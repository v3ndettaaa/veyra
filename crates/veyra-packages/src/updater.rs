use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;
use veyra_core::run_capture;

const RELEASES_LATEST_API: &str =
    "https://api.github.com/repos/v3ndettaaa/veyra/releases/latest";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VeyraReleaseInfo {
    pub tag: String,
    pub version: String,
    pub title: String,
    pub notes: String,
    pub html_url: String,
    pub published_at: String,
    pub archive_name: Option<String>,
    pub archive_url: Option<String>,
    pub checksums_url: Option<String>,
}

#[derive(Debug, Clone)]
pub enum VeyraUpdateStatus {
    UpToDate {
        current: String,
        latest_tag: String,
        html_url: String,
    },
    UpdateAvailable {
        current: String,
        release: VeyraReleaseInfo,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelfUpdateTarget {
    /// Standard per-user executable (e.g. `~/.local/bin/veyra`) that can be atomically updated.
    UserWritable(PathBuf),
    /// System-wide package binary (e.g. `/usr/bin/veyra`) managed by pacman / apt / dnf.
    SystemManaged(PathBuf),
}

pub fn detect_self_update_target() -> SelfUpdateTarget {
    let exe = std::env::current_exe().ok();
    let user_bin = dirs::home_dir().map(|h| h.join(".local/bin/veyra"));

    if let Some(path) = &exe {
        let s = path.to_string_lossy();
        if s.starts_with("/usr/") || s.starts_with("/opt/") {
            return SelfUpdateTarget::SystemManaged(path.clone());
        }
        // If running from a local cargo dev build, target ~/.local/bin/veyra if installed
        if (s.contains("/target/debug/") || s.contains("/target/release/"))
            && let Some(u) = &user_bin
            && u.is_file()
        {
            return SelfUpdateTarget::UserWritable(u.clone());
        }
        return SelfUpdateTarget::UserWritable(path.clone());
    }

    SelfUpdateTarget::UserWritable(
        user_bin.unwrap_or_else(|| PathBuf::from(".local/bin/veyra")),
    )
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = raw
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .split(['-', '+'])
        .next()?;
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

#[derive(Deserialize)]
struct GhReleaseApi {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GhReleaseAsset>,
}

#[derive(Deserialize)]
struct GhReleaseAsset {
    name: String,
    browser_download_url: String,
}

pub fn parse_github_release_json(raw_json: &str, arch: &str) -> Result<VeyraReleaseInfo> {
    let api: GhReleaseApi =
        serde_json::from_str(raw_json).context("parsing GitHub release JSON")?;
    let version = api.tag_name.trim_start_matches('v').to_string();

    let expected_suffix = format!("-{arch}-linux.tar.gz");
    let archive = api
        .assets
        .iter()
        .find(|a| a.name.starts_with("veyra-") && a.name.ends_with(&expected_suffix));

    let checksums = api
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"));

    let published_at = api
        .published_at
        .as_deref()
        .and_then(|s| s.split('T').next())
        .unwrap_or("")
        .to_string();

    Ok(VeyraReleaseInfo {
        tag: api.tag_name.clone(),
        version,
        title: api
            .name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("Veyra {}", api.tag_name)),
        notes: api.body.unwrap_or_default().trim().to_string(),
        html_url: if api.html_url.is_empty() {
            format!(
                "https://github.com/v3ndettaaa/veyra/releases/tag/{}",
                api.tag_name
            )
        } else {
            api.html_url
        },
        published_at,
        archive_name: archive.map(|a| a.name.clone()),
        archive_url: archive.map(|a| a.browser_download_url.clone()),
        checksums_url: checksums.map(|a| a.browser_download_url.clone()),
    })
}

pub fn check_veyra_release(current_version: &str) -> Result<VeyraUpdateStatus> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .build()
        .new_agent();

    let mut resp = agent
        .get(RELEASES_LATEST_API)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", &format!("Veyra/{current_version}"))
        .call()
        .context("connecting to GitHub Releases")?;

    let body = resp
        .body_mut()
        .read_to_string()
        .context("reading GitHub release response")?;

    let release = parse_github_release_json(&body, std::env::consts::ARCH)?;
    if is_newer_version(current_version, &release.tag) {
        Ok(VeyraUpdateStatus::UpdateAvailable {
            current: current_version.to_string(),
            release,
        })
    } else {
        Ok(VeyraUpdateStatus::UpToDate {
            current: current_version.to_string(),
            latest_tag: release.tag,
            html_url: release.html_url,
        })
    }
}

pub fn parse_sha256_for_file(sums_text: &str, filename: &str) -> Option<String> {
    for line in sums_text.lines() {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?;
        let clean_file = file.trim_start_matches('*').trim_start_matches("./");
        if clean_file == filename
            && hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Downloads the verified Linux release archive from GitHub, validates its SHA-256 checksum
/// against `SHA256SUMS.txt`, extracts the new `veyra` executable and icon, and atomically
/// replaces `target_exe` (safe even while Veyra is currently running).
pub fn download_and_install_veyra_update<F>(
    release: &VeyraReleaseInfo,
    target_exe: &Path,
    mut on_log: F,
) -> Result<PathBuf>
where
    F: FnMut(String),
{
    let Some(archive_name) = &release.archive_name else {
        bail!(
            "No prebuilt Linux {} archive attached to {}",
            std::env::consts::ARCH,
            release.tag
        );
    };
    let Some(archive_url) = &release.archive_url else {
        bail!("Missing download URL for {archive_name}");
    };
    let Some(checksums_url) = &release.checksums_url else {
        bail!("Release {} is missing SHA256SUMS.txt for verification", release.tag);
    };

    let target_dir = target_exe
        .parent()
        .context("resolving target binary directory")?;
    fs::create_dir_all(target_dir)
        .with_context(|| format!("creating {}", target_dir.display()))?;

    // Stage beside target_exe on the same filesystem so final rename is atomic!
    let stage_dir = target_dir.join(format!(".veyra-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&stage_dir);
    fs::create_dir_all(&stage_dir)?;

    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _guard = Cleanup(stage_dir.clone());

    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(90)))
        .build()
        .new_agent();

    on_log(format!("[15%] Fetching SHA256SUMS.txt for {}…", release.tag));
    let mut sums_resp = agent
        .get(checksums_url)
        .header("User-Agent", "Veyra-Updater")
        .call()
        .context("downloading SHA256SUMS.txt")?;
    let sums_text = sums_resp.body_mut().read_to_string()?;
    let expected_hash = parse_sha256_for_file(&sums_text, archive_name)
        .with_context(|| format!("no SHA-256 entry found for {archive_name}"))?;

    on_log(format!("[35%] Downloading {archive_name}…"));
    let archive_path = stage_dir.join(archive_name);
    let mut dl_resp = agent
        .get(archive_url)
        .header("User-Agent", "Veyra-Updater")
        .call()
        .with_context(|| format!("downloading {archive_name}"))?;
    let mut reader = dl_resp.body_mut().as_reader();
    let mut out_file = fs::File::create(&archive_path)?;
    let bytes = std::io::copy(&mut reader, &mut out_file)?;
    drop(out_file);
    on_log(format!(
        "[65%] Downloaded {:.1} MiB — verifying SHA-256 checksum…",
        bytes as f64 / (1024.0 * 1024.0)
    ));

    let sha_out = run_capture("sha256sum", &[&archive_path.to_string_lossy()])
        .context("running sha256sum")?;
    if !sha_out.success() {
        bail!("sha256sum verification command failed");
    }
    let actual_hash = sha_out
        .stdout
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if actual_hash != expected_hash {
        bail!("SHA-256 checksum mismatch — aborted update for safety");
    }
    on_log("[80%] SHA-256 checksum verified — extracting release archive…".into());

    let tar_out = run_capture(
        "tar",
        &[
            "-xzf",
            &archive_path.to_string_lossy(),
            "-C",
            &stage_dir.to_string_lossy(),
        ],
    )
    .context("extracting release tarball")?;
    if !tar_out.success() {
        bail!("Failed to extract archive: {}", tar_out.stderr.trim());
    }

    let extracted_bin = stage_dir.join("veyra");
    if !extracted_bin.is_file() {
        bail!("Extracted archive does not contain a veyra binary");
    }
    let mut magic = [0u8; 4];
    fs::File::open(&extracted_bin)?.read_exact(&mut magic)?;
    if &magic != b"\x7fELF" {
        bail!("Extracted binary is not a valid Linux ELF executable");
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&extracted_bin)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&extracted_bin, perms)?;
    }

    // Update desktop icon if bundled
    let extracted_icon = stage_dir.join("veyra.svg");
    if extracted_icon.is_file()
        && let Some(data_dir) = dirs::data_local_dir()
    {
        let icon_dest = data_dir.join("icons/hicolor/scalable/apps/dev.veyra.ControlCenter.svg");
        if let Some(parent) = icon_dest.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::copy(&extracted_icon, &icon_dest);
    }

    on_log(format!(
        "[95%] Atomically installing Veyra {} at {}…",
        release.tag,
        target_exe.display()
    ));
    let staged_target = target_dir.join(".veyra.new");
    fs::copy(&extracted_bin, &staged_target)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&staged_target)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&staged_target, perms)?;
    }
    fs::rename(&staged_target, target_exe)
        .with_context(|| format!("replacing {}", target_exe.display()))?;

    on_log(format!(
        "[100%] Updated to Veyra {} — restart Veyra to launch the new version.",
        release.tag
    ));
    Ok(target_exe.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions_accurately() {
        assert!(is_newer_version("1.4.0", "v1.4.1"));
        assert!(is_newer_version("1.4.1", "v1.5.0"));
        assert!(is_newer_version("1.9.0", "v1.10.0"));
        assert!(!is_newer_version("1.5.0", "v1.5.0"));
        assert!(!is_newer_version("1.5.0", "v1.4.1"));
    }

    #[test]
    fn parses_github_release_json_and_matches_linux_assets() {
        let sample = r#"{
          "tag_name": "v1.4.1",
          "name": "Veyra v1.4.1",
          "body": "Fixes scrolling across all views.",
          "html_url": "https://github.com/v3ndettaaa/veyra/releases/tag/v1.4.1",
          "published_at": "2026-12-26T10:00:00Z",
          "assets": [
            {"name": "veyra-v1.4.1-x86_64-linux.tar.gz", "browser_download_url": "https://example.com/veyra.tar.gz"},
            {"name": "SHA256SUMS.txt", "browser_download_url": "https://example.com/SHA256SUMS.txt"}
          ]
        }"#;
        let info = parse_github_release_json(sample, "x86_64").unwrap();
        assert_eq!(info.tag, "v1.4.1");
        assert_eq!(info.version, "1.4.1");
        assert_eq!(info.published_at, "2026-12-26");
        assert_eq!(
            info.archive_name.as_deref(),
            Some("veyra-v1.4.1-x86_64-linux.tar.gz")
        );
        assert_eq!(
            info.checksums_url.as_deref(),
            Some("https://example.com/SHA256SUMS.txt")
        );
    }

    #[test]
    fn parses_sha256sums_file_and_rejects_bad_hashes() {
        let hash = "a".repeat(64);
        let sums = format!(
            "{hash}  veyra-v1.4.1-x86_64-linux.tar.gz\nshort  bad.tar.gz\n"
        );
        assert_eq!(
            parse_sha256_for_file(&sums, "veyra-v1.4.1-x86_64-linux.tar.gz").as_deref(),
            Some(hash.as_str())
        );
        assert!(parse_sha256_for_file(&sums, "bad.tar.gz").is_none());
        assert!(parse_sha256_for_file(&sums, "missing.tar.gz").is_none());
    }
}
