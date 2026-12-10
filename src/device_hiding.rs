#[derive(Default)]
pub struct DeviceHider {
    #[cfg(windows)]
    hidden_instances: Vec<String>,
}

impl DeviceHider {
    pub fn hide_matching(
        &mut self,
        vendor_id: Option<u16>,
        product_id: Option<u16>,
    ) -> Result<(), String> {
        #[cfg(windows)]
        {
            self.hide_matching_windows(vendor_id, product_id)
        }
        #[cfg(not(windows))]
        {
            let _ = (vendor_id, product_id);
            Ok(())
        }
    }

    pub fn unhide_all(&mut self) {
        #[cfg(windows)]
        self.unhide_all_windows();
    }
}

impl Drop for DeviceHider {
    fn drop(&mut self) {
        self.unhide_all();
    }
}

#[cfg(windows)]
impl DeviceHider {
    fn hidhide_cli() -> Option<std::path::PathBuf> {
        let standard = std::path::PathBuf::from(
            r"C:\Program Files\Nefarius Software Solutions\HidHide\x64\HidHideCLI.exe",
        );
        if standard.exists() {
            return Some(standard);
        }
        std::process::Command::new("HidHideCLI.exe")
            .arg("--help")
            .output()
            .ok()
            .map(|_| std::path::PathBuf::from("HidHideCLI.exe"))
    }

    fn run_cli(cli: &std::path::Path, args: &[&str]) -> Result<String, String> {
        let output = std::process::Command::new(cli)
            .args(args)
            .output()
            .map_err(|e| format!("Failed to run HidHideCLI: {e}"))?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(format!("HidHideCLI {:?} failed: {}", args, stderr.trim()))
        }
    }

    fn hide_matching_windows(
        &mut self,
        vendor_id: Option<u16>,
        product_id: Option<u16>,
    ) -> Result<(), String> {
        let (Some(vid), Some(pid)) = (vendor_id, product_id) else {
            return Ok(());
        };
        let Some(cli) = Self::hidhide_cli() else {
            return Ok(());
        };

        if let Ok(exe) = std::env::current_exe() {
            if let Some(exe_str) = exe.to_str() {
                let _ = Self::run_cli(&cli, &["--app-reg", exe_str]);
            }
        }

        let needle = format!("VID_{vid:04X}&PID_{pid:04X}");
        let list_out = Self::run_cli(&cli, &["--dev-list"])?;
        let instances: Vec<String> = list_out
            .lines()
            .map(str::trim)
            .filter(|line| line.to_ascii_uppercase().contains(&needle))
            .map(str::to_owned)
            .collect();

        if instances.is_empty() {
            return Ok(());
        }

        for instance in &instances {
            Self::run_cli(&cli, &["--dev-hide", instance])?;
            self.hidden_instances.push(instance.clone());
        }
        Self::run_cli(&cli, &["--cloak-on"])?;
        Ok(())
    }

    fn unhide_all_windows(&mut self) {
        if self.hidden_instances.is_empty() {
            return;
        }
        let Some(cli) = Self::hidhide_cli() else {
            self.hidden_instances.clear();
            return;
        };
        for instance in self.hidden_instances.drain(..) {
            let _ = Self::run_cli(&cli, &["--dev-unhide", &instance]);
        }
        let _ = Self::run_cli(&cli, &["--cloak-off"]);
    }
}
