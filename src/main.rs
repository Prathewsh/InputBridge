mod controller_skin;
mod deadzone;
mod device_hiding;
mod hid_extras;
mod mapping;
mod profile;
mod ui_style;
mod virtual_controller;

use controller_skin::ControllerSkin;
use deadzone::{DeadzoneMode, StickCalibration};
use eframe::egui;
use gilrs::{
    ev::filter::axis_dpad_to_button, Axis, Button, EventType, Gamepad, GamepadId, Gilrs,
    GilrsBuilder,
};
use mapping::{evaluate_mapping, KeyboardTarget, StickDirection};
use profile::{GameProfile, ProfileManager};
use std::collections::HashSet;
use virtual_controller::{ControllerOutput, OutputKind, VirtualButton, VirtualControllerState};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 920.0])
            .with_min_inner_size([760.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native(
        "InputBridge",
        options,
        Box::new(|cc| {
            ui_style::install(&cc.egui_ctx);
            Ok(Box::new(InputBridgeApp::new()))
        }),
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Tab {
    Profiles,
    KeyboardMap,
    ControllerMap,
    Deadzone,
    VirtualOutput,
}

struct InputBridgeApp {
    tab: Tab,
    profile_mgr: ProfileManager,
    profiles: Vec<GameProfile>,
    saved_profiles: Vec<GameProfile>,
    active_idx: usize,
    new_profile_name: String,
    pending_delete: Option<usize>,
    new_key_input: String,
    new_key_target_is_stick: bool,
    new_key_button: VirtualButton,
    new_key_stick: StickDirection,
    gilrs: Option<Gilrs>,
    input_id: Option<GamepadId>,
    physical: VirtualControllerState,
    output_kind: OutputKind,
    virtual_ctrl: ControllerOutput,
    status_msg: String,
}

impl InputBridgeApp {
    fn new() -> Self {
        let gilrs = GilrsBuilder::new()
            .with_default_filters(false)
            .set_update_state(false)
            .build()
            .ok();
        Self::with_inputs(ProfileManager::new("profiles"), gilrs)
    }

    fn with_inputs(profile_mgr: ProfileManager, gilrs: Option<Gilrs>) -> Self {
        let profiles = profile_mgr.load_all();

        Self {
            tab: Tab::VirtualOutput,
            profile_mgr,
            saved_profiles: profiles.clone(),
            profiles,
            active_idx: 0,
            new_profile_name: String::new(),
            pending_delete: None,
            new_key_input: String::new(),
            new_key_target_is_stick: false,
            new_key_button: VirtualButton::South,
            new_key_stick: StickDirection::LeftUp,
            gilrs,
            input_id: None,
            physical: VirtualControllerState::default(),
            output_kind: OutputKind::Preview,
            virtual_ctrl: ControllerOutput::preview(),
            status_msg: "Ready".to_string(),
        }
    }

    fn active_profile(&mut self) -> &mut GameProfile {
        &mut self.profiles[self.active_idx]
    }

    fn poll_physical_controllers(&mut self) {
        let Some(gilrs) = &mut self.gilrs else {
            return;
        };
        // Keep D-pad translation and let the active profile apply the stick deadzone.
        while let Some(event) = gilrs.next_event() {
            if self.virtual_ctrl.is_publishing()
                && self.input_id == Some(event.id)
                && matches!(event.event, EventType::Disconnected)
            {
                self.virtual_ctrl.stop();
                self.status_msg = "Input controller disconnected. Output stopped.".into();
            }
            if let Some(event) = axis_dpad_to_button(Some(event), gilrs) {
                gilrs.update(&event);
            }
        }
        gilrs.inc();
        if self.input_id.is_none() {
            self.input_id = gilrs.gamepads().next().map(|(id, _)| id);
        }
        self.physical = self
            .input_id
            .and_then(|id| gilrs.connected_gamepad(id))
            .map(read_controller)
            .unwrap_or_default();
    }

    fn update_output(&mut self, ctx: &egui::Context, had_keyboard_focus: bool) {
        let keyboard_available = !had_keyboard_focus && !ctx.wants_keyboard_input();
        let pressed_keys = ctx.input(|input| {
            let mut keys = HashSet::new();
            if input.focused && keyboard_available {
                keys.extend(input.keys_down.iter().map(|key| format!("{key:?}")));
                for (pressed, name) in [
                    (input.modifiers.shift, "Shift"),
                    (input.modifiers.ctrl, "Control"),
                    (input.modifiers.alt, "Alt"),
                    (input.modifiers.mac_cmd, "Command"),
                ] {
                    if pressed {
                        keys.insert(name.to_owned());
                    }
                }
            }
            keys
        });

        let profile = &self.profiles[self.active_idx];
        let output = evaluate_mapping(
            &profile.mapping,
            &pressed_keys,
            &self.physical,
            &profile.left_stick,
            &profile.right_stick,
        );
        if let Err(error) = self.virtual_ctrl.submit(output) {
            self.status_msg = error;
        }
    }

    fn profile_is_modified(&self, index: usize) -> bool {
        self.profiles[index] != self.saved_profiles[index]
    }

    fn save_active_profile(&mut self) {
        let profile = &self.profiles[self.active_idx];
        self.status_msg = match self.profile_mgr.save(profile) {
            Ok(_) => {
                self.saved_profiles[self.active_idx] = profile.clone();
                format!("Saved {}", profile.name)
            }
            Err(error) => format!("Save failed: {error}"),
        };
    }
}

impl eframe::App for InputBridgeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_physical_controllers();
        self.draw(ctx);
    }
}

impl InputBridgeApp {
    fn draw(&mut self, ctx: &egui::Context) {
        let had_keyboard_focus = ctx.wants_keyboard_input();

        egui::SidePanel::left("navigation")
            .resizable(false)
            .exact_width(ui_style::SIDEBAR_WIDTH)
            .frame(ui_style::panel(ui_style::RAIL, 14.0))
            .show(ctx, |ui| {
                ui.add_space(10.0);
                ui_style::wordmark(ui);
                ui.add_space(25.0);
                for (tab, label) in [
                    (Tab::VirtualOutput, "Controller conversion"),
                    (Tab::Profiles, "Profiles"),
                    (Tab::KeyboardMap, "Keyboard mapping"),
                    (Tab::ControllerMap, "Controller mapping"),
                    (Tab::Deadzone, "Stick calibration"),
                ] {
                    if ui_style::nav_item(ui, label, self.tab == tab).clicked() {
                        self.tab = tab;
                        self.pending_delete = None;
                    }
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(5.0);
                    ui.label(
                        egui::RichText::new(self.input_name())
                            .color(ui_style::RAIL_TEXT)
                            .small(),
                    );
                    ui.label(
                        egui::RichText::new("Physical controller")
                            .color(egui::Color32::WHITE)
                            .strong(),
                    );
                });
            });

        egui::TopBottomPanel::bottom("status")
            .frame(ui_style::panel(ui_style::SURFACE, 8.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let status = match self.virtual_ctrl.active() {
                        Some(OutputKind::Preview) => "Preview running",
                        Some(kind) => kind.label(),
                        None => "Output stopped",
                    };
                    ui.label(egui::RichText::new(status).color(ui_style::ACCENT));
                    ui.separator();
                    ui.add(egui::Label::new(&self.status_msg).truncate())
                        .on_hover_text(&self.status_msg);
                });
            });

        egui::CentralPanel::default()
            .frame(ui_style::panel(ui_style::BACKGROUND, 24.0))
            .show(ctx, |ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        if ui.button("Save profile").clicked() {
                            self.save_active_profile();
                        }
                        if self.profile_is_modified(self.active_idx) {
                            ui.label("Unsaved changes");
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let name = &self.profiles[self.active_idx].name;
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(format!("Profile  /  {name}"))
                                        .color(ui_style::MUTED)
                                        .strong(),
                                )
                                .truncate(),
                            );
                        });
                    },
                );
                ui.add_space(16.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .id_salt(self.tab)
                    .show(ui, |ui| match self.tab {
                        Tab::Profiles => self.ui_profiles(ui),
                        Tab::KeyboardMap => self.ui_keyboard_map(ui),
                        Tab::ControllerMap => self.ui_controller_map(ui),
                        Tab::Deadzone => self.ui_deadzone(ui),
                        Tab::VirtualOutput => self.ui_virtual_output(ui),
                    });
            });

        self.update_output(ctx, had_keyboard_focus);
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}

impl InputBridgeApp {
    fn ui_profiles(&mut self, ui: &mut egui::Ui) {
        ui_style::title(ui, "Profiles");
        ui_style::card(ui, |ui| {
            ui.heading("Create a profile");
            ui.horizontal(|ui| {
                let name = ui.add(
                    egui::TextEdit::singleline(&mut self.new_profile_name)
                        .hint_text("Profile name")
                        .desired_width(220.0),
                );
                let enter =
                    name.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                if ui.add(ui_style::primary("Create")).clicked() || enter {
                    self.create_profile();
                }
            });
        });

        ui_style::card(ui, |ui| {
            ui.heading("Saved profiles");
            let mut remove = None;
            for (index, profile) in self.profiles.iter().enumerate() {
                let label = if self.profile_is_modified(index) {
                    format!("{} · Unsaved changes", profile.name)
                } else {
                    profile.name.clone()
                };
                ui.push_id(index, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(index == self.active_idx, label)
                            .clicked()
                        {
                            self.active_idx = index;
                            self.pending_delete = None;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.pending_delete == Some(index) {
                                if ui.button("Confirm delete").clicked() {
                                    remove = Some(index);
                                }
                                if ui.button("Cancel").clicked() {
                                    self.pending_delete = None;
                                }
                            } else if self.profiles.len() > 1 && ui.button("Delete").clicked() {
                                self.pending_delete = Some(index);
                            }
                        });
                    });
                });
            }
            if let Some(index) = remove {
                let name = &self.profiles[index].name;
                match self.profile_mgr.delete(name) {
                    Ok(()) => {
                        self.status_msg = format!("Deleted {name}");
                        self.profiles.remove(index);
                        self.saved_profiles.remove(index);
                        if index < self.active_idx {
                            self.active_idx -= 1;
                        }
                        self.active_idx = self.active_idx.min(self.profiles.len() - 1);
                        self.pending_delete = None;
                    }
                    Err(error) => self.status_msg = format!("Delete failed: {error}"),
                }
            }
        });

        ui_style::card(ui, |ui| {
            ui.heading("Game executable");
            ui.add(
                egui::TextEdit::singleline(&mut self.active_profile().game_executable)
                    .hint_text("Optional executable path")
                    .desired_width(f32::INFINITY),
            );
        });
    }

    fn create_profile(&mut self) {
        let name = self.new_profile_name.trim();
        if name.is_empty() {
            self.status_msg = "Enter a profile name".into();
            return;
        }
        let filename = profile::sanitize_filename(name).to_lowercase();
        if self
            .profiles
            .iter()
            .any(|p| profile::sanitize_filename(&p.name).to_lowercase() == filename)
        {
            self.status_msg = "Choose a different profile name".into();
            return;
        }

        let profile = GameProfile {
            name: name.into(),
            ..Default::default()
        };
        match self.profile_mgr.save(&profile) {
            Ok(_) => {
                self.status_msg = format!("Created {name}");
                self.saved_profiles.push(profile.clone());
                self.profiles.push(profile);
                self.active_idx = self.profiles.len() - 1;
                self.new_profile_name.clear();
                self.pending_delete = None;
            }
            Err(error) => self.status_msg = format!("Create failed: {error}"),
        }
    }

    fn ui_keyboard_map(&mut self, ui: &mut egui::Ui) {
        ui_style::title(ui, "Keyboard mapping");
        ui.label(
            "Keyboard input works while InputBridge is focused and you are outside a text field.",
        );

        ui_style::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_key_input)
                        .hint_text("Key, e.g. W or Space")
                        .desired_width(126.0),
                );
                ui.checkbox(&mut self.new_key_target_is_stick, "Stick");
                if self.new_key_target_is_stick {
                    egui::ComboBox::from_id_salt("kb_stick")
                        .selected_text(self.new_key_stick.label())
                        .show_ui(ui, |ui| {
                            for &dir in StickDirection::ALL {
                                ui.selectable_value(&mut self.new_key_stick, dir, dir.label());
                            }
                        });
                } else {
                    egui::ComboBox::from_id_salt("kb_btn")
                        .selected_text(self.new_key_button.label())
                        .show_ui(ui, |ui| {
                            for &btn in VirtualButton::ALL {
                                ui.selectable_value(&mut self.new_key_button, btn, btn.label());
                            }
                        });
                }
                if ui.add(ui_style::primary("Set binding")).clicked() {
                    let Some(key) = mapping::canonical_key(&self.new_key_input) else {
                        self.status_msg =
                            "Enter a supported key name, such as W, Space, or Shift".into();
                        return;
                    };
                    let target = if self.new_key_target_is_stick {
                        KeyboardTarget::Stick(self.new_key_stick)
                    } else {
                        KeyboardTarget::Button(self.new_key_button)
                    };
                    self.profiles[self.active_idx]
                        .mapping
                        .keyboard_to_controller
                        .insert(key, target);
                    self.new_key_input.clear();
                    self.status_msg = "Binding updated".into();
                }
            });
        });

        let mut to_remove = None;
        ui_style::card(ui, |ui| {
            let mut entries: Vec<_> = self.profiles[self.active_idx]
                .mapping
                .keyboard_to_controller
                .iter()
                .collect();
            entries.sort_by_key(|(key, _)| *key);
            if entries.is_empty() {
                ui.label("No keyboard bindings");
            }
            egui::Grid::new("keyboard_bindings")
                .striped(true)
                .min_col_width(104.0)
                .show(ui, |ui| {
                    ui.strong("Key");
                    ui.strong("Controller output");
                    ui.end_row();
                    for (key, target) in entries {
                        ui.monospace(key);
                        ui.label(match target {
                            KeyboardTarget::Button(button) => button.label(),
                            KeyboardTarget::Stick(direction) => direction.label(),
                        });
                        if ui.button("Remove").clicked() {
                            to_remove = Some(key.clone());
                        }
                        ui.end_row();
                    }
                });
        });
        if let Some(k) = to_remove {
            self.profiles[self.active_idx]
                .mapping
                .keyboard_to_controller
                .remove(&k);
        }
    }

    fn ui_controller_map(&mut self, ui: &mut egui::Ui) {
        ui_style::title(ui, "Controller mapping");
        ui_style::card(ui, |ui| {
            let map = &mut self.active_profile().mapping.controller_to_controller;
            egui::Grid::new("controller_bindings")
                .striped(true)
                .min_col_width(148.0)
                .show(ui, |ui| {
                    ui.strong("Physical input");
                    ui.strong("Controller output");
                    ui.end_row();
                    for &source in VirtualButton::ALL {
                        let mut target = map.get(&source).copied().unwrap_or(source);
                        ui.label(source.label());
                        egui::ComboBox::from_id_salt(source)
                            .selected_text(target.label())
                            .show_ui(ui, |ui| {
                                for &button in VirtualButton::ALL {
                                    ui.selectable_value(&mut target, button, button.label());
                                }
                            });
                        if target == source {
                            map.remove(&source);
                        } else {
                            map.insert(source, target);
                        }
                        ui.end_row();
                    }
                });
        });
    }

    fn ui_deadzone(&mut self, ui: &mut egui::Ui) {
        ui_style::title(ui, "Stick calibration");

        let profile = &mut self.profiles[self.active_idx];
        ui.columns(2, |cols| {
            draw_stick_calibration(
                &mut cols[0],
                "Left Stick",
                &mut profile.left_stick,
                self.physical.left_stick,
            );
            draw_stick_calibration(
                &mut cols[1],
                "Right Stick",
                &mut profile.right_stick,
                self.physical.right_stick,
            );
        });
    }

    fn selected_input(&self) -> Option<Gamepad<'_>> {
        self.gilrs.as_ref()?.connected_gamepad(self.input_id?)
    }

    fn input_name(&self) -> String {
        if let Some(gamepad) = self.selected_input() {
            return controller_label(&gamepad);
        }
        match &self.gilrs {
            None => "Controller input unavailable",
            Some(gilrs) if gilrs.gamepads().next().is_some() => "Select a connected controller",
            Some(_) => "No controller connected",
        }
        .into()
    }

    fn ui_virtual_output(&mut self, ui: &mut egui::Ui) {
        ui_style::title(ui, "Controller conversion");
        let publishing = self.virtual_ctrl.is_publishing();

        ui_style::card(ui, |ui| {
            let side_width = ((ui.available_width() - 54.0) / 2.0).max(100.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(side_width, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |input| {
                        input.set_min_width(side_width);
                        let input_name = self.input_name();
                        input.heading("From · Physical input");
                        let can_select = !publishing
                            && self
                                .gilrs
                                .as_ref()
                                .is_some_and(|gilrs| gilrs.gamepads().next().is_some());
                        input.add_enabled_ui(can_select, |ui| {
                            egui::ComboBox::from_id_salt("physical_controller")
                                .width((ui.available_width() - 32.0).clamp(80.0, 285.0))
                                .truncate()
                                .selected_text(&input_name)
                                .show_ui(ui, |ui| {
                                    for (id, gamepad) in self.gilrs.iter().flat_map(Gilrs::gamepads)
                                    {
                                        ui.selectable_value(
                                            &mut self.input_id,
                                            Some(id),
                                            format!(
                                                "{} ({})",
                                                controller_label(&gamepad),
                                                usize::from(id) + 1
                                            ),
                                        );
                                    }
                                })
                                .response
                                .on_hover_text(&input_name);
                        });

                        if let Some(gamepad) = self.selected_input() {
                            if let (Some(vendor), Some(product)) =
                                (gamepad.vendor_id(), gamepad.product_id())
                            {
                                input.small(format!(
                                    "Connected · Device ID {vendor:04X}:{product:04X}"
                                ));
                            } else {
                                input.small("Connected");
                            }
                        }
                    },
                );
                ui.vertical(|ui| {
                    ui.add_space(25.0);
                    ui_style::route_arrow(ui);
                });
                ui.allocate_ui_with_layout(
                    egui::vec2(side_width, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |output| {
                        output.set_min_width(side_width);
                        output.heading("To · Virtual output");
                        output.add_enabled_ui(!publishing, |ui| {
                            egui::ComboBox::from_id_salt("output_device")
                                .width((ui.available_width() - 32.0).clamp(80.0, 285.0))
                                .truncate()
                                .selected_text(self.output_kind.label())
                                .show_ui(ui, |ui| {
                                    for kind in OutputKind::ALL {
                                        if kind.available() {
                                            ui.selectable_value(
                                                &mut self.output_kind,
                                                kind,
                                                kind.label(),
                                            );
                                        }
                                    }
                                });
                        });
                    },
                );
            });
            ui.separator();
            let preview = self.output_kind == OutputKind::Preview;
            ui.horizontal_wrapped(|ui| {
                let status = match (self.virtual_ctrl.active(), self.output_kind) {
                    (Some(OutputKind::Preview), OutputKind::Preview) => "Preview only",
                    (Some(active), selected) if active == selected => "Virtual output running",
                    _ => "Virtual output stopped",
                };
                ui_style::badge(ui, status, publishing);
                if self.virtual_ctrl.active() == Some(self.output_kind) {
                    let label = if publishing {
                        "Stop output"
                    } else {
                        "Pause preview"
                    };
                    if ui.button(label).clicked() {
                        self.virtual_ctrl.stop();
                        self.status_msg = "Output stopped".into();
                    }
                } else {
                    let label = if preview {
                        "Resume preview".to_owned()
                    } else {
                        format!("Start {} output", self.output_kind.label())
                    };
                    if ui
                        .add_enabled(
                            preview || self.selected_input().is_some(),
                            ui_style::primary(&label),
                        )
                        .on_disabled_hover_text("Connect and select a physical controller first")
                        .clicked()
                    {
                        let physical_ids = self
                            .selected_input()
                            .map_or((None, None), |g| (g.vendor_id(), g.product_id()));
                        self.status_msg =
                            match self.virtual_ctrl.start(self.output_kind, physical_ids) {
                                Ok(()) => format!("Started {}", self.output_kind.label()),
                                Err(error) => error,
                            };
                    }
                }
            });
            if !preview && cfg!(target_os = "macos") {
                ui.small("Experimental macOS output requires Apple-authorized signing.");
            }
        });
        if let Some(gamepad) = self.selected_input() {
            let skin =
                ControllerSkin::detect(gamepad.name(), gamepad.vendor_id(), gamepad.product_id());
            ui.add_space(9.0);
            ui_style::card(ui, |ui| {
                // Reserve the complete controller stage before laying out its contents.
                ui.set_min_height(480.0);
                ui.heading(controller_label(&gamepad));
                ui.small(format!("Physical input · {}", skin.label()));
                ui.add_space(16.0);
                ui.vertical_centered(|ui| skin.draw(ui, &self.physical));
                ui.add_space(20.0);
            });
        }
        ui.add_space(9.0);
        ui.heading(match self.virtual_ctrl.active() {
            Some(OutputKind::Preview) => "Live preview",
            Some(_) => "Live virtual output",
            None => "Output monitor",
        });
        let state = &self.virtual_ctrl.last_state;
        ui.columns(2, |columns| {
            ui_style::card(&mut columns[0], |ui| {
                ui.heading("Analog sticks");
                ui.columns(2, |sticks| {
                    for (column, (name, value)) in sticks.iter_mut().zip([
                        ("Left stick", state.left_stick),
                        ("Right stick", state.right_stick),
                    ]) {
                        column.vertical_centered(|ui| {
                            ui.label(name);
                            ui_style::stick(ui, value);
                        });
                    }
                });
            });
            ui_style::card(&mut columns[1], |ui| {
                ui.heading("Triggers");
                ui.columns(2, |triggers| {
                    ui_style::meter(&mut triggers[0], "LT / L2", state.left_trigger);
                    ui_style::meter(&mut triggers[1], "RT / R2", state.right_trigger);
                });
                ui.separator();
                ui.heading("Buttons");
                ui.horizontal_wrapped(|ui| {
                    ui.set_max_width(ui.available_width());
                    ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
                    for &button in VirtualButton::ALL {
                        ui_style::input_chip(ui, button.label(), state.pressed.contains(&button));
                    }
                });
            });
        });
    }
}

fn draw_stick_calibration(
    ui: &mut egui::Ui,
    title: &str,
    cal: &mut StickCalibration,
    raw: (f32, f32),
) {
    ui.push_id(title, |ui| {
        ui_style::card(ui, |ui| {
            ui.heading(title);
            ui.horizontal(|ui| {
                ui.radio_value(&mut cal.mode, DeadzoneMode::Radial, "Radial");
                ui.radio_value(&mut cal.mode, DeadzoneMode::Axial, "Axial");
            });
            ui.label("Inner deadzone");
            ui.add(egui::Slider::new(&mut cal.inner_deadzone, 0.0..=0.5));
            ui.label("Outer threshold");
            ui.add(egui::Slider::new(&mut cal.outer_deadzone, 0.55..=1.0));
            ui.label("Sensitivity curve");
            ui.add(egui::Slider::new(&mut cal.sensitivity, 0.3..=2.5));
            ui.separator();
            ui.label("Calibrated output");
            ui_style::stick(ui, cal.apply(raw.0, raw.1));
            if ui.button("Reset to defaults").clicked() {
                *cal = StickCalibration::default();
            }
        })
    });
}

fn controller_label(gamepad: &Gamepad<'_>) -> String {
    match (gamepad.vendor_id(), gamepad.product_id()) {
        (Some(0x054c), Some(0x05c4 | 0x09cc)) => "DualShock 4 (PS4)".into(),
        (Some(0x054c), Some(0x0ce6 | 0x0df2)) => "DualSense (PS5)".into(),
        (Some(0x045e), Some(0x028e)) => "Xbox 360 Controller".into(),
        (Some(0x045e), Some(0x0b20)) => "Xbox Wireless Controller".into(),
        _ => gamepad.name().to_owned(),
    }
}

fn read_controller(controller: Gamepad<'_>) -> VirtualControllerState {
    let trigger = |button, axis| {
        if let Some(data) = controller.button_data(button) {
            data.value()
        } else if let Some(data) = controller.axis_data(axis) {
            (data.value() + 1.0) / 2.0
        } else {
            0.0
        }
    };
    let left_trigger = trigger(Button::LeftTrigger2, Axis::LeftZ);
    let right_trigger = trigger(Button::RightTrigger2, Axis::RightZ);
    let mut pressed: HashSet<_> = VirtualButton::ALL
        .iter()
        .copied()
        .filter(|&button| controller.is_pressed(physical_button(button)))
        .collect();
    for (trigger, value) in [
        (VirtualButton::LeftTriggerBtn, left_trigger),
        (VirtualButton::RightTriggerBtn, right_trigger),
    ] {
        if value >= 0.75 {
            pressed.insert(trigger);
        }
    }

    VirtualControllerState {
        pressed,
        left_stick: (
            controller.value(Axis::LeftStickX),
            controller.value(Axis::LeftStickY),
        ),
        right_stick: (
            controller.value(Axis::RightStickX),
            controller.value(Axis::RightStickY),
        ),
        left_trigger,
        right_trigger,
    }
}

fn physical_button(button: VirtualButton) -> Button {
    match button {
        VirtualButton::South => Button::South,
        VirtualButton::East => Button::East,
        VirtualButton::West => Button::West,
        VirtualButton::North => Button::North,
        VirtualButton::LeftBumper => Button::LeftTrigger,
        VirtualButton::RightBumper => Button::RightTrigger,
        VirtualButton::LeftTriggerBtn => Button::LeftTrigger2,
        VirtualButton::RightTriggerBtn => Button::RightTrigger2,
        VirtualButton::Select => Button::Select,
        VirtualButton::Start => Button::Start,
        VirtualButton::Guide => Button::Mode,
        VirtualButton::LeftStickPress => Button::LeftThumb,
        VirtualButton::RightStickPress => Button::RightThumb,
        VirtualButton::DPadUp => Button::DPadUp,
        VirtualButton::DPadDown => Button::DPadDown,
        VirtualButton::DPadLeft => Button::DPadLeft,
        VirtualButton::DPadRight => Button::DPadRight,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsaved_changes_follow_edits_and_successful_saves() {
        let dir =
            std::env::temp_dir().join(format!("input_bridge_unsaved_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = InputBridgeApp::with_inputs(ProfileManager::new(&dir), None);
        assert!(!app.profile_is_modified(0));
        let original = app.profiles[0].clone();
        app.profiles[0].left_stick.sensitivity = 2.0;
        assert!(app.profile_is_modified(0));
        app.profiles[0] = original;
        assert!(!app.profile_is_modified(0));

        app.profiles[0].game_executable = "game.exe".into();
        // A file in place of the profile directory forces a save failure.
        let blocker = dir.join("blocker");
        std::fs::write(&blocker, "").unwrap();
        app.profile_mgr = ProfileManager::new(&blocker);
        app.save_active_profile();
        assert!(app.status_msg.starts_with("Save failed:"));
        assert!(app.profile_is_modified(0));

        app.profile_mgr = ProfileManager::new(&dir);
        app.save_active_profile();
        assert!(!app.profile_is_modified(0));
        assert_eq!(app.profile_mgr.load_all()[0].game_executable, "game.exe");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn sidebar_clicks_switch_the_visible_page() {
        let ctx = egui::Context::default();
        ui_style::install(&ctx);
        let mut app = InputBridgeApp::with_inputs(ProfileManager::new(""), None);
        let mut run = |events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 500.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| app.draw(ctx),
            )
        };
        let mut frame = run(vec![]);
        for (label, content) in [
            ("Keyboard mapping", "Set binding"),
            ("Controller mapping", "Physical input"),
            ("Stick calibration", "Inner deadzone"),
            ("Controller conversion", "Pause preview"),
            ("Profiles", "Create a profile"),
        ] {
            let position = frame
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text)
                        if text.galley.text() == label && text.pos.x < ui_style::SIDEBAR_WIDTH =>
                    {
                        Some(text.pos + text.galley.size() / 2.0)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing sidebar label {label}"));
            run(vec![egui::Event::PointerMoved(position)]);
            for pressed in [true, false] {
                frame = run(vec![egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }]);
            }
            assert!(
                frame.shapes.iter().any(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) =>
                        text.galley.text() == content && clipped.clip_rect.contains(text.pos),
                    _ => false,
                }),
                "Clicking {label} should show {content}"
            );
        }
    }

    #[test]
    fn selected_output_is_named_and_distinct_from_the_running_preview() {
        let ctx = egui::Context::default();
        ui_style::install(&ctx);
        let mut app = InputBridgeApp::with_inputs(ProfileManager::new(""), None);
        app.output_kind = OutputKind::DualShock4;

        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(760.0, 500.0),
            )),
            ..Default::default()
        };
        let frame = ctx.run(input, |ctx| app.draw(ctx));
        for label in [
            "From · Physical input",
            "To · Virtual output",
            "Start DualShock 4 (PS4) output",
            "Virtual output stopped",
            "Live preview",
        ] {
            assert!(
                frame.shapes.iter().any(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) =>
                        text.galley.text() == label
                            && clipped.clip_rect.contains_rect(text.visual_bounding_rect()),
                    _ => false,
                }),
                "Missing visible label {label}"
            );
        }
    }

    #[test]
    fn pages_render_at_minimum_window_size_and_shift_reaches_the_monitor() {
        let ctx = egui::Context::default();
        ui_style::install(&ctx);
        let mut app = InputBridgeApp::with_inputs(ProfileManager::new(""), None);
        for tab in [
            Tab::Profiles,
            Tab::KeyboardMap,
            Tab::ControllerMap,
            Tab::Deadzone,
            Tab::VirtualOutput,
        ] {
            app.tab = tab;
            let input = egui::RawInput {
                focused: true,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(760.0, 500.0),
                )),
                modifiers: egui::Modifiers::SHIFT,
                ..Default::default()
            };
            let frame = ctx.run(input, |ctx| app.draw(ctx));
            assert!(!frame.shapes.is_empty());
            assert!(app
                .virtual_ctrl
                .last_state
                .pressed
                .contains(&VirtualButton::LeftBumper));
        }

        let input = egui::RawInput {
            focused: false,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.draw(ctx));
        assert!(app.virtual_ctrl.last_state.pressed.is_empty());
    }
}
