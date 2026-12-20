//! FIRMA Studio Auto-Updater
//! Checks https://abdillah8384.github.io/ (manifest) and the official GitHub
//! Releases API for newer versions, downloads the Windows installer, and launches it.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const SITE_URL: &str = "https://abdillah8384.github.io/";
pub const PAGES_MANIFEST_URLS: &[&str] = &[
    "https://abdillah8384.github.io/releases/latest.json",
    "https://abdillah8384.github.io/version.json",
];
pub const GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/abdillah8384/FIRMA-Fast-Optimization-In-Rust-for-Mathematics-and-Algebra-/releases/latest";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub source: String,
    pub release_title: String,
    pub release_notes: String,
    pub release_page_url: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub checked_at_epoch: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadResult {
    pub saved_path: String,
    pub launched: bool,
    pub message: String,
}

/// Parse a semver-like version string (`"v0.4.1-beta"` -> `(0, 4, 1)`).
pub fn parse_semver(v: &str) -> Option<(u64, u64, u64)> {
    let clean = v
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .split('-')
        .next()
        .unwrap_or("")
        .split('+')
        .next()
        .unwrap_or("");
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(c), Some(n)) => n > c,
        _ => candidate.trim().trim_start_matches('v') != current.trim().trim_start_matches('v'),
    }
}

fn pick_best_windows_asset(assets: &[serde_json::Value]) -> (Option<String>, Option<String>) {
    let score = |name: &str| -> i32 {
        let lower = name.to_ascii_lowercase();
        let is_firma = lower.contains("firma");
        let bonus = if is_firma { 10 } else { 0 };
        if lower.ends_with("-setup.exe") || lower.ends_with("_setup.exe") {
            100 + bonus
        } else if lower.ends_with(".msi") {
            90 + bonus
        } else if lower.ends_with(".exe") {
            70 + bonus
        } else if lower.ends_with("windows-x64.zip") || lower.ends_with(".zip") {
            50 + bonus
        } else {
            0
        }
    };

    assets
        .iter()
        .filter_map(|a| {
            let name = a.get("name")?.as_str()?;
            let url = a.get("browser_download_url")?.as_str()?;
            let s = score(name);
            if s > 0 {
                Some((s, name.to_string(), url.to_string()))
            } else {
                None
            }
        })
        .max_by_key(|(s, _, _)| *s)
        .map(|(_, name, url)| (Some(url), Some(name)))
        .unwrap_or((None, None))
}

fn now_epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn build_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(15))
        .user_agent(&format!("FIRMA-Studio/{CURRENT_VERSION}"))
        .build()
}

fn try_pages_manifest(agent: &ureq::Agent, url: &str) -> Option<UpdateInfo> {
    let resp = agent.get(url).set("Accept", "application/json").call().ok()?;
    let json: serde_json::Value = resp.into_json().ok()?;
    let latest = json
        .get("version")
        .or_else(|| json.get("tag_name"))
        .and_then(|v| v.as_str())?
        .trim()
        .to_string();
    if latest.is_empty() {
        return None;
    }
    let download_url = json
        .get("download_url")
        .or_else(|| json.get("url"))
        .or_else(|| json.get("installer_url"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let asset_name = json
        .get("asset_name")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            download_url
                .as_deref()
                .and_then(|u| u.rsplit('/').next())
                .map(|s| s.to_string())
        });
    let release_notes = json
        .get("notes")
        .or_else(|| json.get("body"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let release_title = json
        .get("title")
        .or_else(|| json.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or(&latest)
        .to_string();
    let release_page_url = json
        .get("release_page_url")
        .or_else(|| json.get("html_url"))
        .and_then(|v| v.as_str())
        .unwrap_or(SITE_URL)
        .to_string();

    Some(UpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        update_available: is_newer_version(CURRENT_VERSION, &latest),
        latest_version: latest,
        source: url.to_string(),
        release_title,
        release_notes,
        release_page_url,
        download_url,
        asset_name,
        checked_at_epoch: now_epoch(),
    })
}

fn try_github_releases(agent: &ureq::Agent) -> Result<UpdateInfo, String> {
    let resp = agent
        .get(GITHUB_RELEASES_API)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Failed to reach GitHub Releases API: {e}"))?;
    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("Invalid JSON from GitHub Releases API: {e}"))?;

    let latest = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Release JSON missing tag_name".to_string())?
        .to_string();
    let release_title = json
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(&latest)
        .to_string();
    let release_notes = json
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let release_page_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(SITE_URL)
        .to_string();
    let (download_url, asset_name) = json
        .get("assets")
        .and_then(|v| v.as_array())
        .map(|arr| pick_best_windows_asset(arr))
        .unwrap_or((None, None));

    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        update_available: is_newer_version(CURRENT_VERSION, &latest),
        latest_version: latest,
        source: SITE_URL.to_string(),
        release_title,
        release_notes,
        release_page_url,
        download_url,
        asset_name,
        checked_at_epoch: now_epoch(),
    })
}

#[tauri::command]
pub async fn check_for_update() -> Result<UpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let agent = build_agent();
        for url in PAGES_MANIFEST_URLS {
            if let Some(info) = try_pages_manifest(&agent, url) {
                return Ok(info);
            }
        }
        try_github_releases(&agent)
    })
    .await
    .map_err(|e| format!("Update check task failed: {e}"))?
}

#[tauri::command]
pub async fn download_and_launch_update(
    download_url: String,
    asset_name: Option<String>,
) -> Result<DownloadResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout_read(Duration::from_secs(120))
            .user_agent(&format!("FIRMA-Studio/{CURRENT_VERSION}"))
            .build();

        let resp = agent
            .get(&download_url)
            .call()
            .map_err(|e| format!("Download failed: {e}"))?;

        let raw_name = asset_name
            .filter(|s| !s.trim().is_empty())
            .or_else(|| download_url.rsplit('/').next().map(|s| s.to_string()))
            .unwrap_or_else(|| "FIRMA-Studio-update.exe".to_string());
        let safe_name: String = raw_name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();

        let dir: PathBuf = std::env::temp_dir().join("firma_updates");
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Cannot create update directory: {e}"))?;
        let dest = dir.join(&safe_name);

        let mut reader = resp.into_reader();
        let mut file = std::fs::File::create(&dest)
            .map_err(|e| format!("Cannot create installer file: {e}"))?;
        std::io::copy(&mut reader, &mut file)
            .map_err(|e| format!("Failed writing update file: {e}"))?;
        file.flush()
            .map_err(|e| format!("Failed flushing update file: {e}"))?;
        drop(file);

        let lower = safe_name.to_ascii_lowercase();
        #[cfg(target_os = "windows")]
        let (launched, message) = if lower.ends_with(".msi") {
            let ok = Command::new("msiexec").arg("/i").arg(&dest).spawn().is_ok();
            (
                ok,
                if ok {
                    "MSI installer launched. Close FIRMA Studio if prompted to complete the update.".to_string()
                } else {
                    format!("Downloaded to {}, please run it manually.", dest.display())
                },
            )
        } else if lower.ends_with(".exe") {
            let ok = Command::new(&dest).spawn().is_ok();
            (
                ok,
                if ok {
                    "Setup installer launched. Follow the wizard to complete the update.".to_string()
                } else {
                    format!("Downloaded to {}, please run it manually.", dest.display())
                },
            )
        } else {
            let ok = Command::new("explorer")
                .arg(format!("/select,{}", dest.display()))
                .spawn()
                .is_ok();
            (
                ok,
                format!("Update package downloaded to {}.", dest.display()),
            )
        };

        #[cfg(not(target_os = "windows"))]
        let (launched, message) = (false, format!("Downloaded to {}.", dest.display()));

        Ok(DownloadResult {
            saved_path: dest.display().to_string(),
            launched,
            message,
        })
    })
    .await
    .map_err(|e| format!("Download task failed: {e}"))?
}

#[tauri::command]
pub fn open_update_url(url: Option<String>) -> Result<(), String> {
    let target = url.unwrap_or_else(|| SITE_URL.to_string());
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd")
            .args(["/C", "start", "", &target])
            .spawn()
            .map_err(|e| format!("Cannot open URL: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("Cannot open URL: {e}"))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("Cannot open URL: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_version("0.4.0", "v0.4.1"));
        assert!(is_newer_version("0.4.0", "0.5.0"));
        assert!(is_newer_version("0.4.0", "1.0.0"));
        assert!(!is_newer_version("0.4.0", "0.4.0"));
        assert!(!is_newer_version("0.4.0", "v0.3.1"));
    }

    #[test]
    fn picks_setup_exe_before_msi_and_zip() {
        let assets = vec![
            serde_json::json!({ "name": "FIRMA-0.4.1-windows-x64.zip", "browser_download_url": "https://x/a.zip" }),
            serde_json::json!({ "name": "FIRMA-Studio-0.4.1-windows-x64.msi", "browser_download_url": "https://x/a.msi" }),
            serde_json::json!({ "name": "FIRMA-Studio-0.4.1-windows-x64-setup.exe", "browser_download_url": "https://x/setup.exe" }),
        ];
        let (url, name) = pick_best_windows_asset(&assets);
        assert_eq!(url.as_deref(), Some("https://x/setup.exe"));
        assert_eq!(name.as_deref(), Some("FIRMA-Studio-0.4.1-windows-x64-setup.exe"));
    }
}
