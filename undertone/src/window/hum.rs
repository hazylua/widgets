use eframe::egui::{Align, Context, Layout, Sense, Ui, UiBuilder, vec2};
use self_egui::widgets::{Button, Variant};
use self_egui::{theme, tokens};

use super::{
    FRAME, LONGEST_STEP, PLAYING_HEIGHT, SPECTRUM_HEIGHT, Widget, experiment_title,
    microphone_stopped_text, microphone_text, problem_text, report_line, spectrum_view,
};
use crate::cancel::{Failure, Reduction, State};
use crate::messages::message;

const REPORT_HEIGHT: f32 = 64.0;
const ROW_HEIGHT: f32 = 16.0;
const HERTZ_WIDTH: f32 = 56.0;

impl Widget {
    pub fn follow_microphone(&mut self, ctx: &Context) {
        let seconds = ctx.input(|input| input.stable_dt).min(LONGEST_STEP);
        let (is_on, rate) = if self.matcher.is_listening() {
            self.matcher.copy_latest(&mut self.samples);
            (true, self.matcher.sample_rate())
        } else {
            self.canceler.copy_latest(&mut self.samples);
            (self.canceler.is_on(), self.canceler.sample_rate())
        };
        if is_on && rate > 0 {
            self.microphone_spectrum.follow(&self.samples, rate as f32, seconds);
        } else {
            self.microphone_spectrum.settle(seconds);
        }
        if is_on || !self.microphone_spectrum.is_flat() {
            ctx.request_repaint_after(FRAME);
        }
    }

    pub fn hum(&mut self, ui: &mut Ui) {
        let gap = ui.spacing().item_spacing.y;
        let size = vec2(ui.available_width(), PLAYING_HEIGHT);
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            experiment_title(ui, message!("hum.title"));
        });
        let size = vec2(ui.available_width(), SPECTRUM_HEIGHT - REPORT_HEIGHT - gap);
        let (place, _) = ui.allocate_exact_size(size, Sense::hover());
        spectrum_view::paint(ui, place, self.microphone_spectrum.bars());

        let size = vec2(ui.available_width(), REPORT_HEIGHT);
        let (place, _) = ui.allocate_exact_size(size, Sense::hover());
        let state = self.canceler.state();
        let mut inside = ui.new_child(UiBuilder::new().max_rect(place));
        inside.spacing_mut().item_spacing.y = 0.0;
        report(&mut inside, &state);

        if self.canceler.is_on() {
            if ui.add(Button::new(Variant::Secondary, message!("hum.stop"))).clicked() {
                self.canceler.stop();
            }
        } else if ui.add(Button::new(Variant::Primary, message!("hum.start"))).clicked() {
            self.matcher.stop();
            if let Err(error) = self.canceler.start() {
                self.failure = Some(message!("hum.notStarted", cause = error));
            }
        }
    }
}

fn report(ui: &mut Ui, state: &State) {
    let colors = theme::colors(ui);
    match state {
        State::Off => report_line(ui, message!("hum.place"), colors.text_muted),
        State::Finding => report_line(ui, message!("hum.finding"), colors.text_muted),
        State::Measuring => report_line(ui, message!("hum.measuring"), colors.text_muted),
        State::Canceling(reductions) => {
            for reduction in reductions {
                row(ui, reduction);
            }
        }
        State::Failed(failure) => report_line(ui, &failure_text(failure), colors.danger),
    }
}

fn row(ui: &mut Ui, reduction: &Reduction) {
    let colors = theme::colors(ui);
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    let (place, _) = ui.allocate_exact_size(size, Sense::hover());
    let cells = [
        (0.0, message!("hum.hertz", hertz = reduction.hertz.round()), colors.text_muted),
        (HERTZ_WIDTH, change_text(reduction.decibels), colors.text),
    ];
    for (left, text, color) in cells {
        let font = theme::sans(tokens::SIZE_TYPE_META);
        ui.painter().galley(
            place.min + vec2(left, 0.0),
            ui.painter().layout_no_wrap(text, font, color),
            color,
        );
    }
}

fn change_text(decibels: f32) -> String {
    let change = decibels.round();
    if change > 0.0 {
        message!("hum.louder", decibels = change)
    } else if change < 0.0 {
        message!("hum.quieter", decibels = -change)
    } else {
        message!("hum.unchanged").to_owned()
    }
}

fn failure_text(failure: &Failure) -> String {
    match failure {
        Failure::Microphone(problem) => microphone_text(problem),
        Failure::MicrophoneStopped(problem) => microphone_stopped_text(problem),
        Failure::Speakers(problem) => problem_text(problem),
        Failure::NoHum => message!("hum.noHum").to_owned(),
        Failure::SpeakersNotHeard => message!("hum.speakersNotHeard").to_owned(),
        Failure::SpeakersTooQuiet => message!("hum.speakersTooQuiet").to_owned(),
        Failure::NotQuieter => message!("hum.notQuieter").to_owned(),
    }
}
