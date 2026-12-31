use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use veyra_core::run_capture;
use walkdir::WalkDir;

/// Minimum size (10 MiB) for an individual file to be highlighted in "Largest files".
const LARGE_FILE_MIN_BYTES: u64 = 10 * 1024 * 1024;
const MAX_LARGE_FILES: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrashSafety {
    /// Safe ordinary user file/folder that may be moved reversibly to Trash after confirmation.
    Allowed,
    /// Protected system, config, hidden, or core user root directory — read-only inspection only.
    Protected(String),
}

impl TrashSafety {
    pub fn is_allowed(&self) -> bool {
        matches!(self, Self::Allowed)
    }

    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Allowed => None,
            Self::Protected(r) => Some(r.as_str()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskUsageEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_hidden: bool,
    pub size_bytes: u64,
    pub item_count: u64,
    pub share_percent: f32,
    pub safety: TrashSafety,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LargeFileEntry {
    pub name: String,
    pub relative_path: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub safety: TrashSafety,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuickScanRoot {
    pub label: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiskUsageReport {
    pub root: PathBuf,
    pub total_bytes: u64,
    pub scanned_files: u64,
    pub entries: Vec<DiskUsageEntry>,
    pub largest_files: Vec<LargeFileEntry>,
    pub trash_tool_available: bool,
}

pub fn quick_scan_roots() -> Vec<QuickScanRoot> {
    let mut roots = Vec::new();
    let Some(home) = dirs::home_dir() else {
        return roots;
    };
    roots.push(QuickScanRoot {
        label: "Home (~)".to_string(),
        path: home.clone(),
    });
    for (label, sub) in [
        ("Downloads", "Downloads"),
        ("Documents", "Documents"),
        ("Pictures", "Pictures"),
        ("Videos", "Videos"),
        ("Caches", ".cache"),
    ] {
        let p = home.join(sub);
        if p.is_dir() {
            roots.push(QuickScanRoot {
                label: label.to_string(),
                path: p,
            });
        }
    }
    roots
}

/// Evaluates whether a path is strictly safe to move to the user's reversible Trash.
/// Blocks system directories, `$HOME` root, standard XDG user roots themselves (`~/Downloads`,
/// `~/Documents`, etc.), AppImage libraries, and ALL hidden dot-files/dot-directories (so
/// `~/.config`, `~/.local`, `~/.var`, `~/.ssh`, `~/.gnupg`, `~/.zen`, `~/.mozilla`, etc.
/// can NEVER be trashed by mistake).
pub fn evaluate_trash_safety(path: &Path, home: &Path) -> TrashSafety {
    let Ok(canon_home) = fs::canonicalize(home) else {
        return TrashSafety::Protected("Unable to verify home directory".into());
    };
    let Ok(canon_path) = fs::canonicalize(path) else {
        return TrashSafety::Protected("Path cannot be verified".into());
    };
    if canon_path != path && veyra_core::config::managed_path(path) {
        return TrashSafety::Protected("Linked or version-controlled path".into());
    }
    evaluate_trash_safety_canonical(&canon_path, &canon_home)
}

fn evaluate_trash_safety_canonical(canon_path: &Path, canon_home: &Path) -> TrashSafety {
    if canon_path == canon_home {
        return TrashSafety::Protected("Home directory root".into());
    }

    let Ok(rel) = canon_path.strip_prefix(canon_home) else {
        return TrashSafety::Protected("Outside user home directory".into());
    };

    let components: Vec<String> = rel
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();

    if components.is_empty() {
        return TrashSafety::Protected("Home directory root".into());
    }

    // Never allow trashing hidden files/folders or anything nested inside a hidden folder
    // (protects .config, .local, .ssh, .gnupg, .var, .zen, .mozilla, .cargo, .git, etc.)
    if let Some(hidden) = components.iter().find(|c| c.starts_with('.')) {
        return TrashSafety::Protected(format!("Protected hidden / config path ({hidden})"));
    }

    if components
        .iter()
        .any(|s| s.eq_ignore_ascii_case("dotfiles"))
        || dirs::config_dir().is_some_and(|root| canon_path.starts_with(root))
        || veyra_core::config::managed_path(canon_path)
    {
        return TrashSafety::Protected("Managed settings or dotfiles".into());
    }

    // Protect managed AppImage folders and anything inside them (use AppImages Hub instead)
    if matches!(
        components[0].as_str(),
        "Applications" | "AppImages" | "bin" | ".local"
    ) {
        return TrashSafety::Protected("Managed applications folder".into());
    }

    // Protect top-level standard XDG user roots themselves (drilling inside them is allowed)
    if components.len() == 1
        && matches!(
            components[0].as_str(),
            "Desktop"
                | "Documents"
                | "Downloads"
                | "Music"
                | "Pictures"
                | "Videos"
                | "Public"
                | "Templates"
                | "Projects"
        )
    {
        return TrashSafety::Protected("Primary user folder — open to inspect inside".into());
    }

    TrashSafety::Allowed
}

/// Scans `root` safely on a single filesystem without following symlinks and without
/// double-counting hard links, parallelizing across subdirectories. Strictly read-only.
pub fn scan_disk_usage(root: &Path) -> Result<DiskUsageReport> {
    let cancel = Arc::new(AtomicBool::new(false));
    scan_disk_usage_streaming(root, cancel, |_, _, _| {})
}

/// Live streaming variant of `scan_disk_usage`: expands up to 2 directory levels into a
/// parallel work-stealing queue (up to 8 workers) so huge subtrees like `~/Projects` or
/// `~/.local` spread across cores, emits progressive `DiskUsageReport` snapshots while
/// scanning, and aborts promptly if `cancel` is raised.
pub fn scan_disk_usage_streaming<F>(
    root: &Path,
    cancel: Arc<AtomicBool>,
    on_progress: F,
) -> Result<DiskUsageReport>
where
    F: Fn(DiskUsageReport, usize, usize) + Send + Sync,
{
    if !root.is_dir() {
        bail!("Directory does not exist: {}", root.display());
    }

    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    let canon_home = fs::canonicalize(&home).unwrap_or(home);
    let canon_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let root_dev = fs::symlink_metadata(&canon_root).map(|m| m.dev()).ok();
    let trash_tool_available =
        veyra_core::which("gio").is_some() || veyra_core::which("trash-put").is_some();

    struct ChildSlot {
        path: PathBuf,
        name: String,
        is_dir: bool,
        is_hidden: bool,
        safety: TrashSafety,
        size_bytes: u64,
        item_count: u64,
    }

    struct WorkUnit {
        child_idx: usize,
        dir_path: PathBuf,
    }

    let mut slots: Vec<ChildSlot> = Vec::new();
    let mut work_units: Vec<WorkUnit> = Vec::new();
    let mut initial_large: Vec<LargeFileEntry> = Vec::new();

    if let Ok(rd) = fs::read_dir(&canon_root) {
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if let Some(rdv) = root_dev
                && meta.dev() != rdv
            {
                continue;
            }
            let name = p
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.display().to_string());
            let is_hidden = name.starts_with('.');
            let safety = evaluate_trash_safety_canonical(&p, &canon_home);

            if meta.is_dir() {
                let child_idx = slots.len();
                let mut direct_bytes = 0u64;
                let mut direct_files = 0u64;
                let mut pushed_sub = false;

                // Split 2nd-level subdirectories into separate work units so huge directories
                // (e.g. ~/Projects, ~/.local, ~/Documents) parallelize across all CPU cores!
                if let Ok(sub_rd) = fs::read_dir(&p) {
                    for sub_entry in sub_rd.flatten() {
                        let sp = sub_entry.path();
                        let Ok(smeta) = fs::symlink_metadata(&sp) else {
                            continue;
                        };
                        if let Some(rdv) = root_dev
                            && smeta.dev() != rdv
                        {
                            continue;
                        }
                        if smeta.is_dir() {
                            work_units.push(WorkUnit {
                                child_idx,
                                dir_path: sp,
                            });
                            pushed_sub = true;
                        } else if smeta.is_file() {
                            let sz = allocated_file_size(&smeta);
                            direct_bytes = direct_bytes.saturating_add(sz);
                            direct_files = direct_files.saturating_add(1);
                            if sz >= LARGE_FILE_MIN_BYTES {
                                let fname = sp
                                    .file_name()
                                    .map(|s| s.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| sp.display().to_string());
                                let rel_str = sp
                                    .strip_prefix(&canon_root)
                                    .map(|r| r.to_string_lossy().into_owned())
                                    .unwrap_or_else(|_| fname.clone());
                                initial_large.push(LargeFileEntry {
                                    name: fname,
                                    relative_path: rel_str,
                                    path: sp.clone(),
                                    size_bytes: sz,
                                    safety: evaluate_trash_safety_canonical(&sp, &canon_home),
                                });
                            }
                        }
                    }
                } else {
                    work_units.push(WorkUnit {
                        child_idx,
                        dir_path: p.clone(),
                    });
                    pushed_sub = true;
                }
                let _ = pushed_sub;

                slots.push(ChildSlot {
                    path: p,
                    name,
                    is_dir: true,
                    is_hidden,
                    safety,
                    size_bytes: direct_bytes,
                    item_count: direct_files,
                });
            } else if meta.is_file() {
                let sz = allocated_file_size(&meta);
                if sz >= LARGE_FILE_MIN_BYTES {
                    initial_large.push(LargeFileEntry {
                        name: name.clone(),
                        relative_path: name.clone(),
                        path: p.clone(),
                        size_bytes: sz,
                        safety: safety.clone(),
                    });
                }
                slots.push(ChildSlot {
                    path: p,
                    name,
                    is_dir: false,
                    is_hidden,
                    safety,
                    size_bytes: sz,
                    item_count: 1,
                });
            }
        }
    }

    let total_units = work_units.len();
    let seen_inodes: Mutex<HashSet<(u64, u64)>> = Mutex::new(HashSet::new());

    struct SharedState {
        slots: Vec<ChildSlot>,
        largest_files: Vec<LargeFileEntry>,
        last_emit: Instant,
    }

    let build_report = |state: &SharedState| -> DiskUsageReport {
        let total_bytes: u64 = state.slots.iter().map(|s| s.size_bytes).sum();
        let scanned_files: u64 = state.slots.iter().map(|s| s.item_count).sum();
        let mut entries: Vec<DiskUsageEntry> = state
            .slots
            .iter()
            .map(|s| DiskUsageEntry {
                name: s.name.clone(),
                path: s.path.clone(),
                is_dir: s.is_dir,
                is_hidden: s.is_hidden,
                size_bytes: s.size_bytes,
                item_count: s.item_count,
                share_percent: if total_bytes > 0 {
                    ((s.size_bytes as f64 / total_bytes as f64) * 100.0) as f32
                } else {
                    0.0
                },
                safety: s.safety.clone(),
            })
            .collect();
        entries.sort_by(|a, b| {
            b.size_bytes
                .cmp(&a.size_bytes)
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        let mut large = state.largest_files.clone();
        large.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
        large.truncate(MAX_LARGE_FILES);

        DiskUsageReport {
            root: canon_root.clone(),
            total_bytes,
            scanned_files,
            entries,
            largest_files: large,
            trash_tool_available,
        }
    };

    let shared = Mutex::new(SharedState {
        slots,
        largest_files: initial_large,
        last_emit: Instant::now()
            .checked_sub(Duration::from_secs(1))
            .unwrap_or_else(Instant::now),
    });

    // Emit immediate skeleton snapshot so the UI populates right away
    if total_units > 0 {
        let snap = build_report(&shared.lock().unwrap());
        on_progress(snap, 0, total_units);
    }

    let next_job = AtomicUsize::new(0);
    let done_units = AtomicUsize::new(0);
    let worker_count = total_units.clamp(1, 8);

    if total_units > 0 {
        std::thread::scope(|scope| {
            for _ in 0..worker_count {
                scope.spawn(|| {
                    loop {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        let job = next_job.fetch_add(1, Ordering::Relaxed);
                        if job >= total_units {
                            break;
                        }
                        let unit = &work_units[job];
                        let mut dir_bytes = 0u64;
                        let mut dir_files = 0u64;
                        let mut local_large: Vec<LargeFileEntry> = Vec::new();
                        let mut step = 0u32;

                        for entry in WalkDir::new(&unit.dir_path)
                            .follow_links(false)
                            .same_file_system(true)
                            .into_iter()
                            .filter_map(|e| e.ok())
                        {
                            step = step.wrapping_add(1);
                            if (step & 255) == 0 && cancel.load(Ordering::Relaxed) {
                                break;
                            }
                            if !entry.file_type().is_file() {
                                continue;
                            }
                            let Ok(meta) = entry.metadata() else {
                                continue;
                            };
                            if meta.nlink() > 1 {
                                let key = (meta.dev(), meta.ino());
                                let mut guard = seen_inodes.lock().unwrap();
                                if !guard.insert(key) {
                                    continue;
                                }
                            }
                            let size = allocated_file_size(&meta);
                            dir_bytes = dir_bytes.saturating_add(size);
                            dir_files = dir_files.saturating_add(1);

                            if size >= LARGE_FILE_MIN_BYTES {
                                let p = entry.path();
                                let name = p
                                    .file_name()
                                    .map(|s| s.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| p.display().to_string());
                                let rel_str = p
                                    .strip_prefix(&canon_root)
                                    .map(|r| r.to_string_lossy().into_owned())
                                    .unwrap_or_else(|_| name.clone());
                                let safety = evaluate_trash_safety_canonical(p, &canon_home);
                                local_large.push(LargeFileEntry {
                                    name,
                                    relative_path: rel_str,
                                    path: p.to_path_buf(),
                                    size_bytes: size,
                                    safety,
                                });
                            }
                        }

                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }

                        if local_large.len() > MAX_LARGE_FILES {
                            local_large.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
                            local_large.truncate(MAX_LARGE_FILES);
                        }

                        let completed = done_units.fetch_add(1, Ordering::Relaxed) + 1;
                        let maybe_snap = {
                            let mut guard = shared.lock().unwrap();
                            guard.slots[unit.child_idx].size_bytes = guard.slots[unit.child_idx]
                                .size_bytes
                                .saturating_add(dir_bytes);
                            guard.slots[unit.child_idx].item_count = guard.slots[unit.child_idx]
                                .item_count
                                .saturating_add(dir_files);
                            if !local_large.is_empty() {
                                guard.largest_files.append(&mut local_large);
                                if guard.largest_files.len() > MAX_LARGE_FILES * 3 {
                                    guard
                                        .largest_files
                                        .sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
                                    guard.largest_files.truncate(MAX_LARGE_FILES);
                                }
                            }
                            if guard.last_emit.elapsed() >= Duration::from_millis(220) {
                                guard.last_emit = Instant::now();
                                Some(build_report(&guard))
                            } else {
                                None
                            }
                        };

                        if let Some(snap) = maybe_snap {
                            on_progress(snap, completed, total_units);
                        }
                    }
                });
            }
        });
    }

    let final_report = build_report(&shared.lock().unwrap());
    Ok(final_report)
}

fn allocated_file_size(meta: &fs::Metadata) -> u64 {
    if meta.len() == 0 {
        return 0;
    }
    let alloc = meta.blocks().saturating_mul(512);
    if alloc > 0 { alloc } else { meta.len() }
}

/// Moves a verified safe user file or folder reversibly into the desktop Trash (`gio trash`).
/// Never permanently deletes files and re-validates the path guard right before trashing.
pub fn move_path_to_trash(path: &Path) -> Result<String> {
    let home = dirs::home_dir().context("Unable to determine user home directory")?;
    match evaluate_trash_safety(path, &home) {
        TrashSafety::Allowed => {}
        TrashSafety::Protected(reason) => {
            bail!("Refused to trash protected path ({reason}): {}", path.display());
        }
    }

    let path_str = path.to_string_lossy().into_owned();
    let out = if veyra_core::which("gio").is_some() {
        run_capture("gio", &["trash", &path_str]).context("Failed to execute gio trash")?
    } else if veyra_core::which("trash-put").is_some() {
        run_capture("trash-put", &[&path_str]).context("Failed to execute trash-put")?
    } else {
        bail!("Neither gio nor trash-put is available to safely move files to Trash");
    };

    if !out.success() {
        bail!(
            "Could not move to Trash: {}",
            if out.stderr.trim().is_empty() {
                out.stdout.trim()
            } else {
                out.stderr.trim()
            }
        );
    }

    let label = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or(path_str);
    Ok(format!("Moved \"{label}\" to Trash (reversible)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safety_guard_protects_system_hidden_config_and_primary_roots() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();

        let cfg = home.join(".config/hypr");
        let ssh = home.join(".ssh/id_ed25519");
        let apps = home.join("Applications/tool.AppImage");
        let downloads = home.join("Downloads");
        let iso = downloads.join("archlinux-old.iso");
        let deep_folder = downloads.join("old-archive");

        fs::create_dir_all(&cfg).unwrap();
        fs::create_dir_all(ssh.parent().unwrap()).unwrap();
        fs::write(&ssh, b"secret").unwrap();
        fs::create_dir_all(apps.parent().unwrap()).unwrap();
        fs::write(&apps, b"elf").unwrap();
        fs::create_dir_all(&deep_folder).unwrap();
        fs::write(&iso, b"iso-bytes").unwrap();

        assert!(!evaluate_trash_safety(home, home).is_allowed());
        assert!(!evaluate_trash_safety(Path::new("/etc"), home).is_allowed());
        assert!(!evaluate_trash_safety(&cfg, home).is_allowed());
        assert!(!evaluate_trash_safety(&ssh, home).is_allowed());
        assert!(!evaluate_trash_safety(&apps, home).is_allowed());
        assert!(!evaluate_trash_safety(&downloads, home).is_allowed());

        let repo = home.join("Projects/desktop");
        fs::create_dir_all(repo.join(".git")).unwrap();
        fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main").unwrap();
        fs::write(repo.join("hyprland.lua"), "").unwrap();
        assert!(!evaluate_trash_safety(&repo.join("hyprland.lua"), home).is_allowed());
        let linked = cfg.join("linked.lua");
        std::os::unix::fs::symlink(&iso, &linked).unwrap();
        assert!(!evaluate_trash_safety(&linked, home).is_allowed());

        // Specific user items inside Downloads ARE allowed (reversible Trash only)
        assert!(evaluate_trash_safety(&iso, home).is_allowed());
        assert!(evaluate_trash_safety(&deep_folder, home).is_allowed());
    }

    #[test]
    fn scans_directory_sizes_and_sorts_largest_first() {
        let dir = tempfile::tempdir().unwrap();
        let big = dir.path().join("big-folder");
        let small = dir.path().join("small-folder");
        fs::create_dir_all(&big).unwrap();
        fs::create_dir_all(&small).unwrap();

        fs::write(big.join("a.bin"), vec![0u8; 64 * 1024]).unwrap();
        fs::write(big.join("b.bin"), vec![1u8; 32 * 1024]).unwrap();
        fs::write(small.join("c.txt"), vec![2u8; 4 * 1024]).unwrap();

        let report = scan_disk_usage(dir.path()).unwrap();
        assert_eq!(report.scanned_files, 3);
        assert!(report.total_bytes >= 100 * 1024);
        assert_eq!(report.entries[0].name, "big-folder");
        assert_eq!(report.entries[0].item_count, 2);
        assert_eq!(report.entries[1].name, "small-folder");
        assert!(report.entries[0].share_percent > report.entries[1].share_percent);
    }
}
