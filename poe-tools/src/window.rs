mod entries;

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use eframe::egui::{
    self, Align, Context, Layout, RichText, Sense, Ui, UiBuilder, Vec2, ViewportCommand, pos2,
    text::{LayoutJob, TextWrapping},
    vec2,
};
use eframe::icon_data::from_png_bytes;
use self_egui::theme::{self, Labels};
use self_egui::tokens;
use self_egui::widgets::{Button, NavItem, Variant, select, wordmark};
use widget_shell::controls::{self, Glyph};
use widget_shell::frame;
use widget_shell::instance::{Call, Instance};
use widget_shell::taskbar;

use crate::messages::message;
use crate::python::{News, Python};
use crate::tools::{Shown, Tools};
use crate::tray::{self, Tray};
use crate::wire::{self, Request};
use entries::Pictures;

const WIDTH: f32 = 460.0;
const HEIGHT: f32 = 336.0;
const SIDEBAR_WIDTH: f32 = 140.0;
const TITLE_HEIGHT: f32 = 20.0;
const SECTION_HEIGHT: f32 = 24.0;
const SECTION_PADDING: f32 = 11.0;
const MESSAGE_LINES: usize = 2;
const MESSAGE_HEIGHT: f32 =
    MESSAGE_LINES as f32 * tokens::SIZE_TYPE_META * tokens::LINE_HEIGHT_TYPE_META;
const KEY_WIDTH: f32 = 84.0;
const GAP: f32 = 8.0;
const DOT: f32 = 6.0;
const DOT_MARGIN: f32 = 12.0;
const CALL_CHECK: Duration = Duration::from_millis(300);

pub fn run(folder: PathBuf, instance: Instance) -> anyhow::Result<()> {
    let tray = Tray::show().inspect_err(|error| eprintln!("no tray icon: {error}")).ok();
    let mut viewport = frame::viewport([WIDTH, HEIGHT])
        .with_app_id("poe-tools")
        .with_title(message!("window.title"))
        .with_icon(from_png_bytes(include_bytes!("../icons/window.png"))?);
    if cfg!(windows) && tray.is_some() {
        viewport = viewport.with_taskbar(false);
    }
    let options = eframe::NativeOptions {
        viewport,
        persistence_path: Some(folder.join("window.ron")),
        ..Default::default()
    };
    eframe::run_native(
        "poe-tools",
        options,
        Box::new(move |creation| {
            let ctx = &creation.egui_ctx;
            theme::install(ctx, Labels { close: message!("window.hide"), menu: "" });
            frame::fill(creation);
            if let Some(tray) = &tray {
                tray.wake(ctx);
            }
            Ok(Box::new(Widget::new(folder, instance, tray, ctx)?))
        }),
    )
    .map_err(|error| anyhow::anyhow!("{error}"))
}

struct Widget {
    folder: PathBuf,
    python: Option<Python>,
    failure: Option<String>,
    tools: Tools,
    pictures: Pictures,
    tray: Option<Tray>,
    calls: Receiver<Call>,
    is_hidden: bool,
}

impl Widget {
    fn new(
        folder: PathBuf,
        instance: Instance,
        tray: Option<Tray>,
        ctx: &Context,
    ) -> anyhow::Result<Self> {
        let calls = listen_for_calls(instance, ctx.clone())?;
        let mut widget = Self {
            folder,
            python: None,
            failure: None,
            tools: Tools::default(),
            pictures: Pictures::default(),
            tray,
            calls,
            is_hidden: false,
        };
        widget.start_python(ctx);
        Ok(widget)
    }

    fn start_python(&mut self, ctx: &Context) {
        self.python = None;
        let window = ctx.clone();
        match Python::start(&self.folder, move || window.request_repaint()) {
            Ok(python) => (self.python, self.failure) = (Some(python), None),
            Err(failure) => self.failure = Some(failure),
        }
    }

    fn hear_python(&mut self) {
        while let Some(news) = self.python.as_ref().and_then(Python::news) {
            match news {
                News::Report(report) => self.tools.hear(report),
                News::Ended => {
                    self.python = None;
                    self.tools.list.clear();
                    self.pictures = Pictures::default();
                    self.failure = Some(message!("python.ended").to_owned());
                }
            }
        }
    }

    fn ask(&mut self, request: &Request) {
        if let Some(python) = &mut self.python {
            python.ask(request);
        }
    }

    fn set_hidden(&mut self, ctx: &Context, is_hidden: bool) {
        self.is_hidden = is_hidden;
        ctx.send_viewport_cmd(ViewportCommand::Visible(!is_hidden));
        if !is_hidden {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
    }

    fn leave_screen(&mut self, ctx: &Context) {
        match &self.tray {
            Some(_) if taskbar::has_tray() => self.set_hidden(ctx, true),
            Some(_) => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            None => ctx.send_viewport_cmd(ViewportCommand::Close),
        }
    }

    fn head(&mut self, ui: &mut Ui) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let close =
                if self.tray.is_some() { message!("window.hide") } else { message!("window.quit") };
            if controls::small_button(ui, Glyph::Close, close).clicked() {
                self.leave_screen(ui.ctx());
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                wordmark(ui, "poe-tools");
            });
        });
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = tokens::SIZE_SPACE / 2.0;
        let mut section = "";
        for (index, shown) in self.tools.list.iter().enumerate() {
            if shown.tool.section != section {
                section = &shown.tool.section;
                section_title(ui, section);
            }
            let is_picked = index == self.tools.picked;
            let item = ui.add(NavItem::new(&shown.tool.name).selected(is_picked));
            let colors = theme::colors(ui);
            let tone = match (shown.has_failed, shown.tool.is_on) {
                (true, _) => Some(colors.danger),
                (false, true) => Some(colors.success),
                (false, false) => None,
            };
            if let Some(tone) = tone {
                let center = pos2(item.rect.right() - DOT_MARGIN, item.rect.center().y);
                ui.painter().circle_filled(center, DOT / 2.0, tone);
            }
            if item.clicked() {
                self.tools.picked = index;
            }
        }
    }

    fn sheet(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        if let Some(failure) = self.failure.clone() {
            let text = RichText::new(failure).color(theme::colors(ui).danger);
            ui.add(egui::Label::new(text).wrap());
            if ui.add(Button::new(Variant::Secondary, message!("python.start"))).clicked() {
                self.start_python(ui.ctx());
            }
            return;
        }
        let Some(shown) = self.tools.picked() else {
            let text = RichText::new(message!("python.starting"));
            ui.add(egui::Label::new(text.color(theme::colors(ui).text_muted)).selectable(false));
            return;
        };
        title(ui, &shown.tool.name);
        let below = GAP + MESSAGE_HEIGHT + GAP + tokens::SIZE_CONTROL_H;
        let room = vec2(ui.available_width(), ui.available_height() - below);
        let (place, _) = ui.allocate_exact_size(room, Sense::hover());
        ui.scope_builder(UiBuilder::new().max_rect(place), |ui| {
            self.pictures.show(ui, shown);
        });
        message_lines(ui, shown);
        if let Some(request) = tool_controls(ui, shown) {
            self.ask(&request);
        }
    }
}

impl eframe::App for Widget {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let requests: Vec<tray::Request> =
            self.tray.as_ref().map(|tray| tray.requests().collect()).unwrap_or_default();
        for request in requests {
            match request {
                tray::Request::Show => self.set_hidden(ctx, false),
                tray::Request::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
        if let Some(tray) = &mut self.tray {
            tray.match_taskbar();
        }
        let calls: Vec<Call> = self.calls.try_iter().collect();
        for call in calls {
            match call {
                Call::Show => self.set_hidden(ctx, false),
                Call::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
        self.hear_python();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        if self.is_hidden {
            ui.ctx().send_viewport_cmd(ViewportCommand::Visible(false));
            return;
        }
        let places = frame::show(ui, SIDEBAR_WIDTH);
        ui.scope_builder(UiBuilder::new().max_rect(places.head), |ui| self.head(ui));
        ui.scope_builder(UiBuilder::new().max_rect(places.sidebar), |ui| self.sidebar(ui));
        ui.scope_builder(UiBuilder::new().max_rect(places.sheet), |ui| self.sheet(ui));
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }
}

fn section_title(ui: &mut Ui, section: &str) {
    let size = vec2(ui.available_width(), SECTION_HEIGHT);
    let (place, _) = ui.allocate_exact_size(size, Sense::hover());
    let color = theme::colors(ui).text_muted;
    let font = theme::sans(tokens::SIZE_TYPE_META);
    let text = ui.painter().layout_no_wrap(section.to_owned(), font, color);
    let corner = pos2(place.left() + SECTION_PADDING, place.center().y - text.size().y / 2.0);
    ui.painter().galley(corner, text, color);
}

fn title(ui: &mut Ui, name: &str) {
    let size = vec2(ui.available_width(), TITLE_HEIGHT);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        let name = RichText::new(name).font(theme::semibold(tokens::SIZE_TYPE_BODY));
        ui.add(egui::Label::new(name).selectable(false));
    });
}

fn message_lines(ui: &mut Ui, shown: &Shown) {
    let colors = theme::colors(ui);
    let color = if shown.is_failure { colors.danger } else { colors.text_muted };
    let (place, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), MESSAGE_HEIGHT), Sense::hover());
    let font = theme::sans(tokens::SIZE_TYPE_META);
    let mut job = LayoutJob::simple(shown.message.clone(), font, color, place.width());
    job.wrap = TextWrapping { max_rows: MESSAGE_LINES, ..job.wrap };
    let text = ui.painter().layout_job(job);
    let is_cut = text.elided;
    ui.painter().galley(place.min, text, color);
    if is_cut {
        response.on_hover_text(&shown.message);
    }
}

fn tool_controls(ui: &mut Ui, shown: &Shown) -> Option<Request> {
    let tool = &shown.tool;
    let choose = |is_on, key: &str| {
        Some(Request::Choose { tool: tool.id.clone(), is_on, key: key.to_owned() })
    };
    ui.horizontal(|ui| {
        let mut request = None;
        let power = if tool.is_on {
            controls::main_button(ui, Glyph::Power, message!("tools.turnOff"))
        } else {
            controls::button(ui, Glyph::Power, message!("tools.turnOn"))
        };
        if power.clicked() {
            request = choose(!tool.is_on, &tool.key);
        }
        let keys: Vec<&str> = tool.free_keys.iter().map(String::as_str).collect();
        let chosen = keys.iter().position(|&key| key == tool.key).unwrap_or_default();
        let picked = ui
            .scope(|ui| select(ui, &tool.key_label, &keys, chosen, KEY_WIDTH))
            .inner
            .filter(|&picked| picked != chosen);
        if let Some(picked) = picked {
            request = choose(tool.is_on, keys[picked]);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for (index, button) in tool.buttons.iter().enumerate().rev() {
                let glyph = match button.glyph {
                    wire::Glyph::Folder => Glyph::Folder,
                    wire::Glyph::Tune => Glyph::Tune,
                };
                if controls::button(ui, glyph, &button.label).clicked() {
                    request = Some(Request::Press { tool: tool.id.clone(), button: index });
                }
            }
        });
        request
    })
    .inner
}

fn listen_for_calls(instance: Instance, ctx: Context) -> std::io::Result<Receiver<Call>> {
    let (sender, calls) = mpsc::channel();
    let listen = move || {
        let mut was_light = taskbar::is_light();
        loop {
            thread::sleep(CALL_CHECK);
            let is_light = taskbar::is_light();
            if std::mem::replace(&mut was_light, is_light) != is_light {
                ctx.request_repaint();
            }
            if let Some(call) = instance.take_call() {
                let _window_closed = sender.send(call);
                ctx.request_repaint();
            }
        }
    };
    thread::Builder::new().name("calls".to_owned()).spawn(listen)?;
    Ok(calls)
}
