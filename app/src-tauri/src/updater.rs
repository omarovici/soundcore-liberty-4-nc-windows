use serde::Serialize;
use std::process::Command;

const RELEASES_API_URL: &str =
    "https://api.github.com/repos/ShehabMkk/soundcore-liberty-4-nc-windows/releases/latest";

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub download_url: Option<String>,
    pub release_notes: String,
}

fn parse_semver(tag: &str) -> (u32, u32, u32) {
    let trimmed = tag.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = trimmed.split('.').map(|p| {
        p.chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u32>()
            .unwrap_or(0)
    });
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn is_newer(current: &str, latest: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

pub fn check_for_updates() -> Result<UpdateInfo, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();

    let mut cmd = Command::new("curl");
    cmd.args([
        "-fsSL",
        "--max-time",
        "10",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "User-Agent: SoundcoreControl",
        RELEASES_API_URL,
    ]);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("Failed to reach GitHub: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Could not check for updates ({})", stderr.trim()));
    }

    let json: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Invalid response from GitHub: {e}"))?;

    let tag = json["tag_name"]
        .as_str()
        .ok_or_else(|| "Missing tag_name in release response".to_string())?;
    let latest_version = tag.trim_start_matches('v').trim_start_matches('V').to_string();
    let release_url = json["html_url"]
        .as_str()
        .unwrap_or("https://github.com/ShehabMkk/soundcore-liberty-4-nc-windows/releases/latest")
        .to_string();
    let release_notes = json["body"].as_str().unwrap_or("").to_string();

    let wanted_ext = if cfg!(target_os = "macos") { ".dmg" } else { ".exe" };
    let download_url = json["assets"].as_array().and_then(|assets| {
        assets.iter().find_map(|a| {
            let name = a["name"].as_str()?.to_lowercase();
            if name.ends_with(wanted_ext) {
                a["browser_download_url"].as_str().map(String::from)
            } else {
                None
            }
        })
    });

    Ok(UpdateInfo {
        update_available: is_newer(&current, &latest_version),
        current_version: current,
        latest_version,
        release_url,
        download_url,
        release_notes,
    })
}

pub fn open_release_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://github.com/ShehabMkk/soundcore-liberty-4-nc-windows/") {
        return Err("Refusing to open untrusted URL".to_string());
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| e.to_string())?;
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer("0.1.0", "v0.2.0"));
        assert!(is_newer("0.2.0", "0.10.0"));
        assert!(is_newer("0.2.0", "1.0.0"));
        assert!(!is_newer("0.2.0", "v0.2.0"));
        assert!(!is_newer("0.2.0", "0.1.9"));
    }
}
