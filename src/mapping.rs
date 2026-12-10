use crate::deadzone::StickCalibration;
use crate::virtual_controller::{VirtualButton, VirtualControllerState};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StickDirection {
    LeftUp,
    LeftDown,
    LeftLeft,
    LeftRight,
    RightUp,
    RightDown,
    RightLeft,
    RightRight,
}

impl StickDirection {
    pub const ALL: &'static [StickDirection] = &[
        StickDirection::LeftUp,
        StickDirection::LeftDown,
        StickDirection::LeftLeft,
        StickDirection::LeftRight,
        StickDirection::RightUp,
        StickDirection::RightDown,
        StickDirection::RightLeft,
        StickDirection::RightRight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            StickDirection::LeftUp => "Left Stick Up",
            StickDirection::LeftDown => "Left Stick Down",
            StickDirection::LeftLeft => "Left Stick Left",
            StickDirection::LeftRight => "Left Stick Right",
            StickDirection::RightUp => "Right Stick Up",
            StickDirection::RightDown => "Right Stick Down",
            StickDirection::RightLeft => "Right Stick Left",
            StickDirection::RightRight => "Right Stick Right",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyboardTarget {
    Button(VirtualButton),
    Stick(StickDirection),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MappingConfig {
    pub keyboard_to_controller: HashMap<String, KeyboardTarget>,
    pub controller_to_controller: HashMap<VirtualButton, VirtualButton>,
}

impl Default for MappingConfig {
    fn default() -> Self {
        let mut kb = HashMap::new();
        kb.insert("W".into(), KeyboardTarget::Stick(StickDirection::LeftUp));
        kb.insert("S".into(), KeyboardTarget::Stick(StickDirection::LeftDown));
        kb.insert("A".into(), KeyboardTarget::Stick(StickDirection::LeftLeft));
        kb.insert("D".into(), KeyboardTarget::Stick(StickDirection::LeftRight));
        kb.insert("Space".into(), KeyboardTarget::Button(VirtualButton::South));
        kb.insert("E".into(), KeyboardTarget::Button(VirtualButton::West));
        kb.insert("Q".into(), KeyboardTarget::Button(VirtualButton::North));
        kb.insert(
            "Shift".into(),
            KeyboardTarget::Button(VirtualButton::LeftBumper),
        );
        kb.insert("Enter".into(), KeyboardTarget::Button(VirtualButton::Start));

        let mut c2c = HashMap::new();
        for &btn in VirtualButton::ALL {
            c2c.insert(btn, btn);
        }

        Self {
            keyboard_to_controller: kb,
            controller_to_controller: c2c,
        }
    }
}

impl MappingConfig {
    pub fn normalize_keys(&mut self) {
        let mut entries: Vec<_> = self.keyboard_to_controller.drain().collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (key, target) in entries {
            match canonical_key(&key) {
                Some(canonical) if canonical != key => {
                    self.keyboard_to_controller
                        .entry(canonical)
                        .or_insert(target);
                }
                _ => {
                    self.keyboard_to_controller.insert(key, target);
                }
            }
        }
    }
}

pub fn canonical_key(input: &str) -> Option<String> {
    let input = input.trim();
    for (name, alias) in [
        ("Shift", "shift"),
        ("Control", "ctrl"),
        ("Alt", "option"),
        ("Command", "cmd"),
    ] {
        if input.eq_ignore_ascii_case(name) || input.eq_ignore_ascii_case(alias) {
            return Some(name.into());
        }
    }
    use eframe::egui::Key;
    Key::from_name(input)
        .or_else(|| {
            Key::ALL.iter().copied().find(|key| {
                input.eq_ignore_ascii_case(key.name())
                    || input.eq_ignore_ascii_case(&format!("{key:?}"))
            })
        })
        .map(|key| format!("{key:?}"))
}

pub fn evaluate_mapping(
    config: &MappingConfig,
    pressed_keys: &HashSet<String>,
    physical: &VirtualControllerState,
    left_cal: &StickCalibration,
    right_cal: &StickCalibration,
) -> VirtualControllerState {
    let mut state = VirtualControllerState::default();

    use VirtualButton::{LeftTriggerBtn, RightTriggerBtn};
    for &source in VirtualButton::ALL {
        let pressed = physical.pressed.contains(&source);
        let value = match source {
            LeftTriggerBtn => physical.left_trigger,
            RightTriggerBtn => physical.right_trigger,
            _ => f32::from(pressed),
        };
        let target = config
            .controller_to_controller
            .get(&source)
            .copied()
            .unwrap_or(source);
        apply_button(&mut state, target, pressed, value);
    }

    let (lx, ly) = left_cal.apply(physical.left_stick.0, physical.left_stick.1);
    let (rx, ry) = right_cal.apply(physical.right_stick.0, physical.right_stick.1);
    let mut directions = HashSet::new();

    for key in pressed_keys {
        if let Some(target) = config.keyboard_to_controller.get(key) {
            match target {
                KeyboardTarget::Button(btn) => {
                    apply_button(&mut state, *btn, true, 1.0);
                }
                KeyboardTarget::Stick(dir) => {
                    directions.insert(*dir);
                }
            }
        }
    }

    let digital = |positive, negative| {
        (i8::from(directions.contains(&positive)) - i8::from(directions.contains(&negative))) as f32
    };
    use StickDirection::*;
    state.left_stick = (
        (lx + digital(LeftRight, LeftLeft)).clamp(-1.0, 1.0),
        (ly + digital(LeftUp, LeftDown)).clamp(-1.0, 1.0),
    );
    state.right_stick = (
        (rx + digital(RightRight, RightLeft)).clamp(-1.0, 1.0),
        (ry + digital(RightUp, RightDown)).clamp(-1.0, 1.0),
    );
    state
}

fn apply_button(
    state: &mut VirtualControllerState,
    button: VirtualButton,
    pressed: bool,
    value: f32,
) {
    if pressed {
        state.pressed.insert(button);
    }
    match button {
        VirtualButton::LeftTriggerBtn => state.left_trigger = state.left_trigger.max(value),
        VirtualButton::RightTriggerBtn => state.right_trigger = state.right_trigger.max(value),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_maps_to_button_and_stick() {
        let cfg = MappingConfig::default();
        let keys: HashSet<String> = ["W".into(), "Space".into()].into_iter().collect();
        let state = evaluate_mapping(
            &cfg,
            &keys,
            &VirtualControllerState::default(),
            &StickCalibration::default(),
            &StickCalibration::default(),
        );
        assert!(state.pressed.contains(&VirtualButton::South));
        assert_eq!(state.left_stick, (0.0, 1.0));
    }

    #[test]
    fn opposing_keys_preserve_analog_input_even_with_duplicate_bindings() {
        let mut cfg = MappingConfig::default();
        cfg.keyboard_to_controller
            .insert("Up".into(), KeyboardTarget::Stick(StickDirection::LeftUp));
        cfg.normalize_keys();
        assert!(cfg.keyboard_to_controller.contains_key("ArrowUp"));
        let cal = StickCalibration::default();
        let keys = ["W", "S", "ArrowUp"]
            .into_iter()
            .map(String::from)
            .collect();
        let state = evaluate_mapping(
            &cfg,
            &keys,
            &VirtualControllerState {
                left_stick: (0.0, 0.5),
                ..Default::default()
            },
            &cal,
            &cal,
        );
        assert_eq!(state.left_stick, cal.apply(0.0, 0.5));
    }

    #[test]
    fn trigger_remap_preserves_partial_pull_and_keyboard_can_override_it() {
        use VirtualButton::{LeftTriggerBtn, RightTriggerBtn};
        let mut cfg = MappingConfig::default();
        cfg.controller_to_controller
            .insert(LeftTriggerBtn, RightTriggerBtn);
        cfg.keyboard_to_controller
            .insert("T".into(), KeyboardTarget::Button(RightTriggerBtn));
        let input = VirtualControllerState {
            left_trigger: 0.37,
            ..Default::default()
        };
        let cal = StickCalibration::default();
        let output = evaluate_mapping(&cfg, &HashSet::new(), &input, &cal, &cal);
        assert_eq!(output.left_trigger, 0.0);
        assert_eq!(output.right_trigger, 0.37);
        let output = evaluate_mapping(&cfg, &HashSet::from(["T".into()]), &input, &cal, &cal);
        assert_eq!(output.right_trigger, 1.0);
    }

    #[test]
    fn controller_to_controller_remaps_button() {
        let mut cfg = MappingConfig::default();
        cfg.controller_to_controller
            .insert(VirtualButton::South, VirtualButton::East);
        let phys: HashSet<VirtualButton> = [VirtualButton::South].into_iter().collect();
        let state = evaluate_mapping(
            &cfg,
            &HashSet::new(),
            &VirtualControllerState {
                pressed: phys,
                ..Default::default()
            },
            &StickCalibration::default(),
            &StickCalibration::default(),
        );
        assert!(state.pressed.contains(&VirtualButton::East));
        assert!(!state.pressed.contains(&VirtualButton::South));
    }
}
