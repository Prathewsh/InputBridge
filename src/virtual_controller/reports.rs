use super::{VirtualButton::*, VirtualControllerState};

pub fn trigger(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

pub fn xbox_axis(value: f32) -> i16 {
    let limit = if value < 0.0 { 32768.0 } else { 32767.0 };
    (value.clamp(-1.0, 1.0) * limit).round() as i16
}

#[cfg(any(windows, test))]
pub fn xbox_buttons(state: &VirtualControllerState) -> u16 {
    [
        DPadUp,
        DPadDown,
        DPadLeft,
        DPadRight,
        Start,
        Select,
        LeftStickPress,
        RightStickPress,
        LeftBumper,
        RightBumper,
        Guide,
        South,
        East,
        West,
        North,
    ]
    .into_iter()
    .zip([
        1, 2, 4, 8, 0x10, 0x20, 0x40, 0x80, 0x100, 0x200, 0x400, 0x1000, 0x2000, 0x4000, 0x8000,
    ])
    .filter(|(button, _)| state.pressed.contains(button))
    .fold(0, |buttons, (_, bit)| buttons | bit)
}

pub fn hat(state: &VirtualControllerState) -> u8 {
    let pressed = |button| i8::from(state.pressed.contains(&button));
    match (
        pressed(DPadRight) - pressed(DPadLeft),
        pressed(DPadDown) - pressed(DPadUp),
    ) {
        (0, -1) => 0,
        (1, -1) => 1,
        (1, 0) => 2,
        (1, 1) => 3,
        (0, 1) => 4,
        (-1, 1) => 5,
        (-1, 0) => 6,
        (-1, -1) => 7,
        _ => 8,
    }
}

// USB report 0x01 payload. ViGEm uses the same first nine bytes.
pub fn ds4(state: &VirtualControllerState) -> [u8; 9] {
    let axis = |value: f32| ((value.clamp(-1.0, 1.0) + 1.0) * 127.5).round() as u8;
    let mut buttons = u16::from(hat(state));
    for (index, button) in [
        West,
        South,
        East,
        North,
        LeftBumper,
        RightBumper,
        LeftTriggerBtn,
        RightTriggerBtn,
        Select,
        Start,
        LeftStickPress,
        RightStickPress,
    ]
    .into_iter()
    .enumerate()
    {
        if state.pressed.contains(&button) {
            buttons |= 1 << (index + 4);
        }
    }
    let [low, high] = buttons.to_le_bytes();
    [
        axis(state.left_stick.0),
        axis(-state.left_stick.1),
        axis(state.right_stick.0),
        axis(-state.right_stick.1),
        low,
        high,
        u8::from(state.pressed.contains(&Guide)),
        trigger(state.left_trigger),
        trigger(state.right_trigger),
    ]
}

#[cfg(any(target_os = "macos", test))]
pub fn xbox_wireless(state: &VirtualControllerState) -> [u8; 17] {
    let mut report = [0; 17];
    report[0] = 1;
    for (bytes, value) in report[1..9].chunks_exact_mut(2).zip([
        state.left_stick.0,
        -state.left_stick.1,
        state.right_stick.0,
        -state.right_stick.1,
    ]) {
        let unsigned = (i32::from(xbox_axis(value)) + 32768) as u16;
        bytes.copy_from_slice(&unsigned.to_le_bytes());
    }
    for (bytes, value) in report[9..13]
        .chunks_exact_mut(2)
        .zip([state.left_trigger, state.right_trigger])
    {
        let pressure = (value.clamp(0.0, 1.0) * 1023.0).round() as u16;
        bytes.copy_from_slice(&pressure.to_le_bytes());
    }
    report[13] = (hat(state) + 1) % 9;
    let mut buttons: u16 = 0;
    for (button, bit) in [
        (South, 0),
        (East, 1),
        (West, 3),
        (North, 4),
        (LeftBumper, 6),
        (RightBumper, 7),
        (Select, 10),
        (Start, 11),
        (Guide, 12),
        (LeftStickPress, 13),
        (RightStickPress, 14),
    ] {
        if state.pressed.contains(&button) {
            buttons |= 1 << bit;
        }
    }
    report[14..16].copy_from_slice(&buttons.to_le_bytes());
    report[16] = u8::from(state.pressed.contains(&Select));
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_preserve_face_positions_axes_and_trigger_pressure() {
        let input = VirtualControllerState {
            pressed: [South, DPadUp, DPadRight, Guide].into(),
            left_stick: (-1.0, 1.0),
            right_trigger: 0.5,
            ..Default::default()
        };
        assert_eq!(ds4(&input), [0, 0, 128, 128, 0x21, 0, 1, 0, 128]);
        assert_eq!(xbox_buttons(&input), 0x1409);
        assert_eq!(
            xbox_wireless(&input),
            [1, 0, 0, 0, 0, 0, 128, 0, 128, 0, 0, 0, 2, 2, 1, 16, 0]
        );
        assert_eq!(xbox_axis(-1.0), i16::MIN);
        assert_eq!(xbox_axis(1.0), i16::MAX);
        assert_eq!(
            ds4(&VirtualControllerState::default()),
            [128, 128, 128, 128, 8, 0, 0, 0, 0]
        );
    }
}
