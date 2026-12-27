use eframe::egui::{Rect, Ui, pos2};
use self_egui::theme;

use crate::spectrum::Bar;

pub const BARS: usize = 40;

const GAP: f32 = 2.0;
const CAP: f32 = 2.0;
const CAP_GAP: f32 = 2.0;

pub fn paint(ui: &Ui, place: Rect, bars: &[Bar]) {
    let colors = theme::colors(ui);
    let scale = ui.pixels_per_point();
    let snap = |along: f32| (along * scale).round() / scale;
    let step = (place.width() + GAP) / bars.len() as f32;
    let room = place.height() - CAP - CAP_GAP;
    let painter = ui.painter();
    for (index, bar) in bars.iter().enumerate() {
        let left = snap(place.left() + step * index as f32);
        let right = snap(place.left() + step * (index + 1) as f32 - GAP);
        let top = snap(place.bottom() - (bar.height * room).max(1.0));
        let body = Rect::from_min_max(pos2(left, top), pos2(right, place.bottom()));
        painter.rect_filled(body, 1.0, colors.brand_haze);
        if bar.cap > 0.0 {
            let bottom = snap(place.bottom() - bar.cap * room - CAP_GAP);
            let cap = Rect::from_min_max(pos2(left, bottom - CAP), pos2(right, bottom));
            painter.rect_filled(cap, 0.0, colors.text);
        }
    }
}
