use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use veyra_core::VeyraConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SandboxMode {
    #[default]
    None,
    Bubblewrap,
    Firejail,
}

impl SandboxMode {
    pub const ALL: [SandboxMode; 3] = [Self::None, Self::Bubblewrap, Self::Firejail];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Disabled",
            Self::Bubblewrap => "Bubblewrap (bwrap)",
            Self::Firejail => "Firejail",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppImageOverride {
    pub custom_name: Option<String>,
    pub extra_args: Vec<String>,
    pub env_vars: Vec<(String, String)>,
    pub extract_and_run: bool,
    pub sandbox: SandboxMode,
    pub custom_update_source: Option<String>,
    pub pinned: bool,
    pub tags: Vec<String>,
    pub rollback_backup: Option<PathBuf>,
    pub last_delta_saved_bytes: Option<u64>,
    pub last_updated_at: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppImageStore {
    pub entries: BTreeMap<String, AppImageOverride>,
}

impl AppImageStore {
    pub fn store_path() -> PathBuf {
        VeyraConfig::data_dir().join("appimages.json")
    }

    pub fn load_or_default() -> Self {
        Self::load_from_path(&Self::store_path()).unwrap_or_default()
    }

    pub fn load_from_path(path: &Path) -> Result<Self> {
        let data = fs::read_to_string(path)
            .with_context(|| format!("reading appimage store {}", path.display()))?;
        let store = serde_json::from_str(&data)
            .with_context(|| format!("parsing appimage store {}", path.display()))?;
        Ok(store)
    }

    pub fn save(&self) -> Result<()> {
        self.save_to_path(&Self::store_path())
    }

    pub fn save_to_path(&self, path: &Path) -> Result<()> {
        veyra_core::config::ensure_unmanaged(path)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_string_pretty(self)?;
        let tmp = path.with_extension("json.tmp");
        veyra_core::config::ensure_unmanaged(&tmp)?;
        fs::write(&tmp, body)?;
        fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn get(&self, id: &str) -> AppImageOverride {
        self.entries.get(id).cloned().unwrap_or_default()
    }

    pub fn upsert(&mut self, id: impl Into<String>, ov: AppImageOverride) {
        self.entries.insert(id.into(), ov);
    }

    pub fn remove(&mut self, id: &str) {
        self.entries.remove(id);
    }
}
