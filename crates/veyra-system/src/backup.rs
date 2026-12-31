//! Portable user snapshots. Package names are inventory, never executable commands.
use crate::{
    fonts,
    language_fonts::{Rules, Saved},
};
use anyhow::{Context, Result, ensure};
use chrono::Local;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};
use tempfile::NamedTempFile;
use veyra_core::VeyraConfig;

const MANIFEST: &str = "veyra.json";
const LIMIT: u64 = 128 * 1024 * 1024;
pub fn directory() -> PathBuf {
    VeyraConfig::data_dir().join("backups")
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct AppEntry {
    pub name: String,
    pub source: String,
    pub version: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct Font {
    root: usize,
    path: PathBuf,
    hash: String,
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: u8,
    date: String,
    safety: bool,
    config: VeyraConfig,
    rules: Rules,
    fonts: Vec<Font>,
    apps: Vec<AppEntry>,
}

#[derive(Clone)]
pub struct Snapshot {
    pub dir: PathBuf,
    pub date: String,
    pub fonts: usize,
    pub rules: usize,
    pub safety: bool,
    pub apps: Vec<AppEntry>,
    digest: String,
}

fn roots() -> Vec<PathBuf> {
    let mut roots = vec![fonts::user_fonts_root(), fonts::disabled_fonts_root()];
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".fonts"));
    }
    roots
}

fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let meta =
        fs::symlink_metadata(path).with_context(|| format!("Cannot read {}", path.display()))?;
    ensure!(
        meta.is_file() && meta.len() <= limit,
        "Invalid file or size at {}",
        path.display()
    );
    let mut buf = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut buf)?;
    ensure!(buf.len() as u64 <= limit, "File too large");
    Ok(buf)
}
fn digest(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn load(dir: &Path) -> Result<(Manifest, String)> {
    ensure!(
        fs::symlink_metadata(dir)?.is_dir(),
        "Choose a backup folder"
    );
    let bytes = read(&dir.join(MANIFEST), 16 * 1024 * 1024)?;
    let hash = digest(&bytes);
    ensure!(
        read(&dir.join("veyra.sha256"), 64)? == hash.as_bytes(),
        "Backup index is damaged or incomplete"
    );
    let mut m: Manifest = serde_json::from_slice(&bytes).context("Invalid Veyra backup")?;
    ensure!(m.format == 1, "Unsupported backup version");
    m.config.clamp();
    let mut paths = std::collections::HashSet::new();
    for f in &m.fonts {
        ensure!(
            f.root < 3
                && font_path(&f.path)
                && paths.insert((f.root, &f.path))
                && f.hash.len() == 64
                && f.hash.bytes().all(|b| b.is_ascii_hexdigit()),
            "Unsafe font entry"
        );
    }
    Ok((m, hash))
}
pub fn inspect(dir: &Path) -> Result<Snapshot> {
    let (m, digest) = load(dir)?;
    Ok(Snapshot {
        dir: dir.to_owned(),
        date: m.date,
        fonts: m.fonts.len(),
        rules: m.rules.len(),
        safety: m.safety,
        apps: m.apps,
        digest,
    })
}
pub fn list() -> Result<(Vec<Snapshot>, usize)> {
    let mut items = vec![];
    let mut invalid = 0;
    let base = directory();
    if base.try_exists()? {
        for entry in fs::read_dir(base)? {
            let dir = entry?.path();
            if dir
                .file_name()
                .is_some_and(|s| s.to_string_lossy().starts_with("Veyra-"))
            {
                match inspect(&dir) {
                    Ok(item) => items.push(item),
                    Err(_) => invalid += 1,
                }
            }
        }
    }
    items.sort_by(|a, b| b.dir.cmp(&a.dir));
    Ok((items, invalid))
}
fn font_path(path: &Path) -> bool {
    path.components().all(|p| matches!(p, Component::Normal(_)))
        && path.extension().and_then(|s| s.to_str()).is_some_and(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "ttf" | "otf" | "ttc" | "otc"
            )
        })
}
fn write_snapshot(base: &Path, roots: &[PathBuf], mut m: Manifest) -> Result<Snapshot> {
    veyra_core::config::ensure_unmanaged(base)?;
    fs::create_dir_all(base)?;
    let tmp = tempfile::Builder::new()
        .prefix(".building-")
        .tempdir_in(base)?;
    for (root, dir) in roots.iter().enumerate() {
        if !dir.try_exists()? {
            continue;
        }
        ensure!(
            fs::symlink_metadata(dir)?.is_dir(),
            "Expected a font directory at {}",
            dir.display()
        );
        for item in walkdir::WalkDir::new(dir) {
            let file = item?;
            let path = file.path().strip_prefix(dir)?;
            if !file.file_type().is_file() || !font_path(path) {
                continue;
            }
            let bytes = read(file.path(), LIMIT)?;
            let hash = digest(&bytes);
            let out = tmp.path().join(&hash);
            if !out.exists() {
                fs::write(out, bytes)?
            }
            m.fonts.push(Font {
                root,
                path: path.into(),
                hash,
            });
        }
    }
    let bytes = serde_json::to_vec_pretty(&m)?;
    ensure!(bytes.len() <= 16 * 1024 * 1024, "Backup index too large");
    fs::write(tmp.path().join("veyra.sha256"), digest(&bytes))?;
    fs::write(tmp.path().join(MANIFEST), bytes)?;
    let dir = base.join(format!("Veyra-{}", Local::now().format("%Y%m%d-%H%M%S-%f")));
    fs::rename(tmp.path(), &dir)?;
    inspect(&dir)
}
pub fn create(config: VeyraConfig, apps: Vec<AppEntry>, safety: bool) -> Result<Snapshot> {
    write_snapshot(
        &directory(),
        &roots(),
        Manifest {
            format: 1,
            date: Local::now().format("%Y-%m-%d   %H:%M:%S").to_string(),
            config,
            safety,
            apps,
            rules: Saved::load()?.active,
            fonts: vec![],
        },
    )
}

// Check every path component before writing. Never replace an existing font.
fn destination(root: &Path, path: &Path) -> Result<PathBuf> {
    ensure!(font_path(path), "Unsafe font path");
    veyra_core::config::ensure_unmanaged(&root.join(path))?;
    fs::create_dir_all(root)?;
    ensure!(
        fs::symlink_metadata(root)?.is_dir(),
        "Refusing linked font root {}",
        root.display()
    );
    let mut dir = root.to_owned();
    for part in path.parent().unwrap().iter() {
        dir.push(part);
        fs::create_dir_all(&dir)?;
        ensure!(
            fs::symlink_metadata(&dir)?.is_dir(),
            "Refusing linked font directory {}",
            dir.display()
        );
    }
    Ok(root.join(path))
}

fn add_fonts(dir: &Path, fonts: &[Font], roots: &[PathBuf]) -> Result<usize> {
    let mut pending = vec![];
    for f in fonts {
        let bytes = read(&dir.join(&f.hash), LIMIT)?;
        ensure!(
            digest(&bytes) == f.hash,
            "Damaged font: {}",
            f.path.display()
        );
        let root = roots.get(f.root).context("Missing font location")?;
        let path = destination(root, &f.path)?;
        if path.try_exists()? {
            ensure!(
                read(&path, LIMIT)? == bytes,
                "A different font already exists at {}. No files replaced.",
                path.display()
            );
            continue;
        }
        let mut temp = NamedTempFile::new_in(path.parent().unwrap())?;
        temp.write_all(&bytes)?;
        pending.push((temp.into_temp_path(), path));
    }
    let count = pending.len();
    for (file, path) in pending {
        file.persist_noclobber(path)?;
    }
    Ok(count)
}

#[derive(Clone, Copy)]
pub struct Selection {
    pub settings: bool,
    pub fonts: bool,
    pub rules: bool,
}
pub fn restore(
    snapshot: &Snapshot,
    selection: Selection,
    current: VeyraConfig,
    apps: Vec<AppEntry>,
) -> Result<(Option<VeyraConfig>, usize)> {
    let (m, hash) = load(&snapshot.dir)?;
    ensure!(
        hash == snapshot.digest,
        "Backup changed. Open the backup again."
    );
    ensure!(
        selection.settings || selection.fonts || selection.rules,
        "Choose what to restore"
    );
    let saved = Saved::load()?;
    create(current, apps, true).context("Could not save a safety copy")?;
    let added = if selection.fonts {
        add_fonts(&snapshot.dir, &m.fonts, &roots())?
    } else {
        0
    };
    if added > 0 {
        fonts::refresh_font_cache()
    }
    if selection.rules {
        saved
            .apply(&m.rules)
            .with_context(|| format!("{added} fonts added. Could not restore language rules"))?;
    }
    if selection.settings {
        m.config
            .save()
            .context("Could not restore preferences. Check your safety copy.")?;
    }
    Ok((selection.settings.then_some(m.config), added))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portable_snapshot_checks_content_and_never_replaces_fonts() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("source");
        fs::create_dir_all(src.join("Demo")).unwrap();
        fs::write(src.join("Demo/A.ttf"), b"abc").unwrap();
        fs::write(src.join("private.txt"), b"xyz").unwrap();
        let item = write_snapshot(
            tmp.path(),
            &[src],
            Manifest {
                format: 1,
                date: "today".into(),
                safety: false,
                config: VeyraConfig::default(),
                apps: vec![AppEntry {
                    name: "Browser".into(),
                    source: "Local".into(),
                    version: "1".into(),
                }],
                rules: Rules::new(),
                fonts: vec![],
            },
        )
        .unwrap();
        assert_eq!(item.apps[0].name, "Browser");
        assert_eq!(item.fonts, 1);
        let (m, _) = load(&item.dir).unwrap();
        let roots = [tmp.path().join("restored")];
        assert_eq!(add_fonts(&item.dir, &m.fonts, &roots).unwrap(), 1);
        assert_eq!(add_fonts(&item.dir, &m.fonts, &roots).unwrap(), 0);
        let target = roots[0].join("Demo/A.ttf");
        fs::write(&target, "changed").unwrap();
        assert!(add_fonts(&item.dir, &m.fonts, &roots).is_err());
        assert_eq!(fs::read(target).unwrap(), b"changed");
        fs::write(item.dir.join(MANIFEST), b"{}").unwrap();
        assert!(inspect(&item.dir).is_err());
        fs::write(item.dir.join(&m.fonts[0].hash), "bad").unwrap();
        assert!(add_fonts(&item.dir, &m.fonts, &roots).is_err());
    }
    #[test]
    fn rejects_parent_absolute_and_symlink_paths() {
        let tmp = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink("/tmp", tmp.path().join("link")).unwrap();
        assert!(destination(&tmp.path().join("link"), Path::new("app.ttf")).is_err());
        for name in [
            "../escape.ttf",
            "/absolute.ttf",
            "link/app.ttf",
            "not.ttf.sh",
        ] {
            assert!(destination(tmp.path(), Path::new(name)).is_err());
        }
    }
}
