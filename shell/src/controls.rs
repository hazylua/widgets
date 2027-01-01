use std::f32::consts::TAU;

use eframe::egui::{
    Color32, CursorIcon, Key, Painter, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui,
    Vec2, WidgetInfo, pos2, vec2,
};
use self_egui::{theme, tokens};

const GLYPH: f32 = 16.0;
const GRID: f32 = 24.0;
const ARC_POINTS: u8 = 16;
const TRACK: f32 = 8.0;
const THUMB: f32 = 16.0;
const VALUE_WIDTH: f32 = 36.0;
const BACK_GAP: f32 = 4.0;
const KEY_STEP: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Play,
    Pause,
    Restart,
    Volume,
    Settings,
    Close,
    Update,
    Back,
    Power,
    Tune,
    Folder,
}

impl Glyph {
    fn paint(self, painter: &Painter, rect: Rect, color: Color32) {
        let scale = rect.width() / GRID;
        let stroke = Stroke::new(tokens::SIZE_ICON_STROKE, color);
        let at = |x: f32, y: f32| rect.min + vec2(x, y) * scale;
        let line = |points: &[(f32, f32)]| {
            painter.line(points.iter().map(|&(x, y)| at(x, y)).collect(), stroke);
        };
        let arc = |(x, y): (f32, f32), radius: f32, from: f32, turn: f32| {
            let points = (0..=ARC_POINTS).map(|point| {
                let degrees = from + turn * f32::from(point) / f32::from(ARC_POINTS);
                at(x, y) + radius * scale * Vec2::angled(degrees / 360.0 * TAU)
            });
            painter.line(points.collect(), stroke);
        };
        match self {
            Glyph::Play => {
                let corners = [at(7.0, 4.0), at(20.0, 12.0), at(7.0, 20.0)];
                painter.add(Shape::convex_polygon(corners.to_vec(), color, stroke));
            }
            Glyph::Pause => {
                for left in [6.0, 14.0] {
                    let bar = Rect::from_min_max(at(left, 4.0), at(left + 4.0, 20.0));
                    painter.rect_filled(bar, 1.0, color);
                }
            }
            Glyph::Restart => {
                arc((12.0, 12.0), 9.0, 208.0, 305.0);
                line(&[(3.0, 3.0), (3.0, 8.0), (8.0, 8.0)]);
            }
            Glyph::Volume => {
                line(&[
                    (11.0, 5.0),
                    (6.0, 9.0),
                    (2.0, 9.0),
                    (2.0, 15.0),
                    (6.0, 15.0),
                    (11.0, 19.0),
                    (11.0, 5.0),
                ]);
                arc((12.0, 12.0), 5.0, -37.0, 74.0);
                arc((12.0, 12.0), 9.5, -42.0, 84.0);
            }
            Glyph::Settings => {
                line(&[(3.0, 5.0), (10.0, 5.0)]);
                line(&[(14.0, 5.0), (21.0, 5.0)]);
                line(&[(14.0, 3.0), (14.0, 7.0)]);
                line(&[(3.0, 12.0), (8.0, 12.0)]);
                line(&[(12.0, 12.0), (21.0, 12.0)]);
                line(&[(8.0, 10.0), (8.0, 14.0)]);
                line(&[(3.0, 19.0), (12.0, 19.0)]);
                line(&[(16.0, 19.0), (21.0, 19.0)]);
                line(&[(16.0, 17.0), (16.0, 21.0)]);
            }
            Glyph::Close => {
                line(&[(18.0, 6.0), (6.0, 18.0)]);
                line(&[(6.0, 6.0), (18.0, 18.0)]);
            }
            Glyph::Update => {
                line(&[(12.0, 3.0), (12.0, 15.0)]);
                line(&[(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)]);
                line(&[(4.0, 20.0), (20.0, 20.0)]);
            }
            Glyph::Power => {
                line(&[(12.0, 2.0), (12.0, 12.0)]);
                arc((12.0, 13.0), 9.0, -45.0, 270.0);
            }
            Glyph::Tune => {
                line(&[(9.0, 18.0), (9.0, 5.0), (21.0, 3.0), (21.0, 16.0)]);
                arc((6.0, 18.0), 3.0, 0.0, 360.0);
                arc((18.0, 16.0), 3.0, 0.0, 360.0);
            }
            Glyph::Folder => line(&[
                (2.0, 19.0),
                (2.0, 4.0),
                (9.0, 4.0),
                (12.0, 7.0),
                (22.0, 7.0),
                (22.0, 19.0),
                (2.0, 19.0),
            ]),
            Glyph::Back => line(&[(15.0, 6.0), (9.0, 12.0), (15.0, 18.0)]),
        }
    }
}

pub fn glyph(ui: &mut Ui, glyph: Glyph) {
    let (rect, _) = ui.allocate_exact_size(vec2(GLYPH, tokens::SIZE_CONTROL_H), Sense::hover());
    let place = Rect::from_center_size(rect.center(), Vec2::splat(GLYPH));
    glyph.paint(ui.painter(), place, theme::colors(ui).text_muted);
}

pub fn main_button(ui: &mut Ui, glyph: Glyph, name: &str) -> Response {
    glyph_button(ui, glyph, name, tokens::SIZE_CONTROL_H, filled(ui))
}

pub fn button(ui: &mut Ui, glyph: Glyph, name: &str) -> Response {
    glyph_button(ui, glyph, name, tokens::SIZE_CONTROL_H, quiet(ui))
}

pub fn small_button(ui: &mut Ui, glyph: Glyph, name: &str) -> Response {
    glyph_button(ui, glyph, name, tokens::SIZE_CONTROL_H_SM, quiet(ui))
}

pub fn small_main_button(ui: &mut Ui, glyph: Glyph, name: &str) -> Response {
    glyph_button(ui, glyph, name, tokens::SIZE_CONTROL_H_SM, filled(ui))
}

type Look = (Color32, Color32);

fn filled(ui: &Ui) -> [Look; 2] {
    let colors = theme::colors(ui);
    [
        (colors.accent_fill, colors.accent_contrast),
        (colors.accent_fill_hover, colors.accent_contrast),
    ]
}

fn quiet(ui: &Ui) -> [Look; 2] {
    let colors = theme::colors(ui);
    [(Color32::TRANSPARENT, colors.text_muted), (colors.surface_2, colors.text)]
}

fn glyph_button(ui: &mut Ui, glyph: Glyph, name: &str, side: f32, looks: [Look; 2]) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    let (fill, color) = looks[usize::from(response.hovered())];
    let painter = ui.painter();
    painter.rect_filled(rect, tokens::SIZE_RADIUS_CTL, fill);
    if response.has_focus() {
        let ring = Stroke::new(2.0, theme::colors(ui).accent);
        painter.rect_stroke(rect, tokens::SIZE_RADIUS_CTL, ring, StrokeKind::Outside);
    }
    glyph.paint(painter, Rect::from_center_size(rect.center(), Vec2::splat(GLYPH)), color);
    response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(name)
}

pub fn back_item(ui: &mut Ui, name: &str, action: &str) -> Response {
    let size = vec2(ui.available_width(), tokens::SIZE_CONTROL_H);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), action));
    let colors = theme::colors(ui);
    let (fill, _) = quiet(ui)[usize::from(response.hovered())];
    let painter = ui.painter();
    painter.rect_filled(rect, tokens::SIZE_RADIUS_CTL, fill);
    if response.has_focus() {
        let ring = Stroke::new(2.0, colors.accent);
        painter.rect_stroke(rect, tokens::SIZE_RADIUS_CTL, ring, StrokeKind::Inside);
    }
    let center = pos2(rect.left() + GLYPH / 2.0, rect.center().y);
    let place = Rect::from_center_size(center, Vec2::splat(GLYPH));
    Glyph::Back.paint(painter, place, colors.text_muted);
    let font = theme::semibold(tokens::SIZE_TYPE_BODY);
    let text = painter.layout_no_wrap(name.to_owned(), font, colors.text);
    let corner = pos2(place.right() + BACK_GAP, rect.center().y - text.size().y / 2.0);
    painter.galley(corner, text, colors.text);
    response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(action)
}

pub fn slider(ui: &mut Ui, name: &str, value: &mut f32) -> Response {
    let colors = theme::colors(ui);
    let gap = ui.spacing().item_spacing.x;
    let size = vec2(ui.available_width() - VALUE_WIDTH - gap, tokens::SIZE_CONTROL_H);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let run = rect.x_range().shrink(THUMB / 2.0);

    let before = *value;
    if let Some(pointer) = response.interact_pointer_pos() {
        *value = ((pointer.x - run.min) / run.span()).clamp(0.0, 1.0);
    }
    if response.has_focus() {
        let pressed = |keys: [Key; 2]| {
            ui.input_mut(|input| {
                keys.map(|key| input.count_and_consume_key(Default::default(), key))
                    .iter()
                    .sum::<usize>()
            }) as f32
        };
        let steps =
            pressed([Key::ArrowRight, Key::ArrowUp]) - pressed([Key::ArrowLeft, Key::ArrowDown]);
        *value = (*value + steps * KEY_STEP).clamp(0.0, 1.0);
    }
    *value = (*value * 100.0).round() / 100.0;
    if *value != before {
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), f64::from(*value), name));

    let radius = tokens::SIZE_RADIUS_CTL;
    let painter = ui.painter();
    let track = Rect::from_center_size(rect.center(), vec2(rect.width(), TRACK));
    let outline = Stroke::new(1.0, colors.border_strong);
    painter.rect(track, radius, colors.surface_2, outline, StrokeKind::Inside);
    let center = pos2(run.min + run.span() * *value, rect.center().y);
    let thumb = Rect::from_center_size(center, Vec2::splat(THUMB));
    painter.rect(
        thumb,
        radius,
        colors.accent,
        Stroke::new(2.0, colors.surface),
        StrokeKind::Inside,
    );
    if response.has_focus() {
        painter.rect_stroke(thumb, radius, Stroke::new(2.0, colors.accent), StrokeKind::Outside);
    }

    let (place, _) =
        ui.allocate_exact_size(vec2(VALUE_WIDTH, tokens::SIZE_CONTROL_H), Sense::hover());
    let font = theme::sans(tokens::SIZE_TYPE_SMALL);
    let text = ui.painter().layout_no_wrap(format!("{:.0}%", *value * 100.0), font, colors.text);
    let corner = pos2(place.right() - text.size().x, place.center().y - text.size().y / 2.0);
    ui.painter().galley(corner, text, colors.text);
    response.on_hover_cursor(CursorIcon::PointingHand)
}
