use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PackageSource {
    PacmanOfficial,
    ArchAur,
    Flatpak,
    Snap,
    Apt,
    Dnf,
    Zypper,
    LocalDesktop,
}

impl PackageSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::PacmanOfficial => "Pacman",
            Self::ArchAur => "AUR",
            Self::Flatpak => "Flatpak",
            Self::Snap => "Snap",
            Self::Apt => "APT",
            Self::Dnf => "DNF",
            Self::Zypper => "Zypper",
            Self::LocalDesktop => "Local",
        }
    }

    pub fn full_label(self) -> &'static str {
        match self {
            Self::PacmanOfficial => "Arch Official Repo",
            Self::ArchAur => "Arch User Repository (AUR)",
            Self::Flatpak => "Flatpak",
            Self::Snap => "Snapcraft",
            Self::Apt => "Debian / Ubuntu APT",
            Self::Dnf => "Fedora / RPM DNF",
            Self::Zypper => "openSUSE Zypper",
            Self::LocalDesktop => "Local Desktop App",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledPackage {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub version: String,
    pub source: PackageSource,
    pub repo_detail: String,
    pub size_bytes: u64,
    pub description: String,
    pub explicit: bool,
    pub is_gui_app: bool,
    pub install_date: Option<String>,
    pub homepage: Option<String>,
    pub exec_cmd: Option<String>,
    #[serde(default)]
    pub icon_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingUpdate {
    pub name: String,
    pub source: PackageSource,
    pub current_version: String,
    pub new_version: String,
    pub repo_detail: String,
}

#[derive(Debug, Clone, Default)]
pub struct PackageInventory {
    pub packages: Vec<InstalledPackage>,
    pub counts_by_source: BTreeMap<PackageSource, usize>,
    pub gui_app_count: usize,
    pub total_size_bytes: u64,
    /// Precomputed O(1) lookup from lowercased package name to index in `packages`.
    pub index_by_name: HashMap<String, usize>,
}

impl PackageInventory {
    pub fn from_packages(mut packages: Vec<InstalledPackage>) -> Self {
        packages.sort_by(|a, b| {
            b.is_gui_app
                .cmp(&a.is_gui_app)
                .then_with(|| b.explicit.cmp(&a.explicit))
                .then_with(|| {
                    a.display_name
                        .to_lowercase()
                        .cmp(&b.display_name.to_lowercase())
                })
        });

        let mut counts_by_source = BTreeMap::new();
        let mut gui_app_count = 0usize;
        let mut total_size_bytes = 0u64;
        let mut index_by_name = HashMap::with_capacity(packages.len());

        for (idx, pkg) in packages.iter().enumerate() {
            *counts_by_source.entry(pkg.source).or_insert(0) += 1;
            if pkg.is_gui_app {
                gui_app_count += 1;
            }
            total_size_bytes = total_size_bytes.saturating_add(pkg.size_bytes);
            index_by_name
                .entry(pkg.name.to_lowercase())
                .or_insert(idx);
        }

        Self {
            packages,
            counts_by_source,
            gui_app_count,
            total_size_bytes,
            index_by_name,
        }
    }

    /// O(1) lookup to check whether a package identifier is already installed.
    pub fn find_by_pkg_name(&self, pkg_name: &str) -> Option<&InstalledPackage> {
        let key = pkg_name.to_lowercase();
        self.index_by_name
            .get(&key)
            .and_then(|&idx| self.packages.get(idx))
    }
}

#[derive(Debug, Clone)]
pub struct UpgradeAction {
    pub title: String,
    pub program: String,
    pub args: Vec<String>,
    pub privileged: bool,
}
