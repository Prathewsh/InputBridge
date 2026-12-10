use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VirtualButton {
    South,
    East,
    West,
    North,
    LeftBumper,
    RightBumper,
    LeftTriggerBtn,
    RightTriggerBtn,
    Select,
    Start,
    Guide,
    LeftStickPress,
    RightStickPress,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
}

impl VirtualButton {
    pub const ALL: &'static [VirtualButton] = &[
        VirtualButton::South,
        VirtualButton::East,
        VirtualButton::West,
        VirtualButton::North,
        VirtualButton::LeftBumper,
        VirtualButton::RightBumper,
        VirtualButton::LeftTriggerBtn,
        VirtualButton::RightTriggerBtn,
        VirtualButton::Select,
        VirtualButton::Start,
        VirtualButton::Guide,
        VirtualButton::LeftStickPress,
        VirtualButton::RightStickPress,
        VirtualButton::DPadUp,
        VirtualButton::DPadDown,
        VirtualButton::DPadLeft,
        VirtualButton::DPadRight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VirtualButton::South => "A / Cross",
            VirtualButton::East => "B / Circle",
            VirtualButton::West => "X / Square",
            VirtualButton::North => "Y / Triangle",
            VirtualButton::LeftBumper => "LB / L1",
            VirtualButton::RightBumper => "RB / R1",
            VirtualButton::LeftTriggerBtn => "LT / L2",
            VirtualButton::RightTriggerBtn => "RT / R2",
            VirtualButton::Select => "Back / Share",
            VirtualButton::Start => "Start / Options",
            VirtualButton::Guide => "Guide / Home",
            VirtualButton::LeftStickPress => "L3",
            VirtualButton::RightStickPress => "R3",
            VirtualButton::DPadUp => "D-Pad Up",
            VirtualButton::DPadDown => "D-Pad Down",
            VirtualButton::DPadLeft => "D-Pad Left",
            VirtualButton::DPadRight => "D-Pad Right",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct VirtualControllerState {
    pub pressed: HashSet<VirtualButton>,
    pub left_stick: (f32, f32),
    pub right_stick: (f32, f32),
    pub left_trigger: f32,
    pub right_trigger: f32,
}

#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(windows, target_os = "macos", test))]
mod reports;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
use macos::Device;
#[cfg(windows)]
use windows::Device;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OutputKind {
    Preview,
    Xbox,
    DualShock4,
    DualSense,
}

impl OutputKind {
    pub const ALL: [Self; 4] = [Self::Preview, Self::Xbox, Self::DualShock4, Self::DualSense];

    pub fn label(self) -> &'static str {
        match self {
            Self::Preview => "In-app preview",
            Self::Xbox if cfg!(windows) => "Xbox 360",
            Self::Xbox => "Xbox Wireless Controller",
            Self::DualShock4 => "DualShock 4 (PS4)",
            Self::DualSense => "DualSense (PS5)",
        }
    }

    pub fn available(self) -> bool {
        self == Self::Preview || cfg!(any(windows, target_os = "macos"))
    }
}

pub struct ControllerOutput {
    active: Option<OutputKind>,
    #[cfg(any(windows, target_os = "macos"))]
    device: Option<Device>,
    hider: crate::device_hiding::DeviceHider,
    pub last_state: VirtualControllerState,
}

impl ControllerOutput {
    pub fn preview() -> Self {
        Self {
            active: Some(OutputKind::Preview),
            #[cfg(any(windows, target_os = "macos"))]
            device: None,
            hider: crate::device_hiding::DeviceHider::default(),
            last_state: VirtualControllerState::default(),
        }
    }

    pub fn active(&self) -> Option<OutputKind> {
        self.active
    }

    pub fn is_publishing(&self) -> bool {
        matches!(
            self.active,
            Some(OutputKind::Xbox | OutputKind::DualShock4 | OutputKind::DualSense)
        )
    }

    pub fn start(
        &mut self,
        kind: OutputKind,
        physical_ids: (Option<u16>, Option<u16>),
    ) -> Result<(), String> {
        if !kind.available() {
            return Err("Virtual controller output is unavailable on this platform".into());
        }
        self.stop();
        #[cfg(any(windows, target_os = "macos"))]
        if kind != OutputKind::Preview {
            let mut device = Device::open(kind)?;
            device.submit(&VirtualControllerState::default())?;
            self.device = Some(device);
            self.hider.hide_matching(physical_ids.0, physical_ids.1)?;
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = physical_ids;
        self.active = Some(kind);
        Ok(())
    }

    pub fn stop(&mut self) {
        self.active = None;
        #[cfg(any(windows, target_os = "macos"))]
        {
            self.device = None;
        }
        self.hider.unhide_all();
        self.last_state = VirtualControllerState::default();
    }

    #[allow(dead_code)]
    pub fn take_rumble(&self) -> Option<(u8, u8)> {
        #[cfg(windows)]
        {
            self.device.as_ref().and_then(Device::take_rumble)
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub fn submit(&mut self, state: VirtualControllerState) -> Result<(), String> {
        if self.active.is_some() && self.last_state != state {
            #[cfg(any(windows, target_os = "macos"))]
            if let Some(device) = self.device.as_mut() {
                if let Err(error) = device.submit(&state) {
                    self.stop();
                    return Err(error);
                }
            }
            self.last_state = state;
        }
        Ok(())
    }
}
