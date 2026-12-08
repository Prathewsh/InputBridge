use eframe::egui::{self, Color32, Frame, RichText, Stroke};

pub const BACKGROUND: Color32 = Color32::from_rgb(245, 244, 249);
pub const SURFACE: Color32 = Color32::WHITE;
pub const INK: Color32 = Color32::from_rgb(33, 28, 53);
pub const MUTED: Color32 = Color32::from_rgb(100, 91, 121);
pub const ACCENT: Color32 = Color32::from_rgb(83, 52, 196);
pub const RAIL: Color32 = Color32::from_rgb(31, 24, 50);
pub const RAIL_TEXT: Color32 = Color32::from_rgb(224, 217, 247);
const RAIL_SELECTED: Color32 = Color32::from_rgb(68, 51, 111);
const BORDER: Color32 = Color32::from_rgb(223, 217, 235);
const TINT: Color32 = Color32::from_rgb(237, 232, 253);
const GREEN: Color32 = Color32::from_rgb(30, 111, 75);
const GREEN_TINT: Color32 = Color32::from_rgb(224, 244, 233);

pub const SIDEBAR_WIDTH: f32 = 206.0;

pub fn install(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(12.0, 9.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size.y = 28.0;
    style.visuals = egui::Visuals::light();
    style.visuals.panel_fill = BACKGROUND;
    style.visuals.window_fill = SURFACE;
    style.visuals.extreme_bg_color = SURFACE;
    style.visuals.faint_bg_color = BACKGROUND;
    style.visuals.override_text_color = Some(INK);
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    style.visuals.widgets.inactive.bg_fill = SURFACE;
    style.visuals.widgets.inactive.weak_bg_fill = SURFACE;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    style.visuals.widgets.hovered.bg_fill = TINT;
    style.visuals.widgets.hovered.weak_bg_fill = TINT;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    style.visuals.selection.bg_fill = TINT;
    style.visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    style
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(19.0));
    ctx.set_style(style);
}

pub fn panel(fill: Color32, padding: f32) -> Frame {
    Frame::none().fill(fill).inner_margin(padding)
}

pub fn card(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    panel(SURFACE, 16.0)
        .rounding(14.0)
        .stroke(Stroke::new(1.0, BORDER))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            contents(ui);
        });
}

pub fn title(ui: &mut egui::Ui, title: &str) {
    ui.label(RichText::new(title).size(32.0).strong());
    ui.add_space(7.0);
}

pub fn primary(label: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
        .fill(ACCENT)
        .stroke(Stroke::NONE)
        .rounding(8.0)
        .min_size(egui::vec2(0.0, 34.0))
}

pub fn wordmark(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        let (rect, painter) = ui.allocate_painter(egui::vec2(32.0, 32.0), egui::Sense::hover());
        painter.rect_filled(rect.rect, 9.0, Color32::from_rgb(146, 116, 249));
        let center = rect.rect.center();
        let left = center - egui::vec2(8.0, 0.0);
        let right = center + egui::vec2(8.0, 0.0);
        painter.line_segment([left, right], Stroke::new(2.0, RAIL));
        for point in [left, right] {
            painter.circle_filled(point, 3.0, RAIL);
        }
        ui.label(
            RichText::new("InputBridge")
                .size(20.0)
                .color(Color32::WHITE)
                .strong(),
        );
    });
}

pub fn nav_item(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 39.0), egui::Sense::click());
    if selected || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 8.0, RAIL_SELECTED);
    }
    if response.has_focus() {
        ui.painter()
            .rect_stroke(rect, 8.0, Stroke::new(1.0, RAIL_TEXT));
    }
    if selected {
        let mark = egui::Rect::from_center_size(
            rect.left_center() + egui::vec2(5.0, 0.0),
            egui::vec2(3.0, 17.0),
        );
        ui.painter()
            .rect_filled(mark, 2.0, Color32::from_rgb(191, 169, 255));
    }
    ui.painter().text(
        rect.left_center() + egui::vec2(15.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.0),
        if selected { Color32::WHITE } else { RAIL_TEXT },
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, label)
    });
    response
}

pub fn badge(ui: &mut egui::Ui, text: &str, live: bool) {
    let (fill, foreground) = if live {
        (GREEN_TINT, GREEN)
    } else {
        (TINT, ACCENT)
    };
    Frame::none()
        .fill(fill)
        .rounding(12.0)
        .inner_margin(egui::Margin::symmetric(9.0, 4.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (dot, painter) =
                    ui.allocate_painter(egui::vec2(6.0, 6.0), egui::Sense::hover());
                painter.circle_filled(dot.rect.center(), 3.0, foreground);
                ui.label(RichText::new(text).color(foreground).small().strong());
            });
        });
}

pub fn route_arrow(ui: &mut egui::Ui) {
    let (response, painter) = ui.allocate_painter(egui::Vec2::splat(30.0), egui::Sense::hover());
    let center = response.rect.center();
    painter.circle_filled(center, 15.0, TINT);
    let tip = center + egui::vec2(6.0, 0.0);
    let stroke = Stroke::new(1.7, ACCENT);
    painter.line_segment([center - egui::vec2(6.0, 0.0), tip], stroke);
    for y in [-4.0, 4.0] {
        painter.line_segment([center + egui::vec2(2.0, y), tip], stroke);
    }
}

pub fn stick(ui: &mut egui::Ui, value: (f32, f32)) {
    let diameter = ui.available_width().min(116.0);
    let (rect, painter) = ui.allocate_painter(egui::Vec2::splat(diameter), egui::Sense::hover());
    let center = rect.rect.center();
    let radius = diameter * 0.41;
    painter.circle(center, radius, BACKGROUND, Stroke::new(1.0, BORDER));
    painter.circle_stroke(center, radius * 0.55, Stroke::new(1.0, BORDER));
    for axis in [egui::Vec2::X, egui::Vec2::Y] {
        painter.line_segment(
            [center - axis * radius, center + axis * radius],
            Stroke::new(1.0, BORDER),
        );
    }
    let position = center + egui::vec2(value.0, -value.1) * radius;
    painter.line_segment([center, position], Stroke::new(2.0, ACCENT));
    painter.circle_filled(position, 7.0, TINT);
    painter.circle_filled(position, 4.5, ACCENT);
    ui.label(
        RichText::new(format!("X {:+.2}  Y {:+.2}", value.0, value.1))
            .monospace()
            .small()
            .color(MUTED),
    );
}

pub fn meter(ui: &mut egui::Ui, label: &str, value: f32) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.label(
            RichText::new(format!("{:.0}%", value * 100.0))
                .monospace()
                .small()
                .color(MUTED),
        );
    });
    ui.add(
        egui::ProgressBar::new(value)
            .desired_height(6.0)
            .fill(ACCENT)
            .rounding(4.0),
    );
}

pub fn input_chip(ui: &mut egui::Ui, label: &str, pressed: bool) {
    let (fill, text) = if pressed {
        (ACCENT, Color32::WHITE)
    } else {
        (BACKGROUND, MUTED)
    };
    Frame::none()
        .fill(fill)
        .rounding(6.0)
        .inner_margin(egui::Margin::symmetric(6.0, 3.0))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(RichText::new(label).small().color(text).strong())
                    .wrap_mode(egui::TextWrapMode::Extend),
            )
        });
}
