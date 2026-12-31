use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Treat links and files inside Git working trees as externally maintained.
pub fn managed_path(path: &Path) -> bool {
    path.ancestors().any(|p| {
        p.is_symlink() || p.join(".git").is_file() || p.join(".git/HEAD").is_file()
    }) || path.metadata().is_ok_and(|m| m.is_file() && m.nlink() > 1)
}

/// Check the full destination before making directories or changing related files.
pub fn ensure_unmanaged(path: &Path) -> Result<()> {
    anyhow::ensure!(
        !managed_path(path),
        "Linked or version-controlled path. Edit the source directly at {}",
        path.display()
    );
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    Dark,
    Light,
    System,
}

impl ThemePreference {
    pub const ALL: [ThemePreference; 3] = [
        ThemePreference::Dark,
        ThemePreference::Light,
        ThemePreference::System,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Obsidian Dark",
            Self::Light => "Paper Light",
            Self::System => "Follow System",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AccentPreset {
    #[default]
    Teal,
    Slate,
    Violet,
    Sky,
    Emerald,
    Amber,
    Rose,
    Mono,
}

impl AccentPreset {
    pub const ALL: [AccentPreset; 8] = [
        AccentPreset::Teal,
        AccentPreset::Slate,
        AccentPreset::Violet,
        AccentPreset::Sky,
        AccentPreset::Emerald,
        AccentPreset::Amber,
        AccentPreset::Rose,
        AccentPreset::Mono,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Teal => "Teal",
            Self::Slate => "Slate",
            Self::Violet => "Violet",
            Self::Sky => "Sky",
            Self::Emerald => "Emerald",
            Self::Amber => "Amber",
            Self::Rose => "Rose",
            Self::Mono => "Mono",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum UiDensity {
    Compact,
    #[default]
    Comfortable,
    Spacious,
}

impl UiDensity {
    pub const ALL: [UiDensity; 3] = [
        UiDensity::Compact,
        UiDensity::Comfortable,
        UiDensity::Spacious,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Comfortable => "Comfortable",
            Self::Spacious => "Spacious",
        }
    }

    pub fn row_padding_y(self) -> f32 {
        match self {
            Self::Compact => 5.0,
            Self::Comfortable => 8.0,
            Self::Spacious => 11.0,
        }
    }

    pub fn card_padding(self) -> f32 {
        match self {
            Self::Compact => 12.0,
            Self::Comfortable => 16.0,
            Self::Spacious => 20.0,
        }
    }

    pub fn section_gap(self) -> f32 {
        match self {
            Self::Compact => 10.0,
            Self::Comfortable => 14.0,
            Self::Spacious => 18.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceConfig {
    pub theme: ThemePreference,
    pub accent: AccentPreset,
    pub translucent: bool,
    pub opacity: f32,
    pub density: UiDensity,
    pub ui_font: String,
    pub mono_font: String,
    pub font_size: f32,
    pub mono_font_size: f32,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            theme: ThemePreference::Dark,
            accent: AccentPreset::Teal,
            translucent: true,
            opacity: 0.87,
            density: UiDensity::Comfortable,
            ui_font: "Google Sans".to_string(),
            mono_font: "JetBrainsMono Nerd Font".to_string(),
            font_size: 13.5,
            mono_font_size: 12.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppImageConfig {
    pub managed_dir: String,
    pub scan_dirs: Vec<String>,
    pub prefer_delta_updates: bool,
    pub keep_rollback_backup: bool,
    pub auto_extract_icons: bool,
}

impl Default for AppImageConfig {
    fn default() -> Self {
        Self {
            managed_dir: "~/Applications".to_string(),
            scan_dirs: vec![
                "~/Applications".to_string(),
                "~/AppImages".to_string(),
                "~/Downloads".to_string(),
            ],
            prefer_delta_updates: true,
            keep_rollback_backup: true,
            auto_extract_icons: true,
        }
    }
}

impl AppImageConfig {
    pub fn managed_dir_path(&self) -> PathBuf {
        expand_tilde(&self.managed_dir)
    }

    pub fn scan_dir_paths(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for dir in &self.scan_dirs {
            let expanded = expand_tilde(dir);
            if !out.contains(&expanded) {
                out.push(expanded);
            }
        }
        let managed = self.managed_dir_path();
        if !out.contains(&managed) {
            out.insert(0, managed);
        }
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    pub refresh_interval_ms: u64,
    pub auto_check_updates: bool,
    pub reduce_motion: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            refresh_interval_ms: 1500,
            auto_check_updates: true,
            reduce_motion: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VeyraConfig {
    pub appearance: AppearanceConfig,
    pub appimages: AppImageConfig,
    pub general: GeneralConfig,
}

impl VeyraConfig {
    pub fn config_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from(".config"))
            .join("veyra")
            .join("config.toml")
    }

    pub fn data_dir() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from(".local/share"))
            .join("veyra")
    }

    pub fn load_or_default() -> Self {
        let path = Self::config_path();
        Self::load_from_path(&path).unwrap_or_default()
    }

    pub fn load_from_path(path: &Path) -> Result<Self> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("reading config at {}", path.display()))?;
        let mut cfg: Self = toml::from_str(&content)
            .with_context(|| format!("parsing TOML config at {}", path.display()))?;
        cfg.clamp();
        Ok(cfg)
    }

    pub fn save(&self) -> Result<()> {
        self.save_to_path(&Self::config_path())
    }

    pub fn save_to_path(&self, path: &Path) -> Result<()> {
        anyhow::ensure!(
            !managed_path(path),
            "Veyra settings are linked or version controlled at {}. Edit the source directly.",
            path.display()
        );
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating config dir {}", parent.display()))?;
        }
        let mut copy = self.clone();
        copy.clamp();
        let serialized = toml::to_string_pretty(&copy).context("serializing VeyraConfig")?;
        let parent = path.parent().context("Missing settings directory")?;
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        tmp.write_all(serialized.as_bytes())?;
        tmp.persist(path)
            .with_context(|| format!("replacing config {}", path.display()))?;
        Ok(())
    }

    pub fn clamp(&mut self) {
        self.appearance.opacity = self.appearance.opacity.clamp(0.65, 1.0);
        self.appearance.font_size = self.appearance.font_size.clamp(11.0, 20.0);
        self.appearance.mono_font_size = self.appearance.mono_font_size.clamp(10.0, 18.0);
        self.general.refresh_interval_ms = self.general.refresh_interval_ms.clamp(500, 10_000);
    }
}

pub fn expand_tilde(input: &str) -> PathBuf {
    if let Some(rest) = input.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    } else if input == "~"
        && let Some(home) = dirs::home_dir()
    {
        return home;
    }
    PathBuf::from(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trip() {
        let dir = std::env::temp_dir().join(format!("veyra-cfg-test-{}", std::process::id()));
        let path = dir.join("config.toml");

        let mut cfg = VeyraConfig::default();
        cfg.appearance.theme = ThemePreference::Light;
        cfg.appearance.accent = AccentPreset::Violet;
        cfg.appearance.ui_font = "Inter".to_string();
        cfg.appearance.opacity = 1.5; // should clamp to 1.0
        cfg.save_to_path(&path).unwrap();

        let loaded = VeyraConfig::load_from_path(&path).unwrap();
        assert_eq!(loaded.appearance.theme, ThemePreference::Light);
        assert_eq!(loaded.appearance.accent, AccentPreset::Violet);
        assert_eq!(loaded.appearance.ui_font, "Inter");
        assert!((loaded.appearance.opacity - 1.0).abs() < f32::EPSILON);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_preserves_linked_dotfiles() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("managed.toml");
        fs::write(&file, "original").unwrap();
        let link = root.path().join("config.toml");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(VeyraConfig::default().save_to_path(&link).is_err());
        assert!(link.is_symlink());
        assert_eq!(fs::read_to_string(file).unwrap(), "original");
    }

    #[test]
    fn tilde_expansion_uses_home() {
        let expanded = expand_tilde("~/Applications");
        assert!(expanded.ends_with("Applications"));
        assert!(!expanded.to_string_lossy().starts_with("~/"));
    }
}
