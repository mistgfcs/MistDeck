use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;
use sha2::{Digest, Sha256};

pub const DEFAULT_UPDATE_REPO: &str = "mistgfcs/MistDeck";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

const UPDATE_TEMP_DIR_NAME: &str = "mist-deck-update";
const DOWNLOAD_CHUNK_BYTES: usize = 64 * 1024;
const PROGRESS_THROTTLE_BYTES: u64 = 128 * 1024;

pub fn update_repo() -> String {
    if let Ok(val) = std::env::var("MIST_DECK_UPDATE_REPO") {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    DEFAULT_UPDATE_REPO.to_string()
}

pub fn auto_update_disabled_by_env() -> bool {
    match std::env::var("MIST_DECK_DISABLE_AUTO_UPDATE") {
        Ok(val) => {
            let trimmed = val.trim();
            trimmed == "1" || trimmed.eq_ignore_ascii_case("true")
        }
        Err(_) => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum InstallKind {
    WindowsInstaller,
    WindowsPortable,
    MacOs,
    Unsupported,
}

#[cfg(any(target_os = "windows", test))]
pub fn is_inno_setup_install_dir(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            let lower = name.to_ascii_lowercase();
            if lower.starts_with("unins") && lower.ends_with(".exe") {
                return true;
            }
        }
    }
    false
}

pub fn detect_install_kind() -> InstallKind {
    #[cfg(target_os = "windows")]
    {
        let is_installer = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(is_inno_setup_install_dir))
            .unwrap_or(false);
        if is_installer {
            InstallKind::WindowsInstaller
        } else {
            InstallKind::WindowsPortable
        }
    }
    #[cfg(target_os = "macos")]
    {
        InstallKind::MacOs
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        InstallKind::Unsupported
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
}

pub fn parse_semver(raw: &str) -> Option<SemVer> {
    let trimmed = raw.trim();
    let without_v = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let without_build = without_v.split('+').next().unwrap_or(without_v);
    let (core, pre) = match without_build.split_once('-') {
        Some((c, p)) => {
            if p.is_empty() {
                return None;
            }
            (c, Some(p.to_string()))
        }
        None => (without_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(SemVer {
        major,
        minor,
        patch,
        pre,
    })
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let (Some(cur), Some(cand)) = (parse_semver(current), parse_semver(candidate)) else {
        return false;
    };
    let cur_core = (cur.major, cur.minor, cur.patch);
    let cand_core = (cand.major, cand.minor, cand.patch);
    if cand_core != cur_core {
        return cand_core > cur_core;
    }
    match (cur.pre.as_deref(), cand.pre.as_deref()) {
        (Some(_), None) => true,
        (None, Some(_)) => false,
        (None, None) => false,
        (Some(a), Some(b)) => b > a,
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct GitHubRelease {
    pub tag_name: String,
    pub body: Option<String>,
    pub html_url: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<GitHubAsset>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct GitHubAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub tag: String,
    pub release_url: String,
    pub notes: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub sha256_url: Option<String>,
    pub asset_size: Option<u64>,
    pub install_kind: InstallKind,
}

#[derive(Clone, Debug)]
pub enum UpdateCheckResult {
    UpToDate,
    Available(UpdateInfo),
    Error(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateApplyProgress {
    Downloading { downloaded: u64, total: Option<u64> },
    Verifying,
    Applying,
    ReadyToRestart,
    InstallerLaunched,
    Error(String),
}

pub fn select_release_asset(
    assets: &[GitHubAsset],
    kind: InstallKind,
) -> Option<(&GitHubAsset, Option<&GitHubAsset>)> {
    let find_matching = |preferred_suffixes: &[&str], fallback_suffix: &str| {
        for suffix in preferred_suffixes {
            if let Some(asset) = assets
                .iter()
                .find(|a| !a.name.ends_with(".sha256") && a.name.ends_with(suffix))
            {
                return Some(asset);
            }
        }
        assets
            .iter()
            .find(|a| !a.name.ends_with(".sha256") && a.name.ends_with(fallback_suffix))
    };

    let primary = match kind {
        InstallKind::WindowsInstaller => {
            find_matching(&["-windows-x86_64-setup.exe"], "-setup.exe")?
        }
        InstallKind::WindowsPortable => find_matching(&["-windows-x86_64.zip"], ".zip")?,
        InstallKind::MacOs => {
            #[cfg(target_arch = "x86_64")]
            let preferred = ["-macos-x86_64.tar.gz", "-macos-aarch64.tar.gz"];
            #[cfg(not(target_arch = "x86_64"))]
            let preferred = ["-macos-aarch64.tar.gz"];
            find_matching(&preferred, ".tar.gz")?
        }
        InstallKind::Unsupported => return None,
    };

    let sha_name = format!("{}.sha256", primary.name);
    let sha_asset = assets.iter().find(|a| a.name == sha_name);
    Some((primary, sha_asset))
}

pub fn parse_sha256_text(text: &str) -> Option<String> {
    let first_line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let token = first_line.split_whitespace().next()?;
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(token.to_ascii_lowercase())
}

#[cfg(test)]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    bytes_to_hex(&digest)
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn build_check_agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .user_agent(format!("mist-deck/{CURRENT_VERSION}"))
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into()
}

fn build_download_agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .user_agent(format!("mist-deck/{CURRENT_VERSION}"))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(Duration::from_secs(300)))
        .build()
        .into()
}

pub fn spawn_update_check_job() -> Receiver<UpdateCheckResult> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let res = check_latest_release();
        let _ = tx.send(res);
    });
    rx
}

fn check_latest_release() -> UpdateCheckResult {
    let repo = update_repo();
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let agent = build_check_agent();

    let resp = match agent
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .call()
    {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(404)) => return UpdateCheckResult::UpToDate,
        Err(err) => return UpdateCheckResult::Error(err.to_string()),
    };

    let body = match resp.into_body().read_to_string() {
        Ok(s) => s,
        Err(err) => return UpdateCheckResult::Error(err.to_string()),
    };

    let release: GitHubRelease = match serde_json::from_str(&body) {
        Ok(r) => r,
        Err(err) => return UpdateCheckResult::Error(format!("invalid release json: {err}")),
    };

    if release.draft || release.prerelease {
        return UpdateCheckResult::UpToDate;
    }

    if !is_newer_version(CURRENT_VERSION, &release.tag_name) {
        return UpdateCheckResult::UpToDate;
    }

    let install_kind = detect_install_kind();
    let (asset_name, asset_url, sha256_url, asset_size) =
        match select_release_asset(&release.assets, install_kind) {
            Some((primary, sha)) => (
                Some(primary.name.clone()),
                Some(primary.browser_download_url.clone()),
                sha.map(|s| s.browser_download_url.clone()),
                Some(primary.size),
            ),
            None => (None, None, None, None),
        };

    let version = release
        .tag_name
        .strip_prefix('v')
        .or_else(|| release.tag_name.strip_prefix('V'))
        .unwrap_or(&release.tag_name)
        .to_string();

    UpdateCheckResult::Available(UpdateInfo {
        version,
        tag: release.tag_name,
        release_url: release.html_url,
        notes: release.body.unwrap_or_default(),
        asset_name,
        asset_url,
        sha256_url,
        asset_size,
        install_kind,
    })
}

pub fn spawn_update_apply_job(info: UpdateInfo) -> Receiver<UpdateApplyProgress> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        if let Err(err) = apply_update(&info, &tx) {
            let _ = tx.send(UpdateApplyProgress::Error(format!("{err:#}")));
        }
    });
    rx
}

fn sanitize_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("mist-deck-update.bin");
    base.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn apply_update(info: &UpdateInfo, tx: &mpsc::Sender<UpdateApplyProgress>) -> Result<()> {
    let asset_url = info
        .asset_url
        .as_deref()
        .ok_or_else(|| anyhow!("No compatible update package found for this platform"))?;
    let asset_name = info
        .asset_name
        .as_deref()
        .ok_or_else(|| anyhow!("Update package filename is missing"))?;
    let sha256_url = info
        .sha256_url
        .as_deref()
        .ok_or_else(|| anyhow!("SHA-256 checksum file is missing from release assets"))?;

    if !asset_url.starts_with("https://") || !sha256_url.starts_with("https://") {
        bail!("Refusing to download update over non-HTTPS URL");
    }

    let temp_dir = std::env::temp_dir().join(UPDATE_TEMP_DIR_NAME);
    if temp_dir.exists() {
        let _ = fs::remove_dir_all(&temp_dir);
    }
    fs::create_dir_all(&temp_dir).context("Failed to create temp update directory")?;

    let downloaded_path = temp_dir.join(sanitize_filename(asset_name));
    let agent = build_download_agent();

    let resp = agent
        .get(asset_url)
        .call()
        .context("Failed to download update package")?;

    let total = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .or(info.asset_size);

    let mut reader = resp.into_body().into_reader();
    let mut out_file =
        File::create(&downloaded_path).context("Failed to create downloaded update file")?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; DOWNLOAD_CHUNK_BYTES];
    let mut downloaded: u64 = 0;
    let mut last_reported: u64 = 0;

    let _ = tx.send(UpdateApplyProgress::Downloading { downloaded: 0, total });

    loop {
        let n = reader
            .read(&mut buf)
            .context("Failed while reading update package stream")?;
        if n == 0 {
            break;
        }
        out_file
            .write_all(&buf[..n])
            .context("Failed while writing update package to disk")?;
        hasher.update(&buf[..n]);
        downloaded += n as u64;
        if downloaded - last_reported >= PROGRESS_THROTTLE_BYTES {
            last_reported = downloaded;
            let _ = tx.send(UpdateApplyProgress::Downloading { downloaded, total });
        }
    }
    out_file.flush().ok();
    drop(out_file);

    let _ = tx.send(UpdateApplyProgress::Downloading { downloaded, total });
    let actual_hash = bytes_to_hex(&hasher.finalize());

    let _ = tx.send(UpdateApplyProgress::Verifying);
    let sha_text = agent
        .get(sha256_url)
        .call()
        .context("Failed to download SHA-256 checksum file")?
        .into_body()
        .read_to_string()
        .context("Failed to read SHA-256 checksum file")?;
    let expected_hash =
        parse_sha256_text(&sha_text).ok_or_else(|| anyhow!("Invalid SHA-256 checksum format"))?;

    if actual_hash != expected_hash {
        let _ = fs::remove_file(&downloaded_path);
        bail!("SHA-256 mismatch (expected {expected_hash}, got {actual_hash})");
    }

    let _ = tx.send(UpdateApplyProgress::Applying);

    match info.install_kind {
        InstallKind::WindowsInstaller => {
            #[cfg(target_os = "windows")]
            {
                Command::new(&downloaded_path)
                    .args(["/CLOSEAPPLICATIONS", "/RESTARTAPPLICATIONS"])
                    .spawn()
                    .context("Failed to launch Windows installer")?;
                let _ = tx.send(UpdateApplyProgress::InstallerLaunched);
                Ok(())
            }
            #[cfg(not(target_os = "windows"))]
            {
                bail!("Windows installer updates are only supported on Windows");
            }
        }
        InstallKind::WindowsPortable => {
            let current_exe =
                std::env::current_exe().context("Failed to resolve current executable path")?;
            let exe_dir = current_exe
                .parent()
                .ok_or_else(|| anyhow!("Executable has no parent directory"))?;
            let staged_new = exe_dir.join("mist-deck.exe.new");
            extract_exe_from_zip(&downloaded_path, "mist-deck.exe", &staged_new)?;
            replace_binary_safely(&current_exe, &staged_new)?;
            let _ = fs::remove_dir_all(&temp_dir);
            Command::new(&current_exe)
                .spawn()
                .context("Failed to relaunch updated executable")?;
            let _ = tx.send(UpdateApplyProgress::ReadyToRestart);
            Ok(())
        }
        InstallKind::MacOs => {
            #[cfg(target_os = "macos")]
            {
                let extract_dir = temp_dir.join("extracted");
                fs::create_dir_all(&extract_dir)
                    .context("Failed to create archive extraction directory")?;
                let status = Command::new("tar")
                    .args([
                        "-xzf",
                        downloaded_path.to_string_lossy().as_ref(),
                        "-C",
                        extract_dir.to_string_lossy().as_ref(),
                    ])
                    .status()
                    .context("Failed to run tar to extract macOS update archive")?;
                if !status.success() {
                    bail!("tar extraction failed with status {status}");
                }
                let extracted_bin = find_file_named(&extract_dir, "mist-deck")
                    .ok_or_else(|| anyhow!("mist-deck binary not found in update archive"))?;
                let current_exe = std::env::current_exe()
                    .context("Failed to resolve current executable path")?;
                let exe_dir = current_exe
                    .parent()
                    .ok_or_else(|| anyhow!("Executable has no parent directory"))?;
                let staged_new = exe_dir.join("mist-deck.new");
                fs::copy(&extracted_bin, &staged_new)
                    .context("Failed to stage updated macOS binary")?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mut perms = fs::metadata(&staged_new)?.permissions();
                    perms.set_mode(0o755);
                    fs::set_permissions(&staged_new, perms)?;
                }
                replace_binary_safely(&current_exe, &staged_new)?;
                let _ = fs::remove_dir_all(&temp_dir);
                Command::new(&current_exe)
                    .spawn()
                    .context("Failed to relaunch updated executable")?;
                let _ = tx.send(UpdateApplyProgress::ReadyToRestart);
                Ok(())
            }
            #[cfg(not(target_os = "macos"))]
            {
                bail!("macOS archive updates are only supported on macOS");
            }
        }
        InstallKind::Unsupported => {
            bail!("Automatic update installation is not supported on this platform");
        }
    }
}

#[cfg(target_os = "macos")]
fn find_file_named(dir: &Path, target: &str) -> Option<PathBuf> {
    for entry in walkdir::WalkDir::new(dir).into_iter().flatten() {
        if entry.file_type().is_file()
            && entry
                .file_name()
                .to_str()
                .is_some_and(|n| n == target)
        {
            return Some(entry.into_path());
        }
    }
    None
}

pub fn extract_exe_from_zip(zip_path: &Path, target_name: &str, out_path: &Path) -> Result<()> {
    let file = File::open(zip_path).context("Failed to open downloaded ZIP archive")?;
    let mut archive = zip::ZipArchive::new(file).context("Failed to read ZIP archive")?;

    let mut found_index = None;
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .context("Failed to read ZIP archive entry")?;
        if entry.is_dir() {
            continue;
        }
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        if enclosed
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case(target_name))
        {
            found_index = Some(i);
            break;
        }
    }

    let idx = found_index.ok_or_else(|| anyhow!("{target_name} not found inside ZIP archive"))?;
    let mut entry = archive.by_index(idx)?;
    let mut out = File::create(out_path).context("Failed to create staged executable")?;
    io::copy(&mut entry, &mut out).context("Failed to extract executable from ZIP archive")?;
    out.flush().ok();
    Ok(())
}

pub fn old_backup_path(current_exe: &Path) -> PathBuf {
    let file_name = current_exe
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "mist-deck".to_string());
    current_exe.with_file_name(format!("{file_name}.old"))
}

pub fn replace_binary_safely(current_exe: &Path, new_exe: &Path) -> Result<()> {
    let backup = old_backup_path(current_exe);
    if backup.exists() {
        fs::remove_file(&backup).ok();
    }
    fs::rename(current_exe, &backup)
        .context("Failed to move current executable to backup path (check write permissions)")?;
    if let Err(err) = fs::rename(new_exe, current_exe) {
        let _ = fs::rename(&backup, current_exe);
        return Err(err).context("Failed to move updated executable into place; rolled back");
    }
    Ok(())
}

pub fn cleanup_old_binary_on_startup() {
    if let Ok(exe) = std::env::current_exe() {
        let backup = old_backup_path(&exe);
        if backup.exists() {
            let _ = fs::remove_file(&backup);
        }
    }
    let temp_dir = std::env::temp_dir().join(UPDATE_TEMP_DIR_NAME);
    if temp_dir.exists() {
        let _ = fs::remove_dir_all(&temp_dir);
    }
}

pub fn open_url_in_browser(url: &str) -> Result<()> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        bail!("Refusing to open non-HTTP(S) URL");
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
            .context("Failed to open URL in browser")?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .context("Failed to open URL in browser")?;
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .context("Failed to open URL in browser")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    #[test]
    fn semver_parse_and_compare() {
        assert_eq!(
            parse_semver("v1.2.3"),
            Some(SemVer {
                major: 1,
                minor: 2,
                patch: 3,
                pre: None,
            })
        );
        assert_eq!(
            parse_semver("0.2.0-beta.1+build.7"),
            Some(SemVer {
                major: 0,
                minor: 2,
                patch: 0,
                pre: Some("beta.1".to_string()),
            })
        );
        assert_eq!(parse_semver("invalid"), None);
        assert_eq!(parse_semver("1.2"), None);
        assert_eq!(parse_semver("1.2.3.4"), None);
        assert_eq!(parse_semver("1.2.3-"), None);

        assert!(!is_newer_version("0.1.0", "v0.1.0"));
        assert!(is_newer_version("0.1.0", "v0.1.1"));
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("0.9.9", "v1.0.0"));
        assert!(!is_newer_version("1.0.0", "v0.9.9"));
        assert!(is_newer_version("0.2.0-alpha", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0-alpha"));
        assert!(!is_newer_version("0.1.0", "not-a-version"));
    }

    #[test]
    fn sha256_parse_and_verify() {
        let abc_hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256_hex(b"abc"), abc_hash);

        let upper = format!("\n  {}  mist-deck-v0.2.0.zip\n", abc_hash.to_ascii_uppercase());
        assert_eq!(parse_sha256_text(&upper), Some(abc_hash.to_string()));
        assert_eq!(parse_sha256_text("deadbeef  file.zip"), None);
        assert_eq!(parse_sha256_text(""), None);
    }

    #[test]
    fn select_asset_per_install_kind() {
        let assets = vec![
            GitHubAsset {
                name: "mist-deck-v0.2.0-windows-x86_64-setup.exe".to_string(),
                browser_download_url: "https://example.com/app-setup.exe".to_string(),
                size: 100,
            },
            GitHubAsset {
                name: "mist-deck-v0.2.0-windows-x86_64-setup.exe.sha256".to_string(),
                browser_download_url: "https://example.com/app-setup.exe.sha256".to_string(),
                size: 80,
            },
            GitHubAsset {
                name: "mist-deck-v0.2.0-windows-x86_64.zip".to_string(),
                browser_download_url: "https://example.com/app.zip".to_string(),
                size: 90,
            },
            GitHubAsset {
                name: "mist-deck-v0.2.0-windows-x86_64.zip.sha256".to_string(),
                browser_download_url: "https://example.com/app.zip.sha256".to_string(),
                size: 80,
            },
            GitHubAsset {
                name: "mist-deck-v0.2.0-macos-aarch64.tar.gz".to_string(),
                browser_download_url: "https://example.com/app.tar.gz".to_string(),
                size: 95,
            },
            GitHubAsset {
                name: "mist-deck-v0.2.0-macos-aarch64.tar.gz.sha256".to_string(),
                browser_download_url: "https://example.com/app.tar.gz.sha256".to_string(),
                size: 80,
            },
        ];

        let (installer, installer_sha) =
            select_release_asset(&assets, InstallKind::WindowsInstaller).unwrap();
        assert!(installer.name.ends_with("-setup.exe"));
        assert_eq!(
            installer_sha.map(|s| s.name.as_str()),
            Some("mist-deck-v0.2.0-windows-x86_64-setup.exe.sha256")
        );

        let (zip_asset, zip_sha) =
            select_release_asset(&assets, InstallKind::WindowsPortable).unwrap();
        assert!(zip_asset.name.ends_with(".zip"));
        assert_eq!(
            zip_sha.map(|s| s.name.as_str()),
            Some("mist-deck-v0.2.0-windows-x86_64.zip.sha256")
        );

        let (mac, mac_sha) = select_release_asset(&assets, InstallKind::MacOs).unwrap();
        assert!(mac.name.ends_with(".tar.gz"));
        assert_eq!(
            mac_sha.map(|s| s.name.as_str()),
            Some("mist-deck-v0.2.0-macos-aarch64.tar.gz.sha256")
        );

        assert!(select_release_asset(&assets, InstallKind::Unsupported).is_none());
    }

    #[test]
    fn extract_exe_from_zip_works() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("update.zip");
        let out_path = dir.path().join("mist-deck.exe.new");

        {
            let file = File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            writer.start_file("mist-deck.exe", options).unwrap();
            writer.write_all(b"NEW_BINARY_PAYLOAD").unwrap();
            writer.finish().unwrap();
        }

        extract_exe_from_zip(&zip_path, "mist-deck.exe", &out_path).unwrap();
        assert_eq!(fs::read(&out_path).unwrap(), b"NEW_BINARY_PAYLOAD");
    }

    #[test]
    fn replace_binary_safely_swaps_and_creates_backup() {
        let dir = tempfile::tempdir().unwrap();
        let current = dir.path().join("mist-deck.exe");
        let staged = dir.path().join("mist-deck.exe.new");
        let backup = old_backup_path(&current);

        fs::write(&current, b"OLD_BIN").unwrap();
        fs::write(&staged, b"NEW_BIN").unwrap();

        replace_binary_safely(&current, &staged).unwrap();
        assert_eq!(fs::read(&current).unwrap(), b"NEW_BIN");
        assert_eq!(fs::read(&backup).unwrap(), b"OLD_BIN");
        assert!(!staged.exists());
    }

    #[test]
    fn detect_inno_setup_dir_works() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!is_inno_setup_install_dir(dir.path()));

        fs::write(dir.path().join("mist-deck.exe"), b"bin").unwrap();
        assert!(!is_inno_setup_install_dir(dir.path()));

        fs::write(dir.path().join("unins000.exe"), b"uninst").unwrap();
        assert!(is_inno_setup_install_dir(dir.path()));
    }
}
