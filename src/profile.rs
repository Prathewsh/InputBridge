use crate::deadzone::StickCalibration;
use crate::mapping::MappingConfig;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameProfile {
    pub name: String,
    pub game_executable: String,
    pub mapping: MappingConfig,
    pub left_stick: StickCalibration,
    pub right_stick: StickCalibration,
}

impl Default for GameProfile {
    fn default() -> Self {
        Self {
            name: "Default".to_string(),
            game_executable: String::new(),
            mapping: MappingConfig::default(),
            left_stick: StickCalibration::default(),
            right_stick: StickCalibration::default(),
        }
    }
}

pub struct ProfileManager {
    dir: PathBuf,
}

impl ProfileManager {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn load_all(&self) -> Vec<GameProfile> {
        let mut profiles = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) == Some("json") {
                    if let Ok(data) = fs::read_to_string(&path) {
                        if let Ok(mut profile) = serde_json::from_str::<GameProfile>(&data) {
                            profile.mapping.normalize_keys();
                            profiles.push(profile);
                        }
                    }
                }
            }
        }
        if profiles.is_empty() {
            profiles.push(GameProfile::default());
        }
        profiles.sort_by(|a, b| a.name.cmp(&b.name));
        profiles
    }

    pub fn save(&self, profile: &GameProfile) -> Result<PathBuf, String> {
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let path = self.profile_path(&profile.name);
        self.check_owner(&path, &profile.name)?;
        let json = serde_json::to_vec_pretty(profile).map_err(|error| error.to_string())?;

        static NEXT_SAVE: AtomicU64 = AtomicU64::new(0);
        let (temporary_path, mut file) = loop {
            let id = NEXT_SAVE.fetch_add(1, Ordering::Relaxed);
            let temporary_path = self
                .dir
                .join(format!(".profile-{}-{id}.tmp", std::process::id()));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary_path)
            {
                Ok(file) => break (temporary_path, file),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.to_string()),
            }
        };
        let result = file.write_all(&json).and_then(|()| file.sync_all());
        drop(file);
        if let Err(error) = result.and_then(|()| fs::rename(&temporary_path, &path)) {
            let _ = fs::remove_file(&temporary_path);
            return Err(error.to_string());
        }
        Ok(path)
    }

    pub fn delete(&self, name: &str) -> Result<(), String> {
        let path = self.profile_path(name);
        self.check_owner(&path, name)?;
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }

    fn profile_path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{}.json", sanitize_filename(name)))
    }

    fn check_owner(&self, path: &Path, name: &str) -> Result<(), String> {
        match fs::read_to_string(path) {
            Ok(json) => {
                let existing: GameProfile = serde_json::from_str(&json).map_err(|error| {
                    format!("{} contains an unreadable profile: {error}", path.display())
                })?;
                if existing.name == name {
                    Ok(())
                } else {
                    Err(format!("This filename belongs to {}", existing.name))
                }
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }
}

pub fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "profile".to_string()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_load_profile_roundtrip() {
        let dir =
            std::env::temp_dir().join(format!("input_bridge_profile_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mgr = ProfileManager::new(&dir);

        let profile = GameProfile {
            name: "Elden Ring".into(),
            game_executable: "eldenring.exe".into(),
            ..Default::default()
        };
        mgr.save(&profile).expect("save profile");
        let collision = GameProfile {
            name: "Elden_Ring".into(),
            ..Default::default()
        };
        assert!(mgr.save(&collision).is_err());
        assert!(mgr.delete(&collision.name).is_err());
        let loaded = mgr.load_all();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "Elden Ring");
        assert_eq!(loaded[0].game_executable, "eldenring.exe");
        let _ = fs::remove_dir_all(&dir);
    }
}
