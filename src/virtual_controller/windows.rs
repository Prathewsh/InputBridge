use super::{reports, OutputKind, VirtualControllerState};
use std::sync::{Arc, Mutex};
use vigem_client::{
    Client, DS4Report, DualShock4Wired, TargetId, XButtons, XGamepad, Xbox360Wired,
};

pub struct Device {
    inner: DeviceInner,
    rumble: Arc<Mutex<Option<(u8, u8)>>>,
}

enum DeviceInner {
    Xbox(Xbox360Wired<Client>),
    DualShock(DualShock4Wired<Client>),
}

impl Device {
    pub fn open(kind: OutputKind) -> Result<Self, String> {
        let client = Client::connect().map_err(|error| {
            format!("ViGEmBus connection failed. Check the driver installation. {error}")
        })?;
        let error = |error| format!("Virtual controller setup failed: {error}");
        let rumble = Arc::new(Mutex::new(None));
        let inner = match kind {
            OutputKind::Xbox => {
                let mut target = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
                target.plugin().map_err(error)?;
                target.wait_ready().map_err(error)?;
                let rumble_tx = Arc::clone(&rumble);
                let _ = target.request_notification(move |_, data| {
                    if let Ok(mut slot) = rumble_tx.lock() {
                        *slot = Some((data.large_motor, data.small_motor));
                    }
                });
                DeviceInner::Xbox(target)
            }
            OutputKind::DualShock4 | OutputKind::DualSense => {
                let mut target = DualShock4Wired::new(client, TargetId::DUALSHOCK4_WIRED);
                target.plugin().map_err(error)?;
                target.wait_ready().map_err(error)?;
                let rumble_tx = Arc::clone(&rumble);
                let _ = target.request_notification(move |_, data| {
                    if let Ok(mut slot) = rumble_tx.lock() {
                        *slot = Some((data.large_motor, data.small_motor));
                    }
                });
                DeviceInner::DualShock(target)
            }
            OutputKind::Preview => unreachable!("preview does not create a device"),
        };
        Ok(Self { inner, rumble })
    }

    pub fn take_rumble(&self) -> Option<(u8, u8)> {
        self.rumble.lock().ok().and_then(|mut slot| slot.take())
    }

    pub fn submit(&mut self, state: &VirtualControllerState) -> Result<(), String> {
        match &mut self.inner {
            DeviceInner::Xbox(target) => target.update(&XGamepad {
                buttons: XButtons(reports::xbox_buttons(state)),
                thumb_lx: reports::xbox_axis(state.left_stick.0),
                thumb_ly: reports::xbox_axis(state.left_stick.1),
                thumb_rx: reports::xbox_axis(state.right_stick.0),
                thumb_ry: reports::xbox_axis(state.right_stick.1),
                left_trigger: reports::trigger(state.left_trigger),
                right_trigger: reports::trigger(state.right_trigger),
            }),
            DeviceInner::DualShock(target) => {
                let [thumb_lx, thumb_ly, thumb_rx, thumb_ry, low, high, special, trigger_l, trigger_r] = reports::ds4(state);
                target.update(&DS4Report {
                    thumb_lx, thumb_ly, thumb_rx, thumb_ry,
                    buttons: u16::from_le_bytes([low, high]),
                    special, trigger_l, trigger_r,
                })
            }
        }.map_err(|error| format!("Virtual controller update failed: {error}"))
    }
}
