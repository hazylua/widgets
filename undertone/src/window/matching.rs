use eframe::egui::{Align, Context, Layout, Sense, Ui, UiBuilder, vec2};
use self_egui::widgets::{Button, Variant};
use self_egui::{theme, tokens};

use super::{
    PLAYING_HEIGHT, SPECTRUM_HEIGHT, Widget, experiment_title, microphone_stopped_text,
    microphone_text, report_line, spectrum_view,
};
use crate::matching::{Failure, State};
use crate::messages::message;
use crate::noise::Sound;
use crate::settings::Settings;

const REPORT_HEIGHT: f32 = 32.0;

impl Widget {
    pub fn play_match(&mut self, ctx: &Context) {
        let Some(profile) = self.matcher.take_match() else { return };
        let sound = Sound::Matched(profile);
        self.apply(ctx, Settings { sound, matched: Some(profile), ..self.settings.clone() });
        if !self.is_playing {
            self.play_or_pause();
        }
    }

    pub fn matching(&mut self, ui: &mut Ui) {
        let gap = ui.spacing().item_spacing.y;
        let size = vec2(ui.available_width(), PLAYING_HEIGHT);
        let is_listening = self.matcher.is_listening();
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            experiment_title(ui, message!("match.title"));
            if !is_listening {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.status(ui));
            }
        });

        let below = REPORT_HEIGHT + tokens::SIZE_CONTROL_H + 2.0 * gap;
        let size = vec2(ui.available_width(), SPECTRUM_HEIGHT - below);
        let (place, _) = ui.allocate_exact_size(size, Sense::hover());
        let has_match = matches!(self.settings.sound, Sound::Matched(_));
        let shown =
            if has_match && !is_listening { &self.spectrum } else { &self.microphone_spectrum };
        spectrum_view::paint(ui, place, shown.bars());

        let size = vec2(ui.available_width(), REPORT_HEIGHT);
        let (place, _) = ui.allocate_exact_size(size, Sense::hover());
        self.match_report(&mut ui.new_child(UiBuilder::new().max_rect(place)), has_match);

        if is_listening {
            if ui.add(Button::new(Variant::Secondary, message!("match.stop"))).clicked() {
                self.matcher.stop();
            }
            return;
        }
        let (variant, label) = if has_match {
            (Variant::Secondary, message!("match.again"))
        } else {
            (Variant::Primary, message!("match.start"))
        };
        if ui.add(Button::new(variant, label)).clicked() {
            let window = ui.ctx().clone();
            if let Err(error) = self.matcher.start(move || window.request_repaint()) {
                self.failure = Some(message!("match.notStarted", cause = error));
            }
        }
        if has_match {
            self.player(ui);
        }
    }

    fn match_report(&self, ui: &mut Ui, has_match: bool) {
        let colors = theme::colors(ui);
        match self.matcher.state() {
            State::Listening { seconds_left } => {
                let left = message!("match.listening", count = seconds_left.ceil() as u32);
                report_line(ui, &left, colors.text_muted);
            }
            State::Failed(failure) => report_line(ui, &failure_text(&failure), colors.danger),
            State::Off | State::Matched(_) => {
                let hint = if has_match { message!("match.volume") } else { message!("match.how") };
                report_line(ui, hint, colors.text_muted);
            }
        }
    }
}

fn failure_text(failure: &Failure) -> String {
    match failure {
        Failure::Microphone(problem) => microphone_text(problem),
        Failure::MicrophoneStopped(problem) => microphone_stopped_text(problem),
        Failure::Silence => message!("match.silence").to_owned(),
    }
}
