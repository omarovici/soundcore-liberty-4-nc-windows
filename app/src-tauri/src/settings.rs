use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// How battery levels are drawn in the main window and the tray panel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BatteryStyle {
    #[default]
    Bars,
    Percent,
}

// `default` keeps settings files from older versions readable when a field is added.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub open_with_windows: bool,
    pub start_minimized: bool,
    pub minimize_to_tray: bool,
    pub auto_connect: bool,
    pub battery_style: BatteryStyle,
    /// Bluetooth address. Decides which one to use when several are connected.
    pub last_device: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            open_with_windows: false,
            start_minimized: false,
            minimize_to_tray: true,
            auto_connect: true,
            battery_style: BatteryStyle::Bars,
            last_device: String::new(),
        }
    }
}

fn settings_file_path() -> PathBuf {
    let base = if cfg!(target_os = "macos") {
        std::env::var("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    } else {
        std::env::var("APPDATA").map(PathBuf::from)
    }
    .unwrap_or_else(|_| PathBuf::from("."));
    base.join("Liberty4NCControl").join("settings.json")
}

pub fn load_settings() -> AppSettings {
    let path = settings_file_path();
    let mut settings = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<AppSettings>(&s).ok())
        .unwrap_or_default();

    // Sync open_with_windows with actual Windows Registry Run key
    settings.open_with_windows = is_windows_autostart_enabled();
    settings
}

pub fn save_settings(settings: &AppSettings, update_autostart: bool) -> Result<(), String> {
    if update_autostart {
        set_windows_autostart(settings.open_with_windows, settings.start_minimized)?;
    }

    let path = settings_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(windows)]
fn is_windows_autostart_enabled() -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "Liberty4NCControl",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn is_windows_autostart_enabled() -> bool {
    false
}

#[cfg(windows)]
fn set_windows_autostart(enabled: bool, start_minimized: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE_NAME: &str = "Liberty4NCControl";

    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let cmd_val = if start_minimized {
            format!("\"{}\" --minimized", exe.display())
        } else {
            format!("\"{}\"", exe.display())
        };
        let out = Command::new("reg")
            .args(["add", RUN_KEY, "/v", VALUE_NAME, "/t", "REG_SZ", "/d", &cmd_val, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).to_string());
        }
    } else {
        let _ = Command::new("reg")
            .args(["delete", RUN_KEY, "/v", VALUE_NAME, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    Ok(())
}

#[cfg(not(windows))]
fn set_windows_autostart(_enabled: bool, _start_minimized: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_settings_saved_before_battery_style_existed() {
        let old = r#"{
            "open_with_windows": false,
            "start_minimized": true,
            "minimize_to_tray": false,
            "auto_connect": false
        }"#;
        let settings: AppSettings = serde_json::from_str(old).unwrap();
        assert!(settings.start_minimized);
        assert!(!settings.minimize_to_tray);
        assert_eq!(settings.battery_style, BatteryStyle::Bars);
    }
}
