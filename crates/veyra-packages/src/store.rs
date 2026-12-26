use crate::model::{PackageSource, UpgradeAction};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use veyra_core::{IconResolver, SystemCapabilities, run_capture};

const FLATHUB_API_BASE: &str = "https://flathub.org/api/v2";
const AUR_RPC_BASE: &str = "https://aur.archlinux.org/rpc/v5";
const BROWSE_CACHE_TTL: Duration = Duration::from_secs(60 * 15);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StoreCategory {
    Popular,
    Trending,
    Development,
    Internet,
    Media,
    Graphics,
    Office,
    Games,
    Utilities,
    System,
}

impl StoreCategory {
    pub const ALL: [Self; 10] = [
        Self::Popular,
        Self::Trending,
        Self::Development,
        Self::Internet,
        Self::Media,
        Self::Graphics,
        Self::Office,
        Self::Games,
        Self::Utilities,
        Self::System,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Popular => "Popular",
            Self::Trending => "Trending",
            Self::Development => "Dev",
            Self::Internet => "Internet",
            Self::Media => "Media",
            Self::Graphics => "Graphics",
            Self::Office => "Office",
            Self::Games => "Games",
            Self::Utilities => "Utilities",
            Self::System => "System",
        }
    }

    pub fn flathub_endpoint(self) -> &'static str {
        match self {
            Self::Popular => "collection/popular",
            Self::Trending => "collection/trending",
            Self::Development => "collection/category/development",
            Self::Internet => "collection/category/network",
            Self::Media => "collection/category/audiovideo",
            Self::Graphics => "collection/category/graphics",
            Self::Office => "collection/category/office",
            Self::Games => "collection/category/game",
            Self::Utilities => "collection/category/utility",
            Self::System => "collection/category/system",
        }
    }

    fn curated_arch_official(self) -> &'static [&'static str] {
        match self {
            Self::Popular => &[
                "firefox",
                "obsidian",
                "vlc",
                "obs-studio",
                "gimp",
                "blender",
                "zed",
                "ghostty",
                "neovim",
                "btop",
                "fastfetch",
                "libreoffice-fresh",
                "telegram-desktop",
                "discord",
                "bitwarden",
                "thunderbird",
                "kdenlive",
                "inkscape",
                "steam",
                "docker",
            ],
            Self::Trending => &[
                "zed",
                "ghostty",
                "helix",
                "yazi",
                "obsidian",
                "lazygit",
                "starship",
                "zoxide",
                "eza",
                "bat",
                "ripgrep",
                "fd",
                "uv",
                "mise",
                "btop",
            ],
            Self::Development => &[
                "zed",
                "neovim",
                "helix",
                "ghostty",
                "alacritty",
                "kitty",
                "git",
                "lazygit",
                "docker",
                "podman",
                "rustup",
                "go",
                "nodejs",
                "uv",
                "ripgrep",
                "fd",
                "tmux",
                "meld",
            ],
            Self::Internet => &[
                "firefox",
                "chromium",
                "thunderbird",
                "telegram-desktop",
                "discord",
                "signal-desktop",
                "qbittorrent",
                "transmission-gtk",
                "filezilla",
                "wireshark-qt",
            ],
            Self::Media => &[
                "vlc",
                "mpv",
                "obs-studio",
                "kdenlive",
                "audacity",
                "handbrake",
                "rhythmbox",
                "elisa",
                "shotcut",
                "ffmpeg",
            ],
            Self::Graphics => &[
                "gimp",
                "inkscape",
                "blender",
                "krita",
                "darktable",
                "rawtherapee",
                "loupe",
                "gwenview",
            ],
            Self::Office => &[
                "obsidian",
                "libreoffice-fresh",
                "okular",
                "evince",
                "zathura",
                "calibre",
                "xournalpp",
                "foliate",
            ],
            Self::Games => &[
                "steam",
                "lutris",
                "gamemode",
                "mangohud",
                "wine",
                "retroarch",
                "prismlauncher",
            ],
            Self::Utilities => &[
                "bitwarden",
                "keepassxc",
                "flameshot",
                "grim",
                "slurp",
                "syncthing",
                "bleachbit",
                "gparted",
                "gnome-calculator",
                "ark",
                "file-roller",
            ],
            Self::System => &[
                "btop",
                "htop",
                "fastfetch",
                "nvtop",
                "gparted",
                "timeshift",
                "snapper",
                "ufw",
                "gufw",
                "virt-manager",
                "flatseal",
                "mission-center",
            ],
        }
    }

    fn curated_aur_packages(self) -> &'static [&'static str] {
        match self {
            Self::Popular | Self::Trending => &[
                "zen-browser-bin",
                "brave-bin",
                "visual-studio-code-bin",
                "spotify",
                "vscodium-bin",
                "vesktop-bin",
                "localsend-bin",
                "google-chrome",
                "1password",
                "cursor-bin",
                "sublime-text-4",
                "waterfox-bin",
                "floorp-bin",
                "heroic-games-launcher-bin",
                "protonup-qt-bin",
                "mission-center",
            ],
            Self::Development => &[
                "visual-studio-code-bin",
                "vscodium-bin",
                "cursor-bin",
                "sublime-text-4",
                "insomnia-bin",
                "bruno-bin",
                "postman-bin",
                "gitkraken",
                "jetbrains-toolbox",
                "lazydocker-bin",
            ],
            Self::Internet => &[
                "zen-browser-bin",
                "brave-bin",
                "google-chrome",
                "vesktop-bin",
                "localsend-bin",
                "waterfox-bin",
                "floorp-bin",
                "vivaldi",
                "mullvad-browser-bin",
            ],
            Self::Media => &[
                "spotify",
                "stremio",
                "freetube-bin",
                "tidal-hifi-bin",
                "youtube-music-bin",
                "jellyfin-media-player",
            ],
            Self::Graphics => &[
                "figma-linux-bin",
                "upscayl-bin",
                "aseprite",
                "pencil2d",
                "pureref",
            ],
            Self::Office => &[
                "anytype-bin",
                "logseq-desktop-bin",
                "notion-app-electron",
                "onlyoffice-bin",
                "joplin-appimage",
                "zotero-bin",
            ],
            Self::Games => &[
                "heroic-games-launcher-bin",
                "protonup-qt-bin",
                "bottles",
                "minecraft-launcher",
                "r2modman-bin",
            ],
            Self::Utilities | Self::System => &[
                "1password",
                "localsend-bin",
                "mission-center",
                "wlogout",
                "swayosd-git",
                "nwg-look",
                "ventoy-bin",
                "balena-etcher",
                "peazip-qt-bin",
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StoreSourceFilter {
    All,
    Official,
    Aur,
    Flathub,
}

impl StoreSourceFilter {
    pub fn available_for(caps: &SystemCapabilities) -> Vec<Self> {
        let mut out = vec![Self::All, Self::Official];
        if caps.pacman {
            out.push(Self::Aur);
        }
        if caps.flatpak {
            out.push(Self::Flathub);
        }
        out
    }

    pub fn label(self, caps: &SystemCapabilities) -> &'static str {
        match self {
            Self::All => "All",
            Self::Official => {
                if caps.pacman {
                    "Pacman"
                } else if caps.apt || caps.dpkg {
                    "APT"
                } else if caps.dnf {
                    "DNF"
                } else if caps.zypper {
                    "Zypper"
                } else {
                    "Official"
                }
            }
            Self::Aur => "AUR",
            Self::Flathub => "Flathub",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreApp {
    pub id: String,
    pub pkg_name: String,
    pub display_name: String,
    pub summary: String,
    pub description: String,
    pub version: String,
    pub source: PackageSource,
    pub repo_detail: String,
    pub developer: Option<String>,
    pub license: Option<String>,
    pub homepage: Option<String>,
    pub web_url: Option<String>,
    pub icon_url: Option<String>,
    #[serde(default)]
    pub icon_path: Option<PathBuf>,
    pub verified: bool,
    pub out_of_date: bool,
    pub votes: Option<u32>,
    pub popularity: Option<f64>,
    pub installs_last_month: Option<u64>,
    pub download_size: Option<String>,
    pub installed_size: Option<String>,
    #[serde(default)]
    pub depends: Vec<String>,
    #[serde(default)]
    pub opt_depends: Vec<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub details_loaded: bool,
}

pub fn store_cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from(".cache"))
        .join("veyra")
        .join("store")
}

pub fn store_icons_cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from(".cache"))
        .join("veyra")
        .join("store-icons")
}

/// Fetches curated / popular apps for browsing without a search query.
pub fn fetch_store_browse(
    category: StoreCategory,
    source_filter: StoreSourceFilter,
    caps: &SystemCapabilities,
    force_refresh: bool,
) -> Result<Vec<StoreApp>> {
    let icons = IconResolver::build();
    let mut results = Vec::new();

    match source_filter {
        StoreSourceFilter::Flathub => {
            results.extend(fetch_flathub_collection(category, force_refresh)?);
        }
        StoreSourceFilter::Official => {
            results.extend(fetch_official_curated(category, caps, &icons));
        }
        StoreSourceFilter::Aur => {
            results.extend(fetch_aur_curated(category, force_refresh)?);
        }
        StoreSourceFilter::All => {
            if caps.flatpak
                && let Ok(flathub) = fetch_flathub_collection(category, force_refresh)
            {
                results.extend(flathub);
            }
            if results.is_empty() || matches!(category, StoreCategory::Development | StoreCategory::System) {
                let official = fetch_official_curated(category, caps, &icons);
                let existing: HashSet<String> = results
                    .iter()
                    .map(|a| a.display_name.to_lowercase())
                    .collect();
                for app in official {
                    if !existing.contains(&app.display_name.to_lowercase()) {
                        results.push(app);
                    }
                }
            }
        }
    }

    attach_cached_or_local_icons(&mut results, &icons);
    Ok(results)
}

/// Performs parallel live search across all enabled system repositories, AUR RPC v5, and Flathub v2.
pub fn search_store(
    raw_query: &str,
    source_filter: StoreSourceFilter,
    caps: &SystemCapabilities,
) -> Result<Vec<StoreApp>> {
    let query = raw_query.trim();
    if query.is_empty() {
        return fetch_store_browse(StoreCategory::Popular, source_filter, caps, false);
    }

    let do_official = matches!(
        source_filter,
        StoreSourceFilter::All | StoreSourceFilter::Official
    );
    let do_aur = caps.pacman
        && matches!(source_filter, StoreSourceFilter::All | StoreSourceFilter::Aur);
    let do_flathub = caps.flatpak
        && matches!(
            source_filter,
            StoreSourceFilter::All | StoreSourceFilter::Flathub
        );

    let (official_res, aur_res, flathub_res) = std::thread::scope(|s| {
        let h_off = s.spawn(|| {
            if do_official {
                search_official_packages(query, caps)
            } else {
                Vec::new()
            }
        });
        let h_aur = s.spawn(|| {
            if do_aur {
                search_aur_rpc(query).unwrap_or_default()
            } else {
                Vec::new()
            }
        });
        let h_flat = s.spawn(|| {
            if do_flathub {
                search_flathub_api(query).unwrap_or_else(|_| search_flatpak_cli(query))
            } else {
                Vec::new()
            }
        });

        (
            h_off.join().unwrap_or_default(),
            h_aur.join().unwrap_or_default(),
            h_flat.join().unwrap_or_default(),
        )
    });

    let mut combined = Vec::with_capacity(official_res.len() + aur_res.len() + flathub_res.len());
    combined.extend(flathub_res);
    combined.extend(official_res);
    combined.extend(aur_res);

    let q_lower = query.to_lowercase();
    combined.sort_by(|a, b| {
        let sa = relevance_score(a, &q_lower);
        let sb = relevance_score(b, &q_lower);
        sb.cmp(&sa).then_with(|| {
            a.display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase())
        })
    });

    combined.truncate(120);
    let icons = IconResolver::build();
    attach_cached_or_local_icons(&mut combined, &icons);
    Ok(combined)
}

/// Lazily enriches a selected `StoreApp` with rich metadata (sizes, dependencies, license, latest release).
pub fn inspect_store_app(app: &StoreApp) -> StoreApp {
    let mut enriched = app.clone();
    match app.source {
        PackageSource::PacmanOfficial => {
            if let Ok(out) = run_capture("pacman", &["-Si", &app.pkg_name])
                && out.success()
            {
                apply_pacman_si_details(&mut enriched, &out.stdout);
            }
            if enriched.web_url.is_none() {
                enriched.web_url = Some(format!(
                    "https://archlinux.org/packages/?q={}",
                    url_encode(&app.pkg_name)
                ));
            }
        }
        PackageSource::Flatpak => {
            if let Ok(extra) = fetch_flathub_appstream(&app.pkg_name) {
                if let Some(ver) = extra.version {
                    enriched.version = ver;
                }
                if let Some(hp) = extra.homepage {
                    enriched.homepage = Some(hp);
                }
                if let Some(lic) = extra.license {
                    enriched.license = Some(lic);
                }
                if let Some(desc) = extra.description
                    && !desc.is_empty()
                {
                    enriched.description = desc;
                }
            }
            if enriched.web_url.is_none() {
                enriched.web_url = Some(format!("https://flathub.org/apps/{}", app.pkg_name));
            }
        }
        PackageSource::ArchAur => {
            if let Ok(info) = fetch_aur_single_info(&app.pkg_name) {
                if let Some(lic) = info.license {
                    enriched.license = Some(lic);
                }
                if !info.depends.is_empty() {
                    enriched.depends = info.depends;
                }
                if !info.opt_depends.is_empty() {
                    enriched.opt_depends = info.opt_depends;
                }
                if info.homepage.is_some() {
                    enriched.homepage = info.homepage;
                }
            }
            if enriched.web_url.is_none() {
                enriched.web_url = Some(format!(
                    "https://aur.archlinux.org/packages/{}",
                    app.pkg_name
                ));
            }
        }
        _ => {}
    }
    enriched.details_loaded = true;
    enriched
}

/// Downloads and caches a remote PNG app icon (e.g. from Flathub CDN) into `~/.cache/veyra/store-icons/`.
pub fn cache_store_icon(app_id: &str, url: &str) -> Option<PathBuf> {
    let dir = store_icons_cache_dir();
    fs::create_dir_all(&dir).ok()?;
    let slug = slugify(app_id);
    let ext = if url.to_lowercase().ends_with(".svg") {
        "svg"
    } else {
        "png"
    };
    let dest = dir.join(format!("{slug}.{ext}"));
    if dest.is_file() && fs::metadata(&dest).is_ok_and(|m| m.len() > 256) {
        return Some(dest);
    }

    let agent = http_agent(8);
    let bytes = agent
        .get(url)
        .header("User-Agent", "Veyra/1.2")
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_to_vec()
        .ok()?;
    if bytes.len() < 128 {
        return None;
    }

    let tmp = dir.join(format!("{slug}.{ext}.part"));
    fs::write(&tmp, &bytes).ok()?;
    fs::rename(&tmp, &dest).ok()?;
    Some(dest)
}

/// Builds the exact safe installation command for any supported Linux package source.
pub fn build_install_action(
    app: &StoreApp,
    caps: &SystemCapabilities,
) -> Option<UpgradeAction> {
    match app.source {
        PackageSource::PacmanOfficial => Some(UpgradeAction {
            title: format!("Install {}", app.display_name),
            program: "pacman".into(),
            args: vec![
                "-S".into(),
                "--noconfirm".into(),
                "--needed".into(),
                app.pkg_name.clone(),
            ],
            privileged: true,
        }),
        PackageSource::ArchAur => caps.aur_helper().map(|helper| {
            let mut args = vec![
                "-S".into(),
                "--noconfirm".into(),
                "--needed".into(),
            ];
            if helper == "paru" {
                args.push("--skipreview".into());
            } else {
                args.extend([
                    "--answerdiff".into(),
                    "None".into(),
                    "--answerclean".into(),
                    "None".into(),
                    "--answeredit".into(),
                    "None".into(),
                ]);
            }
            if caps.pkexec {
                args.extend([
                    "--nosudoloop".into(),
                    "--sudo".into(),
                    "pkexec".into(),
                    "--sudoflags".into(),
                    String::new(),
                ]);
            }
            args.push(app.pkg_name.clone());
            UpgradeAction {
                title: format!("Install {} (AUR via {helper})", app.display_name),
                program: helper.into(),
                args,
                privileged: false,
            }
        }),
        PackageSource::Flatpak => Some(UpgradeAction {
            title: format!("Install {} (Flathub)", app.display_name),
            program: "flatpak".into(),
            args: vec![
                "install".into(),
                "-y".into(),
                "--noninteractive".into(),
                "flathub".into(),
                app.pkg_name.clone(),
            ],
            privileged: false,
        }),
        PackageSource::Snap => Some(UpgradeAction {
            title: format!("Install {} (Snap)", app.display_name),
            program: "snap".into(),
            args: vec!["install".into(), app.pkg_name.clone()],
            privileged: true,
        }),
        PackageSource::Apt => Some(UpgradeAction {
            title: format!("Install {}", app.display_name),
            program: "apt-get".into(),
            args: vec!["install".into(), "-y".into(), app.pkg_name.clone()],
            privileged: true,
        }),
        PackageSource::Dnf => Some(UpgradeAction {
            title: format!("Install {}", app.display_name),
            program: "dnf".into(),
            args: vec!["install".into(), "-y".into(), app.pkg_name.clone()],
            privileged: true,
        }),
        PackageSource::Zypper => Some(UpgradeAction {
            title: format!("Install {}", app.display_name),
            program: "zypper".into(),
            args: vec![
                "--non-interactive".into(),
                "install".into(),
                app.pkg_name.clone(),
            ],
            privileged: true,
        }),
        PackageSource::LocalDesktop => None,
    }
}

// ---------- Flathub v2 API ----------

#[derive(Deserialize)]
struct FlathubSearchResponse {
    #[serde(default)]
    hits: Vec<FlathubHit>,
}

#[derive(Deserialize)]
struct FlathubHit {
    #[serde(default)]
    app_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    developer_name: Option<String>,
    #[serde(default)]
    project_license: Option<String>,
    #[serde(default)]
    verification_verified: bool,
    #[serde(default)]
    installs_last_month: Option<u64>,
    #[serde(default)]
    main_categories: Option<serde_json::Value>,
}

fn fetch_flathub_collection(
    category: StoreCategory,
    force_refresh: bool,
) -> Result<Vec<StoreApp>> {
    let cache_path = store_cache_dir().join(format!("flathub-{:?}.json", category));
    let raw = if !force_refresh && is_fresh_cache(&cache_path, BROWSE_CACHE_TTL) {
        fs::read_to_string(&cache_path)?
    } else {
        let url = format!(
            "{FLATHUB_API_BASE}/{}?page=1&per_page=36",
            category.flathub_endpoint()
        );
        let text = http_agent(12)
            .get(&url)
            .header("User-Agent", "Veyra/1.2")
            .call()
            .with_context(|| format!("fetching {url}"))?
            .body_mut()
            .with_config()
            .limit(4 * 1024 * 1024)
            .read_to_string()?;
        if let Some(parent) = cache_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&cache_path, &text);
        text
    };

    parse_flathub_hits_json(&raw)
}

fn search_flathub_api(query: &str) -> Result<Vec<StoreApp>> {
    let url = format!("{FLATHUB_API_BASE}/search");
    let body = serde_json::json!({
        "query": query,
        "hits_per_page": 30,
    });
    let text = http_agent(10)
        .post(&url)
        .header("User-Agent", "Veyra/1.2")
        .send_json(&body)
        .context("searching Flathub API")?
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_string()?;

    parse_flathub_hits_json(&text)
}

pub fn parse_flathub_hits_json(raw: &str) -> Result<Vec<StoreApp>> {
    let parsed: FlathubSearchResponse =
        serde_json::from_str(raw).context("parsing Flathub response")?;
    let mut apps = Vec::with_capacity(parsed.hits.len());

    for hit in parsed.hits {
        if hit.app_id.is_empty() {
            continue;
        }
        let categories = extract_json_strings(hit.main_categories.as_ref());
        let clean_desc = clean_description(&hit.description);
        let summary = if hit.summary.is_empty() {
            clean_desc.lines().next().unwrap_or("").to_string()
        } else {
            hit.summary
        };
        let description = if clean_desc.is_empty() {
            summary.clone()
        } else {
            clean_desc
        };

        apps.push(StoreApp {
            id: format!("flathub:{}", hit.app_id),
            display_name: if hit.name.is_empty() {
                hit.app_id.clone()
            } else {
                hit.name
            },
            web_url: Some(format!("https://flathub.org/apps/{}", hit.app_id)),
            pkg_name: hit.app_id,
            summary,
            description,
            version: "Flathub latest".into(),
            source: PackageSource::Flatpak,
            repo_detail: "flathub".into(),
            developer: hit.developer_name.filter(|s| !s.trim().is_empty()),
            license: hit.project_license.filter(|s| !s.trim().is_empty()),
            homepage: None,
            icon_url: hit.icon.filter(|s| s.starts_with("http")),
            icon_path: None,
            verified: hit.verification_verified,
            out_of_date: false,
            votes: None,
            popularity: None,
            installs_last_month: hit.installs_last_month,
            download_size: None,
            installed_size: None,
            depends: Vec::new(),
            opt_depends: Vec::new(),
            categories,
            details_loaded: false,
        });
    }

    Ok(apps)
}

struct FlathubExtraDetails {
    version: Option<String>,
    homepage: Option<String>,
    license: Option<String>,
    description: Option<String>,
}

fn fetch_flathub_appstream(app_id: &str) -> Result<FlathubExtraDetails> {
    let url = format!("{FLATHUB_API_BASE}/appstream/{}", url_encode(app_id));
    let val: serde_json::Value = http_agent(8)
        .get(&url)
        .header("User-Agent", "Veyra/1.2")
        .call()?
        .body_mut()
        .read_json()?;

    let version = val
        .get("releases")
        .and_then(|r| r.as_array())
        .and_then(|arr| arr.first())
        .and_then(|rel| rel.get("version"))
        .and_then(|v| v.as_str())
        .map(String::from);
    let homepage = val
        .get("urls")
        .and_then(|u| u.get("homepage"))
        .and_then(|v| v.as_str())
        .map(String::from);
    let license = val
        .get("project_license")
        .and_then(|v| v.as_str())
        .map(String::from);
    let description = val
        .get("description")
        .and_then(|v| v.as_str())
        .map(clean_description)
        .filter(|s| !s.is_empty());

    Ok(FlathubExtraDetails {
        version,
        homepage,
        license,
        description,
    })
}

fn search_flatpak_cli(query: &str) -> Vec<StoreApp> {
    let Ok(out) = run_capture(
        "flatpak",
        &[
            "search",
            "--columns=application,name,description,version,remotes",
            query,
        ],
    ) else {
        return Vec::new();
    };
    if !out.success() {
        return Vec::new();
    }
    let mut apps = Vec::new();
    for line in out.stdout.lines().take(25) {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 3 {
            continue;
        }
        let app_id = cols[0].trim();
        if app_id.is_empty() || !app_id.contains('.') {
            continue;
        }
        let name = cols[1].trim();
        let desc = cols[2].trim();
        let ver = cols.get(3).map(|s| s.trim()).unwrap_or("latest");
        apps.push(StoreApp {
            id: format!("flathub:{app_id}"),
            pkg_name: app_id.to_string(),
            display_name: if name.is_empty() {
                app_id.to_string()
            } else {
                name.to_string()
            },
            summary: desc.to_string(),
            description: desc.to_string(),
            version: if ver.is_empty() {
                "latest".into()
            } else {
                ver.to_string()
            },
            source: PackageSource::Flatpak,
            repo_detail: "flathub".into(),
            developer: None,
            license: None,
            homepage: None,
            web_url: Some(format!("https://flathub.org/apps/{app_id}")),
            icon_url: None,
            icon_path: None,
            verified: false,
            out_of_date: false,
            votes: None,
            popularity: None,
            installs_last_month: None,
            download_size: None,
            installed_size: None,
            depends: Vec::new(),
            opt_depends: Vec::new(),
            categories: Vec::new(),
            details_loaded: false,
        });
    }
    apps
}

// ---------- AUR RPC v5 ----------

#[derive(Deserialize)]
struct AurRpcResponse {
    #[serde(default)]
    results: Vec<AurRpcItem>,
}

#[derive(Deserialize)]
struct AurRpcItem {
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "Version", default)]
    version: String,
    #[serde(rename = "Description", default)]
    description: Option<String>,
    #[serde(rename = "URL", default)]
    url: Option<String>,
    #[serde(rename = "Maintainer", default)]
    maintainer: Option<String>,
    #[serde(rename = "NumVotes", default)]
    num_votes: u32,
    #[serde(rename = "Popularity", default)]
    popularity: f64,
    #[serde(rename = "OutOfDate", default)]
    out_of_date: Option<serde_json::Value>,
    #[serde(rename = "License", default)]
    license: Vec<String>,
    #[serde(rename = "Depends", default)]
    depends: Vec<String>,
    #[serde(rename = "OptDepends", default)]
    opt_depends: Vec<String>,
}

fn fetch_aur_curated(category: StoreCategory, force_refresh: bool) -> Result<Vec<StoreApp>> {
    let cache_path = store_cache_dir().join(format!("aur-{:?}.json", category));
    let raw = if !force_refresh && is_fresh_cache(&cache_path, BROWSE_CACHE_TTL) {
        fs::read_to_string(&cache_path)?
    } else {
        let pkgs = category.curated_aur_packages();
        let params: Vec<String> = pkgs
            .iter()
            .map(|p| format!("arg[]={}", url_encode(p)))
            .collect();
        let url = format!("{AUR_RPC_BASE}/info?{}", params.join("&"));
        let text = http_agent(10)
            .get(&url)
            .header("User-Agent", "Veyra/1.2")
            .call()
            .context("fetching curated AUR packages")?
            .body_mut()
            .with_config()
            .limit(4 * 1024 * 1024)
            .read_to_string()?;
        if let Some(parent) = cache_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&cache_path, &text);
        text
    };

    let mut apps = parse_aur_rpc_json(&raw)?;
    apps.sort_by(|a, b| {
        b.votes
            .unwrap_or(0)
            .cmp(&a.votes.unwrap_or(0))
            .then_with(|| a.pkg_name.cmp(&b.pkg_name))
    });
    Ok(apps)
}

fn search_aur_rpc(query: &str) -> Result<Vec<StoreApp>> {
    let url = format!("{AUR_RPC_BASE}/search/{}?by=name-desc", url_encode(query));
    let text = http_agent(10)
        .get(&url)
        .header("User-Agent", "Veyra/1.2")
        .call()
        .context("searching AUR RPC")?
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_string()?;

    let mut apps = parse_aur_rpc_json(&text)?;
    apps.sort_by(|a, b| {
        b.popularity
            .unwrap_or(0.0)
            .total_cmp(&a.popularity.unwrap_or(0.0))
            .then_with(|| b.votes.unwrap_or(0).cmp(&a.votes.unwrap_or(0)))
    });
    apps.truncate(35);
    Ok(apps)
}

struct AurExtraDetails {
    license: Option<String>,
    homepage: Option<String>,
    depends: Vec<String>,
    opt_depends: Vec<String>,
}

fn fetch_aur_single_info(pkg_name: &str) -> Result<AurExtraDetails> {
    let url = format!("{AUR_RPC_BASE}/info/{}", url_encode(pkg_name));
    let text = http_agent(8)
        .get(&url)
        .header("User-Agent", "Veyra/1.2")
        .call()?
        .body_mut()
        .read_to_string()?;
    let parsed: AurRpcResponse = serde_json::from_str(&text)?;
    let item = parsed
        .results
        .into_iter()
        .next()
        .context("empty AUR info response")?;
    Ok(AurExtraDetails {
        license: (!item.license.is_empty()).then(|| item.license.join(", ")),
        homepage: item.url.filter(|s| !s.is_empty()),
        depends: item.depends,
        opt_depends: item.opt_depends,
    })
}

pub fn parse_aur_rpc_json(raw: &str) -> Result<Vec<StoreApp>> {
    let parsed: AurRpcResponse =
        serde_json::from_str(raw).context("parsing AUR RPC v5 JSON")?;
    let mut out = Vec::with_capacity(parsed.results.len());

    for item in parsed.results {
        if item.name.is_empty() {
            continue;
        }
        let desc = item
            .description
            .unwrap_or_else(|| "Arch User Repository package".into());
        let out_of_date = item
            .out_of_date
            .as_ref()
            .is_some_and(|v| !v.is_null() && v.as_u64().unwrap_or(1) > 0);

        out.push(StoreApp {
            id: format!("aur:{}", item.name),
            display_name: prettify_pkg_display(&item.name),
            web_url: Some(format!("https://aur.archlinux.org/packages/{}", item.name)),
            pkg_name: item.name,
            summary: desc.clone(),
            description: desc,
            version: item.version,
            source: PackageSource::ArchAur,
            repo_detail: "AUR".into(),
            developer: item.maintainer.filter(|s| !s.is_empty()),
            license: (!item.license.is_empty()).then(|| item.license.join(", ")),
            homepage: item.url.filter(|s| !s.is_empty()),
            icon_url: None,
            icon_path: None,
            verified: false,
            out_of_date,
            votes: Some(item.num_votes),
            popularity: Some(item.popularity),
            installs_last_month: None,
            download_size: None,
            installed_size: None,
            depends: item.depends,
            opt_depends: item.opt_depends,
            categories: Vec::new(),
            details_loaded: false,
        });
    }

    Ok(out)
}

// ---------- Official Distro Repositories (Pacman, APT, DNF, Zypper) ----------

fn fetch_official_curated(
    category: StoreCategory,
    caps: &SystemCapabilities,
    icons: &IconResolver,
) -> Vec<StoreApp> {
    if caps.pacman {
        let mut args = vec!["-Si"];
        args.extend(category.curated_arch_official().iter().copied());
        if let Ok(out) = run_capture("pacman", &args)
            && !out.stdout.trim().is_empty()
        {
            let mut apps = parse_pacman_si_multi(&out.stdout);
            attach_cached_or_local_icons(&mut apps, icons);
            return apps;
        }
    }
    Vec::new()
}

fn search_official_packages(query: &str, caps: &SystemCapabilities) -> Vec<StoreApp> {
    if caps.pacman {
        if let Ok(out) = run_capture("pacman", &["-Ss", query])
            && out.success()
        {
            return parse_pacman_ss(&out.stdout);
        }
    } else if caps.apt {
        if let Ok(out) = run_capture("apt-cache", &["search", query])
            && out.success()
        {
            return parse_apt_search(&out.stdout);
        }
    } else if caps.dnf {
        if let Ok(out) = run_capture("dnf", &["search", "-q", query])
            && out.success()
        {
            return parse_dnf_search(&out.stdout);
        }
    } else if caps.zypper
        && let Ok(out) = run_capture("zypper", &["--non-interactive", "search", query])
        && out.success()
    {
        return parse_zypper_search(&out.stdout);
    }
    Vec::new()
}

pub fn parse_pacman_ss(stdout: &str) -> Vec<StoreApp> {
    let mut apps = Vec::new();
    let mut lines = stdout.lines().peekable();

    while let Some(header) = lines.next() {
        if header.starts_with(' ') || header.trim().is_empty() {
            continue;
        }
        let desc = if lines.peek().is_some_and(|l| l.starts_with(' ')) {
            lines.next().unwrap_or("").trim().to_string()
        } else {
            String::new()
        };

        let mut toks = header.split_whitespace();
        let Some(repo_name) = toks.next() else {
            continue;
        };
        let Some((repo, name)) = repo_name.split_once('/') else {
            continue;
        };
        let version = toks.next().unwrap_or("").to_string();

        apps.push(StoreApp {
            id: format!("pacman:{name}"),
            pkg_name: name.to_string(),
            display_name: prettify_pkg_display(name),
            summary: desc.clone(),
            description: desc,
            version,
            source: PackageSource::PacmanOfficial,
            repo_detail: repo.to_string(),
            developer: None,
            license: None,
            homepage: None,
            web_url: Some(format!(
                "https://archlinux.org/packages/?q={}",
                url_encode(name)
            )),
            icon_url: None,
            icon_path: None,
            verified: true,
            out_of_date: false,
            votes: None,
            popularity: None,
            installs_last_month: None,
            download_size: None,
            installed_size: None,
            depends: Vec::new(),
            opt_depends: Vec::new(),
            categories: Vec::new(),
            details_loaded: false,
        });
        if apps.len() >= 45 {
            break;
        }
    }
    apps
}

pub fn parse_pacman_si_multi(stdout: &str) -> Vec<StoreApp> {
    let mut out = Vec::new();
    for block in stdout.split("\n\n") {
        if !block.contains("Name") {
            continue;
        }
        let mut app = StoreApp {
            id: String::new(),
            pkg_name: String::new(),
            display_name: String::new(),
            summary: String::new(),
            description: String::new(),
            version: String::new(),
            source: PackageSource::PacmanOfficial,
            repo_detail: "extra".into(),
            developer: None,
            license: None,
            homepage: None,
            web_url: None,
            icon_url: None,
            icon_path: None,
            verified: true,
            out_of_date: false,
            votes: None,
            popularity: None,
            installs_last_month: None,
            download_size: None,
            installed_size: None,
            depends: Vec::new(),
            opt_depends: Vec::new(),
            categories: Vec::new(),
            details_loaded: true,
        };
        apply_pacman_si_details(&mut app, block);
        if !app.pkg_name.is_empty() {
            app.id = format!("pacman:{}", app.pkg_name);
            app.display_name = prettify_pkg_display(&app.pkg_name);
            app.web_url = Some(format!(
                "https://archlinux.org/packages/?q={}",
                url_encode(&app.pkg_name)
            ));
            out.push(app);
        }
    }
    out
}

pub fn apply_pacman_si_details(app: &mut StoreApp, block: &str) {
    let mut in_opt_deps = false;
    let mut opt_deps = Vec::new();

    for raw in block.lines() {
        if raw.starts_with("                  ") && in_opt_deps {
            let trimmed = raw.trim();
            if !trimmed.is_empty() && trimmed != "None" {
                opt_deps.push(trimmed.to_string());
            }
            continue;
        }
        in_opt_deps = false;
        let Some((k, v)) = raw.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "Repository" => app.repo_detail = val.to_string(),
            "Name" if app.pkg_name.is_empty() => app.pkg_name = val.to_string(),
            "Version" => app.version = val.to_string(),
            "Description" => {
                if app.summary.is_empty() {
                    app.summary = val.to_string();
                }
                if app.description.is_empty() {
                    app.description = val.to_string();
                }
            }
            "URL" if val != "None" => app.homepage = Some(val.to_string()),
            "Licenses" if val != "None" => app.license = Some(val.to_string()),
            "Download Size" => app.download_size = Some(val.to_string()),
            "Installed Size" => app.installed_size = Some(val.to_string()),
            "Packager" if val != "Unknown Packager" => {
                let clean = val.split('<').next().unwrap_or(val).trim();
                if !clean.is_empty() {
                    app.developer = Some(clean.to_string());
                }
            }
            "Depends On" if val != "None" => {
                app.depends = val.split_whitespace().map(String::from).collect();
            }
            "Optional Deps" if val != "None" => {
                in_opt_deps = true;
                if !val.is_empty() {
                    opt_deps.push(val.to_string());
                }
            }
            _ => {}
        }
    }
    if !opt_deps.is_empty() {
        app.opt_depends = opt_deps;
    }
}

fn parse_apt_search(stdout: &str) -> Vec<StoreApp> {
    let mut out = Vec::new();
    for line in stdout.lines().take(40) {
        let Some((name, desc)) = line.split_once(" - ") else {
            continue;
        };
        let name = name.trim();
        let desc = desc.trim();
        out.push(StoreApp {
            id: format!("apt:{name}"),
            pkg_name: name.to_string(),
            display_name: prettify_pkg_display(name),
            summary: desc.to_string(),
            description: desc.to_string(),
            version: "APT repo".into(),
            source: PackageSource::Apt,
            repo_detail: "APT".into(),
            developer: None,
            license: None,
            homepage: None,
            web_url: None,
            icon_url: None,
            icon_path: None,
            verified: true,
            out_of_date: false,
            votes: None,
            popularity: None,
            installs_last_month: None,
            download_size: None,
            installed_size: None,
            depends: Vec::new(),
            opt_depends: Vec::new(),
            categories: Vec::new(),
            details_loaded: false,
        });
    }
    out
}

fn parse_dnf_search(stdout: &str) -> Vec<StoreApp> {
    let mut out = Vec::new();
    for line in stdout.lines().take(50) {
        if line.starts_with('=') || !line.contains(" : ") {
            continue;
        }
        let Some((left, desc)) = line.split_once(" : ") else {
            continue;
        };
        let name = left.trim().split('.').next().unwrap_or(left.trim());
        out.push(StoreApp {
            id: format!("dnf:{name}"),
            pkg_name: name.to_string(),
            display_name: prettify_pkg_display(name),
            summary: desc.trim().to_string(),
            description: desc.trim().to_string(),
            version: "DNF repo".into(),
            source: PackageSource::Dnf,
            repo_detail: "DNF".into(),
            developer: None,
            license: None,
            homepage: None,
            web_url: None,
            icon_url: None,
            icon_path: None,
            verified: true,
            out_of_date: false,
            votes: None,
            popularity: None,
            installs_last_month: None,
            download_size: None,
            installed_size: None,
            depends: Vec::new(),
            opt_depends: Vec::new(),
            categories: Vec::new(),
            details_loaded: false,
        });
    }
    out
}

fn parse_zypper_search(stdout: &str) -> Vec<StoreApp> {
    let mut out = Vec::new();
    for line in stdout.lines().take(60) {
        let cols: Vec<&str> = line.split('|').map(str::trim).collect();
        if cols.len() < 4 || cols[1] == "Name" || cols[1].starts_with('-') {
            continue;
        }
        let name = cols[1];
        let desc = cols[2];
        out.push(StoreApp {
            id: format!("zypper:{name}"),
            pkg_name: name.to_string(),
            display_name: prettify_pkg_display(name),
            summary: desc.to_string(),
            description: desc.to_string(),
            version: "Zypper repo".into(),
            source: PackageSource::Zypper,
            repo_detail: "Zypper".into(),
            developer: None,
            license: None,
            homepage: None,
            web_url: None,
            icon_url: None,
            icon_path: None,
            verified: true,
            out_of_date: false,
            votes: None,
            popularity: None,
            installs_last_month: None,
            download_size: None,
            installed_size: None,
            depends: Vec::new(),
            opt_depends: Vec::new(),
            categories: Vec::new(),
            details_loaded: false,
        });
    }
    out
}

// ---------- Helpers ----------

fn attach_cached_or_local_icons(apps: &mut [StoreApp], icons: &IconResolver) {
    let icon_cache = store_icons_cache_dir();
    for app in apps {
        if app.icon_path.is_some() {
            continue;
        }
        let slug = slugify(&app.pkg_name);
        for ext in ["png", "svg"] {
            let cached = icon_cache.join(format!("{slug}.{ext}"));
            if cached.is_file() {
                app.icon_path = Some(cached);
                break;
            }
        }
        if app.icon_path.is_none() {
            let base = app
                .pkg_name
                .trim_end_matches("-bin")
                .trim_end_matches("-git")
                .trim_end_matches("-desktop");
            app.icon_path = icons
                .resolve(&app.pkg_name)
                .or_else(|| icons.resolve(base))
                .or_else(|| icons.resolve(&app.display_name));
        }
    }
}

fn relevance_score(app: &StoreApp, q_lower: &str) -> i64 {
    let name_l = app.pkg_name.to_lowercase();
    let disp_l = app.display_name.to_lowercase();
    let mut score: i64 = 0;

    if name_l == q_lower || disp_l == q_lower {
        score += 10_000;
    } else if name_l.starts_with(q_lower) || disp_l.starts_with(q_lower) {
        score += 5_000;
    } else if name_l.contains(q_lower) || disp_l.contains(q_lower) {
        score += 2_000;
    }

    match app.source {
        PackageSource::Flatpak => {
            score += 450;
            if app.verified {
                score += 250;
            }
            score += (app.installs_last_month.unwrap_or(0) as f64).log10().max(0.0) as i64 * 120;
        }
        PackageSource::PacmanOfficial
        | PackageSource::Apt
        | PackageSource::Dnf
        | PackageSource::Zypper => {
            score += 600;
        }
        PackageSource::ArchAur => {
            score += 150;
            score += (app.votes.unwrap_or(0) as i64).min(2000) / 4;
            score += (app.popularity.unwrap_or(0.0) * 60.0) as i64;
            if app.out_of_date {
                score -= 300;
            }
        }
        _ => {}
    }

    score
}

fn prettify_pkg_display(pkg: &str) -> String {
    let is_git = pkg.ends_with("-git");
    let trimmed = pkg
        .trim_end_matches("-bin")
        .trim_end_matches("-git")
        .trim_end_matches("-fresh")
        .trim_end_matches("-desktop");
    let mut out = Vec::new();
    for part in trimmed.split(['-', '_']) {
        if part.is_empty() {
            continue;
        }
        let formatted = match part.to_lowercase().as_str() {
            "obs" => "OBS".into(),
            "vlc" => "VLC".into(),
            "gimp" => "GIMP".into(),
            "mpv" => "mpv".into(),
            "btop" => "btop".into(),
            "htop" => "htop".into(),
            "ufw" => "UFW".into(),
            "gufw" => "GUFW".into(),
            "nvtop" => "nvtop".into(),
            "qt" => "Qt".into(),
            "gtk" => "GTK".into(),
            "vscode" => "VS Code".into(),
            "vscodium" => "VSCodium".into(),
            "libreoffice" => "LibreOffice".into(),
            "qbittorrent" => "qBittorrent".into(),
            "keepassxc" => "KeePassXC".into(),
            "xournalpp" => "Xournal++".into(),
            "1password" => "1Password".into(),
            _ => {
                let mut chars = part.chars();
                match chars.next() {
                    Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
                    None => String::new(),
                }
            }
        };
        out.push(formatted);
    }
    if out.is_empty() {
        pkg.to_string()
    } else if is_git {
        format!("{} (git)", out.join(" "))
    } else {
        out.join(" ")
    }
}

pub fn clean_description(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    let mut tag_buf = String::new();

    for ch in raw.chars() {
        match ch {
            '<' => {
                in_tag = true;
                tag_buf.clear();
            }
            '>' if in_tag => {
                in_tag = false;
                let t = tag_buf.trim().to_lowercase();
                if matches!(t.as_str(), "/p" | "br" | "br/" | "/li" | "/ul" | "/ol") {
                    out.push('\n');
                } else if t == "li" {
                    out.push_str("• ");
                }
            }
            c if in_tag => tag_buf.push(c),
            c => out.push(c),
        }
    }

    let decoded = out
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'");

    decoded
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn extract_json_strings(val: Option<&serde_json::Value>) -> Vec<String> {
    match val {
        Some(serde_json::Value::String(s)) if !s.is_empty() => vec![s.clone()],
        Some(serde_json::Value::Array(arr)) => arr
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect(),
        _ => Vec::new(),
    }
}

fn http_agent(timeout_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .build()
        .into()
}

fn is_fresh_cache(path: &Path, ttl: Duration) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    SystemTime::now()
        .duration_since(modified)
        .is_ok_and(|age| age < ttl)
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(b as char),
            b' ' => out.push_str("%20"),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pacman_ss_search_output() {
        let sample = "\
extra/obsidian 1.16.2-1
    A powerful knowledge base on top of local Markdown files
extra/zed 0.180.0-1 [installed]
    High-performance multiplayer code editor
";
        let apps = parse_pacman_ss(sample);
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].pkg_name, "obsidian");
        assert_eq!(apps[0].repo_detail, "extra");
        assert_eq!(apps[0].version, "1.16.2-1");
        assert_eq!(apps[1].display_name, "Zed");
    }

    #[test]
    fn parses_pacman_si_rich_metadata() {
        let sample = "\
Repository      : extra
Name            : firefox
Version         : 162.0.2-1
Description     : Fast, Private & Safe Web Browser
URL             : https://www.firefox.com/
Licenses        : MPL-2.0
Depends On      : gtk3  nss  dbus
Optional Deps   : ffmpeg: H.264 video
                  libnotify: Notification integration
Download Size   : 88.49 MiB
Installed Size  : 308.14 MiB
Packager        : Christian Hesse <eworm@archlinux.org>
";
        let apps = parse_pacman_si_multi(sample);
        assert_eq!(apps.len(), 1);
        let ff = &apps[0];
        assert_eq!(ff.pkg_name, "firefox");
        assert_eq!(ff.download_size.as_deref(), Some("88.49 MiB"));
        assert_eq!(ff.installed_size.as_deref(), Some("308.14 MiB"));
        assert_eq!(ff.developer.as_deref(), Some("Christian Hesse"));
        assert_eq!(ff.depends.len(), 3);
        assert_eq!(ff.opt_depends.len(), 2);
    }

    #[test]
    fn parses_aur_rpc_v5_response() {
        let sample = r#"{
          "resultcount": 1,
          "results": [{
            "Name": "zen-browser-bin",
            "Version": "1.28b-1",
            "Description": "Privacy-focused browser",
            "URL": "https://zen-browser.app",
            "Maintainer": "noureddinex",
            "NumVotes": 52,
            "Popularity": 1.74,
            "OutOfDate": null
          }]
        }"#;
        let apps = parse_aur_rpc_json(sample).unwrap();
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].display_name, "Zen Browser");
        assert_eq!(apps[0].votes, Some(52));
        assert!(!apps[0].out_of_date);
    }

    #[test]
    fn parses_flathub_hits_and_cleans_html() {
        let sample = r#"{
          "hits": [{
            "app_id": "com.obsproject.Studio",
            "name": "OBS Studio",
            "summary": "Live stream and record videos",
            "description": "<p>Free &amp; open source.</p><ul><li>Capture</li><li>Stream</li></ul>",
            "icon": "https://dl.flathub.org/media/icons/128x128/com.obsproject.Studio.png",
            "developer_name": "OBS Project",
            "project_license": "GPL-2.0-or-later",
            "verification_verified": true,
            "installs_last_month": 150000
          }]
        }"#;
        let apps = parse_flathub_hits_json(sample).unwrap();
        assert_eq!(apps.len(), 1);
        assert!(apps[0].verified);
        assert!(apps[0].description.contains("Free & open source."));
        assert!(apps[0].description.contains("• Capture"));
    }

    #[test]
    fn builds_safe_non_interactive_install_commands() {
        let caps = SystemCapabilities {
            pacman: true,
            paru: true,
            flatpak: true,
            pkexec: true,
            ..Default::default()
        };
        let aur_app = StoreApp {
            id: "aur:zen-browser-bin".into(),
            pkg_name: "zen-browser-bin".into(),
            display_name: "Zen Browser".into(),
            summary: String::new(),
            description: String::new(),
            version: "1.0".into(),
            source: PackageSource::ArchAur,
            repo_detail: "AUR".into(),
            developer: None,
            license: None,
            homepage: None,
            web_url: None,
            icon_url: None,
            icon_path: None,
            verified: false,
            out_of_date: false,
            votes: None,
            popularity: None,
            installs_last_month: None,
            download_size: None,
            installed_size: None,
            depends: Vec::new(),
            opt_depends: Vec::new(),
            categories: Vec::new(),
            details_loaded: false,
        };
        let act = build_install_action(&aur_app, &caps).unwrap();
        assert_eq!(act.program, "paru");
        assert!(act.args.contains(&"--skipreview".to_string()));
        assert!(act.args.contains(&"pkexec".to_string()));
    }
}
