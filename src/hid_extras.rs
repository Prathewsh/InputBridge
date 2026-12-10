#![allow(dead_code)]

use hidapi::{HidApi, HidDevice};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MotionState {
    pub gyro: [i16; 3],
    pub accel: [i16; 3],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TouchPoint {
    pub active: bool,
    pub x: u16,
    pub y: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TouchpadState {
    pub fingers: [TouchPoint; 2],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AdaptiveTriggerMode {
    #[default]
    Off,
    Feedback {
        position: u8,
        strength: u8,
    },
    Weapon {
        start: u8,
        end: u8,
        strength: u8,
    },
    Vibration {
        position: u8,
        amplitude: u8,
        frequency: u8,
    },
}

impl AdaptiveTriggerMode {
    pub fn to_dualsense_bytes(self) -> [u8; 11] {
        let mut out = [0u8; 11];
        match self {
            Self::Off => {
                out[0] = 0x05;
            }
            Self::Feedback { position, strength } => {
                out[0] = 0x21;
                out[1] = position;
                out[2] = strength;
            }
            Self::Weapon {
                start,
                end,
                strength,
            } => {
                out[0] = 0x25;
                out[1] = start;
                out[2] = end;
                out[3] = strength;
            }
            Self::Vibration {
                position,
                amplitude,
                frequency,
            } => {
                out[0] = 0x26;
                out[1] = position;
                out[2] = amplitude;
                out[3] = frequency;
            }
        }
        out
    }
}

#[derive(Default)]
pub struct HidExtras {
    device: Option<HidDevice>,
    is_dualsense: bool,
    pub motion: MotionState,
    pub touchpad: TouchpadState,
}

impl HidExtras {
    pub fn connect(&mut self, vendor_id: u16, product_id: u16) -> Result<(), String> {
        self.device = None;
        self.is_dualsense = vendor_id == 0x054c && matches!(product_id, 0x0ce6 | 0x0df2);
        let api = HidApi::new().map_err(|e| format!("HidApi init failed: {e}"))?;
        let device = api.open(vendor_id, product_id).map_err(|e| {
            format!("Failed to open HID device {vendor_id:04x}:{product_id:04x}: {e}")
        })?;
        device
            .set_blocking_mode(false)
            .map_err(|e| format!("Failed to set non-blocking HID mode: {e}"))?;
        self.device = Some(device);
        Ok(())
    }

    pub fn disconnect(&mut self) {
        self.device = None;
        self.motion = MotionState::default();
        self.touchpad = TouchpadState::default();
    }

    pub fn poll(&mut self) {
        let Some(device) = self.device.as_ref() else {
            return;
        };
        let mut buf = [0u8; 78];
        while let Ok(len) = device.read(&mut buf) {
            if len == 0 {
                break;
            }
            if self.is_dualsense && len >= 41 && buf[0] == 0x01 {
                (self.motion, self.touchpad) = Self::parse_dualsense_usb(&buf[..len]);
            } else if !self.is_dualsense && len >= 42 && buf[0] == 0x01 {
                (self.motion, self.touchpad) = Self::parse_ds4_usb(&buf[..len]);
            }
        }
    }

    pub fn set_adaptive_triggers(
        &self,
        left: AdaptiveTriggerMode,
        right: AdaptiveTriggerMode,
    ) -> Result<(), String> {
        let Some(device) = self.device.as_ref() else {
            return Ok(());
        };
        if !self.is_dualsense {
            return Ok(());
        }
        let mut report = [0u8; 48];
        report[0] = 0x02;
        report[1] = 0x0C;
        report[11..22].copy_from_slice(&right.to_dualsense_bytes());
        report[22..33].copy_from_slice(&left.to_dualsense_bytes());
        device
            .write(&report)
            .map(|_| ())
            .map_err(|e| format!("Failed to write DualSense adaptive trigger report: {e}"))
    }

    fn parse_dualsense_usb(buf: &[u8]) -> (MotionState, TouchpadState) {
        let motion = MotionState {
            gyro: [
                i16::from_le_bytes([buf[16], buf[17]]),
                i16::from_le_bytes([buf[18], buf[19]]),
                i16::from_le_bytes([buf[20], buf[21]]),
            ],
            accel: [
                i16::from_le_bytes([buf[22], buf[23]]),
                i16::from_le_bytes([buf[24], buf[25]]),
                i16::from_le_bytes([buf[26], buf[27]]),
            ],
        };
        let touchpad = TouchpadState {
            fingers: [
                parse_touch_point(&buf[33..37]),
                parse_touch_point(&buf[37..41]),
            ],
        };
        (motion, touchpad)
    }

    fn parse_ds4_usb(buf: &[u8]) -> (MotionState, TouchpadState) {
        let motion = MotionState {
            gyro: [
                i16::from_le_bytes([buf[13], buf[14]]),
                i16::from_le_bytes([buf[15], buf[16]]),
                i16::from_le_bytes([buf[17], buf[18]]),
            ],
            accel: [
                i16::from_le_bytes([buf[19], buf[20]]),
                i16::from_le_bytes([buf[21], buf[22]]),
                i16::from_le_bytes([buf[23], buf[24]]),
            ],
        };
        let touchpad = TouchpadState {
            fingers: [
                parse_touch_point(&buf[35..39]),
                parse_touch_point(&buf[39..43]),
            ],
        };
        (motion, touchpad)
    }
}

fn parse_touch_point(bytes: &[u8]) -> TouchPoint {
    let active = (bytes[0] & 0x80) == 0;
    let x = u16::from(bytes[1]) | (u16::from(bytes[2] & 0x0F) << 8);
    let y = (u16::from(bytes[2] >> 4)) | (u16::from(bytes[3]) << 4);
    TouchPoint { active, x, y }
}
