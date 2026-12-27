use eframe::egui::{Label, RichText, Stroke, Ui};
use self_egui::widgets::{Button, Variant, checkbox, field, select};
use self_egui::{theme, tokens};

use super::Widget;
use crate::messages::message;
use crate::settings::{FADES, Settings};
use crate::update::{self, State};

impl Widget {
    pub fn options(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        let line = Stroke::new(1.0, theme::colors(ui).border);
        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), line);
        ui.add_space(8.0);

        let mut wanted = self.settings.clone();
        let names = FADES.map(fade_name);
        let names = names.each_ref().map(String::as_str);
        let chosen = FADES.iter().rposition(|&fade| fade <= wanted.login_fade_seconds);
        let width = ui.available_width();
        let label = message!("settings.loginFade");
        let picked = field(ui, label, "", None, |ui| {
            select(ui, label, &names, chosen.unwrap_or_default(), width)
        });
        if let Some(picked) = picked {
            wanted.login_fade_seconds = FADES[picked];
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        checkbox(ui, &mut wanted.start_at_login, message!("settings.startAtLogin"));
        checkbox(ui, &mut wanted.keep_on_top, message!("settings.keepOnTop"));
        checkbox(ui, &mut wanted.check_for_updates, message!("update.checkAutomatically"));
        if wanted != self.settings {
            self.before_reset = None;
            self.apply(ui.ctx(), wanted);
        }

        ui.add_space(8.0);
        self.version(ui);
        ui.add_space(8.0);
        match self.before_reset.take() {
            Some(before) => {
                let undo = Button::new(Variant::Secondary, message!("settings.undoReset"));
                if ui.add(undo).clicked() {
                    self.apply(ui.ctx(), before);
                } else {
                    self.before_reset = Some(before);
                }
            }
            None => {
                let reset = Button::new(Variant::Secondary, message!("settings.reset"));
                if ui.add(reset).clicked() {
                    self.before_reset = Some(self.settings.clone());
                    self.apply(ui.ctx(), Settings::default());
                }
            }
        }
    }
}

impl Widget {
    fn version(&self, ui: &mut Ui) {
        let state = self.updates.state();
        let version = update::current_version();
        let text = match &state {
            State::Checking => message!("update.checking").to_owned(),
            State::Newest => message!("update.newest", version = version),
            _ => message!("update.version", version = version),
        };
        ui.horizontal(|ui| {
            if let Some(release) = state.offered() {
                let label = message!("update.to", version = release.version);
                if ui.add(Button::new(Variant::Primary, &label)).clicked() {
                    self.updates.update(self.is_playing);
                }
            } else {
                let is_busy = matches!(
                    state,
                    State::Checking | State::Downloading(..) | State::Installing(_)
                );
                let check = Button::new(Variant::Secondary, message!("update.check"));
                if ui.add_enabled(!is_busy, check).clicked() {
                    self.updates.check();
                }
            }
            let text = RichText::new(text)
                .size(tokens::SIZE_TYPE_META)
                .color(theme::colors(ui).text_muted);
            ui.add(Label::new(text).selectable(false).truncate());
        });
    }
}

fn fade_name(seconds: u32) -> String {
    match seconds {
        0 => message!("fades.none").to_owned(),
        1..60 => message!("fades.seconds", count = seconds),
        _ => message!("fades.minutes", count = seconds / 60),
    }
}
