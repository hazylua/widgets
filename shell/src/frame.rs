use eframe::egui::{
    CornerRadius, Id, PointerButton, Rect, Sense, Stroke, StrokeKind, Ui, ViewportBuilder,
    ViewportCommand, pos2, vec2,
};
use self_egui::{theme, tokens};

pub const PADDING: f32 = 12.0;
pub const SIDEBAR_PADDING: f32 = 8.0;

const HEAD: f32 = 40.0;

pub struct Places {
    pub head: Rect,
    pub sidebar: Rect,
    pub sheet: Rect,
}

pub fn viewport(size: [f32; 2]) -> ViewportBuilder {
    ViewportBuilder::default()
        .with_inner_size(size)
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
}

// https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/windows/event_loop.rs#L1186
#[cfg(windows)]
pub fn fill(creation: &eframe::CreationContext<'_>) {
    use winit::platform::windows::WindowExtWindows;

    if let Some(window) = creation.winit_window() {
        window.set_undecorated_shadow(false);
    }
}

#[cfg(not(windows))]
pub fn fill(_creation: &eframe::CreationContext<'_>) {}

pub fn show(ui: &mut Ui, sidebar_width: f32) -> Places {
    let whole = ui.max_rect();
    let ground = ui.interact(whole, Id::unique("ground"), Sense::click_and_drag());
    if ground.drag_started_by(PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    let colors = theme::colors(ui);
    let radius = tokens::ROOMY.size_radius_card;
    let line = Stroke::new(1.0, colors.border);
    let (left, top) = (whole.left() + sidebar_width, whole.top() + HEAD);
    ui.painter().rect_filled(whole, radius, colors.room);
    let sheet = Rect::from_min_max(pos2(left, top), whole.max);
    let corners = CornerRadius { se: radius as u8, ..CornerRadius::ZERO };
    ui.painter().rect_filled(sheet, corners, colors.surface);
    ui.painter().hline(whole.x_range(), top, line);
    ui.painter().vline(left, sheet.y_range(), line);
    ui.painter().rect_stroke(whole, radius, line, StrokeKind::Inside);

    let head = Rect::from_min_max(whole.min, pos2(whole.right(), top));
    let sidebar = Rect::from_min_max(pos2(whole.left(), top), pos2(left, whole.bottom()));
    Places {
        head: head.shrink2(vec2(PADDING, 0.0)),
        sidebar: sidebar.shrink(SIDEBAR_PADDING),
        sheet: sheet.shrink(PADDING),
    }
}
