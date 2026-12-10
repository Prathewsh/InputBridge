# InputBridge

A Rust desktop app for mapping physical controller input to virtual Xbox and PlayStation controllers on Windows and macOS.
Choose your physical controller, select the virtual output, and use profiles to customize buttons and stick response.

## Features

- Xbox-to-PlayStation and PlayStation-to-Xbox conversion.
- Use playstation remote with any controllers ( input bridge needs to be running in background )
- Controller button remapping and keyboard bindings.
- Independent radial or axial deadzones and sensitivity curves for each stick.
- Analog trigger pressure passthrough and remapping.
- Live input display with Xbox One, DualShock 4, and DualSense artwork.
- Generic layouts for other detected controllers.
- Local JSON profiles and an in-app preview mode.

## Platform support

| Platform | Virtual output                        | Setup                                                          |
| -------- | ------------------------------------- | -------------------------------------------------------------- |
| Windows  | Xbox 360, DualShock 4, DualSense (via DS4) | ViGEmBus driver                                                |
| macOS    | Xbox Wireless Controller, DualShock 4, DualSense | Experimental Virtual HID backend with Apple-authorized signing |

Physical controller compatibility depends on the operating system and the mappings provided by gilrs. USB and Bluetooth controllers can be selected when the operating system exposes them to the app.

### Windows

Install Rust with the MSVC toolchain and Visual Studio Build Tools with the **Desktop development with C++** workload.

Virtual output requires ViGEmBus. The project is retired, and the app currently uses its existing driver interface. [Official ViGEmBus releases](https://github.com/nefarius/ViGEmBus/releases)

### macOS

Install Rust and Apple's Command Line Tools.

```sh
xcode-select --install
```

Virtual controller creation requires the appropriate Apple-approved Virtual HID entitlement and signing. A normal Cargo build supports the UI and in-app preview. The app reports an error when macOS refuses virtual device creation. [Apple Virtual HID entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.hid.virtual.device)

## Build and run

From the repository directory with a current stable Rust toolchain installed, run the following commands.

```sh
cargo run --locked
```

To create an optimized build, run the release build command.

```sh
cargo build --release --locked
```

The executable is written to `target/release/InputBridge` on macOS or `target/release/InputBridge.exe` on Windows.

## Convert a controller

1. Connect a controller over USB or Bluetooth.
2. Open **Controller conversion**.
3. Select the device under **From · Physical input**.
4. Choose the destination under **To · Virtual output**.
5. Click the start button named for that output.
6. Open the game and select the virtual controller if the game offers a device selector.

Choose **DualShock 4 (PS4)** or **DualSense (PS5)** to expose PlayStation-style output from an Xbox controller (for example, for PS Remote Play). Choose the **Xbox** output to expose Xbox-style output from a PlayStation controller.

The physical-controller artwork follows your selected input device. The output monitor displays the mapped state. **In-app preview** displays that state within InputBridge. Use **Stop output** before changing devices. Disconnecting the selected physical controller stops active virtual output.

## Profiles and mappings

Create or select a profile on the **Profiles** page. Use **Keyboard mapping**, **Controller mapping**, and **Stick calibration** to edit it, then click **Save profile**.

New profiles are saved on creation. Subsequent edits require **Save profile**. The header and profile list show **Unsaved changes** when a profile differs from its last loaded or saved version. Switching profiles keeps those edits in memory; save them before closing the app. Deletion requires confirmation.

Profiles are stored as JSON files in `profiles/`, relative to the directory where the app is launched. Launch from the same directory to keep using the same profile collection. Back up that folder to preserve your configuration.

Default keyboard bindings include WASD for the left stick, Space for A/Cross, Q and E for face buttons, Shift for the left bumper, and Enter for Start/Options. Keyboard input is captured while InputBridge has focus and a text field is inactive.

The optional game executable field stores profile metadata. Automatic profile switching by running game is pending.

## Current limitations

- Virtual output forwards buttons, sticks, and analog triggers. Windows ViGEmBus rumble notifications and raw HID motion sensors, touchpad input, and DualSense adaptive trigger reports are integrated, while macOS rumble/HID passthrough remains experimental.
- On Windows, automatic physical controller hiding is supported via **HidHide** (`HidHideCLI.exe`). On macOS, the physical controller remains visible alongside the virtual output.
- Input polling currently runs with the desktop UI.
- The macOS backend is experimental. Game recognition and physical hardware behavior still require runtime testing on both platforms.
- Controller artwork is chosen from detected device IDs and names. Unknown devices use a generic layout.

## Development checks

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

A Windows compile check can also be run from another development platform after installing its Rust target.

```sh
rustup target add x86_64-pc-windows-msvc
cargo check --locked --target x86_64-pc-windows-msvc
```

Keep `Cargo.lock` in version control so application builds use the recorded dependency versions.

## Controller artwork

The bundled Xbox and PlayStation assets come from e7d's Gamepad Viewer, based on artwork by mrmcpowned. Attribution and the upstream MIT license are included with the assets. [Artwork source](https://github.com/e7d/gamepad-viewer), [bundled attribution](assets/controllers/ATTRIBUTION.md), [asset license](assets/controllers/LICENSE)
