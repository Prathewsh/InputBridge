use eframe::egui::{self, Align2, Color32, FontId, Mesh, Rect, Shape, Stroke, Vec2};

use crate::ui_style::ACCENT;
use crate::virtual_controller::{VirtualButton, VirtualControllerState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControllerSkin {
    Xbox,
    DualShock4,
    DualSense,
    Switch,
    Generic,
}

impl ControllerSkin {
    pub fn detect(name: &str, vendor: Option<u16>, product: Option<u16>) -> Self {
        let name = name.to_ascii_lowercase();
        match (vendor, product) {
            (Some(0x054c), Some(0x05c4 | 0x09cc)) => Self::DualShock4,
            (Some(0x054c), Some(0x0ce6 | 0x0df2)) => Self::DualSense,
            (Some(0x045e), Some(0x028e | 0x0b20)) => Self::Xbox,
            _ if name.contains("dualsense") || name.contains("ps5") => Self::DualSense,
            _ if name.contains("dualshock 4") || name.contains("dualshock4") => Self::DualShock4,
            _ if name.contains("xbox") => Self::Xbox,
            _ if name.contains("switch pro")
                || (vendor == Some(0x057e) && name.contains("pro controller")) =>
            {
                Self::Switch
            }
            _ => Self::Generic,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Xbox => "Xbox layout",
            Self::DualShock4 => "DualShock 4 layout",
            Self::DualSense => "DualSense layout",
            Self::Switch => "Switch Pro layout",
            Self::Generic => "Standard gamepad layout",
        }
    }

    fn draw_artwork(self, ui: &mut egui::Ui, state: &VirtualControllerState) {
        use VirtualButton::*;
        macro_rules! asset {
            ($name:literal) => {
                match self {
                    Self::Xbox => egui::include_image!(concat!(
                        "../assets/controllers/templates/xbox-one/",
                        $name,
                        ".svg"
                    )),
                    Self::DualShock4 => egui::include_image!(concat!(
                        "../assets/controllers/templates/ds4/",
                        $name,
                        ".svg"
                    )),
                    _ => egui::include_image!(concat!(
                        "../assets/controllers/templates/dualsense/",
                        $name,
                        ".png"
                    )),
                }
            };
        }
        let xbox = self == Self::Xbox;
        let ds5 = self == Self::DualSense;
        let size = if xbox {
            Vec2::new(750.0, 630.0)
        } else if ds5 {
            Vec2::new(1200.0, 700.0)
        } else {
            Vec2::new(806.0, 599.0)
        };
        let scale = (ui.available_width() / size.x).min(310.0 / size.y);
        let (rect, _) = ui.allocate_exact_size(size * scale, egui::Sense::hover());
        let sprite = |source, xy: Vec2, dimensions: Vec2, sheet: Vec2, offset: Vec2| {
            let uv = Rect::from_min_max(
                egui::pos2(offset.x / sheet.x, offset.y / sheet.y),
                egui::pos2(
                    (offset.x + dimensions.x) / sheet.x,
                    (offset.y + dimensions.y) / sheet.y,
                ),
            );
            // Rasterize the whole sheet at its displayed scale before cropping a cell.
            // Loading at the cell size shrinks every button in the sheet several times.
            let image = egui::Image::new(source).fit_to_exact_size(sheet * scale);
            if let Ok(egui::load::TexturePoll::Ready { texture }) =
                image.load_for_size(ui.ctx(), sheet * scale)
            {
                ui.painter().image(
                    texture.id,
                    Rect::from_min_size(rect.min + xy * scale, dimensions * scale),
                    uv,
                    Color32::WHITE,
                );
            }
        };
        egui::Image::new(if ds5 {
            asset!("base-white")
        } else {
            asset!("base-black")
        })
        .paint_at(ui, rect);
        let face = if xbox {
            [
                (540.0, 303.0),
                (590.0, 253.0),
                (490.0, 253.0),
                (540.0, 202.0),
            ]
        } else if ds5 {
            [
                (820.0, 316.0),
                (880.0, 257.0),
                (762.0, 257.0),
                (820.0, 197.0),
            ]
        } else {
            [
                (623.0, 273.0),
                (681.0, 215.0),
                (567.0, 215.0),
                (623.0, 159.0),
            ]
        };
        let unit = if xbox { 53.0 } else { 56.0 };
        for (index, ((x, y), button)) in
            face.into_iter().zip([South, East, West, North]).enumerate()
        {
            sprite(
                asset!("buttons"),
                Vec2::new(x, y),
                Vec2::splat(unit),
                Vec2::new(unit * 4.0, unit * 2.0),
                Vec2::new(
                    index as f32 * unit,
                    if state.pressed.contains(&button) {
                        unit
                    } else {
                        0.0
                    },
                ),
            );
        }
        let sticks = if xbox {
            [(144.0, 239.0), (432.0, 352.0)]
        } else if ds5 {
            [(422.0, 348.0), (681.0, 348.0)]
        } else {
            [(228.0, 308.0), (484.0, 308.0)]
        };
        for (index, ((x, y), (button, value))) in sticks
            .into_iter()
            .zip([
                (LeftStickPress, state.left_stick),
                (RightStickPress, state.right_stick),
            ])
            .enumerate()
        {
            let source = match self {
                Self::Xbox => {
                    egui::include_image!("../assets/controllers/templates/xbox-one/stick.svg")
                }
                Self::DualShock4 => {
                    egui::include_image!("../assets/controllers/templates/ds4/sticks.svg")
                }
                _ => egui::include_image!("../assets/controllers/templates/dualsense/sticks.png"),
            };
            let width = if xbox { 83.0 } else { 94.0 };
            let offset = if xbox {
                if state.pressed.contains(&button) {
                    0.0
                } else {
                    85.0
                }
            } else if state.pressed.contains(&button) {
                96.0 * (index + 1) as f32
            } else {
                0.0
            };
            sprite(
                source,
                Vec2::new(x + value.0 * 12.0, y - value.1 * 12.0),
                Vec2::splat(width),
                Vec2::new(
                    if xbox { 168.77 } else { 286.0 },
                    if xbox { 83.383 } else { 94.0 },
                ),
                Vec2::new(offset, 0.0),
            );
        }
        if !xbox {
            let origin = if ds5 {
                Vec2::new(286.0, 220.0)
            } else {
                Vec2::new(92.0, 181.0)
            };
            for (button, position, dimensions, offset) in [
                (
                    DPadUp,
                    Vec2::new(44.0, 0.0),
                    Vec2::new(36.0, 52.0),
                    Vec2::new(37.0, 0.0),
                ),
                (
                    DPadDown,
                    Vec2::new(44.0, 74.0),
                    Vec2::new(36.0, 52.0),
                    Vec2::ZERO,
                ),
                (
                    DPadLeft,
                    Vec2::new(0.0, 44.0),
                    Vec2::new(52.0, 36.0),
                    Vec2::new(74.5, 0.0),
                ),
                (
                    DPadRight,
                    Vec2::new(73.0, 44.0),
                    Vec2::new(52.0, 36.0),
                    Vec2::new(126.5, 0.0),
                ),
            ] {
                sprite(
                    asset!("dpad"),
                    origin + position,
                    dimensions,
                    Vec2::new(178.5, 104.0),
                    offset
                        + Vec2::new(
                            0.0,
                            if state.pressed.contains(&button) {
                                52.0
                            } else {
                                0.0
                            },
                        ),
                );
            }
        }
        // Highlight the remaining physical controls without obscuring the original artwork.
        let positions = if xbox {
            [
                (278.0, 365.0),
                (278.0, 440.0),
                (240.0, 400.0),
                (315.0, 400.0),
                (185.0, 150.0),
                (560.0, 150.0),
                (195.0, 60.0),
                (550.0, 60.0),
                (322.0, 280.0),
                (430.0, 280.0),
                (375.0, 235.0),
            ]
        } else if ds5 {
            [
                (348.0, 240.0),
                (348.0, 326.0),
                (305.0, 282.0),
                (390.0, 282.0),
                (350.0, 150.0),
                (850.0, 150.0),
                (350.0, 75.0),
                (850.0, 75.0),
                (410.0, 200.0),
                (786.0, 200.0),
                (596.0, 385.0),
            ]
        } else {
            [
                (154.0, 205.0),
                (154.0, 283.0),
                (112.0, 243.0),
                (196.0, 243.0),
                (158.0, 105.0),
                (648.0, 105.0),
                (158.0, 45.0),
                (648.0, 45.0),
                (241.0, 165.0),
                (565.0, 165.0),
                (403.0, 361.0),
            ]
        };
        for ((x, y), button) in positions.into_iter().zip([
            DPadUp,
            DPadDown,
            DPadLeft,
            DPadRight,
            LeftBumper,
            RightBumper,
            LeftTriggerBtn,
            RightTriggerBtn,
            Select,
            Start,
            Guide,
        ]) {
            let pressure = match button {
                LeftTriggerBtn => state.left_trigger,
                RightTriggerBtn => state.right_trigger,
                _ => f32::from(state.pressed.contains(&button)),
            };
            if pressure > 0.0 {
                ui.painter().circle_filled(
                    rect.min + Vec2::new(x, y) * scale,
                    16.0 * scale,
                    ACCENT.gamma_multiply(pressure),
                );
            }
        }
    }

    pub fn draw(self, ui: &mut egui::Ui, state: &VirtualControllerState) {
        if matches!(self, Self::Xbox | Self::DualShock4 | Self::DualSense) {
            self.draw_artwork(ui, state);
            return;
        }
        use VirtualButton::*;

        let scale = (ui.available_width() / 350.0).min(1.28);
        let (response, paint) =
            ui.allocate_painter(egui::vec2(350.0, 190.0) * scale, egui::Sense::hover());
        let origin = response.rect.min;
        let point = |x, y| origin + egui::vec2(x, y) * scale;
        let panel = |x, y, w, h| Rect::from_min_size(point(x, y), Vec2::new(w, h) * scale);
        let line = |width, color| Stroke::new(width * scale, color);

        let sony = matches!(self, Self::DualShock4 | Self::DualSense);
        let (shell_top, shell_bottom, edge) = match self {
            Self::Xbox => (
                Color32::from_rgb(63, 77, 72),
                Color32::from_rgb(36, 47, 44),
                Color32::from_rgb(25, 36, 33),
            ),
            Self::DualShock4 => (
                Color32::from_rgb(67, 70, 85),
                Color32::from_rgb(39, 41, 55),
                Color32::from_rgb(25, 27, 38),
            ),
            Self::DualSense => (
                Color32::from_rgb(249, 249, 253),
                Color32::from_rgb(201, 204, 222),
                Color32::from_rgb(106, 109, 137),
            ),
            Self::Switch => (
                Color32::from_rgb(78, 83, 93),
                Color32::from_rgb(43, 48, 58),
                Color32::from_rgb(29, 33, 41),
            ),
            Self::Generic => (
                Color32::from_rgb(97, 89, 121),
                Color32::from_rgb(58, 49, 82),
                Color32::from_rgb(44, 36, 65),
            ),
        };
        let well = Color32::from_rgb(28, 27, 38);
        let face = Color32::from_rgb(54, 52, 68);
        let bright = Color32::from_rgb(239, 235, 250);
        let lit = |button| {
            if state.pressed.contains(&button) {
                ACCENT
            } else {
                face
            }
        };

        // Shoulder and trigger controls sit behind the shell.
        for (x, bumper, trigger, amount) in [
            (62.0, LeftBumper, LeftTriggerBtn, state.left_trigger),
            (221.0, RightBumper, RightTriggerBtn, state.right_trigger),
        ] {
            paint.rect_filled(panel(x + 10.0, 5.0, 47.0, 24.0), 8.0 * scale, lit(trigger));
            if amount > 0.0 {
                paint.rect_filled(
                    panel(x + 15.0, 10.0, 37.0 * amount, 4.0),
                    2.0 * scale,
                    Color32::from_rgb(177, 151, 255),
                );
            }
            paint.rect_filled(panel(x, 23.0, 67.0, 15.0), 6.0 * scale, lit(bumper));
        }

        // Mirror the right grip around the center of the body.
        let right = [
            (175.0, 37.0),
            (216.0, 33.0),
            (249.0, 31.0),
            (274.0, 38.0),
            (294.0, 53.0),
            (307.0, 76.0),
            (318.0, 111.0),
            (322.0, 141.0),
            (319.0, 157.0),
            (309.0, 168.0),
            (294.0, 170.0),
            (282.0, 164.0),
            (268.0, 150.0),
            (254.0, 133.0),
            (238.0, 125.0),
            (216.0, 123.0),
            (175.0, 123.0),
        ];
        let outline: Vec<_> = right
            .into_iter()
            .chain(
                right
                    .into_iter()
                    .rev()
                    .skip(1)
                    .take(right.len() - 2)
                    .map(|(x, y)| (350.0 - x, y)),
            )
            .collect();
        let mut mesh = Mesh::default();
        mesh.colored_vertex(
            point(175.0, 86.0),
            shell_top.lerp_to_gamma(shell_bottom, 0.45),
        );
        for &(x, y) in &outline {
            mesh.colored_vertex(
                point(x, y),
                shell_top.lerp_to_gamma(shell_bottom, (y - 31.0) / 139.0),
            );
        }
        for i in 0..outline.len() as u32 {
            mesh.add_triangle(0, i + 1, (i + 1) % outline.len() as u32 + 1);
        }
        paint.add(mesh);
        paint.add(Shape::closed_line(
            outline.into_iter().map(|(x, y)| point(x, y)).collect(),
            line(2.0, edge),
        ));

        let button = |x, y, radius, control, label: &str, color| {
            let center = point(x, y);
            paint.circle(center, radius * scale, lit(control), line(1.0, well));
            if !label.is_empty() {
                let text = if state.pressed.contains(&control) {
                    Color32::WHITE
                } else {
                    color
                };
                paint.text(
                    center,
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional((radius + 1.0) * scale),
                    text,
                );
            }
        };

        let (dpad_x, dpad_y) = if sony { (89.0, 73.0) } else { (128.0, 103.0) };
        paint.circle_filled(point(dpad_x, dpad_y), 20.0 * scale, well);
        for (dx, dy, control) in [
            (0.0, -10.0, DPadUp),
            (10.0, 0.0, DPadRight),
            (0.0, 10.0, DPadDown),
            (-10.0, 0.0, DPadLeft),
        ] {
            button(dpad_x + dx, dpad_y + dy, 6.0, control, "", bright);
        }

        let face_labels = match self {
            Self::Xbox => ["A", "B", "X", "Y"],
            Self::Switch => ["B", "A", "Y", "X"],
            Self::DualShock4 | Self::DualSense => [""; 4],
            Self::Generic => ["1", "2", "3", "4"],
        };
        for (((dx, dy, control), label), color) in [
            (0.0, 15.0, South),
            (15.0, 0.0, East),
            (-15.0, 0.0, West),
            (0.0, -15.0, North),
        ]
        .into_iter()
        .zip(face_labels)
        .zip([
            Color32::from_rgb(160, 223, 175),
            Color32::from_rgb(255, 161, 178),
            Color32::from_rgb(165, 202, 255),
            Color32::from_rgb(255, 226, 151),
        ]) {
            button(261.0 + dx, 73.0 + dy, 8.5, control, label, color);
            if sony {
                let center = point(261.0 + dx, 73.0 + dy);
                let size = 3.4 * scale;
                let stroke = line(
                    1.15,
                    if state.pressed.contains(&control) {
                        Color32::WHITE
                    } else {
                        color
                    },
                );
                match control {
                    South => {
                        for y in [-size, size] {
                            paint.line_segment(
                                [center + Vec2::new(-size, y), center + Vec2::new(size, -y)],
                                stroke,
                            );
                        }
                    }
                    East => {
                        paint.circle_stroke(center, size, stroke);
                    }
                    West => {
                        paint.rect_stroke(
                            Rect::from_center_size(center, Vec2::splat(2.0 * size)),
                            0.0,
                            stroke,
                        );
                    }
                    North => {
                        paint.add(Shape::closed_line(
                            vec![
                                center + Vec2::new(0.0, -size),
                                center + Vec2::new(size, size),
                                center + Vec2::new(-size, size),
                            ],
                            stroke,
                        ));
                    }
                    _ => unreachable!("only face buttons have PlayStation symbols"),
                }
            }
        }

        if sony {
            let pad = panel(143.0, 45.0, 64.0, 30.0);
            paint.rect_filled(pad, 5.0 * scale, well);
            paint.rect_stroke(
                pad,
                5.0 * scale,
                line(1.0, Color32::from_rgb(115, 105, 154)),
            );
        }
        let (left_x, left_y, right_x) = if sony {
            (125.0, 101.0, 225.0)
        } else {
            (84.0, 73.0, 221.0)
        };
        for (x, y, control, value) in [
            (left_x, left_y, LeftStickPress, state.left_stick),
            (right_x, 101.0, RightStickPress, state.right_stick),
        ] {
            paint.circle_filled(point(x, y), 18.0 * scale, well);
            let center = point(x + value.0 * 7.0, y - value.1 * 7.0);
            paint.circle(
                center,
                12.0 * scale,
                lit(control),
                line(1.3, Color32::from_rgb(117, 112, 138)),
            );
            paint.circle_stroke(center, 8.0 * scale, line(1.0, well));
        }

        let (left, right, y, home_y) = if sony {
            (129.0, 221.0, 60.0, 100.0)
        } else {
            (151.0, 199.0, 77.0, 53.0)
        };
        button(left, y, 6.0, Select, "−", bright);
        button(right, y, 6.0, Start, "+", bright);
        button(175.0, home_y, 7.0, Guide, "•", bright);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_skin_renders_with_pressed_inputs() {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let mut state = VirtualControllerState::default();
        for pressed in [false, true] {
            if pressed {
                state.pressed.insert(VirtualButton::South);
            }
            for skin in [
                ControllerSkin::Xbox,
                ControllerSkin::DualShock4,
                ControllerSkin::DualSense,
                ControllerSkin::Switch,
                ControllerSkin::Generic,
            ] {
                let frame = ctx.run(egui::RawInput::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| skin.draw(ui, &state));
                });
                assert!(!frame.shapes.is_empty(), "{skin:?}");
            }
        }
    }

    #[test]
    fn known_devices_and_reported_names_select_their_layout() {
        use ControllerSkin::*;
        for (name, vendor, product, expected) in [
            (
                "Wireless Controller",
                Some(0x054c),
                Some(0x09cc),
                DualShock4,
            ),
            ("Xbox Elite", None, None, Xbox),
            ("DualSense Wireless Controller", None, None, DualSense),
            ("Pro Controller", Some(0x057e), None, Switch),
            ("Wireless Controller", None, None, Generic),
        ] {
            assert_eq!(ControllerSkin::detect(name, vendor, product), expected);
        }
    }
}
