use std::fs::{self, File};
use std::io;
use std::process::Command;
use std::time::Duration;

use serde::Deserialize;

use crate::profiles;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

// Укажи свой репозиторий "username/repo" (или запиши его в %APPDATA%\MonolithDSP\update_repo.txt)
pub const DEFAULT_GITHUB_REPO: &str = "Cobalt60V1/monolith-dsp";

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub download_url: String,
}

#[derive(Debug, Clone)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available(UpdateInfo),
    Downloading,
    Error(String),
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    assets: Vec<GhAsset>,
}

fn resolve_repo() -> String {
    let custom = profiles::app_data_root().join("update_repo.txt");
    if let Ok(text) = fs::read_to_string(custom) {
        let trimmed = text.trim();
        if !trimmed.is_empty() && trimmed.contains('/') {
            return trimmed.to_owned();
        }
    }
    String::from(DEFAULT_GITHUB_REPO)
}

fn parse_semver(s: &str) -> (u32, u32, u32) {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.').map(|p| {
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

fn is_newer(remote: &str, current: &str) -> bool {
    parse_semver(remote) > parse_semver(current)
}

pub fn check_for_update() -> Result<Option<UpdateInfo>, String> {
    let repo = resolve_repo();
    if repo.starts_with("OWNER/") {
        return Err(String::from("SET REPO IN updater.rs"));
    }

    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .build();

    let resp = agent
        .get(&url)
        .set("User-Agent", &format!("MonolithDSP/{CURRENT_VERSION}"))
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("HTTP: {e}"))?;

    let release: GhRelease = resp.into_json().map_err(|e| format!("JSON: {e}"))?;
    if !is_newer(&release.tag_name, CURRENT_VERSION) {
        return Ok(None);
    }

    let asset = release
        .assets
        .iter()
        .find(|a| {
            let n = a.name.to_lowercase();
            n.ends_with(".exe") && n.contains("setup")
        })
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.to_lowercase().ends_with(".exe"))
        })
        .ok_or_else(|| String::from("NO SETUP .EXE IN RELEASE"))?;

    Ok(Some(UpdateInfo {
        version: release.tag_name,
        download_url: asset.browser_download_url.clone(),
    }))
}

pub fn download_and_launch_installer(url: &str, version: &str) -> Result<(), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(120))
        .build();

    let resp = agent
        .get(url)
        .set("User-Agent", &format!("MonolithDSP/{CURRENT_VERSION}"))
        .call()
        .map_err(|e| format!("DOWNLOAD: {e}"))?;

    let safe_ver: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let out_path = std::env::temp_dir().join(format!("MonolithDSP-Setup-{safe_ver}.exe"));

    let mut file = File::create(&out_path).map_err(|e| format!("FILE: {e}"))?;
    let mut reader = resp.into_reader();
    io::copy(&mut reader, &mut file).map_err(|e| format!("WRITE: {e}"))?;
    drop(file);

    Command::new(&out_path)
        .args(["/SILENT", "/CLOSEAPPLICATIONS", "/NORESTART"])
        .spawn()
        .map_err(|e| format!("LAUNCH: {e}"))?;

    Ok(())
}