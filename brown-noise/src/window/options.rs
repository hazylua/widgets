use eframe::egui::{Stroke, Ui};
use self_egui::theme;
use self_egui::widgets::{Button, Variant, checkbox, field, select};

use super::Widget;
use crate::messages::message;
use crate::settings::{FADES, Settings};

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
        if wanted != self.settings {
            self.before_reset = None;
            self.apply(ui.ctx(), wanted);
        }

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

fn fade_name(seconds: u32) -> String {
    match seconds {
        0 => message!("fades.none").to_owned(),
        1..60 => message!("fades.seconds", count = seconds),
        _ => message!("fades.minutes", count = seconds / 60),
    }
}
