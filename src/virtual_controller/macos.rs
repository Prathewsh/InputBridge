use std::ffi::c_void;
use std::ptr::{self, NonNull};

use core_foundation::base::{CFRelease, TCFType};
use core_foundation::data::CFData;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;

use super::{reports, OutputKind, VirtualControllerState};

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOHIDUserDeviceCreate(allocator: *const c_void, properties: CFDictionaryRef) -> *mut c_void;
    fn IOHIDUserDeviceHandleReport(device: *mut c_void, report: *const u8, length: isize) -> i32;
}

// Bluetooth Xbox Wireless layout (model 1708, firmware 5.x), input report 1.
const XBOX_DESCRIPTOR: &[u8] = &[
    0x05, 0x01, 0x09, 0x05, 0xa1, 0x01, 0x85, 0x01,
    // Four 16-bit stick axes, in X, Y, Z, Rz order.
    0x09, 0x30, 0x09, 0x31, 0x09, 0x32, 0x09, 0x35, 0x15, 0x00, 0x27, 0xff, 0xff, 0x00, 0x00, 0x75,
    0x10, 0x95, 0x04, 0x81, 0x02,
    // Brake and accelerator, each 10 bits followed by padding.
    0x05, 0x02, 0x09, 0xc5, 0x26, 0xff, 0x03, 0x75, 0x0a, 0x95, 0x01, 0x81, 0x02, 0x75, 0x06, 0x81,
    0x03, 0x09, 0xc4, 0x75, 0x0a, 0x81, 0x02, 0x75, 0x06, 0x81, 0x03,
    // Hat, 15 numbered buttons and one consumer control.
    0x05, 0x01, 0x09, 0x39, 0x15, 0x01, 0x25, 0x08, 0x75, 0x04, 0x81, 0x42, 0x81, 0x03, 0x05, 0x09,
    0x19, 0x01, 0x29, 0x0f, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x0f, 0x81, 0x02, 0x95, 0x01,
    0x81, 0x03, 0x05, 0x0c, 0x09, 0xb2, 0x81, 0x02, 0x75, 0x07, 0x81, 0x03, 0xc0,
];

// DualShock 4 USB input report 1, with the extended fields exposed as vendor data.
const DS4_DESCRIPTOR: &[u8] = &[
    0x05, 0x01, 0x09, 0x05, 0xa1, 0x01, 0x85, 0x01, 0x09, 0x30, 0x09, 0x31, 0x09, 0x32, 0x09, 0x35,
    0x15, 0x00, 0x26, 0xff, 0x00, 0x75, 0x08, 0x95, 0x04, 0x81, 0x02, 0x09, 0x39, 0x25, 0x07, 0x75,
    0x04, 0x95, 0x01, 0x81, 0x42, 0x05, 0x09, 0x19, 0x01, 0x29, 0x0e, 0x25, 0x01, 0x75, 0x01, 0x95,
    0x0e, 0x81, 0x02, 0x75, 0x06, 0x95, 0x01, 0x81, 0x03, 0x05, 0x01, 0x09, 0x33, 0x09, 0x34, 0x26,
    0xff, 0x00, 0x75, 0x08, 0x95, 0x02, 0x81, 0x02, 0x06, 0x00, 0xff, 0x09, 0x20, 0x95, 0x36, 0x81,
    0x02, 0xc0,
];

pub struct Device {
    raw: NonNull<c_void>,
    kind: OutputKind,
}

impl Device {
    pub fn open(kind: OutputKind) -> Result<Self, String> {
        let (vendor, product, name, transport, descriptor) = match kind {
            OutputKind::Xbox => (
                0x045e,
                0x0b20,
                "InputBridge Xbox Wireless Controller",
                "Bluetooth",
                XBOX_DESCRIPTOR,
            ),
            OutputKind::DualShock4 => (
                0x054c,
                0x05c4,
                "InputBridge DualShock 4",
                "USB",
                DS4_DESCRIPTOR,
            ),
            OutputKind::DualSense => (
                0x054c,
                0x0ce6,
                "InputBridge DualSense",
                "USB",
                DS4_DESCRIPTOR,
            ),
            OutputKind::Preview => unreachable!("preview does not create a device"),
        };

        let number = |value: i32| CFNumber::from(value).into_CFType();
        let properties = CFDictionary::from_CFType_pairs(&[
            (CFString::new("VendorID"), number(vendor)),
            (CFString::new("ProductID"), number(product)),
            (CFString::new("PrimaryUsagePage"), number(1)),
            (CFString::new("PrimaryUsage"), number(5)),
            (CFString::new("Product"), CFString::new(name).into_CFType()),
            (
                CFString::new("Transport"),
                CFString::new(transport).into_CFType(),
            ),
            (
                CFString::new("ReportDescriptor"),
                CFData::from_buffer(descriptor).into_CFType(),
            ),
        ]);

        // IOKit returns an owned reference for a successful Create call.
        let raw = unsafe { IOHIDUserDeviceCreate(ptr::null(), properties.as_concrete_TypeRef()) };
        let raw = NonNull::new(raw).ok_or_else(|| {
            "macOS declined to create the virtual controller. Check the Apple Virtual HID entitlement and device-control permission.".to_owned()
        })?;
        Ok(Self { raw, kind })
    }

    pub fn submit(&mut self, state: &VirtualControllerState) -> Result<(), String> {
        match self.kind {
            OutputKind::Xbox => self.send(&reports::xbox_wireless(state)),
            OutputKind::DualShock4 | OutputKind::DualSense => {
                let mut data = [0; 64];
                data[0] = 1;
                data[1..10].copy_from_slice(&reports::ds4(state));
                // USB power status, with no touch or motion samples in the report.
                data[30] = 0x1b;
                self.send(&data)
            }
            OutputKind::Preview => unreachable!("preview does not create a device"),
        }
    }

    fn send(&self, data: &[u8]) -> Result<(), String> {
        // The device remains owned by self and this synchronous call borrows the report.
        let result = unsafe {
            IOHIDUserDeviceHandleReport(self.raw.as_ptr(), data.as_ptr(), data.len() as isize)
        };
        if result == 0 {
            Ok(())
        } else {
            Err(format!(
                "macOS rejected the controller report (0x{:08x})",
                result as u32
            ))
        }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // Balances the successful Create call in open.
        unsafe { CFRelease(self.raw.as_ptr()) };
    }
}
