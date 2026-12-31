use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use veyra_core::{SystemCapabilities, run_capture};
use walkdir::WalkDir;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CleanupKind {
    Thumbnails,
    UserTrash,
    AurHelperCache,
    PacmanCache,
    FlatpakUnused,
    JournalLogs,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupTarget {
    pub kind: CleanupKind,
    pub title: String,
    pub description: String,
    pub reclaimable_bytes: u64,
    pub requires_privilege: bool,
    pub path_hint: Option<PathBuf>,
}

pub fn scan_cleanup_targets(caps: &SystemCapabilities) -> Vec<CleanupTarget> {
    let mut targets = Vec::new();

    if let Some(cache) = dirs::cache_dir() {
        let thumbs = cache.join("thumbnails");
        let thumb_bytes = dir_size(&thumbs);
        targets.push(CleanupTarget {
            kind: CleanupKind::Thumbnails,
            title: "Thumbnail Cache".to_string(),
            description: "Cached image and file preview thumbnails (regenerated automatically)."
                .to_string(),
            reclaimable_bytes: thumb_bytes,
            requires_privilege: false,
            path_hint: Some(thumbs),
        });

        let mut aur_bytes = 0u64;
        for helper in ["paru/clone", "yay"] {
            let p = cache.join(helper);
            if p.exists() {
                aur_bytes += dir_size(&p);
            }
        }
        if caps.paru || caps.yay || aur_bytes > 0 {
            targets.push(CleanupTarget {
                kind: CleanupKind::AurHelperCache,
                title: "AUR Build Cache".to_string(),
                description: "Cached source tarballs and build artifacts from paru / yay."
                    .to_string(),
                reclaimable_bytes: aur_bytes,
                requires_privilege: false,
                path_hint: Some(cache),
            });
        }
    }

    if let Some(data) = dirs::data_local_dir() {
        let trash = data.join("Trash/files");
        let trash_bytes = dir_size(&trash);
        targets.push(CleanupTarget {
            kind: CleanupKind::UserTrash,
            title: "User Trash".to_string(),
            description: "Deleted files currently resting in ~/.local/share/Trash.".to_string(),
            reclaimable_bytes: trash_bytes,
            requires_privilege: false,
            path_hint: Some(trash),
        });
    }

    if caps.pacman {
        let pacman_cache = PathBuf::from("/var/cache/pacman/pkg");
        let bytes = dir_size(&pacman_cache);
        targets.push(CleanupTarget {
            kind: CleanupKind::PacmanCache,
            title: "Pacman Package Cache".to_string(),
            description: "Keep only latest versions and remove old cached .pkg.tar.zst archives."
                .to_string(),
            reclaimable_bytes: bytes,
            requires_privilege: true,
            path_hint: Some(pacman_cache),
        });
    }

    if caps.flatpak {
        targets.push(CleanupTarget {
            kind: CleanupKind::FlatpakUnused,
            title: "Unused Flatpak Runtimes".to_string(),
            description: "Safely removes orphaned Flatpak SDKs and runtimes no longer required by any installed app — never touches apps or personal data."
                .to_string(),
            reclaimable_bytes: 0,
            requires_privilege: false,
            path_hint: None,
        });
    }

    if caps.systemctl {
        let journal_bytes = dir_size(Path::new("/var/log/journal"));
        targets.push(CleanupTarget {
            kind: CleanupKind::JournalLogs,
            title: "Systemd Journal Logs (> 7 days)".to_string(),
            description: "Vacuum archived systemd journal logs older than 7 days.".to_string(),
            reclaimable_bytes: journal_bytes,
            requires_privilege: true,
            path_hint: Some(PathBuf::from("/var/log/journal")),
        });
    }

    targets
}

pub fn execute_cleanup(target: &CleanupTarget) -> Result<String> {
    match target.kind {
        CleanupKind::Thumbnails => {
            if let Some(path) = &target.path_hint
                && path.exists()
            {
                clear_directory_contents(path)?;
            }
            Ok("Cleared thumbnail cache.".to_string())
        }
        CleanupKind::UserTrash => {
            if let Some(data) = dirs::data_local_dir() {
                let files = data.join("Trash/files");
                let info = data.join("Trash/info");
                if files.exists() {
                    clear_directory_contents(&files)?;
                }
                if info.exists() {
                    clear_directory_contents(&info)?;
                }
            }
            Ok("Emptied user Trash.".to_string())
        }
        CleanupKind::AurHelperCache => {
            if let Some(cache) = dirs::cache_dir() {
                for rel in ["paru/clone", "yay"] {
                    let p = cache.join(rel);
                    if p.exists() {
                        clear_directory_contents(&p)?;
                    }
                }
            }
            Ok("Cleared AUR helper build cache.".to_string())
        }
        CleanupKind::PacmanCache => {
            let out = if veyra_core::which("paccache").is_some() {
                run_capture("pkexec", &["paccache", "-rk1"])?
            } else {
                run_capture("pkexec", &["pacman", "-Sc", "--noconfirm"])?
            };
            if !out.success() {
                bail!("pacman cache cleanup failed: {}", out.stderr.trim());
            }
            Ok("Cleaned pacman package cache.".to_string())
        }
        CleanupKind::FlatpakUnused => {
            let out = run_capture("flatpak", &["uninstall", "--unused", "-y"])?;
            if !out.success() {
                bail!("flatpak cleanup failed: {}", out.stderr.trim());
            }
            Ok("Removed unused Flatpak runtimes.".to_string())
        }
        CleanupKind::JournalLogs => {
            let out = run_capture("pkexec", &["journalctl", "--vacuum-time=7d"])?;
            if !out.success() {
                bail!("journalctl vacuum failed: {}", out.stderr.trim());
            }
            Ok("Vacuumed systemd journal logs older than 7 days.".to_string())
        }
    }
}

fn dir_size(path: &Path) -> u64 {
    if !path.exists() || veyra_core::config::managed_path(path) {
        return 0;
    }
    WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

fn clear_directory_contents(dir: &Path) -> Result<()> {
    veyra_core::config::ensure_unmanaged(dir)?;
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            let _ = fs::remove_dir_all(&path);
        } else {
            let _ = fs::remove_file(&path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleaning_never_follows_a_linked_cache_root() {
        let d = tempfile::tempdir().unwrap();
        let config = d.path().join("hypr");
        fs::create_dir(&config).unwrap();
        fs::write(config.join("hyprland.lua"), "config").unwrap();
        let link = d.path().join("thumbnails");
        std::os::unix::fs::symlink(&config, &link).unwrap();
        assert_eq!(dir_size(&link), 0);
        assert!(clear_directory_contents(&link).is_err());
        assert!(config.join("hyprland.lua").is_file());
    }
}
