mod controls;
mod options;
mod spectrum_view;

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Context, Frame, IconData, Id, Key, Layout, Margin, PointerButton, Rect,
    Sense, Stroke, Ui, Vec2, ViewportBuilder, ViewportCommand, WindowLevel, vec2,
};
use self_egui::theme::{self, Labels};
use self_egui::tokens;
use self_egui::widgets::segmented;

use crate::instance::{Call, Instance};
use crate::messages::message;
use crate::noise::{Section, Sound};
use crate::playback::{Playback, Problem, TAPPED};
use crate::settings::Settings;
use crate::spectrum::Spectrum;
use crate::start::Options;
use crate::tray::{Request, Tray};
use crate::update::{self, State, Updates};
use crate::{autostart, icon};
use controls::Glyph;

pub const SHORT_FADE: f32 = 1.0;

const PAUSE_FADE: f32 = 0.6;
const WIDTH: f32 = 330.0;
const HEIGHT: f32 = 276.0;
const HEIGHT_WITH_OPTIONS: f32 = 536.0;
const FAILURE_HEIGHT: f32 = 36.0;
const PADDING: i8 = 12;
const SPECTRUM_HEIGHT: f32 = 96.0;
const FRAME: Duration = Duration::from_millis(33);
const LONGEST_STEP: f32 = 0.1;
const CALL_CHECK: Duration = Duration::from_millis(500);
const UPDATED_SHOWN: Duration = Duration::from_secs(60);
const ICON_SIZE: u32 = 64;

pub struct Start {
    pub options: Options,
    pub folder: PathBuf,
    pub instance: Instance,
    pub settings: Settings,
    pub playback: Playback,
}

pub fn run(start: Start) -> anyhow::Result<()> {
    let tray = Tray::show().inspect_err(|error| eprintln!("no tray icon: {error}")).ok();
    let is_hidden = start.settings.is_hidden && tray.is_some();
    let level =
        if start.settings.keep_on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
    let mut viewport = ViewportBuilder::default()
        .with_app_id("undertone")
        .with_title(message!("window.title"))
        .with_icon(IconData { rgba: icon::draw(ICON_SIZE), width: ICON_SIZE, height: ICON_SIZE })
        .with_inner_size([WIDTH, HEIGHT])
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_window_level(level)
        .with_active(start.options.is_by_hand())
        .with_visible(!is_hidden);
    if cfg!(windows) && tray.is_some() {
        viewport = viewport.with_taskbar(false);
    }
    let options = eframe::NativeOptions {
        viewport,
        persistence_path: Some(start.folder.join("window.ron")),
        ..Default::default()
    };
    eframe::run_native(
        "undertone",
        options,
        Box::new(move |creation| {
            let ctx = &creation.egui_ctx;
            theme::install(
                ctx,
                Labels { close: message!("window.hide"), menu: message!("window.settings") },
            );
            #[cfg(windows)]
            fill_the_frame(creation);
            if let Some(tray) = &tray {
                tray.wake(ctx);
            }
            Ok(Box::new(Widget::new(start, tray, is_hidden, ctx)?))
        }),
    )
    .map_err(|error| anyhow::anyhow!("{error}"))
}

// https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/windows/event_loop.rs#L1186
#[cfg(windows)]
fn fill_the_frame(creation: &eframe::CreationContext<'_>) {
    use winit::platform::windows::WindowExtWindows;

    if let Some(window) = creation.winit_window() {
        window.set_undecorated_shadow(false);
    }
}

struct Widget {
    folder: PathBuf,
    settings: Settings,
    before_reset: Option<Settings>,
    playback: Playback,
    last_sounds: [Sound; Section::ALL.len()],
    spectrum: Spectrum,
    samples: Vec<f32>,
    tray: Option<Tray>,
    calls: Receiver<Call>,
    updates: Updates,
    updated: Option<Instant>,
    is_playing: bool,
    is_hidden: bool,
    has_options: bool,
    shown_height: f32,
    failure: Option<String>,
}

impl Widget {
    fn new(
        start: Start,
        tray: Option<Tray>,
        is_hidden: bool,
        ctx: &Context,
    ) -> anyhow::Result<Self> {
        let calls = listen_for_calls(start.instance, ctx.clone())?;
        let window = ctx.clone();
        let is_automatic = start.settings.check_for_updates;
        let updates =
            Updates::start(&start.folder, is_automatic, move || window.request_repaint())?;
        let is_newer = start.options.updated_from.as_deref().map(update::is_newer_than);
        let log = update::log(&start.folder);
        let failure =
            (is_newer == Some(false)).then(|| message!("update.failed", log = log.display()));
        Ok(Self {
            folder: start.folder,
            settings: start.settings,
            before_reset: None,
            playback: start.playback,
            last_sounds: Section::ALL.map(|section| section.sounds()[0]),
            spectrum: Spectrum::new(TAPPED, spectrum_view::BARS),
            samples: vec![0.0; TAPPED],
            tray,
            calls,
            updates,
            updated: (is_newer == Some(true)).then(Instant::now),
            is_playing: !start.options.is_paused,
            is_hidden,
            has_options: false,
            shown_height: 0.0,
            failure,
        })
    }

    fn play_or_pause(&mut self) {
        self.is_playing = !self.is_playing;
        if self.is_playing {
            self.playback.play(SHORT_FADE);
        } else {
            self.playback.pause(PAUSE_FADE);
        }
        self.name_tray_action();
    }

    fn restart(&mut self) {
        self.is_playing = true;
        self.playback.restart((self.settings.login_fade_seconds as f32).max(SHORT_FADE));
        self.name_tray_action();
    }

    fn name_tray_action(&self) {
        if let Some(tray) = &self.tray {
            tray.set_playing(self.is_playing);
        }
    }

    fn set_hidden(&mut self, ctx: &Context, is_hidden: bool) {
        self.is_hidden = is_hidden;
        self.settings.is_hidden = is_hidden;
        self.save();
        ctx.send_viewport_cmd(ViewportCommand::Visible(!is_hidden));
        if !is_hidden {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
    }

    fn leave_screen(&mut self, ctx: &Context) {
        match &self.tray {
            Some(tray) if tray.is_visible() => self.set_hidden(ctx, true),
            Some(_) => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            None => ctx.send_viewport_cmd(ViewportCommand::Close),
        }
    }

    fn save(&mut self) {
        self.failure = self
            .settings
            .save(&self.folder)
            .err()
            .map(|error| message!("settings.notSaved", cause = error));
    }

    fn apply(&mut self, ctx: &Context, wanted: Settings) {
        let old = std::mem::replace(&mut self.settings, wanted);
        let new = &self.settings;
        if new.sound != old.sound {
            self.playback.set_sound(new.sound);
        }
        if new.volume != old.volume {
            self.playback.set_volume(new.volume);
        }
        if new.keep_on_top != old.keep_on_top {
            let level =
                if new.keep_on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
        }
        let autostart = (new.start_at_login != old.start_at_login)
            .then(|| autostart::set(new.start_at_login))
            .and_then(Result::err);
        if autostart.is_some() {
            self.settings.start_at_login = old.start_at_login;
        }
        self.updates.set_automatic(self.settings.check_for_updates);
        self.save();
        if let Some(error) = autostart {
            self.failure = Some(message!("settings.startAtLoginFailed", cause = error));
        }
    }

    fn follow_sound(&mut self, ctx: &Context) {
        let seconds = ctx.input(|input| input.stable_dt).min(LONGEST_STEP);
        let is_sounding = self.playback.is_sounding();
        if is_sounding {
            self.playback.copy_latest(&mut self.samples);
            self.spectrum.follow(&self.samples, self.playback.sample_rate() as f32, seconds);
        } else {
            self.spectrum.settle(seconds);
        }
        if is_sounding || self.is_playing || !self.spectrum.is_flat() {
            ctx.request_repaint_after(FRAME);
        }
    }

    fn fit(&mut self, ctx: &Context) {
        let height = match (self.has_options, self.failure_text()) {
            (false, _) => HEIGHT,
            (true, None) => HEIGHT_WITH_OPTIONS,
            (true, Some(_)) => HEIGHT_WITH_OPTIONS + FAILURE_HEIGHT,
        };
        if self.shown_height != height {
            self.shown_height = height;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(WIDTH, height)));
        }
    }

    fn head(&mut self, ui: &mut Ui) {
        let size = vec2(ui.available_width(), tokens::SIZE_CONTROL_H_SM);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let close =
                if self.tray.is_some() { message!("window.hide") } else { message!("window.quit") };
            if controls::small_button(ui, Glyph::Close, close).clicked() {
                self.leave_screen(ui.ctx());
            }
            let settings = if self.has_options {
                message!("window.closeSettings")
            } else {
                message!("window.settings")
            };
            if controls::small_button(ui, Glyph::Settings, settings).clicked() {
                self.has_options = !self.has_options;
                self.before_reset = None;
            }
            if let Some(release) = self.updates.state().offered() {
                let update = message!("update.to", version = release.version);
                if controls::small_main_button(ui, Glyph::Update, &update).clicked() {
                    self.updates.update(self.is_playing);
                }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let title = egui::RichText::new(message!("window.title"))
                    .font(theme::semibold(tokens::SIZE_TYPE_SMALL));
                ui.add(egui::Label::new(title).selectable(false));
                self.status(ui);
            });
        });
    }

    fn status(&self, ui: &mut Ui) {
        let colors = theme::colors(ui);
        let left = self.playback.seconds_left_rising();
        let (text, color) = if let Some(progress) = update_progress(&self.updates.state()) {
            (progress, colors.text_muted)
        } else if let Some(problem) = self.playback.problem().filter(|_| self.is_playing) {
            (problem_text(&problem), colors.danger)
        } else if self.is_playing && left > SHORT_FADE {
            (message!("status.fading", time = clock(left)), colors.text_muted)
        } else if self.updated.is_some_and(|updated| updated.elapsed() < UPDATED_SHOWN) {
            let version = update::current_version();
            (message!("update.updated", version = version), colors.text_muted)
        } else {
            return;
        };
        let text = egui::RichText::new(text).size(tokens::SIZE_TYPE_META).color(color);
        ui.add(egui::Label::new(text).selectable(false).truncate());
    }

    fn player(&mut self, ui: &mut Ui) {
        let mut wanted = self.settings.clone();
        let mut section = Section::of(wanted.sound);
        let names = Section::ALL.map(|section| (section, section_name(section)));
        let is_moved = segmented(ui, &mut section, &names);
        if is_moved {
            self.last_sounds[Section::of(wanted.sound) as usize] = wanted.sound;
            wanted.sound = self.last_sounds[section as usize];
        }
        let names: Vec<_> =
            section.sounds().iter().map(|&sound| (sound, sound_name(sound))).collect();
        if segmented(ui, &mut wanted.sound, &names) || is_moved {
            self.apply(ui.ctx(), wanted.clone());
        }
        ui.horizontal(|ui| {
            let (glyph, name) = if self.is_playing {
                (Glyph::Pause, message!("controls.pause"))
            } else {
                (Glyph::Play, message!("controls.play"))
            };
            if controls::main_button(ui, glyph, name).clicked() {
                self.play_or_pause();
            }
            if controls::button(ui, Glyph::Restart, message!("controls.restart")).clicked() {
                self.restart();
            }
            let name = message!("controls.volume");
            controls::glyph(ui, Glyph::Volume);
            let slider = controls::slider(ui, name, &mut wanted.volume);
            if slider.changed() {
                self.settings.volume = wanted.volume;
                self.playback.set_volume(wanted.volume);
            }
            if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
                self.save();
            }
        });
    }
}

impl eframe::App for Widget {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let requests: Vec<Request> =
            self.tray.as_ref().map(|tray| tray.requests().collect()).unwrap_or_default();
        for request in requests {
            match request {
                Request::Show => self.set_hidden(ctx, false),
                Request::PlayOrPause => self.play_or_pause(),
                Request::Update => self.updates.update(self.is_playing),
                Request::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
        if let Some(tray) = &mut self.tray {
            tray.offer_update(self.updates.state().offered().map(|release| release.version));
        }
        let calls: Vec<Call> = self.calls.try_iter().collect();
        for call in calls {
            match call {
                Call::Show => self.set_hidden(ctx, false),
                Call::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.is_hidden {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            return;
        }
        self.fit(&ctx);
        self.follow_sound(&ctx);

        let whole = ui.max_rect();
        let ground = ui.interact(whole, Id::unique("ground"), Sense::click_and_drag());
        if ground.drag_started_by(PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let colors = theme::colors(ui);
        let radius = tokens::ROOMY.size_radius_card;
        ui.painter().rect(
            whole,
            radius,
            colors.surface,
            Stroke::new(1.0, colors.border),
            egui::StrokeKind::Inside,
        );
        Frame::new().inner_margin(Margin::same(PADDING)).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(8.0);
            self.head(ui);
            let size = vec2(ui.available_width(), SPECTRUM_HEIGHT);
            let (place, _) = ui.allocate_exact_size(size, Sense::hover());
            spectrum_view::paint(ui, place, self.spectrum.bars());
            self.player(ui);
            if self.has_options {
                self.options(ui);
            }
        });
        self.failure(ui, whole);

        let is_free = ctx.memory(|memory| memory.focused().is_none());
        if is_free && ctx.input(|input| input.key_pressed(Key::Space)) {
            self.play_or_pause();
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }
}

impl Widget {
    fn failure_text(&self) -> Option<String> {
        match self.updates.state() {
            State::NotUpdated(_, cause) => Some(message!("update.notUpdated", cause = cause)),
            State::NotChecked(cause) if self.has_options => {
                Some(message!("update.notChecked", cause = cause))
            }
            _ => self.failure.clone(),
        }
    }

    fn failure(&self, ui: &mut Ui, whole: Rect) {
        let Some(failure) = self.failure_text() else { return };
        let colors = theme::colors(ui);
        let font = theme::sans(tokens::SIZE_TYPE_META);
        let room = whole.width() - 2.0 * f32::from(PADDING);
        let text = ui.painter().layout(failure, font, colors.danger, room);
        let place = Align2::LEFT_BOTTOM
            .anchor_size(whole.left_bottom() + vec2(f32::from(PADDING), -4.0), text.size());
        ui.painter().rect_filled(place.expand(4.0), tokens::SIZE_RADIUS_CTL, colors.surface);
        ui.painter().galley(place.min, text, colors.danger);
    }
}

fn listen_for_calls(instance: Instance, ctx: Context) -> std::io::Result<Receiver<Call>> {
    let (sender, calls) = mpsc::channel();
    let listen = move || {
        loop {
            thread::sleep(CALL_CHECK);
            if let Some(call) = instance.take_call() {
                let _window_closed = sender.send(call);
                ctx.request_repaint();
            }
        }
    };
    thread::Builder::new().name("calls".to_owned()).spawn(listen)?;
    Ok(calls)
}

fn section_name(section: Section) -> &'static str {
    match section {
        Section::Brown => message!("sections.brown"),
        Section::Colors => message!("sections.colors"),
        Section::Nature => message!("sections.nature"),
        Section::Machines => message!("sections.machines"),
    }
}

fn sound_name(sound: Sound) -> &'static str {
    match sound {
        Sound::Brown => message!("sounds.brown"),
        Sound::Deep => message!("sounds.deep"),
        Sound::Bright => message!("sounds.bright"),
        Sound::White => message!("sounds.white"),
        Sound::Pink => message!("sounds.pink"),
        Sound::Green => message!("sounds.green"),
        Sound::Blue => message!("sounds.blue"),
        Sound::Violet => message!("sounds.violet"),
        Sound::Waves => message!("sounds.waves"),
        Sound::Rain => message!("sounds.rain"),
        Sound::Wind => message!("sounds.wind"),
        Sound::Stream => message!("sounds.stream"),
        Sound::Cabin => message!("sounds.cabin"),
        Sound::Fan => message!("sounds.fan"),
        Sound::Train => message!("sounds.train"),
    }
}

fn update_progress(state: &State) -> Option<String> {
    match state {
        State::Downloading(_, done) => {
            Some(message!("update.downloading", percent = (done * 100.0) as u32))
        }
        State::Installing(release) => {
            Some(message!("update.installing", version = release.version))
        }
        _ => None,
    }
}

fn problem_text(problem: &Problem) -> String {
    match problem {
        Problem::NoDevice => message!("status.noDevice").to_owned(),
        Problem::Refused(cause) => message!("status.refused", cause = cause),
    }
}

fn clock(seconds: f32) -> String {
    let seconds = seconds.ceil() as u32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_down_in_whole_seconds() {
        assert_eq!(clock(59.2), "1:00");
        assert_eq!(clock(42.0), "0:42");
        assert_eq!(clock(1800.0), "30:00");
    }
}
