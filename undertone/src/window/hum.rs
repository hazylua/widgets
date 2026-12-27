use eframe::egui::{Align, Color32, Context, Label, Layout, RichText, Sense, Ui, UiBuilder, vec2};
use self_egui::widgets::{Button, Variant};
use self_egui::{theme, tokens};

use super::{
    FRAME, LONGEST_STEP, PLAYING_HEIGHT, SPECTRUM_HEIGHT, Widget, problem_text, spectrum_view,
};
use crate::cancel::{Failure, Reduction, State};
use crate::messages::message;
use crate::playback::Problem;

const REPORT_HEIGHT: f32 = 64.0;
const ROW_HEIGHT: f32 = 16.0;
const HERTZ_WIDTH: f32 = 56.0;

impl Widget {
    pub fn follow_microphone(&mut self, ctx: &Context) {
        let seconds = ctx.input(|input| input.stable_dt).min(LONGEST_STEP);
        let rate = self.canceler.sample_rate();
        let is_on = self.canceler.is_on();
        if is_on && rate > 0 {
            self.canceler.copy_latest(&mut self.samples);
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
            let title =
                RichText::new(message!("hum.title")).font(theme::semibold(tokens::SIZE_TYPE_BODY));
            ui.add(Label::new(title).selectable(false));
            let note =
                RichText::new(message!("hum.experimental")).color(theme::colors(ui).text_muted);
            ui.add(Label::new(note).selectable(false));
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
        } else if ui.add(Button::new(Variant::Primary, message!("hum.start"))).clicked()
            && let Err(error) = self.canceler.start()
        {
            self.failure = Some(message!("hum.notStarted", cause = error));
        }
    }
}

fn report(ui: &mut Ui, state: &State) {
    let colors = theme::colors(ui);
    match state {
        State::Off => line(ui, message!("hum.place"), colors.text_muted),
        State::Finding => line(ui, message!("hum.finding"), colors.text_muted),
        State::Measuring => line(ui, message!("hum.measuring"), colors.text_muted),
        State::Canceling(reductions) => {
            for reduction in reductions {
                row(ui, reduction);
            }
        }
        State::Failed(failure) => line(ui, &failure_text(failure), colors.danger),
    }
}

fn line(ui: &mut Ui, text: &str, color: Color32) {
    let text = RichText::new(text).size(tokens::SIZE_TYPE_META).color(color);
    ui.add(Label::new(text).selectable(false).wrap());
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
        Failure::Microphone(Problem::NoDevice) | Failure::MicrophoneStopped(Problem::NoDevice) => {
            message!("hum.noMicrophone").to_owned()
        }
        Failure::Microphone(Problem::Refused(cause)) => {
            message!("hum.microphoneRefused", cause = cause)
        }
        Failure::MicrophoneStopped(Problem::Refused(cause)) => {
            message!("hum.microphoneStopped", cause = cause)
        }
        Failure::Speakers(problem) => problem_text(problem),
        Failure::NoHum => message!("hum.noHum").to_owned(),
        Failure::SpeakersNotHeard => message!("hum.speakersNotHeard").to_owned(),
        Failure::SpeakersTooQuiet => message!("hum.speakersTooQuiet").to_owned(),
        Failure::NotQuieter => message!("hum.notQuieter").to_owned(),
    }
}
