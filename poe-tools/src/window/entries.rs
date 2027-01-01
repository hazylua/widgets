use std::collections::HashMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align2, Color32, ColorImage, FontId, Image, Rect, ScrollArea, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};
use eframe::icon_data::from_png_bytes;
use self_egui::{theme, tokens};

use crate::tools::Shown;
use crate::wire::Entry;

const TILE: Vec2 = vec2(70.0, 76.0);
const PICTURE: f32 = 48.0;
const FRAME: f32 = 2.0;
const NAME_HEIGHT: f32 = 18.0;
const ROW: f32 = 24.0;
const NUMBER: f32 = 24.0;
const FADED: f32 = 0.35;
const EMPTY_MARGIN: f32 = 24.0;

#[derive(Default)]
pub struct Pictures {
    drawn: HashMap<String, (u64, Vec<Option<TextureHandle>>)>,
}

impl Pictures {
    pub fn show(&mut self, ui: &mut Ui, shown: &Shown) {
        if shown.entries.is_empty() {
            show_empty(ui, &shown.tool.when_empty);
            return;
        }
        let drawn = self.drawn.entry(shown.tool.id.clone()).or_default();
        if drawn.0 != shown.version {
            let pictures = shown.entries.iter().map(|entry| load(ui, entry)).collect();
            *drawn = (shown.version, pictures);
        }
        let has_pictures = drawn.1.iter().any(Option::is_some);
        ScrollArea::vertical()
            .id_salt(&shown.tool.id)
            .auto_shrink(false)
            .stick_to_bottom(!has_pictures)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                if has_pictures {
                    ui.horizontal_wrapped(|ui| {
                        for (entry, picture) in shown.entries.iter().zip(&drawn.1) {
                            show_tile(ui, entry, picture.as_ref(), shown.tool.is_on);
                        }
                    });
                } else {
                    for (index, entry) in shown.entries.iter().enumerate() {
                        show_row(ui, entry, index + 1);
                    }
                }
            });
    }
}

fn load(ui: &Ui, entry: &Entry) -> Option<TextureHandle> {
    let bytes = STANDARD.decode(entry.picture.as_ref()?).ok()?;
    let picture = from_png_bytes(&bytes).ok()?;
    let size = [picture.width as usize, picture.height as usize];
    let picture = ColorImage::from_rgba_unmultiplied(size, &picture.rgba);
    Some(ui.ctx().load_texture(&entry.name, picture, TextureOptions::LINEAR))
}

fn show_empty(ui: &mut Ui, text: &str) {
    let color = theme::colors(ui).text_muted;
    let place = ui.max_rect();
    let mut job = LayoutJob::simple(
        text.to_owned(),
        theme::sans(tokens::SIZE_TYPE_SMALL),
        color,
        place.width() - 2.0 * EMPTY_MARGIN,
    );
    job.halign = egui::Align::Center;
    let text = ui.painter().layout_job(job);
    let top = place.center().y - text.size().y / 2.0;
    ui.painter().galley(pos2(place.center().x, top), text, color);
    ui.allocate_space(place.size());
}

fn show_tile(ui: &mut Ui, entry: &Entry, picture: Option<&TextureHandle>, is_tool_on: bool) {
    let (area, response) = ui.allocate_exact_size(TILE, Sense::hover());
    let colors = theme::colors(ui);
    let is_lit = entry.is_on && is_tool_on;
    let place = Rect::from_min_size(area.min + Vec2::splat(FRAME), Vec2::splat(PICTURE));
    let radius = tokens::SIZE_RADIUS_CTL;
    if let Some(picture) = picture {
        let tint = if is_lit { Color32::WHITE } else { Color32::WHITE.gamma_multiply(FADED) };
        Image::new(picture).corner_radius(radius).tint(tint).paint_at(ui, place);
    }
    if is_lit {
        let frame = Stroke::new(FRAME, colors.brand);
        ui.painter().rect_stroke(place, radius, frame, StrokeKind::Outside);
    }
    let color = if is_lit { colors.text } else { colors.text_muted };
    let room = TILE.x - 3.0 * FRAME;
    let middle = pos2(place.left(), place.bottom() + 4.0 + NAME_HEIGHT / 2.0);
    let is_cut =
        show_line(ui, &entry.name, theme::sans(tokens::SIZE_TYPE_META), color, middle, room);
    if is_cut {
        response.on_hover_text(&entry.name);
    }
}

fn show_row(ui: &mut Ui, entry: &Entry, number: usize) {
    let size = vec2(ui.available_width(), ROW);
    let (area, response) = ui.allocate_exact_size(size, Sense::hover());
    let colors = theme::colors(ui);
    ui.painter().text(
        area.left_center(),
        Align2::LEFT_CENTER,
        number,
        theme::sans(tokens::SIZE_TYPE_META),
        colors.text_muted,
    );
    let middle = pos2(area.left() + NUMBER, area.center().y);
    let room = area.width() - NUMBER - tokens::SIZE_SPACE;
    let font = theme::sans(tokens::SIZE_TYPE_SMALL);
    if show_line(ui, &entry.name, font, colors.text, middle, room) {
        response.on_hover_text(&entry.name);
    }
}

fn show_line(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    middle: egui::Pos2,
    room: f32,
) -> bool {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping::truncate_at_width(room);
    let line = ui.painter().layout_job(job);
    let is_cut = line.elided;
    ui.painter().galley(pos2(middle.x, middle.y - line.size().y / 2.0), line, color);
    is_cut
}
