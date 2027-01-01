use eframe::egui::{Key, Modifiers, Response, Stroke, Ui, UiBuilder, vec2};
use self_egui::widgets::NavItem;
use self_egui::{theme, tokens};

use crate::messages::message;
use crate::noise::{Color, Profile, Sound};
use widget_shell::controls;

const SLIDE: f32 = 16.0;
const DIVIDER_SPACE: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Noise,
    Match,
    Hum,
}

pub struct Sidebar {
    opened: Option<Color>,
    page: Page,
    last_presets: [Sound; Color::ALL.len()],
    moves_focus: bool,
}

impl Sidebar {
    pub fn new(playing: Sound) -> Self {
        let page = if matches!(playing, Sound::Matched(_)) { Page::Match } else { Page::Noise };
        Self {
            opened: None,
            page,
            last_presets: Color::ALL.map(|color| color.presets()[0]),
            moves_focus: false,
        }
    }

    pub fn page(&self) -> Page {
        self.page
    }

    pub fn show(&mut self, ui: &mut Ui, playing: Sound, matched: Option<Profile>) -> Option<Sound> {
        if let Some(color) = Color::of(playing) {
            self.last_presets[color as usize] = playing;
        }
        let id = ui.scope_id().with("presets");
        let is_open = self.opened.is_some();
        let share = ui.ctx().animate_bool_with_time(id, is_open, tokens::DURATION_FAST);
        let (shown, from) = if is_open { (share, SLIDE) } else { (1.0 - share, -SLIDE) };
        let place = ui.max_rect().translate(vec2(from * (1.0 - shown), 0.0));
        ui.scope_builder(UiBuilder::new().max_rect(place), |ui| {
            ui.multiply_opacity(shown);
            ui.spacing_mut().item_spacing.y = tokens::SIZE_SPACE / 2.0;
            match self.opened {
                Some(color) => self.presets(ui, color, playing),
                None => self.pages(ui, playing, matched),
            }
        })
        .inner
    }

    fn pages(&mut self, ui: &mut Ui, playing: Sound, matched: Option<Profile>) -> Option<Sound> {
        let current = Color::of(playing);
        let mut picked = None;
        for color in Color::ALL {
            let is_shown = Some(color) == current && self.page == Page::Noise;
            let item = ui.add(NavItem::new(color_name(color)).selected(is_shown));
            if Some(color) == current && self.opened.is_none() {
                self.take_focus(&item);
            }
            if item.clicked() {
                self.page = Page::Noise;
                self.open(Some(color), &item);
                picked = Some(self.last_presets[color as usize]);
            }
        }
        ui.add_space(DIVIDER_SPACE);
        let line = Stroke::new(1.0, theme::colors(ui).border);
        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), line);
        ui.add_space(DIVIDER_SPACE);
        let pages = [(Page::Match, message!("match.title")), (Page::Hum, message!("hum.title"))];
        for (page, title) in pages {
            if ui.add(NavItem::new(title).selected(self.page == page)).clicked() {
                self.page = page;
                if page == Page::Match {
                    picked = matched.map(Sound::Matched);
                }
            }
        }
        picked.filter(|&sound| sound != playing)
    }

    fn presets(&mut self, ui: &mut Ui, color: Color, playing: Sound) -> Option<Sound> {
        let back = controls::back_item(ui, color_name(color), message!("sidebar.back"));
        let is_left = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        if back.clicked() || is_left {
            self.open(None, &back);
            self.moves_focus |= is_left;
        }
        let mut picked = None;
        for &sound in color.presets() {
            let item = ui.add(NavItem::new(preset_name(sound)).selected(sound == playing));
            if sound == playing && self.opened.is_some() {
                self.take_focus(&item);
            }
            if item.clicked() {
                picked = Some(sound);
            }
        }
        picked.filter(|&sound| sound != playing)
    }

    fn open(&mut self, color: Option<Color>, item: &Response) {
        self.opened = color;
        self.moves_focus = item.has_focus();
        item.ctx.request_repaint();
    }

    fn take_focus(&mut self, item: &Response) {
        if std::mem::take(&mut self.moves_focus) {
            item.request_focus();
        }
    }
}

pub fn color_name(color: Color) -> &'static str {
    match color {
        Color::White => message!("colors.white"),
        Color::Violet => message!("colors.violet"),
        Color::Blue => message!("colors.blue"),
        Color::Green => message!("colors.green"),
        Color::Pink => message!("colors.pink"),
        Color::Brown => message!("colors.brown"),
    }
}

pub fn preset_name(sound: Sound) -> &'static str {
    match sound {
        Sound::White | Sound::Violet | Sound::Blue | Sound::Green | Sound::Pink | Sound::Brown => {
            message!("presets.plain")
        }
        Sound::SoftWhite
        | Sound::SoftViolet
        | Sound::SoftBlue
        | Sound::SoftGreen
        | Sound::SoftPink => message!("presets.soft"),
        Sound::SwellViolet | Sound::SwellBlue | Sound::SwellGreen => message!("presets.swell"),
        Sound::Deep => message!("presets.deep"),
        Sound::Bright => message!("presets.bright"),
        Sound::Waves => message!("presets.waves"),
        Sound::Rain => message!("presets.rain"),
        Sound::Wind => message!("presets.wind"),
        Sound::Stream => message!("presets.stream"),
        Sound::Cabin => message!("presets.airplane"),
        Sound::Fan => message!("presets.fan"),
        Sound::Train => message!("presets.train"),
        Sound::Matched(_) => message!("match.title"),
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Context, Event, RawInput};
    use self_egui::theme::Labels;

    use super::*;
    use crate::noise::BANDS;

    fn press(ctx: &Context, sidebar: &mut Sidebar, playing: &mut Sound, key: Key) {
        let press = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        for events in [vec![press(true)], vec![press(false)], vec![]] {
            let mut picked = None;
            let mut output = ctx.run_ui(RawInput { events, ..RawInput::default() }, |ui| {
                picked = picked.or(sidebar.show(ui, *playing, Some(Profile([0; BANDS]))));
            });
            output.textures_delta.clear();
            *playing = picked.unwrap_or(*playing);
        }
    }

    #[test]
    fn a_noise_and_its_preset_can_be_picked_with_the_keyboard() {
        let ctx = Context::default();
        theme::install(&ctx, Labels { close: "", menu: "" });
        let (mut sidebar, mut playing) = (Sidebar::new(Sound::Brown), Sound::Brown);

        press(&ctx, &mut sidebar, &mut playing, Key::Tab);
        press(&ctx, &mut sidebar, &mut playing, Key::Enter);
        assert_eq!((sidebar.opened, playing), (Some(Color::White), Sound::White));

        press(&ctx, &mut sidebar, &mut playing, Key::ArrowDown);
        press(&ctx, &mut sidebar, &mut playing, Key::Enter);
        assert_eq!((sidebar.opened, playing), (Some(Color::White), Sound::SoftWhite));

        press(&ctx, &mut sidebar, &mut playing, Key::Escape);
        assert_eq!((sidebar.opened, playing), (None, Sound::SoftWhite));

        press(&ctx, &mut sidebar, &mut playing, Key::ArrowDown);
        press(&ctx, &mut sidebar, &mut playing, Key::Enter);
        press(&ctx, &mut sidebar, &mut playing, Key::Escape);
        press(&ctx, &mut sidebar, &mut playing, Key::ArrowUp);
        press(&ctx, &mut sidebar, &mut playing, Key::Enter);
        assert_eq!((sidebar.opened, playing), (Some(Color::White), Sound::SoftWhite));
    }

    #[test]
    fn the_other_pages_open_and_close_with_the_keyboard() {
        let ctx = Context::default();
        theme::install(&ctx, Labels { close: "", menu: "" });
        let (mut sidebar, mut playing) = (Sidebar::new(Sound::White), Sound::White);

        press(&ctx, &mut sidebar, &mut playing, Key::Tab);
        for _ in Color::ALL {
            press(&ctx, &mut sidebar, &mut playing, Key::ArrowDown);
        }
        press(&ctx, &mut sidebar, &mut playing, Key::Enter);
        assert_eq!((sidebar.page(), playing), (Page::Match, Sound::Matched(Profile([0; BANDS]))));
        press(&ctx, &mut sidebar, &mut playing, Key::ArrowDown);
        press(&ctx, &mut sidebar, &mut playing, Key::Enter);
        assert_eq!(sidebar.page(), Page::Hum);

        press(&ctx, &mut sidebar, &mut playing, Key::ArrowUp);
        for _ in Color::ALL {
            press(&ctx, &mut sidebar, &mut playing, Key::ArrowUp);
        }
        press(&ctx, &mut sidebar, &mut playing, Key::Enter);
        assert_eq!(sidebar.page(), Page::Noise);
        assert_eq!((sidebar.opened, playing), (Some(Color::White), Sound::White));
    }
}
