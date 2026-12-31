use crate::state::*;
use crate::views;
use crate::widgets::{
    BtnTone, hairline_bar, keycap, keycap_pair, status_dot, tag, veyra_brand_icon, veyra_btn,
    veyra_btn_sm, veyra_icon_btn,
};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::scroll::{ScrollableElement as _, Scrollbar};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use smol::Timer;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use veyra_appimage::{
    AppImageItem, AppImageManager, MigrationBackupSummary, OrganizePlan, OrganizeSelection,
    SandboxMode, ScanReport, UpdateAvailability, apply_update, build_organize_plan,
    check_for_update, execute_organize_plan, extract_cached_preview_icon, latest_migration_backup,
    restore_latest_migration_backup,
};
use veyra_core::{
    AccentPreset, DistroInfo, SystemCapabilities, ThemePreference, UiDensity, VeyraConfig,
    format_bytes, run_streaming, spawn_detached,
};
use veyra_packages::{
    FlatpakPermKey, FlatpakPermissionsReport, InstalledPackage, PackageInventory, PackageSource,
    PendingUpdate, SelfUpdateTarget, StoreApp, StoreCategory, StoreSourceFilter, UpgradeAction,
    VeyraReleaseInfo, VeyraUpdateStatus, cache_store_icon, check_all_updates, check_veyra_release,
    detect_self_update_target, download_and_install_veyra_update, fetch_store_browse,
    inspect_store_app, list_arch_orphans, load_flatpak_permissions, load_package_inventory,
    reset_flatpak_overrides, search_store, set_flatpak_permission,
};
use veyra_system::{
    BlockDisk, BluetoothSnapshot, CleanupTarget, DefaultAppCategory,
    DefaultAppsSnapshot, DevicesSnapshot, DiskUsageReport, FirewallBackend, FirewallSnapshot,
    FontFamilyInfo, FontInventory, FontSource, NetworkSnapshot, PowerProfile, RemoteFontEntry,
    RemoteFontProvider, SavedWifiProfile, ServiceScope, SnapshotBackend, StorageHardwareSnapshot,
    SystemControlSnapshot, SystemSnapshot, SystemTelemetry, SystemdUnit, apply_system_gtk_font,
    bluetooth_connect, bluetooth_disconnect, bluetooth_set_power, control_unit,
    create_system_snapshot, eject_removable_disk, execute_cleanup, fetch_google_font_preview,
    fetch_google_fonts_catalog, fetch_unit_logs, forget_saved_wifi, install_google_font,
    install_local_font_paths, install_nerd_font, kill_process, list_systemd_units,
    load_bluetooth_snapshot, load_default_apps_snapshot, load_devices_snapshot,
    load_firewall_snapshot, load_installed_fonts, load_network_snapshot, load_saved_wifi_profiles,
    load_storage_hardware_snapshot, load_system_control_snapshot, mount_block_device,
    move_path_to_trash, nerd_fonts_catalog, pick_local_font_files, read_current_gtk_font,
    read_saved_wifi_password, refresh_font_cache, remove_user_font, scan_cleanup_targets,
    scan_disk_usage_streaming, set_brightness_percent, set_default_app, set_default_audio_sink,
    set_firewall_enabled, set_ntp_enabled, set_power_profile, set_system_hostname,
    set_system_timezone, set_user_font_enabled, set_volume_percent, set_wifi_autoconnect,
    switch_next_keyboard_layout, terminate_process, toggle_mic_mute,
    toggle_volume_mute, unmount_block_device, wifi_connect, wifi_set_enabled,
};
use veyra_theme::{
    DIALOG_OPEN, SystemFonts, VeyraPalette, apply_theme, discover_system_fonts, ease_out,
};

pub struct VeyraShell {
    pub config: VeyraConfig,
    pub distro: DistroInfo,
    pub capabilities: SystemCapabilities,
    pub system_fonts: SystemFonts,
    pub resolved_ui_font: String,
    pub resolved_mono_font: String,
    pub palette: VeyraPalette,

    pub active_section: NavSection,
    pub settings_tab: SettingsTab,
    pub sidebar_collapsed: bool,
    pub status_message: String,
    pub username: String,

    // Live telemetry
    pub telemetry_snapshot: SystemSnapshot,
    pub history: TelemetryHistory,
    pub proc_sort: ProcessSort,

    // AppImage Hub
    pub appimage_report: ScanReport,
    pub appimage_inventory_ready: bool,
    pub appimage_filter: AppImageFilter,
    pub selected_appimage_id: Option<String>,
    pub appimage_updates: HashMap<String, UpdateAvailability>,
    pub organize_plan: OrganizePlan,
    pub organize_selection: OrganizeSelection,
    pub organize_modal_open: bool,
    pub organize_anim_epoch: usize,
    pub organize_running: bool,
    pub latest_migration_backup: Option<MigrationBackupSummary>,
    auto_open_organize_once: bool,

    // Packages, Discover App Store & Updates
    pub packages: PackageInventory,
    pub packages_loading: bool,
    pub pkg_filter_mode: PackageFilterMode,
    pub pkg_source_filter: Option<PackageSource>,
    pub selected_pkg_id: Option<String>,
    pub selected_flatpak_report: Option<FlatpakPermissionsReport>,
    pub pending_updates: Vec<PendingUpdate>,
    pub visible_updates: usize,
    pub checking_updates: bool,
    pub updates_checked: bool,
    pub arch_orphans: Vec<String>,

    // Built-in Veyra Self-Updater
    pub veyra_update_status: Option<VeyraUpdateStatus>,
    pub veyra_update_checking: bool,
    pub veyra_update_installing: bool,
    pub veyra_update_installed_tag: Option<String>,
    pub veyra_update_error: Option<String>,
    pub veyra_update_target: SelfUpdateTarget,

    // Discover App Store
    pub store_apps: Vec<StoreApp>,
    pub store_loading: bool,
    pub store_error: Option<String>,
    pub store_category: StoreCategory,
    pub store_source_filter: StoreSourceFilter,
    pub selected_store_app_id: Option<String>,
    pub store_search: Entity<InputState>,
    pub store_search_epoch: u64,
    pub store_list_scroll: UniformListScrollHandle,
    pub service_scroll: UniformListScrollHandle,
    pub language_scroll: UniformListScrollHandle,
    pub pkg_scroll: UniformListScrollHandle,

    // Services & Startup
    pub service_tab: ServiceTab,
    pub service_filter: ServiceFilter,
    pub system_units: Vec<SystemdUnit>,
    pub user_units: Vec<SystemdUnit>,
    pub startup: views::startup::Panel,
    pub startup_search: Entity<InputState>,
    pub displays: views::displays::Panel,
    pub loading_sections: HashSet<NavSection>,
    pub loaded_sections: HashSet<NavSection>,
    pub selected_unit_name: Option<String>,
    pub selected_unit_logs: Vec<String>,

    // Connectivity, Devices, Storage & System Controls
    pub network: NetworkSnapshot,
    pub firewall: FirewallSnapshot,
    pub saved_wifi: Vec<SavedWifiProfile>,
    pub bluetooth: BluetoothSnapshot,
    pub devices: DevicesSnapshot,
    pub storage_hw: StorageHardwareSnapshot,
    pub sys_control: SystemControlSnapshot,
    pub cleanup_targets: Vec<CleanupTarget>,
    pub storage_tab: StorageTab,
    pub disk_usage: Option<DiskUsageReport>,
    pub disk_usage_loading: bool,
    pub disk_usage_progress: Option<(usize, usize)>,
    pub disk_usage_error: Option<String>,
    pub disk_usage_root: PathBuf,
    pub disk_usage_show_hidden: bool,
    pub disk_usage_epoch: u64,
    pub disk_usage_cancel: Arc<AtomicBool>,
    pub disk_usage_cache: HashMap<PathBuf, DiskUsageReport>,
    pub default_apps: DefaultAppsSnapshot,
    pub default_apps_loading: bool,
    pub expanded_default_cat: Option<DefaultAppCategory>,

    // Fonts Hub (Installed, Google Fonts, Nerd Fonts, Live Specimens)
    pub font_inventory: FontInventory,
    pub fonts_loading: bool,
    pub google_fonts: Vec<RemoteFontEntry>,
    pub google_fonts_loading: bool,
    pub google_fonts_error: Option<String>,
    pub nerd_fonts: Vec<RemoteFontEntry>,
    pub personal: views::personal::Panel,
    pub health: views::health::Doctor,
    pub printing: views::printing::Panel,
    pub printer_name: Entity<InputState>,
    pub printer_address: Entity<InputState>,
    pub printer_model: Entity<InputState>,
    pub language_fonts: views::language_fonts::Editor,
    pub language_search: Entity<InputState>,
    pub font_hub_tab: FontHubTab,
    pub installed_font_filter: InstalledFontFilter,
    pub google_font_category: GoogleFontCategory,
    pub nerd_font_filter: NerdFontFilter,
    pub selected_installed_font: Option<String>,
    pub selected_remote_font: Option<String>,
    pub font_preview_preset: SpecimenPreset,
    pub font_preview_size: f32,
    pub font_preview_slider: Entity<SliderState>,
    pub font_hub_search: Entity<InputState>,
    pub font_preview_input: Entity<InputState>,
    pub loaded_preview_families: HashSet<String>,
    pub loading_preview_family: Option<String>,
    pub installing_font_id: Option<String>,
    pub installed_fonts_scroll: UniformListScrollHandle,
    pub google_fonts_scroll: UniformListScrollHandle,
    pub nerd_fonts_scroll: UniformListScrollHandle,
    pub drawer_scroll: ScrollHandle,

    // Command Palette (Ctrl+K), Confirmation Modal & Live Streaming Drawer
    pub command_palette_open: bool,
    pub palette_anim_epoch: usize,
    pub palette_selected_idx: usize,
    pub confirm_dialog: Option<ConfirmDialog>,
    pub confirm_anim_epoch: usize,
    pub command_drawer: CommandDrawerState,

    // Continuous hardware sliders (PipeWire Volume & Display Backlight)
    pub volume_slider: Entity<SliderState>,
    pub brightness_slider: Entity<SliderState>,
    pub last_applied_volume: u8,
    pub last_applied_brightness: u8,
    pub pending_slider_sync: bool,

    // Input entities
    pub palette_input: Entity<InputState>,
    pub appimage_search: Entity<InputState>,
    pub ai_update_url_input: Entity<InputState>,
    pub ai_args_input: Entity<InputState>,
    pub ai_env_input: Entity<InputState>,
    pub pkg_search: Entity<InputState>,
    pub proc_search: Entity<InputState>,
    pub service_search: Entity<InputState>,
    pub font_search: Entity<InputState>,
    pub hostname_input: Entity<InputState>,

    pub focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl VeyraShell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut config = VeyraConfig::load_or_default();
        if let Ok(override_theme) = std::env::var("VEYRA_THEME") {
            match override_theme.to_lowercase().as_str() {
                "light" => config.appearance.theme = ThemePreference::Light,
                "dark" => config.appearance.theme = ThemePreference::Dark,
                _ => {}
            }
        }
        if let Ok(override_accent) = std::env::var("VEYRA_ACCENT") {
            match override_accent.to_lowercase().as_str() {
                "teal" => config.appearance.accent = AccentPreset::Teal,
                "slate" => config.appearance.accent = AccentPreset::Slate,
                "violet" => config.appearance.accent = AccentPreset::Violet,
                "sky" => config.appearance.accent = AccentPreset::Sky,
                "emerald" => config.appearance.accent = AccentPreset::Emerald,
                "amber" => config.appearance.accent = AccentPreset::Amber,
                "rose" => config.appearance.accent = AccentPreset::Rose,
                "mono" => config.appearance.accent = AccentPreset::Mono,
                _ => {}
            }
        }
        let distro = DistroInfo::detect();
        let capabilities = SystemCapabilities::probe();
        let system_fonts = discover_system_fonts();
        let resolved_ui_font = system_fonts.resolve_ui_font(&config.appearance.ui_font);
        let resolved_mono_font = system_fonts.resolve_mono_font(&config.appearance.mono_font);
        let palette = apply_theme(
            &config.appearance,
            &resolved_ui_font,
            &resolved_mono_font,
            Some(window),
            cx,
        );

        let username = std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .unwrap_or_else(|_| "user".to_string());

        let palette_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Search or run a command…")
        });
        let appimage_search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter AppImages…"));
        let ai_update_url_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("https://github.com/owner/repo or .zsync URL")
        });
        let ai_args_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("--ozone-platform=wayland --no-sandbox")
        });
        let ai_env_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("ELECTRON_OZONE_PLATFORM_HINT=auto")
        });
        let pkg_search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter packages…"));
        let proc_search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter processes…"));
        let startup_search = cx.new(|cx| InputState::new(window, cx).placeholder("Search startup apps…"));
        let service_search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter units…"));
        let font_search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter system fonts…"));
        let initial_hostname = distro.hostname.clone();
        let hostname_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("Device hostname…");
            st.set_value(initial_hostname, window, cx);
            st
        });
        let printer_name = cx.new(|cx| InputState::new(window, cx).placeholder("Queue name"));
        let printer_address = cx.new(|cx| InputState::new(window, cx).placeholder("IP address or ipp://host/ipp/print"));
        let printer_model = cx.new(|cx| InputState::new(window, cx).placeholder("Model (default: everywhere)"));
        let language_search = cx.new(|cx| InputState::new(window, cx).placeholder("Find language or code…"));
        let font_hub_search = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Search fonts…")
        });
        let font_preview_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Type custom text to preview live…")
        });
        let store_search = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("Search apps & packages…");
            if let Ok(q) = std::env::var("VEYRA_STORE_QUERY")
                && !q.trim().is_empty()
            {
                st.set_value(q, window, cx);
            }
            st
        });

        let volume_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(50.0)
        });
        let brightness_slider = cx.new(|_| {
            SliderState::new()
                .min(5.0)
                .max(100.0)
                .step(1.0)
                .default_value(100.0)
        });
        let font_preview_slider = cx.new(|_| {
            SliderState::new()
                .min(14.0)
                .max(56.0)
                .step(1.0)
                .default_value(28.0)
        });

        let mut subs = Vec::new();
        subs.push(cx.subscribe_in(&palette_input, window, |this, _, ev: &InputEvent, _, cx| {
            match ev {
                InputEvent::Change => {
                    this.palette_selected_idx = 0;
                    cx.notify();
                }
                InputEvent::Focus | InputEvent::Blur => {
                    cx.notify();
                }
                _ => {}
            }
        }));
        subs.push(cx.subscribe_in(&store_search, window, |this, _, ev: &InputEvent, _, cx| {
            match ev {
                InputEvent::Change => {
                    this.store_search_epoch = this.store_search_epoch.wrapping_add(1);
                    let epoch = this.store_search_epoch;
                    this.store_list_scroll
                        .scroll_to_item(0, ScrollStrategy::Top);
                    cx.notify();
                    cx.spawn(async move |weak, cx| {
                        Timer::after(Duration::from_millis(380)).await;
                        let _ = weak.update(cx, |shell, cx| {
                            if shell.store_search_epoch == epoch {
                                shell.refresh_discover(false, cx);
                            }
                        });
                    })
                    .detach();
                }
                InputEvent::PressEnter { .. } => {
                    this.store_search_epoch = this.store_search_epoch.wrapping_add(1);
                    this.refresh_discover(false, cx);
                }
                InputEvent::Focus | InputEvent::Blur => {
                    cx.notify();
                }
            }
        }));
        subs.push(cx.subscribe_in(&font_hub_search, window, |this, _, ev: &InputEvent, _, cx| {
            match ev {
                InputEvent::Change => {
                    this.installed_fonts_scroll
                        .scroll_to_item(0, ScrollStrategy::Top);
                    this.google_fonts_scroll
                        .scroll_to_item(0, ScrollStrategy::Top);
                    this.nerd_fonts_scroll
                        .scroll_to_item(0, ScrollStrategy::Top);
                    cx.notify();
                }
                InputEvent::Focus | InputEvent::Blur => {
                    cx.notify();
                }
                _ => {}
            }
        }));
        for inp in [
            &appimage_search,
            &ai_update_url_input,
            &ai_args_input,
            &ai_env_input,
            &pkg_search,
            &proc_search,
            &service_search,
            &startup_search,
            &printer_name,
            &printer_address,
            &printer_model,
            &language_search,
            &font_search,
            &font_preview_input,
            &hostname_input,
        ] {
            subs.push(cx.subscribe_in(inp, window, |this, input, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    if *input == this.pkg_search {
                        this.pkg_scroll.scroll_to_item(0, ScrollStrategy::Top);
                    } else if *input == this.language_search {
                        this.language_scroll.scroll_to_item(0, ScrollStrategy::Top);
                    } else if *input == this.service_search {
                        this.service_scroll.scroll_to_item(0, ScrollStrategy::Top);
                    }
                }
                if matches!(ev, InputEvent::Change | InputEvent::Focus | InputEvent::Blur) {
                    cx.notify();
                }
            }));
        }

        subs.push(cx.subscribe(&volume_slider, |this, _, ev: &SliderEvent, cx| {
            match ev {
                SliderEvent::Change(val) => {
                    let pct = val.end().round().clamp(0.0, 100.0) as u8;
                    this.devices.audio.volume_percent = pct;
                    if pct.abs_diff(this.last_applied_volume) >= 4 {
                        this.last_applied_volume = pct;
                        cx.background_executor()
                            .spawn(async move {
                                let _ = set_volume_percent(pct);
                            })
                            .detach();
                    }
                    cx.notify();
                }
                SliderEvent::Release(val) => {
                    let pct = val.end().round().clamp(0.0, 100.0) as u8;
                    this.devices.audio.volume_percent = pct;
                    this.last_applied_volume = pct;
                    this.set_volume(pct, cx);
                }
            }
        }));

        subs.push(cx.subscribe(&brightness_slider, |this, _, ev: &SliderEvent, cx| {
            match ev {
                SliderEvent::Change(val) => {
                    let pct = val.end().round().clamp(5.0, 100.0) as u8;
                    this.devices.brightness_percent = Some(pct);
                    if pct.abs_diff(this.last_applied_brightness) >= 5 {
                        this.last_applied_brightness = pct;
                        cx.background_executor()
                            .spawn(async move {
                                let _ = set_brightness_percent(pct);
                            })
                            .detach();
                    }
                    cx.notify();
                }
                SliderEvent::Release(val) => {
                    let pct = val.end().round().clamp(5.0, 100.0) as u8;
                    this.devices.brightness_percent = Some(pct);
                    this.last_applied_brightness = pct;
                    this.set_brightness(pct, cx);
                }
            }
        }));

        subs.push(cx.subscribe(&font_preview_slider, |this, _, ev: &SliderEvent, cx| {
            let val = match ev {
                SliderEvent::Change(v) | SliderEvent::Release(v) => v.end(),
            };
            this.font_preview_size = val.round().clamp(14.0, 56.0);
            cx.notify();
        }));

        let focus_handle = cx.focus_handle();

        // Allow optional initial section via VEYRA_INITIAL_VIEW env var (useful for QA screenshots!)
        let initial_section = match std::env::var("VEYRA_INITIAL_VIEW")
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "discover" | "store" => NavSection::Discover,
            "appimages" => NavSection::AppImages,
            "applications" | "apps" => NavSection::Applications,
            "fonts" => NavSection::Fonts,
            "displays" => NavSection::Displays,
            "startup" => NavSection::Startup,
            "appearance" => NavSection::Appearance,
            "backups" => NavSection::Backups,
            "health" | "doctor" => NavSection::Health,
            "printers" => NavSection::Printers,
            "updates" => NavSection::Updates,
            "monitor" => NavSection::Monitor,
            "services" => NavSection::Services,
            "connectivity" => NavSection::Connectivity,
            "devices" => NavSection::DevicesPower,
            "storage" => NavSection::StorageCleaner,
            "settings" => NavSection::Settings,
            _ => NavSection::Overview,
        };

        let initial_settings_tab = match std::env::var("VEYRA_SETTINGS_TAB")
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "appearance" => SettingsTab::Appearance,
            "typography" => SettingsTab::Typography,
            "appimages" => SettingsTab::AppImages,
            "system" | "input" | "time" => SettingsTab::System,
            "defaults" | "default-apps" => SettingsTab::DefaultApps,
            "about" => SettingsTab::About,
            _ => SettingsTab::Appearance,
        };

        let initial_storage_tab = match std::env::var("VEYRA_STORAGE_TAB")
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "analyzer" | "usage" | "disk" => StorageTab::Analyzer,
            _ => StorageTab::Overview,
        };

        let initial_analyzer_root = std::env::var("VEYRA_ANALYZER_ROOT")
            .ok()
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("/"));

        let initial_font_tab = match std::env::var("VEYRA_FONT_TAB")
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "defaults" => FontHubTab::Defaults,
            "google" => FontHubTab::Google,
            "nerd" | "nerdfonts" => FontHubTab::NerdFonts,
            _ => FontHubTab::Installed,
        };

        let initial_google_cat = match std::env::var("VEYRA_FONT_CAT")
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "sans" => GoogleFontCategory::Sans,
            "serif" => GoogleFontCategory::Serif,
            "mono" => GoogleFontCategory::Mono,
            "display" => GoogleFontCategory::Display,
            "persian" | "arabic" => GoogleFontCategory::PersianArabic,
            _ => GoogleFontCategory::Popular,
        };

        let initial_specimen_preset = if initial_google_cat == GoogleFontCategory::PersianArabic {
            SpecimenPreset::Persian
        } else if initial_font_tab == FontHubTab::NerdFonts
            || initial_google_cat == GoogleFontCategory::Mono
        {
            SpecimenPreset::Code
        } else {
            SpecimenPreset::Latin
        };

        let initial_store_source = match std::env::var("VEYRA_STORE_SOURCE")
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "official" | "pacman" => StoreSourceFilter::Official,
            "aur" => StoreSourceFilter::Aur,
            "flathub" | "flatpak" => StoreSourceFilter::Flathub,
            _ => StoreSourceFilter::All,
        };

        let initial_pkg_source = match std::env::var("VEYRA_PKG_SOURCE")
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "flatpak" => Some(PackageSource::Flatpak),
            "aur" => Some(PackageSource::ArchAur),
            "pacman" => Some(PackageSource::PacmanOfficial),
            "snap" => Some(PackageSource::Snap),
            _ => None,
        };

        let mut shell = Self {
            config,
            distro,
            capabilities,
            system_fonts,
            resolved_ui_font,
            resolved_mono_font,
            palette,
            active_section: initial_section,
            settings_tab: initial_settings_tab,
            sidebar_collapsed: false,
            status_message: "Ready".to_string(),
            username,
            telemetry_snapshot: SystemSnapshot::default(),
            history: TelemetryHistory::default(),
            proc_sort: ProcessSort::Cpu,
            appimage_report: ScanReport::default(),
            appimage_inventory_ready: false,
            appimage_filter: AppImageFilter::All,
            selected_appimage_id: None,
            appimage_updates: HashMap::new(),
            organize_plan: OrganizePlan::default(),
            organize_selection: OrganizeSelection::default(),
            organize_modal_open: false,
            organize_anim_epoch: 0,
            organize_running: false,
            latest_migration_backup: None,
            auto_open_organize_once: std::env::var("VEYRA_OPEN_ORGANIZE").is_ok(),
            packages: PackageInventory::default(),
            packages_loading: true,
            pkg_filter_mode: PackageFilterMode::GuiApps,
            pkg_source_filter: initial_pkg_source,
            selected_pkg_id: None,
            selected_flatpak_report: None,
            pending_updates: Vec::new(),
            visible_updates: 48,
            checking_updates: false,
            updates_checked: false,
            arch_orphans: Vec::new(),
            veyra_update_status: None,
            veyra_update_checking: false,
            veyra_update_installing: false,
            veyra_update_installed_tag: None,
            veyra_update_error: None,
            veyra_update_target: detect_self_update_target(),
            store_apps: Vec::new(),
            store_loading: false,
            store_error: None,
            store_category: StoreCategory::Popular,
            store_source_filter: initial_store_source,
            selected_store_app_id: None,
            store_search,
            store_search_epoch: 0,
            store_list_scroll: UniformListScrollHandle::new(),
            service_scroll: UniformListScrollHandle::new(),
            language_scroll: UniformListScrollHandle::new(),
            pkg_scroll: UniformListScrollHandle::new(),
            service_tab: ServiceTab::System,
            service_filter: ServiceFilter::All,
            system_units: Vec::new(),
            user_units: Vec::new(),
            startup: Default::default(),
            startup_search,
            displays: Default::default(),
            loading_sections: HashSet::new(),
            loaded_sections: HashSet::new(),
            selected_unit_name: None,
            selected_unit_logs: Vec::new(),
            network: NetworkSnapshot::default(),
            firewall: FirewallSnapshot::default(),
            saved_wifi: Vec::new(),
            bluetooth: BluetoothSnapshot::default(),
            devices: DevicesSnapshot::default(),
            storage_hw: StorageHardwareSnapshot::default(),
            sys_control: SystemControlSnapshot::default(),
            cleanup_targets: Vec::new(),
            storage_tab: initial_storage_tab,
            disk_usage: None,
            disk_usage_loading: false,
            disk_usage_progress: None,
            disk_usage_error: None,
            disk_usage_root: initial_analyzer_root,
            disk_usage_show_hidden: true,
            disk_usage_epoch: 0,
            disk_usage_cancel: Arc::new(AtomicBool::new(false)),
            disk_usage_cache: HashMap::new(),
            default_apps: DefaultAppsSnapshot::default(),
            default_apps_loading: false,
            expanded_default_cat: None,
            font_inventory: FontInventory::default(),
            fonts_loading: true,
            google_fonts: Vec::new(),
            google_fonts_loading: false,
            google_fonts_error: None,
            nerd_fonts: nerd_fonts_catalog(),
            personal: Default::default(),
            health: Default::default(),
            printing: Default::default(),
            printer_name,
            printer_address,
            printer_model,
            language_fonts: Default::default(),
            language_search,
            font_hub_tab: initial_font_tab,
            installed_font_filter: InstalledFontFilter::All,
            google_font_category: initial_google_cat,
            nerd_font_filter: NerdFontFilter::All,
            selected_installed_font: None,
            selected_remote_font: None,
            font_preview_preset: initial_specimen_preset,
            font_preview_size: 28.0,
            font_preview_slider,
            font_hub_search,
            font_preview_input,
            loaded_preview_families: HashSet::new(),
            loading_preview_family: None,
            installing_font_id: None,
            installed_fonts_scroll: UniformListScrollHandle::new(),
            google_fonts_scroll: UniformListScrollHandle::new(),
            nerd_fonts_scroll: UniformListScrollHandle::new(),
            drawer_scroll: ScrollHandle::new(),
            command_palette_open: std::env::var("VEYRA_OPEN_PALETTE").is_ok(),
            palette_anim_epoch: 0,
            palette_selected_idx: 0,
            confirm_dialog: std::env::var("VEYRA_OPEN_CONFIRM").ok().map(|_| ConfirmDialog {
                title: "Clean duplicate AppImage copies?".into(),
                message: "Older versions across 3 duplicate AppImage groups will be removed while keeping the newest managed copy.".into(),
                detail: Some("Reclaims 798.7 MiB across ~/Downloads and ~/Applications".into()),
                confirm_label: "Clean old copies".into(),
                action: ConfirmAction::CleanDuplicateAppImages,
            }),
            confirm_anim_epoch: 0,
            command_drawer: if std::env::var("VEYRA_OPEN_DRAWER").is_ok() {
                let mut dr = CommandDrawerState::default();
                dr.start("Install font · JetBrainsMono Nerd Font");
                for i in 1..=22 {
                    dr.push_line(format!(
                        "[{:3}%] Downloading JetBrainsMono.tar.xz · step {i}/22 · verified block checksum",
                        (i * 100) / 22
                    ));
                }
                dr.finish(0);
                dr
            } else {
                CommandDrawerState::default()
            },
            volume_slider,
            brightness_slider,
            last_applied_volume: 50,
            last_applied_brightness: 100,
            pending_slider_sync: true,
            palette_input,
            appimage_search,
            ai_update_url_input,
            ai_args_input,
            ai_env_input,
            pkg_search,
            proc_search,
            service_search,
            font_search,
            hostname_input,
            focus_handle,
            _subscriptions: subs,
        };

        if initial_font_tab == FontHubTab::Defaults {
            shell.load_language_fonts(cx);
        }
        if matches!(initial_section, NavSection::Startup | NavSection::Displays | NavSection::Health | NavSection::Printers | NavSection::Appearance | NavSection::Backups) {
            shell.refresh_active(cx);
        }
        shell.start_telemetry_loop(cx);
        shell.rescan_appimages(cx);
        shell.reload_packages(cx);
        shell.reload_connectivity(cx);
        shell.reload_devices(cx);
        if initial_section == NavSection::Services { shell.reload_services(cx); }
        shell.reload_cleaner(cx);
        if initial_section == NavSection::StorageCleaner { shell.reload_storage_hw(cx); }
        shell.reload_sys_control(cx);
        shell.reload_fonts(cx);
        if shell.font_hub_tab == FontHubTab::Google {
            shell.load_google_catalog(false, cx);
        }
        if shell.active_section == NavSection::Discover {
            shell.refresh_discover(false, cx);
        }
        if shell.active_section == NavSection::Settings && shell.settings_tab == SettingsTab::About {
            shell.check_veyra_self_update(cx);
        }
        if shell.active_section == NavSection::Settings
            && shell.settings_tab == SettingsTab::DefaultApps
        {
            shell.reload_default_apps(cx);
        }
        if shell.active_section == NavSection::StorageCleaner
            && shell.storage_tab == StorageTab::Analyzer
        {
            let root = shell.disk_usage_root.clone();
            shell.scan_disk_usage_path(root, false, cx);
        }
        if shell.config.general.auto_check_updates {
            shell.trigger_check_updates(cx);
        }

        shell
    }

    fn start_telemetry_loop(&mut self, cx: &mut Context<Self>) {
        let interval_ms = self.config.general.refresh_interval_ms;
        let telemetry = Arc::new(Mutex::new(SystemTelemetry::new()));

        cx.spawn(async move |this, cx| {
            loop {
                let tel = telemetry.clone();
                let snapshot = cx
                    .background_executor()
                    .spawn(async move {
                        let mut guard = tel.lock().unwrap_or_else(|e| e.into_inner());
                        guard.sample()
                    })
                    .await;

                let ok = this.update(cx, |shell, cx| {
                    shell.history.push(
                        snapshot.cpu_usage,
                        snapshot.memory_percent(),
                        snapshot.net_rx_bytes_per_sec,
                    );
                    shell.telemetry_snapshot = snapshot;
                    cx.notify();
                });
                if ok.is_err() {
                    break;
                }
                Timer::after(Duration::from_millis(interval_ms)).await;
            }
        })
        .detach();
    }

    pub fn navigate(&mut self, section: NavSection, cx: &mut Context<Self>) {
        if self.active_section == NavSection::Displays && section != NavSection::Displays {
            self.displays.drop_screen();
            if self.displays.preview.is_some() { self.finish_displays(false, cx); }
        }
        self.active_section = section;
        self.command_palette_open = false;
        if matches!(section, NavSection::Health | NavSection::Printers | NavSection::Appearance | NavSection::Backups | NavSection::Startup)
            || (section == NavSection::Displays && !self.displays.editing())
        {
            self.refresh_active(cx);
        }
        if !self.loaded_sections.contains(&section) && !self.loading_sections.contains(&section) {
            match section {
                NavSection::Services => self.reload_services(cx),
                NavSection::StorageCleaner => self.reload_storage_hw(cx),
                _ => {}
            }
        }
        if section == NavSection::Fonts {
            if self.font_inventory.families.is_empty() && !self.fonts_loading {
                self.reload_fonts(cx);
            }
            if self.font_hub_tab == FontHubTab::Google && self.google_fonts.is_empty() {
                self.load_google_catalog(false, cx);
            }
        }
        if section == NavSection::Discover && self.store_apps.is_empty() && !self.store_loading {
            self.refresh_discover(false, cx);
        }
        if section == NavSection::Settings
            && self.settings_tab == SettingsTab::DefaultApps
            && self.default_apps.slots.is_empty()
            && !self.default_apps_loading
        {
            self.reload_default_apps(cx);
        }
        if section == NavSection::StorageCleaner
            && self.storage_tab == StorageTab::Analyzer
            && self.disk_usage.is_none()
            && !self.disk_usage_loading
        {
            let root = self.disk_usage_root.clone();
            self.scan_disk_usage_path(root, false, cx);
        }
        cx.notify();
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        cx.notify();
    }

    pub fn toggle_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.command_palette_open = !self.command_palette_open;
        if self.command_palette_open {
            self.confirm_dialog = None;
            self.palette_selected_idx = 0;
            self.palette_anim_epoch = self.palette_anim_epoch.wrapping_add(1);
            self.palette_input.update(cx, |inp, cx| {
                inp.set_value("", window, cx);
                inp.focus(window, cx);
            });
        }
        cx.notify();
    }

    pub fn request_confirm(&mut self, dialog: ConfirmDialog, cx: &mut Context<Self>) {
        self.command_palette_open = false;
        self.confirm_anim_epoch = self.confirm_anim_epoch.wrapping_add(1);
        self.confirm_dialog = Some(dialog);
        cx.notify();
    }

    pub fn cancel_confirm(&mut self, cx: &mut Context<Self>) {
        if self.confirm_dialog.take().is_some() {
            cx.notify();
        }
    }

    pub fn execute_confirmed(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = self.confirm_dialog.take() else {
            return;
        };
        match dialog.action {
            ConfirmAction::UninstallAppImage(item) => self.uninstall_appimage(*item, cx),
            ConfirmAction::Startup(item, action) => self.startup_task(Some((*item, action)), cx),
            ConfirmAction::Desktop(kind, value, backend) => self.desktop_task(Some((kind, value, backend)), cx),
            ConfirmAction::RestoreSnapshot(item, options) => self.restore_snapshot(*item, options, cx),
            ConfirmAction::Print(action) => self.update_printers(Some(action), cx),
            ConfirmAction::ApplyLanguageFonts => self.apply_language_fonts(cx),
            ConfirmAction::CleanDuplicateAppImages => self.clean_duplicate_appimages(cx),
            ConfirmAction::RestoreMigrationBackup => self.restore_migration_backup(cx),
            ConfirmAction::InstallPackage(act) => self.run_upgrade_action(act, cx),
            ConfirmAction::UninstallPackage(act) => self.run_upgrade_action(act, cx),
            ConfirmAction::ResetFlatpakPermissions { app_id, .. } => {
                self.reset_flatpak_app_overrides(app_id, cx);
            }
            ConfirmAction::InstallVeyraUpdate(rel) => self.install_veyra_self_update(*rel, cx),
            ConfirmAction::RunCleanup(target) => self.run_cleanup(target, cx),
            ConfirmAction::TrashDiskItem { path, .. } => self.trash_disk_item(path, cx),
            ConfirmAction::RemoveArchOrphans => self.remove_arch_orphans(cx),
            ConfirmAction::RemoveUserFont(fam) => self.remove_installed_user_font(*fam, cx),
            ConfirmAction::ApplyGtkFont { family, mono } => {
                self.apply_font_to_system_gtk(family, mono, cx);
            }
            ConfirmAction::EjectDisk(disk) => self.eject_disk(*disk, cx),
            ConfirmAction::CreateSnapshot { backend, note } => {
                self.create_snapshot(backend, note, cx);
            }
            ConfirmAction::ToggleFirewall { backend, enable } => {
                self.toggle_firewall(backend, enable, cx);
            }
            ConfirmAction::ForgetWifi(name) => self.forget_wifi_profile(name, cx),
            ConfirmAction::SetNtp(enable) => self.apply_ntp(enable, cx),
            ConfirmAction::SetTimezone(tz) => self.apply_timezone(tz, cx),
            ConfirmAction::SetHostname(name) => self.apply_hostname(name, cx),
            ConfirmAction::KillProcess { pid, name } => {
                self.signal_process(pid, &name, true, cx);
            }
        }
    }

    pub fn close_overlay(&mut self, cx: &mut Context<Self>) {
        if self.confirm_dialog.take().is_some() {
            cx.notify();
        } else if self.organize_modal_open && !self.organize_running {
            self.organize_modal_open = false;
            cx.notify();
        } else if self.command_palette_open {
            self.command_palette_open = false;
            cx.notify();
        } else if self.command_drawer.open && !self.command_drawer.running {
            self.command_drawer.open = false;
            cx.notify();
        }
    }

    pub fn refresh_active(&mut self, cx: &mut Context<Self>) {
        match self.active_section {
            NavSection::Overview => {
                self.rescan_appimages(cx);
                self.reload_connectivity(cx);
                self.reload_devices(cx);
            }
            NavSection::Discover => self.refresh_discover(true, cx),
            NavSection::AppImages => self.rescan_appimages(cx),
            NavSection::Applications => self.reload_packages(cx),
            NavSection::Appearance => self.desktop_task(None, cx),
            NavSection::Backups => self.load_backups(cx),
            NavSection::Displays => self.refresh_displays(cx),
            NavSection::Startup => self.startup_task(None, cx),
            NavSection::Health => self.scan_health(cx),
            NavSection::Printers => self.update_printers(None, cx),
            NavSection::Fonts => self.refresh_fonts_tab(cx),
            NavSection::Updates => self.trigger_check_updates(cx),
            NavSection::Services => self.reload_services(cx),
            NavSection::Connectivity => self.reload_connectivity(cx),
            NavSection::DevicesPower => self.reload_devices(cx),
            NavSection::StorageCleaner => {
                self.reload_cleaner(cx);
                self.reload_storage_hw(cx);
                if self.storage_tab == StorageTab::Analyzer {
                    let root = self.disk_usage_root.clone();
                    self.scan_disk_usage_path(root, true, cx);
                }
            }
            NavSection::Settings => {
                self.reload_sys_control(cx);
                if self.settings_tab == SettingsTab::DefaultApps {
                    self.reload_default_apps(cx);
                }
            }
            NavSection::Monitor => {}
        }
    }

    // ---------- Theme & Font Live Controls ----------

    pub(crate) fn save_preferences(&mut self) {
        if let Err(e) = self.config.save() {
            self.status_message = format!("Session only. {e}");
        }
    }

    fn reapply_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.resolved_ui_font = self
            .system_fonts
            .resolve_ui_font(&self.config.appearance.ui_font);
        self.resolved_mono_font = self
            .system_fonts
            .resolve_mono_font(&self.config.appearance.mono_font);
        self.palette = apply_theme(
            &self.config.appearance,
            &self.resolved_ui_font,
            &self.resolved_mono_font,
            Some(window),
            cx,
        );
        self.save_preferences();
        cx.refresh_windows();
        cx.notify();
    }

    pub fn toggle_dark_light(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.config.appearance.theme = if self.palette.is_dark {
            ThemePreference::Light
        } else {
            ThemePreference::Dark
        };
        self.status_message = format!("Theme changed to {}", self.config.appearance.theme.label());
        self.reapply_appearance(window, cx);
    }

    pub fn set_theme_preference(
        &mut self,
        pref: ThemePreference,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.config.appearance.theme = pref;
        self.status_message = "Changes apply immediately".to_string();
        self.reapply_appearance(window, cx);
    }

    pub fn set_accent(&mut self, acc: AccentPreset, window: &mut Window, cx: &mut Context<Self>) {
        self.config.appearance.accent = acc;
        self.status_message = format!("Accent set to {}", acc.label());
        self.reapply_appearance(window, cx);
    }

    pub fn set_density(&mut self, dens: UiDensity, cx: &mut Context<Self>) {
        self.config.appearance.density = dens;
        self.status_message = "Changes apply immediately".to_string();
        self.save_preferences();
        cx.notify();
    }

    pub fn set_translucent(&mut self, enabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.config.appearance.translucent = enabled;
        self.reapply_appearance(window, cx);
    }

    pub fn set_opacity(&mut self, opacity: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.config.appearance.opacity = opacity;
        self.reapply_appearance(window, cx);
    }

    pub fn set_font_size(&mut self, size: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.config.appearance.font_size = size;
        self.reapply_appearance(window, cx);
    }

    pub fn set_ui_font(&mut self, font: String, window: &mut Window, cx: &mut Context<Self>) {
        self.config.appearance.ui_font = font.clone();
        self.status_message = format!("UI font: {font}");
        self.reapply_appearance(window, cx);
    }

    pub fn set_mono_font(&mut self, font: String, window: &mut Window, cx: &mut Context<Self>) {
        self.config.appearance.mono_font = font.clone();
        self.status_message = format!("Monospace font: {font}");
        self.reapply_appearance(window, cx);
    }

    // ---------- AppImage Hub Actions ----------

    pub fn rescan_appimages(&mut self, cx: &mut Context<Self>) {
        let cfg = self.config.appimages.clone();
        cx.spawn(async move |this, cx| {
            let (report, plan, latest_bak) = smol::unblock(move || {
                    let report = AppImageManager::new(cfg).scan();
                    let plan = build_organize_plan(&report);
                    let latest_bak = latest_migration_backup();
                    (report, plan, latest_bak)
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                let total = report.items.len();
                let inbox = report.inbox_count;
                let missing_icons: Vec<(String, std::path::PathBuf, Option<u64>)> = report
                    .items
                    .iter()
                    .filter(|i| i.resolved_icon.is_none() && i.squashfs_offset.is_some())
                    .map(|i| (i.id.clone(), i.path.clone(), i.squashfs_offset))
                    .collect();

                shell.appimage_report = report;
                shell.appimage_inventory_ready = true;
                shell.organize_plan = plan;
                shell.latest_migration_backup = latest_bak;
                if shell.auto_open_organize_once {
                    shell.auto_open_organize_once = false;
                    shell.open_organize_modal(cx);
                }
                if shell.selected_appimage_id.is_none()
                    && let Some(first) = shell.appimage_report.items.first()
                {
                    shell.selected_appimage_id = Some(first.id.clone());
                }
                shell.status_message = format!("{total} AppImages indexed ({inbox} in inbox)");
                if !missing_icons.is_empty() {
                    shell.extract_missing_appimage_icons(missing_icons, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_organize_modal(&mut self, cx: &mut Context<Self>) {
        self.command_palette_open = false;
        self.organize_plan = build_organize_plan(&self.appimage_report);
        self.organize_selection = OrganizeSelection::default_for(&self.organize_plan);
        self.organize_anim_epoch = self.organize_anim_epoch.wrapping_add(1);
        self.organize_modal_open = true;
        cx.notify();
    }

    pub fn close_organize_modal(&mut self, cx: &mut Context<Self>) {
        if self.organize_modal_open && !self.organize_running {
            self.organize_modal_open = false;
            cx.notify();
        }
    }

    pub fn toggle_organize_migrate_all(&mut self, cx: &mut Context<Self>) {
        let all_on = !self.organize_plan.migrate_items.is_empty()
            && self.organize_selection.migrate_ids.len() == self.organize_plan.migrate_items.len();
        if all_on {
            self.organize_selection.migrate_ids.clear();
        } else {
            self.organize_selection.migrate_ids = self
                .organize_plan
                .migrate_items
                .iter()
                .map(|m| m.item.id.clone())
                .collect();
        }
        cx.notify();
    }

    pub fn toggle_organize_migrate_item(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.organize_selection.migrate_ids.remove(&id) {
            self.organize_selection.migrate_ids.insert(id);
        }
        cx.notify();
    }

    pub fn toggle_organize_inbox_all(&mut self, cx: &mut Context<Self>) {
        let all_on = !self.organize_plan.inbox_items.is_empty()
            && self.organize_selection.inbox_ids.len() == self.organize_plan.inbox_items.len();
        if all_on {
            self.organize_selection.inbox_ids.clear();
        } else {
            self.organize_selection.inbox_ids = self
                .organize_plan
                .inbox_items
                .iter()
                .map(|i| i.item.id.clone())
                .collect();
        }
        cx.notify();
    }

    pub fn toggle_organize_inbox_item(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.organize_selection.inbox_ids.remove(&id) {
            self.organize_selection.inbox_ids.insert(id);
        }
        cx.notify();
    }

    pub fn toggle_organize_clean_dups(&mut self, cx: &mut Context<Self>) {
        self.organize_selection.clean_duplicates = !self.organize_selection.clean_duplicates;
        cx.notify();
    }

    pub fn execute_organize(&mut self, cx: &mut Context<Self>) {
        if self.organize_running {
            return;
        }
        let cfg = self.config.appimages.clone();
        let plan = self.organize_plan.clone();
        let selection = self.organize_selection.clone();
        self.organize_running = true;
        self.organize_modal_open = false;
        self.command_drawer.start("Organize & Migrate AppImages");
        self.status_message = "Organizing AppImage library…".into();
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<String>();

        cx.spawn(async move |this, cx| {
            let handle = cx.background_executor().spawn(async move {
                execute_organize_plan(&cfg, &plan, &selection, |line| {
                    let _ = tx.send(line);
                })
                .map_err(|e| e.to_string())
            });

            loop {
                while let Ok(line) = rx.try_recv() {
                    let _ = this.update(cx, |shell, cx| {
                        shell.command_drawer.push_line(line);
                        shell.drawer_scroll.scroll_to_bottom();
                        cx.notify();
                    });
                }
                if handle.is_ready() {
                    break;
                }
                Timer::after(Duration::from_millis(60)).await;
            }

            let res = handle.await;
            let _ = this.update(cx, |shell, cx| {
                shell.organize_running = false;
                match res {
                    Ok(summary) => {
                        shell.command_drawer.finish(0);
                        shell.drawer_scroll.scroll_to_bottom();
                        shell.status_message = format!(
                            "Organized: {} migrated, {} moved, {} duplicate(s) cleaned",
                            summary.migrated_count,
                            summary.moved_count,
                            summary.cleaned_duplicates
                        );
                        shell.rescan_appimages(cx);
                    }
                    Err(e) => {
                        shell.command_drawer.push_line(format!("Error: {e}"));
                        shell.command_drawer.finish(1);
                        shell.status_message = format!("Organize failed: {e}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn restore_migration_backup(&mut self, cx: &mut Context<Self>) {
        self.organize_modal_open = false;
        self.status_message = "Restoring previous shortcuts…".into();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { restore_latest_migration_backup().map_err(|e| e.to_string()) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.rescan_appimages(cx);
                    }
                    Err(e) => shell.status_message = format!("Restore failed: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn extract_missing_appimage_icons(
        &mut self,
        missing: Vec<(String, std::path::PathBuf, Option<u64>)>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let resolved: Vec<(String, std::path::PathBuf)> = cx
                .background_executor()
                .spawn(async move {
                    missing
                        .into_iter()
                        .filter_map(|(id, path, off)| {
                            extract_cached_preview_icon(&path, off, &id).map(|icon| (id, icon))
                        })
                        .collect()
                })
                .await;

            if resolved.is_empty() {
                return;
            }
            let _ = this.update(cx, |shell, cx| {
                for (id, icon) in resolved {
                    if let Some(item) = shell
                        .appimage_report
                        .items
                        .iter_mut()
                        .find(|i| i.id == id)
                    {
                        item.resolved_icon = Some(icon.clone());
                    }
                    if let Some(m) = shell
                        .organize_plan
                        .migrate_items
                        .iter_mut()
                        .find(|m| m.item.id == id)
                    {
                        m.item.resolved_icon = Some(icon.clone());
                    }
                    if let Some(inb) = shell
                        .organize_plan
                        .inbox_items
                        .iter_mut()
                        .find(|i| i.item.id == id)
                    {
                        inb.item.resolved_icon = Some(icon);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_appimage(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.selected_appimage_id = Some(id.to_string());
        if let Some(item) = self.appimage_report.items.iter().find(|i| i.id == id).cloned() {
            let url = item
                .overrides
                .custom_update_source
                .clone()
                .or(item.desktop_update_url.clone())
                .unwrap_or_default();
            let args = item.overrides.extra_args.join(" ");
            let env_str = item
                .overrides
                .env_vars
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(" ");

            self.ai_update_url_input
                .update(cx, |inp, cx| inp.set_value(url, window, cx));
            self.ai_args_input
                .update(cx, |inp, cx| inp.set_value(args, window, cx));
            self.ai_env_input
                .update(cx, |inp, cx| inp.set_value(env_str, window, cx));
        }
        cx.notify();
    }

    pub fn launch_appimage(&mut self, item: &AppImageItem, cx: &mut Context<Self>) {
        let mgr = AppImageManager::new(self.config.appimages.clone());
        match mgr.launch(item) {
            Ok(()) => self.status_message = format!("Launched {}", item.display_name),
            Err(err) => self.status_message = format!("Launch failed: {err}"),
        }
        cx.notify();
    }

    pub fn integrate_appimage(&mut self, item: AppImageItem, cx: &mut Context<Self>) {
        let cfg = self.config.appimages.clone();
        let name = item.display_name.clone();
        self.status_message = format!("Integrating {name}…");
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { AppImageManager::new(cfg).integrate(&item) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(dest) => {
                        shell.status_message = format!("Integrated {name} → {}", dest.display());
                        shell.rescan_appimages(cx);
                    }
                    Err(e) => shell.status_message = format!("Integration failed: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn uninstall_appimage(&mut self, item: AppImageItem, cx: &mut Context<Self>) {
        let cfg = self.config.appimages.clone();
        let name = item.display_name.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { AppImageManager::new(cfg).uninstall(&item) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(()) => {
                        shell.selected_appimage_id = None;
                        shell.status_message = format!("Removed {name}");
                        shell.rescan_appimages(cx);
                    }
                    Err(e) => shell.status_message = format!("Remove failed: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn clean_duplicate_appimages(&mut self, cx: &mut Context<Self>) {
        let dups = self.appimage_report.duplicates.clone();
        cx.spawn(async move |this, cx| {
            let removed = cx
                .background_executor()
                .spawn(async move {
                    let mut count = 0usize;
                    let mut bytes = 0u64;
                    for grp in dups {
                        for stale in grp.items.into_iter().skip(1) {
                            if let Ok(meta) = std::fs::metadata(&stale) {
                                bytes += meta.len();
                            }
                            if std::fs::remove_file(&stale).is_ok() {
                                count += 1;
                            }
                        }
                    }
                    (count, bytes)
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.status_message = format!(
                    "Removed {} duplicate(s), freed {}",
                    removed.0,
                    format_bytes(removed.1)
                );
                shell.rescan_appimages(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn check_single_appimage_update(&mut self, item: AppImageItem, cx: &mut Context<Self>) {
        let name = item.display_name.clone();
        let id = item.id.clone();
        self.status_message = format!("Checking zsync metadata for {name}…");
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { check_for_update(&item) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(avail) => {
                        shell.status_message = format!("{name}: {}", avail.summary);
                        shell.appimage_updates.insert(id, avail);
                    }
                    Err(err) => {
                        shell.status_message = format!("{name}: {err}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn apply_appimage_update(
        &mut self,
        item: AppImageItem,
        avail: UpdateAvailability,
        cx: &mut Context<Self>,
    ) {
        let keep_backup = self.config.appimages.keep_rollback_backup;
        let cfg = self.config.appimages.clone();
        let name = item.display_name.clone();
        self.command_drawer.start(format!("Delta update · {name}"));
        self.command_drawer
            .push_line(format!("Method: {}", avail.method.label()));
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let path = item.path.clone();

        cx.spawn(async move |this, cx| {
            let handle = cx.background_executor().spawn(async move {
                apply_update(&path, &avail, keep_backup, |msg, pct| {
                    let _ = tx.send(format!("[{:3.0}%] {msg}", pct * 100.0));
                })
            });

            loop {
                while let Ok(line) = rx.try_recv() {
                    let _ = this.update(cx, |shell, cx| {
                        shell.command_drawer.push_line(line);
                        shell.drawer_scroll.scroll_to_bottom();
                        cx.notify();
                    });
                }
                if handle.is_ready() {
                    break;
                }
                Timer::after(Duration::from_millis(80)).await;
            }

            let result = handle.await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok(stats) => {
                        let saved = stats.total_bytes.saturating_sub(stats.downloaded_bytes);
                        shell.command_drawer.push_line(format!(
                            "Complete ({}) — Downloaded {} of {} (reused {:.1}%, saved {})",
                            stats.method.label(),
                            format_bytes(stats.downloaded_bytes),
                            format_bytes(stats.total_bytes),
                            stats.savings_percent,
                            format_bytes(saved)
                        ));
                        shell.command_drawer.finish(0);
                        shell.drawer_scroll.scroll_to_bottom();

                        let mut mgr = AppImageManager::new(cfg);
                        let mut ov = mgr.store.get(&item.id);
                        ov.rollback_backup = stats.backup_path;
                        ov.last_delta_saved_bytes = Some(saved);
                        ov.last_updated_at =
                            Some(chrono::Local::now().format("%Y-%m-%d %H:%M").to_string());
                        mgr.store.upsert(item.id.clone(), ov);
                        let _ = mgr.store.save();

                        shell.appimage_updates.remove(&item.id);
                        shell.status_message =
                            format!("Updated {name} — saved {} via zsync", format_bytes(saved));
                        shell.rescan_appimages(cx);
                    }
                    Err(e) => {
                        shell.command_drawer.push_line(format!("Error: {e}"));
                        shell.command_drawer.finish(1);
                        shell.status_message = format!("Delta update failed: {e}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn rollback_appimage(&mut self, item: AppImageItem, cx: &mut Context<Self>) {
        let mut mgr = AppImageManager::new(self.config.appimages.clone());
        match mgr.rollback(&item) {
            Ok(()) => {
                self.status_message = format!("Restored previous build of {}", item.display_name);
                self.rescan_appimages(cx);
            }
            Err(e) => self.status_message = format!("Rollback failed: {e}"),
        }
        cx.notify();
    }

    pub fn toggle_appimage_pin(&mut self, item: &AppImageItem, cx: &mut Context<Self>) {
        let mut mgr = AppImageManager::new(self.config.appimages.clone());
        let mut ov = mgr.store.get(&item.id);
        ov.pinned = !ov.pinned;
        mgr.store.upsert(item.id.clone(), ov);
        let _ = mgr.store.save();
        self.rescan_appimages(cx);
    }

    pub fn set_appimage_extract_and_run(
        &mut self,
        item: &AppImageItem,
        val: bool,
        cx: &mut Context<Self>,
    ) {
        let mut mgr = AppImageManager::new(self.config.appimages.clone());
        let mut ov = mgr.store.get(&item.id);
        ov.extract_and_run = val;
        let _ = mgr.apply_overrides(item, ov);
        self.rescan_appimages(cx);
    }

    pub fn set_appimage_sandbox(
        &mut self,
        item: &AppImageItem,
        mode: SandboxMode,
        cx: &mut Context<Self>,
    ) {
        let mut mgr = AppImageManager::new(self.config.appimages.clone());
        let mut ov = mgr.store.get(&item.id);
        ov.sandbox = mode;
        let _ = mgr.apply_overrides(item, ov);
        self.rescan_appimages(cx);
    }

    pub fn save_appimage_inspector_inputs(&mut self, item: AppImageItem, cx: &mut Context<Self>) {
        let update_url = self.ai_update_url_input.read(cx).value().trim().to_string();
        let args_raw = self.ai_args_input.read(cx).value().to_string();
        let env_raw = self.ai_env_input.read(cx).value().to_string();

        let mut mgr = AppImageManager::new(self.config.appimages.clone());
        let mut ov = mgr.store.get(&item.id);
        ov.custom_update_source = if update_url.is_empty() {
            None
        } else {
            Some(update_url)
        };
        ov.extra_args = args_raw.split_whitespace().map(String::from).collect();
        ov.env_vars = env_raw
            .split_whitespace()
            .filter_map(|tok| {
                let (k, v) = tok.split_once('=')?;
                Some((k.to_string(), v.to_string()))
            })
            .collect();

        match mgr.apply_overrides(&item, ov) {
            Ok(()) => {
                self.status_message = format!("Saved launcher settings for {}", item.display_name);
                self.rescan_appimages(cx);
            }
            Err(e) => self.status_message = format!("Save failed: {e}"),
        }
        cx.notify();
    }

    // ---------- Packages & Updates Actions ----------

    pub fn reload_packages(&mut self, cx: &mut Context<Self>) {
        self.packages_loading = true;
        let caps = self.capabilities.clone();
        cx.spawn(async move |this, cx| {
            let (inv, orphans) = smol::unblock(move || {
                    let inv = load_package_inventory(&caps);
                    let orphans = list_arch_orphans(&caps);
                    (inv, orphans)
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.packages = inv;
                shell.packages_loading = false;
                shell.arch_orphans = orphans;
                if shell.selected_pkg_id.is_none()
                    && let Some(first) = shell.packages.packages.iter().find(|p| {
                        let mode_ok = match shell.pkg_filter_mode {
                            PackageFilterMode::GuiApps => p.is_gui_app,
                            PackageFilterMode::ExplicitOnly => p.explicit,
                            PackageFilterMode::AllPackages => true,
                        };
                        mode_ok
                            && shell
                                .pkg_source_filter
                                .is_none_or(|src| p.source == src)
                    })
                {
                    let id = first.id.clone();
                    shell.select_package(&id, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_package(&mut self, id: &str, cx: &mut Context<Self>) {
        self.selected_pkg_id = Some(id.to_string());
        self.selected_flatpak_report = None;
        if let Some(pkg) = self.packages.packages.iter().find(|p| p.id == id).cloned()
            && pkg.source == PackageSource::Flatpak
        {
            self.reload_flatpak_permissions(pkg.name, cx);
        }
        cx.notify();
    }

    pub fn reload_flatpak_permissions(&mut self, app_id: String, cx: &mut Context<Self>) {
        let target_id = app_id.clone();
        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move { load_flatpak_permissions(&app_id) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                let still_selected = shell
                    .selected_pkg_id
                    .as_ref()
                    .and_then(|sid| shell.packages.packages.iter().find(|p| &p.id == sid))
                    .is_some_and(|p| p.name == target_id);
                if still_selected {
                    shell.selected_flatpak_report = Some(report);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn toggle_flatpak_permission(
        &mut self,
        app_id: String,
        key: FlatpakPermKey,
        enable: bool,
        cx: &mut Context<Self>,
    ) {
        // Optimistic immediate toggle for instant UI responsiveness
        if let Some(rep) = self
            .selected_flatpak_report
            .as_mut()
            .filter(|r| r.app_id == app_id)
            && let Some(slot) = rep.items.iter_mut().find(|i| i.key == key)
        {
            slot.enabled = enable;
            slot.overridden = true;
            rep.has_any_user_overrides = true;
            rep.modified_count = rep.items.iter().filter(|i| i.overridden).count();
        }
        self.status_message = format!(
            "Updating {} for {app_id}…",
            key.label().to_lowercase()
        );
        cx.notify();

        let aid = app_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { set_flatpak_permission(&aid, key, enable) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.reload_flatpak_permissions(app_id, cx);
                    }
                    Err(e) => {
                        shell.status_message = format!("Flatpak override failed: {e}");
                        shell.reload_flatpak_permissions(app_id, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn reset_flatpak_app_overrides(&mut self, app_id: String, cx: &mut Context<Self>) {
        self.status_message = format!("Resetting permissions for {app_id}…");
        cx.notify();
        let aid = app_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { reset_flatpak_overrides(&aid) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.reload_flatpak_permissions(app_id, cx);
                    }
                    Err(e) => shell.status_message = format!("Reset failed: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn check_veyra_self_update(&mut self, cx: &mut Context<Self>) {
        if self.veyra_update_checking {
            return;
        }
        self.veyra_update_checking = true;
        self.veyra_update_error = None;
        cx.notify();

        let current = env!("CARGO_PKG_VERSION").to_string();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { check_veyra_release(&current).map_err(|e| e.to_string()) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.veyra_update_checking = false;
                match res {
                    Ok(st) => {
                        if let VeyraUpdateStatus::UpdateAvailable { ref release, .. } = st {
                            shell.status_message = format!("Veyra {} is available", release.tag);
                        }
                        shell.veyra_update_status = Some(st);
                        shell.veyra_update_error = None;
                    }
                    Err(e) => {
                        shell.veyra_update_error = Some(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn install_veyra_self_update(
        &mut self,
        release: VeyraReleaseInfo,
        cx: &mut Context<Self>,
    ) {
        if self.veyra_update_installing {
            return;
        }
        let target_exe = match &self.veyra_update_target {
            SelfUpdateTarget::UserWritable(p) => p.clone(),
            SelfUpdateTarget::SystemManaged(p) => {
                self.status_message = format!(
                    "Veyra at {} is managed by your system package manager",
                    p.display()
                );
                cx.notify();
                return;
            }
        };

        let tag = release.tag.clone();
        self.veyra_update_installing = true;
        self.command_drawer.start(format!("Update Veyra · {tag}"));
        self.status_message = format!("Downloading Veyra {tag}…");
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<String>();

        cx.spawn(async move |this, cx| {
            let handle = cx.background_executor().spawn(async move {
                download_and_install_veyra_update(&release, &target_exe, |line| {
                    let _ = tx.send(line);
                })
                .map_err(|e| e.to_string())
            });

            loop {
                while let Ok(line) = rx.try_recv() {
                    let _ = this.update(cx, |shell, cx| {
                        shell.command_drawer.push_line(line);
                        shell.drawer_scroll.scroll_to_bottom();
                        cx.notify();
                    });
                }
                if handle.is_ready() {
                    break;
                }
                Timer::after(Duration::from_millis(60)).await;
            }

            let res = handle.await;
            let _ = this.update(cx, |shell, cx| {
                shell.veyra_update_installing = false;
                match res {
                    Ok(_) => {
                        shell.command_drawer.finish(0);
                        shell.drawer_scroll.scroll_to_bottom();
                        shell.veyra_update_installed_tag = Some(tag.clone());
                        shell.status_message =
                            format!("Updated to Veyra {tag} — restart to launch");
                    }
                    Err(e) => {
                        shell.command_drawer.push_line(format!("Error: {e}"));
                        shell.command_drawer.finish(1);
                        shell.status_message = format!("Self-update failed: {e}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn restart_veyra(&mut self, cx: &mut Context<Self>) {
        let exe = match &self.veyra_update_target {
            SelfUpdateTarget::UserWritable(p) | SelfUpdateTarget::SystemManaged(p) => p.clone(),
        };
        match spawn_detached(&exe.to_string_lossy(), &[], &[]) {
            Ok(()) => cx.quit(),
            Err(e) => {
                self.status_message = format!("Could not restart Veyra: {e}");
                cx.notify();
            }
        }
    }

    pub fn launch_installed_package(&mut self, pkg: &InstalledPackage, cx: &mut Context<Self>) {
        if let Some(exec) = &pkg.exec_cmd {
            let parts: Vec<String> = exec
                .split_whitespace()
                .filter(|t| !t.starts_with('%'))
                .map(|s| s.trim_matches('"').to_string())
                .collect();
            if let Some((bin, args)) = parts.split_first() {
                match spawn_detached(bin, args, &[]) {
                    Ok(()) => self.status_message = format!("Launched {}", pkg.display_name),
                    Err(e) => self.status_message = format!("Launch failed: {e}"),
                }
            }
        }
        cx.notify();
    }

    pub fn trigger_check_updates(&mut self, cx: &mut Context<Self>) {
        if self.checking_updates {
            return;
        }
        self.checking_updates = true;
        self.status_message = "Checking updates…".to_string();
        self.check_veyra_self_update(cx);
        cx.notify();

        let caps = self.capabilities.clone();
        cx.spawn(async move |this, cx| {
            let updates = smol::unblock(move || check_all_updates(&caps))
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.checking_updates = false;
                shell.updates_checked = true;
                let count = updates.len();
                shell.pending_updates = updates;
                shell.visible_updates = 48;
                shell.status_message = if count == 0 {
                    "Up to date".to_string()
                } else {
                    format!("{count} update(s) available")
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_upgrade_action(&mut self, action: UpgradeAction, cx: &mut Context<Self>) {
        self.command_drawer.start(action.title.clone());
        let cmd_preview = format!(
            "$ {}{} {}",
            if action.privileged { "pkexec " } else { "" },
            action.program,
            action.args.join(" ")
        );
        self.command_drawer.push_line(cmd_preview);
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let prog = action.program;
        let args = action.args;
        let priv_flag = action.privileged;

        cx.spawn(async move |this, cx| {
            let handle = cx.background_executor().spawn(async move {
                run_streaming(&prog, &args, priv_flag, |line| {
                    let _ = tx.send(line);
                })
            });

            loop {
                while let Ok(line) = rx.try_recv() {
                    let _ = this.update(cx, |shell, cx| {
                        shell.command_drawer.push_line(line);
                        shell.drawer_scroll.scroll_to_bottom();
                        cx.notify();
                    });
                }
                if handle.is_ready() {
                    break;
                }
                Timer::after(Duration::from_millis(60)).await;
            }

            let res = handle.await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(code) => {
                        shell.command_drawer.finish(code);
                        shell.status_message = if code == 0 {
                            "Operation finished".to_string()
                        } else {
                            format!("Exited with status {code}")
                        };
                        shell.reload_packages(cx);
                        shell.trigger_check_updates(cx);
                    }
                    Err(e) => {
                        shell.command_drawer.push_line(format!("Error: {e}"));
                        shell.command_drawer.finish(1);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn remove_arch_orphans(&mut self, cx: &mut Context<Self>) {
        if self.arch_orphans.is_empty() {
            return;
        }
        let mut args = vec!["-Rns".into(), "--noconfirm".into()];
        args.extend(self.arch_orphans.clone());
        self.run_upgrade_action(
            UpgradeAction {
                title: "Remove orphaned Arch packages".into(),
                program: "pacman".into(),
                args,
                privileged: true,
            },
            cx,
        );
    }

    // ---------- Discover App Store Actions ----------

    pub fn refresh_discover(&mut self, force_refresh: bool, cx: &mut Context<Self>) {
        self.store_search_epoch = self.store_search_epoch.wrapping_add(1);
        let epoch = self.store_search_epoch;
        let query = self.store_search.read(cx).value().trim().to_string();
        let category = self.store_category;
        let source_filter = self.store_source_filter;
        let caps = self.capabilities.clone();

        self.store_loading = true;
        self.store_error = None;
        self.status_message = if query.is_empty() {
            format!("Loading {} apps…", category.label())
        } else {
            format!("Searching repositories for \"{query}\"…")
        };
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = smol::unblock(move || {
                    if query.is_empty() {
                        fetch_store_browse(category, source_filter, &caps, force_refresh)
                    } else {
                        search_store(&query, source_filter, &caps)
                    }
                    .map_err(|e| e.to_string())
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                if shell.store_search_epoch != epoch {
                    return;
                }
                shell.store_loading = false;
                match res {
                    Ok(apps) => {
                        let count = apps.len();
                        let missing_icons: Vec<(String, String, String)> = apps
                            .iter()
                            .filter(|a| a.icon_path.is_none() && a.icon_url.is_some())
                            .take(24)
                            .filter_map(|a| {
                                Some((a.id.clone(), a.pkg_name.clone(), a.icon_url.clone()?))
                            })
                            .collect();

                        shell.store_apps = apps;
                        shell.store_error = None;
                        shell.status_message = format!("Loaded {count} apps in Discover");

                        let still_valid = shell
                            .selected_store_app_id
                            .as_ref()
                            .is_some_and(|id| shell.store_apps.iter().any(|a| &a.id == id));
                        if !still_valid {
                            if let Some(first_id) =
                                shell.store_apps.first().map(|a| a.id.clone())
                            {
                                shell.select_store_app(first_id, cx);
                            } else {
                                shell.selected_store_app_id = None;
                            }
                        }

                        if !missing_icons.is_empty() {
                            shell.cache_missing_store_icons(missing_icons, epoch, cx);
                        }
                    }
                    Err(err) => {
                        shell.store_error = Some(err.clone());
                        shell.status_message = format!("Discover failed: {err}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn cache_missing_store_icons(
        &mut self,
        missing: Vec<(String, String, String)>,
        epoch: u64,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let resolved: Vec<(String, std::path::PathBuf)> = cx
                .background_executor()
                .spawn(async move {
                    let mut out = Vec::new();
                    for (id, pkg_name, url) in missing {
                        if let Some(path) = cache_store_icon(&pkg_name, &url) {
                            out.push((id, path));
                        }
                    }
                    out
                })
                .await;

            if resolved.is_empty() {
                return;
            }
            let _ = this.update(cx, |shell, cx| {
                if shell.store_search_epoch != epoch {
                    return;
                }
                for (id, path) in resolved {
                    if let Some(app) = shell.store_apps.iter_mut().find(|a| a.id == id) {
                        app.icon_path = Some(path);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_store_app(&mut self, id: String, cx: &mut Context<Self>) {
        self.selected_store_app_id = Some(id.clone());
        let Some(app) = self.store_apps.iter().find(|a| a.id == id).cloned() else {
            cx.notify();
            return;
        };
        if !app.details_loaded {
            let epoch = self.store_search_epoch;
            cx.spawn(async move |this, cx| {
                let enriched = cx
                    .background_executor()
                    .spawn(async move { inspect_store_app(&app) })
                    .await;
                let _ = this.update(cx, |shell, cx| {
                    if shell.store_search_epoch != epoch {
                        return;
                    }
                    if let Some(slot) = shell.store_apps.iter_mut().find(|a| a.id == id) {
                        let keep_icon = slot.icon_path.clone();
                        *slot = enriched;
                        if slot.icon_path.is_none() {
                            slot.icon_path = keep_icon;
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    pub fn set_store_category(&mut self, category: StoreCategory, cx: &mut Context<Self>) {
        self.store_category = category;
        self.store_list_scroll
            .scroll_to_item(0, ScrollStrategy::Top);
        self.refresh_discover(false, cx);
    }

    pub fn set_store_source_filter(&mut self, src: StoreSourceFilter, cx: &mut Context<Self>) {
        self.store_source_filter = src;
        self.store_list_scroll
            .scroll_to_item(0, ScrollStrategy::Top);
        self.refresh_discover(false, cx);
    }

    pub fn clear_store_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.store_search
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        self.store_list_scroll
            .scroll_to_item(0, ScrollStrategy::Top);
        self.refresh_discover(false, cx);
    }

    pub fn open_discover_with_query(
        &mut self,
        query: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_section = NavSection::Discover;
        self.store_source_filter = StoreSourceFilter::All;
        self.store_search
            .update(cx, |inp, cx| inp.set_value(query, window, cx));
        self.store_list_scroll
            .scroll_to_item(0, ScrollStrategy::Top);
        self.refresh_discover(false, cx);
    }

    // ---------- Monitor, Services, Connectivity, Devices, Cleaner ----------

    pub fn signal_process(&mut self, pid: u32, name: &str, force: bool, cx: &mut Context<Self>) {
        let res = if force {
            kill_process(pid)
        } else {
            terminate_process(pid)
        };
        self.status_message = match res {
            Ok(()) => format!(
                "Sent {} to {name} ({pid})",
                if force { "SIGKILL" } else { "SIGTERM" }
            ),
            Err(e) => format!("Signal failed: {e}"),
        };
        cx.notify();
    }

    pub fn reload_services(&mut self, cx: &mut Context<Self>) {
        if !self.loading_sections.insert(NavSection::Services) { return; }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (sys, usr) = smol::unblock(move || {
                    (
                        list_systemd_units(ServiceScope::System),
                        list_systemd_units(ServiceScope::User),
                    )
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.loading_sections.remove(&NavSection::Services);
                shell.loaded_sections.insert(NavSection::Services);
                shell.system_units = sys;
                shell.user_units = usr;
                if shell.selected_unit_name.is_none()
                    && let Some(first) = shell.system_units.first()
                {
                    let name = first.name.clone();
                    let scope = first.scope;
                    shell.select_systemd_unit(name, scope, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_systemd_unit(
        &mut self,
        name: String,
        scope: ServiceScope,
        cx: &mut Context<Self>,
    ) {
        self.selected_unit_name = Some(name.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let logs = cx
                .background_executor()
                .spawn(async move { fetch_unit_logs(&name, scope, 35) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.selected_unit_logs = logs;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_systemd_action(
        &mut self,
        name: &str,
        scope: ServiceScope,
        action: &str,
        cx: &mut Context<Self>,
    ) {
        let uname = name.to_string();
        let act = action.to_string();
        self.status_message = format!("systemctl {act} {uname}…");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { control_unit(&uname, scope, &act) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.status_message = match res {
                    Ok(msg) => {
                        shell.reload_services(cx);
                        msg
                    }
                    Err(e) => format!("{e}"),
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub fn reload_connectivity(&mut self, cx: &mut Context<Self>) {
        self.loading_sections.insert(NavSection::Connectivity);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (net, bt, fw, saved) = smol::unblock(move || {
                    (
                        load_network_snapshot(),
                        load_bluetooth_snapshot(),
                        load_firewall_snapshot(),
                        load_saved_wifi_profiles(),
                    )
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.loading_sections.remove(&NavSection::Connectivity);
                shell.loaded_sections.insert(NavSection::Connectivity);
                shell.network = net;
                shell.bluetooth = bt;
                shell.firewall = fw;
                shell.saved_wifi = saved;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_firewall(
        &mut self,
        backend: FirewallBackend,
        enable: bool,
        cx: &mut Context<Self>,
    ) {
        self.status_message = format!(
            "{} {}…",
            if enable { "Enabling" } else { "Disabling" },
            backend.label()
        );
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { set_firewall_enabled(backend, enable) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.reload_connectivity(cx);
                    }
                    Err(e) => shell.status_message = format!("Firewall error: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_wifi_autoconnect(
        &mut self,
        name: String,
        autoconnect: bool,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { set_wifi_autoconnect(&name, autoconnect) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.reload_connectivity(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn copy_wifi_password(&mut self, name: String, cx: &mut Context<Self>) {
        let label = name.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { read_saved_wifi_password(&name) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(psk) => {
                        cx.write_to_clipboard(ClipboardItem::new_string(psk));
                        shell.status_message =
                            format!("Copied saved password for \"{label}\" to clipboard");
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn forget_wifi_profile(&mut self, name: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { forget_saved_wifi(&name) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.reload_connectivity(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_wifi(&mut self, cx: &mut Context<Self>) {
        let next = !self.network.wifi_enabled;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { wifi_set_enabled(next) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(()) => {
                        shell.status_message =
                            format!("Wi-Fi turned {}", if next { "on" } else { "off" });
                        shell.reload_connectivity(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn connect_wifi(&mut self, ssid: String, cx: &mut Context<Self>) {
        self.status_message = format!("Connecting to {ssid}…");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { wifi_connect(&ssid) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(()) => {
                        shell.status_message = "Connected to Wi-Fi".to_string();
                        shell.reload_connectivity(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_bluetooth(&mut self, cx: &mut Context<Self>) {
        let next = !self.bluetooth.powered;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { bluetooth_set_power(next) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(()) => {
                        shell.status_message =
                            format!("Bluetooth turned {}", if next { "on" } else { "off" });
                        shell.reload_connectivity(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_bluetooth_device(&mut self, mac: String, connect: bool, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    if connect {
                        bluetooth_connect(&mac)
                    } else {
                        bluetooth_disconnect(&mac)
                    }
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(()) => {
                        shell.status_message = if connect {
                            "Bluetooth device connected".into()
                        } else {
                            "Bluetooth device disconnected".into()
                        };
                        shell.reload_connectivity(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn reload_devices(&mut self, cx: &mut Context<Self>) {
        self.loading_sections.insert(NavSection::DevicesPower);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let dev = smol::unblock(load_devices_snapshot)
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.loading_sections.remove(&NavSection::DevicesPower);
                shell.loaded_sections.insert(NavSection::DevicesPower);
                shell.last_applied_volume = dev.audio.volume_percent;
                if let Some(br) = dev.brightness_percent {
                    shell.last_applied_brightness = br;
                }
                shell.devices = dev;
                shell.pending_slider_sync = true;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_audio_mute(&mut self, cx: &mut Context<Self>) {
        let _ = toggle_volume_mute();
        self.reload_devices(cx);
    }

    pub fn toggle_mic_mute(&mut self, cx: &mut Context<Self>) {
        let _ = toggle_mic_mute();
        self.reload_devices(cx);
    }

    pub fn set_volume(&mut self, pct: u8, cx: &mut Context<Self>) {
        let _ = set_volume_percent(pct);
        self.reload_devices(cx);
    }

    pub fn select_audio_sink(&mut self, sink_id: String, cx: &mut Context<Self>) {
        let _ = set_default_audio_sink(&sink_id);
        self.reload_devices(cx);
    }

    pub fn set_brightness(&mut self, pct: u8, cx: &mut Context<Self>) {
        let _ = set_brightness_percent(pct);
        self.reload_devices(cx);
    }

    pub fn set_power_profile(&mut self, prof: PowerProfile, cx: &mut Context<Self>) {
        match set_power_profile(prof) {
            Ok(()) => {
                self.status_message = format!("Power profile: {}", prof.label());
                self.reload_devices(cx);
            }
            Err(e) => self.status_message = format!("{e}"),
        }
        cx.notify();
    }

    pub fn reload_cleaner(&mut self, cx: &mut Context<Self>) {
        let caps = self.capabilities.clone();
        cx.spawn(async move |this, cx| {
            let targets = smol::unblock(move || scan_cleanup_targets(&caps))
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.cleanup_targets = targets;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn reload_storage_hw(&mut self, cx: &mut Context<Self>) {
        if !self.loading_sections.insert(NavSection::StorageCleaner) { return; }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let hw = smol::unblock(load_storage_hardware_snapshot)
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.loading_sections.remove(&NavSection::StorageCleaner);
                shell.loaded_sections.insert(NavSection::StorageCleaner);
                shell.storage_hw = hw;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn scan_disk_usage_path(
        &mut self,
        root: PathBuf,
        force_rescan: bool,
        cx: &mut Context<Self>,
    ) {
        // Cancel any previously running scan immediately
        self.disk_usage_cancel.store(true, Ordering::Relaxed);
        self.disk_usage_root = root.clone();
        self.disk_usage_error = None;

        if !force_rescan
            && let Some(cached) = self.disk_usage_cache.get(&root).cloned()
        {
            self.disk_usage = Some(cached);
            self.disk_usage_loading = false;
            self.disk_usage_progress = None;
            cx.notify();
            return;
        }

        let cancel = Arc::new(AtomicBool::new(false));
        self.disk_usage_cancel = cancel.clone();
        self.disk_usage_loading = true;
        self.disk_usage_progress = None;
        self.disk_usage_epoch = self.disk_usage_epoch.wrapping_add(1);
        let epoch = self.disk_usage_epoch;
        cx.notify();

        let latest_snap: Arc<Mutex<Option<(DiskUsageReport, usize, usize)>>> =
            Arc::new(Mutex::new(None));
        let done_flag = Arc::new(AtomicBool::new(false));

        let snap_writer = latest_snap.clone();
        let done_writer = done_flag.clone();
        let scan_root = root.clone();

        // Spawn live progress poller on UI executor
        let snap_reader = latest_snap.clone();
        let done_reader = done_flag.clone();
        cx.spawn(async move |this, cx| {
            while !done_reader.load(Ordering::Relaxed) {
                Timer::after(Duration::from_millis(160)).await;
                let update = snap_reader.lock().unwrap().take();
                if let Some((report, done_n, total_n)) = update {
                    let ok = this.update(cx, |shell, cx| {
                        if shell.disk_usage_epoch != epoch {
                            return;
                        }
                        shell.disk_usage = Some(report);
                        shell.disk_usage_progress = Some((done_n, total_n));
                        cx.notify();
                    });
                    if ok.is_err() {
                        break;
                    }
                }
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let out = scan_disk_usage_streaming(&scan_root, cancel, move |rep, done_n, total_n| {
                        *snap_writer.lock().unwrap() = Some((rep, done_n, total_n));
                    });
                    done_writer.store(true, Ordering::Relaxed);
                    out
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if shell.disk_usage_epoch != epoch {
                    return;
                }
                shell.disk_usage_loading = false;
                shell.disk_usage_progress = None;
                match res {
                    Ok(report) => {
                        shell.disk_usage_cache.insert(root.clone(), report.clone());
                        shell.disk_usage_cache.insert(report.root.clone(), report.clone());
                        shell.disk_usage = Some(report);
                        shell.disk_usage_error = None;
                    }
                    Err(e) => {
                        shell.disk_usage_error = Some(e.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trash_disk_item(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.status_message = format!(
            "Moving {} to Trash…",
            path.file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string())
        );
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { move_path_to_trash(&path) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.disk_usage_cache.clear();
                        let root = shell.disk_usage_root.clone();
                        shell.scan_disk_usage_path(root, true, cx);
                        shell.reload_cleaner(cx);
                    }
                    Err(e) => {
                        shell.status_message = format!("{e}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn reload_default_apps(&mut self, cx: &mut Context<Self>) {
        self.default_apps_loading = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let snap = cx
                .background_executor()
                .spawn(async move { load_default_apps_snapshot() })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.default_apps = snap;
                shell.default_apps_loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn apply_default_app(
        &mut self,
        category: DefaultAppCategory,
        desktop_id: String,
        display_name: String,
        cx: &mut Context<Self>,
    ) {
        self.expanded_default_cat = None;
        self.status_message = format!("Setting {} default to {display_name}…", category.label());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { set_default_app(category, &desktop_id) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(_) => {
                        shell.status_message =
                            format!("{} default set to {display_name}", category.label());
                        shell.reload_default_apps(cx);
                    }
                    Err(e) => {
                        shell.status_message = format!("{e}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn mount_partition(&mut self, dev_path: String, cx: &mut Context<Self>) {
        self.status_message = format!("Mounting {dev_path}…");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { mount_block_device(&dev_path) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.reload_storage_hw(cx);
                    }
                    Err(e) => shell.status_message = format!("Mount failed: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn unmount_partition(&mut self, dev_path: String, cx: &mut Context<Self>) {
        self.status_message = format!("Unmounting {dev_path}…");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { unmount_block_device(&dev_path) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.reload_storage_hw(cx);
                    }
                    Err(e) => shell.status_message = format!("Unmount failed: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn eject_disk(&mut self, disk: BlockDisk, cx: &mut Context<Self>) {
        self.status_message = format!("Safely ejecting {}…", disk.model);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { eject_removable_disk(&disk) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.reload_storage_hw(cx);
                    }
                    Err(e) => shell.status_message = format!("Eject failed: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn create_snapshot(
        &mut self,
        backend: SnapshotBackend,
        note: String,
        cx: &mut Context<Self>,
    ) {
        self.status_message = format!("Creating {} snapshot…", backend.label());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { create_system_snapshot(backend, &note) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.reload_storage_hw(cx);
                    }
                    Err(e) => shell.status_message = format!("Snapshot failed: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn reload_sys_control(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let sc = smol::unblock(load_system_control_snapshot)
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.distro.hostname = sc.hostname.clone();
                shell.sys_control = sc;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn apply_ntp(&mut self, enable: bool, cx: &mut Context<Self>) {
        self.status_message = "Updating NTP synchronization…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { set_ntp_enabled(enable) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.reload_sys_control(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn apply_timezone(&mut self, tz: String, cx: &mut Context<Self>) {
        self.status_message = format!("Setting timezone to {tz}…");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { set_system_timezone(&tz) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.reload_sys_control(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn apply_hostname(&mut self, name: String, cx: &mut Context<Self>) {
        self.status_message = format!("Renaming device to {name}…");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { set_system_hostname(&name) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.reload_sys_control(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn switch_keyboard_layout(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { switch_next_keyboard_layout() })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.status_message = msg;
                        shell.reload_sys_control(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_cleanup(&mut self, target: CleanupTarget, cx: &mut Context<Self>) {
        let title = target.title.clone();
        self.status_message = format!("Cleaning {title}…");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { execute_cleanup(&target) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.status_message = match res {
                    Ok(msg) => {
                        shell.reload_cleaner(cx);
                        msg
                    }
                    Err(e) => format!("Cleanup error: {e}"),
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_folder(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        let target = path.to_string_lossy().to_string();
        match spawn_detached("xdg-open", &[target], &[]) {
            Ok(()) => self.status_message = format!("Opened {}", path.display()),
            Err(e) => self.status_message = format!("Could not open folder: {e}"),
        }
        cx.notify();
    }

    pub fn open_external_url(&mut self, url: &str, cx: &mut Context<Self>) {
        match spawn_detached("xdg-open", &[url.to_string()], &[]) {
            Ok(()) => self.status_message = format!("Opened {url}"),
            Err(e) => self.status_message = format!("Could not open link: {e}"),
        }
        cx.notify();
    }

    // ---------- Fonts Hub Actions ----------

    pub fn reload_fonts(&mut self, cx: &mut Context<Self>) {
        if self.font_inventory.families.is_empty() {
            self.fonts_loading = true;
        }
        cx.spawn(async move |this, cx| {
            let (inv, sys_fonts) = smol::unblock(move || { (load_installed_fonts(), discover_system_fonts()) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.font_inventory = inv;
                shell.fonts_loading = false;
                shell.system_fonts = sys_fonts;

                let sel_still_exists = shell
                    .selected_installed_font
                    .as_ref()
                    .is_some_and(|id| shell.font_inventory.families.iter().any(|f| &f.id == id));
                if !sel_still_exists {
                    let preferred = shell
                        .font_inventory
                        .families
                        .iter()
                        .find(|f| {
                            f.source != FontSource::Disabled
                                && f.family.eq_ignore_ascii_case(&shell.resolved_ui_font)
                        })
                        .or_else(|| {
                            shell
                                .font_inventory
                                .families
                                .iter()
                                .find(|f| f.source != FontSource::Disabled)
                        });
                    shell.selected_installed_font = preferred.map(|f| f.id.clone());
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn refresh_fonts_tab(&mut self, cx: &mut Context<Self>) {
        match self.font_hub_tab {
            FontHubTab::Defaults => self.load_language_fonts(cx),
            FontHubTab::Installed => {
                self.status_message = "Rebuilding Fontconfig cache…".into();
                cx.notify();
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .spawn(async move { refresh_font_cache() })
                        .await;
                    let _ = this.update(cx, |shell, cx| {
                        shell.status_message = "Font cache refreshed".into();
                        shell.reload_fonts(cx);
                    });
                })
                .detach();
            }
            FontHubTab::Google => self.load_google_catalog(true, cx),
            FontHubTab::NerdFonts => self.reload_fonts(cx),
        }
    }

    pub fn set_font_hub_tab(&mut self, tab: FontHubTab, cx: &mut Context<Self>) {
        self.font_hub_tab = tab;
        match tab {
            FontHubTab::Defaults => self.load_language_fonts(cx),
            FontHubTab::Installed => {
                if self.font_inventory.families.is_empty() && !self.fonts_loading {
                    self.reload_fonts(cx);
                }
            }
            FontHubTab::Google => {
                if self.google_fonts.is_empty() && !self.google_fonts_loading {
                    self.load_google_catalog(false, cx);
                } else if let Some(first_id) = self.first_matching_google_id() {
                    let cur_is_google = self
                        .selected_remote_font
                        .as_deref()
                        .is_some_and(|id| id.starts_with("google:"));
                    if !cur_is_google {
                        self.select_remote_font(first_id, cx);
                    }
                }
            }
            FontHubTab::NerdFonts => {
                let cur_is_nerd = self
                    .selected_remote_font
                    .as_deref()
                    .is_some_and(|id| id.starts_with("nerd:"));
                if !cur_is_nerd
                    && let Some(first) = self.nerd_fonts.first()
                {
                    self.selected_remote_font = Some(first.id.clone());
                }
            }
        }
        cx.notify();
    }

    fn first_matching_google_id(&self) -> Option<String> {
        self.google_fonts
            .iter()
            .find(|entry| match self.google_font_category {
                GoogleFontCategory::Popular => true,
                GoogleFontCategory::Sans => entry.category.eq_ignore_ascii_case("Sans Serif"),
                GoogleFontCategory::Serif => entry.category.eq_ignore_ascii_case("Serif"),
                GoogleFontCategory::Mono => entry.category.eq_ignore_ascii_case("Monospace"),
                GoogleFontCategory::Display => {
                    entry.category.eq_ignore_ascii_case("Display")
                        || entry.category.eq_ignore_ascii_case("Handwriting")
                }
                GoogleFontCategory::PersianArabic => entry.supports_persian_arabic(),
            })
            .map(|e| e.id.clone())
    }

    pub fn load_google_catalog(&mut self, force_refresh: bool, cx: &mut Context<Self>) {
        if self.google_fonts_loading {
            return;
        }
        self.google_fonts_loading = true;
        self.google_fonts_error = None;
        self.status_message = "Loading Google Fonts catalog…".into();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = smol::unblock(move || fetch_google_fonts_catalog(force_refresh))
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.google_fonts_loading = false;
                match res {
                    Ok(entries) => {
                        let count = entries.len();
                        shell.google_fonts = entries;
                        shell.google_fonts_error = None;
                        shell.status_message = format!("Loaded {count} Google Fonts");
                        if shell.font_hub_tab == FontHubTab::Google {
                            let env_target = std::env::var("VEYRA_FONT_SELECT")
                                .ok()
                                .and_then(|wanted| {
                                    shell
                                        .google_fonts
                                        .iter()
                                        .find(|e| e.family.eq_ignore_ascii_case(&wanted))
                                        .map(|e| e.id.clone())
                                });
                            if let Some(target_id) =
                                env_target.or_else(|| shell.first_matching_google_id())
                            {
                                let valid = shell.selected_remote_font.as_ref().is_some_and(|id| {
                                    shell.google_fonts.iter().any(|e| &e.id == id)
                                });
                                if !valid {
                                    shell.select_remote_font(target_id, cx);
                                }
                            }
                        }
                    }
                    Err(err) => {
                        shell.google_fonts_error = Some(err.to_string());
                        shell.status_message = format!("Google Fonts sync failed: {err}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn set_google_font_category(
        &mut self,
        cat: GoogleFontCategory,
        cx: &mut Context<Self>,
    ) {
        self.google_font_category = cat;
        self.google_fonts_scroll
            .scroll_to_item(0, ScrollStrategy::Top);
        if cat == GoogleFontCategory::PersianArabic {
            self.font_preview_preset = SpecimenPreset::Persian;
        } else if cat == GoogleFontCategory::Mono {
            self.font_preview_preset = SpecimenPreset::Code;
        } else if self.font_preview_preset == SpecimenPreset::Persian {
            self.font_preview_preset = SpecimenPreset::Latin;
        }
        if let Some(first_id) = self.first_matching_google_id() {
            self.select_remote_font(first_id, cx);
        } else {
            cx.notify();
        }
    }

    pub fn select_remote_font(&mut self, id: String, cx: &mut Context<Self>) {
        self.selected_remote_font = Some(id.clone());
        if let Some(entry) = self.google_fonts.iter().find(|e| e.id == id).cloned()
            && !entry.is_installed_in(&self.font_inventory)
            && !self.loaded_preview_families.contains(&entry.family)
        {
            self.load_google_preview_for(entry, cx);
        }
        cx.notify();
    }

    pub fn load_google_preview_for(&mut self, entry: RemoteFontEntry, cx: &mut Context<Self>) {
        if entry.provider != RemoteFontProvider::GoogleFonts {
            return;
        }
        if self.loaded_preview_families.contains(&entry.family) {
            return;
        }
        let family = entry.family.clone();
        self.loading_preview_family = Some(family.clone());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let path = fetch_google_font_preview(&entry).map_err(|e| e.to_string())?;
                    std::fs::read(&path).map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if shell.loading_preview_family.as_deref() == Some(family.as_str()) {
                    shell.loading_preview_family = None;
                }
                if let Ok(bytes) = res
                    && cx.text_system().add_fonts(vec![Cow::Owned(bytes)]).is_ok()
                {
                    shell.loaded_preview_families.insert(family);
                    cx.refresh_windows();
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn install_remote_font(&mut self, entry: RemoteFontEntry, cx: &mut Context<Self>) {
        if self.installing_font_id.is_some() {
            return;
        }
        let entry_id = entry.id.clone();
        let family = entry.family.clone();
        self.installing_font_id = Some(entry_id);
        self.command_drawer.start(format!("Install font · {family}"));
        self.status_message = format!("Downloading {family}…");
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<String>();

        cx.spawn(async move |this, cx| {
            let handle = cx.background_executor().spawn(async move {
                let paths = match entry.provider {
                    RemoteFontProvider::GoogleFonts => install_google_font(&entry, |line| {
                        let _ = tx.send(line);
                    }),
                    RemoteFontProvider::NerdFonts => install_nerd_font(&entry, |line| {
                        let _ = tx.send(line);
                    }),
                }
                .map_err(|e| e.to_string())?;
                let font_blobs = read_font_bytes_for_live_registration(&paths);
                Ok::<_, String>((paths.len(), font_blobs))
            });

            loop {
                while let Ok(line) = rx.try_recv() {
                    let _ = this.update(cx, |shell, cx| {
                        shell.command_drawer.push_line(line);
                        shell.drawer_scroll.scroll_to_bottom();
                        cx.notify();
                    });
                }
                if handle.is_ready() {
                    break;
                }
                Timer::after(Duration::from_millis(80)).await;
            }

            let res = handle.await;
            let _ = this.update(cx, |shell, cx| {
                shell.installing_font_id = None;
                match res {
                    Ok((count, blobs)) => {
                        if !blobs.is_empty() {
                            let _ = cx.text_system().add_fonts(blobs);
                        }
                        shell.loaded_preview_families.insert(family.clone());
                        shell.command_drawer.finish(0);
                        shell.status_message = format!("Installed {family} ({count} files)");
                        shell.reload_fonts(cx);
                        cx.refresh_windows();
                    }
                    Err(e) => {
                        shell.command_drawer.push_line(format!("Error: {e}"));
                        shell.command_drawer.finish(1);
                        shell.status_message = format!("Font install failed: {e}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn import_local_fonts(&mut self, cx: &mut Context<Self>) {
        self.status_message = "Select font files or archives to import…".into();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let picked = pick_local_font_files();
                    if picked.is_empty() {
                        return Ok::<_, String>(None);
                    }
                    let installed =
                        install_local_font_paths(&picked).map_err(|e| e.to_string())?;
                    let blobs = read_font_bytes_for_live_registration(&installed);
                    Ok(Some((installed.len(), blobs)))
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(Some((count, blobs))) => {
                        if !blobs.is_empty() {
                            let _ = cx.text_system().add_fonts(blobs);
                        }
                        shell.status_message =
                            format!("Imported {count} font file(s) into user library");
                        shell.font_hub_tab = FontHubTab::Installed;
                        shell.installed_font_filter = InstalledFontFilter::User;
                        shell.reload_fonts(cx);
                        cx.refresh_windows();
                    }
                    Ok(None) => {
                        shell.status_message = "Ready".into();
                    }
                    Err(e) => {
                        shell.status_message = format!("Font import failed: {e}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_user_font_enabled(
        &mut self,
        family: FontFamilyInfo,
        enable: bool,
        cx: &mut Context<Self>,
    ) {
        let name = family.family.clone();
        self.status_message = format!("{} {name}…", if enable { "Enabling" } else { "Disabling" });
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { set_user_font_enabled(&family, enable) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(()) => {
                        shell.status_message = format!(
                            "{} {name}",
                            if enable { "Enabled" } else { "Disabled" }
                        );
                        shell.reload_fonts(cx);
                    }
                    Err(e) => shell.status_message = format!("{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn remove_installed_user_font(&mut self, family: FontFamilyInfo, cx: &mut Context<Self>) {
        let name = family.family.clone();
        self.status_message = format!("Removing {name}…");
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { remove_user_font(&family) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(()) => {
                        shell.selected_installed_font = None;
                        shell.status_message = format!("Removed font {name}");
                        shell.reload_fonts(cx);
                    }
                    Err(e) => shell.status_message = format!("Remove failed: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn request_apply_gtk_font(
        &mut self,
        family: String,
        mono: bool,
        cx: &mut Context<Self>,
    ) {
        let current = read_current_gtk_font(mono).unwrap_or_else(|| "System default".to_string());
        let kind = if mono { "GTK monospace" } else { "GTK apps" };
        self.request_confirm(
            ConfirmDialog {
                title: format!("Set {kind} font to {family}?"),
                message: "This updates the default font for GTK desktop apps via gsettings. It does not change your Fontconfig rules or your desktop shell's own theme.".into(),
                detail: Some(format!("Current setting: {current}")),
                confirm_label: format!("Apply to {kind}"),
                action: ConfirmAction::ApplyGtkFont { family, mono },
            },
            cx,
        );
    }

    pub fn apply_font_to_system_gtk(
        &mut self,
        family: String,
        mono: bool,
        cx: &mut Context<Self>,
    ) {
        let size = if mono { 10 } else { 11 };
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { apply_system_gtk_font(&family, mono, size) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.status_message = match res {
                    Ok(msg) => msg,
                    Err(e) => format!("{e}"),
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub fn set_font_preview_preset(
        &mut self,
        preset: SpecimenPreset,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.font_preview_preset = preset;
        self.font_preview_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        cx.notify();
    }

    // ---------- Command Palette (Ctrl+K) ----------

    fn build_palette_commands(&self) -> Vec<PaletteCommand> {
        let mut cmds = vec![
            PaletteCommand {
                id: "nav-overview".into(),
                title: "Go to Overview".into(),
                subtitle: "System identity, telemetry, quick controls".into(),
                shortcut: Some(("Ctrl", "1")),
                icon: IconName::LayoutDashboard,
                action: CommandAction::Navigate(NavSection::Overview),
            },
            PaletteCommand {
                id: "nav-discover".into(),
                title: "Discover & install apps".into(),
                subtitle: "Search and install from Official repos, AUR, and Flathub".into(),
                shortcut: Some(("Ctrl", "D")),
                icon: IconName::Globe,
                action: CommandAction::Navigate(NavSection::Discover),
            },
            PaletteCommand {
                id: "nav-appimages".into(),
                title: "Go to AppImages".into(),
                subtitle: "Organize, integrate & delta-update with zsync".into(),
                shortcut: Some(("Ctrl", "2")),
                icon: IconName::Inbox,
                action: CommandAction::Navigate(NavSection::AppImages),
            },
            PaletteCommand {
                id: "nav-apps".into(),
                title: "Installed Apps".into(),
                subtitle: "Remove apps, manage Flatpak permissions and installed packages".into(),
                shortcut: Some(("Ctrl", "3")),
                icon: IconName::FolderOpen,
                action: CommandAction::Navigate(NavSection::Applications),
            },
            PaletteCommand {
                id: "nav-displays".into(),
                title: "Displays".into(),
                subtitle: "Arrange monitors, screens, resolution, scale, orientation and refresh rate".into(),
                shortcut: None,
                icon: NavSection::Displays.icon(),
                action: CommandAction::Navigate(NavSection::Displays),
            },
            PaletteCommand {
                id: "nav-startup".into(),
                title: "Startup Apps".into(),
                subtitle: "Launch apps at login, XDG autostart and Hyprland dotfiles".into(),
                shortcut: None,
                icon: NavSection::Startup.icon(),
                action: CommandAction::Navigate(NavSection::Startup),
            },
            PaletteCommand {
                id: "nav-appearance".into(),
                title: "Desktop appearance".into(),
                subtitle: "Wallpaper, background, GTK themes, colors, icons and cursor".into(),
                shortcut: None,
                icon: NavSection::Appearance.icon(),
                action: CommandAction::Navigate(NavSection::Appearance),
            },
            PaletteCommand {
                id: "nav-backups".into(),
                title: "Backup & Restore".into(),
                subtitle: "Save settings, recover fonts and find missing applications".into(),
                shortcut: None,
                icon: NavSection::Backups.icon(),
                action: CommandAction::Navigate(NavSection::Backups),
            },
            PaletteCommand {
                id: "nav-health".into(),
                title: "System Health".into(),
                subtitle: "Veyra Doctor · Scan for system issues".into(),
                shortcut: None,
                icon: NavSection::Health.icon(),
                action: CommandAction::Navigate(NavSection::Health),
            },
            PaletteCommand {
                id: "nav-printers".into(),
                title: "Printers & Scanners".into(),
                subtitle: "CUPS queues, jobs, IPP printers and SANE scans".into(),
                shortcut: None,
                icon: NavSection::Printers.icon(),
                action: CommandAction::Navigate(NavSection::Printers),
            },
            PaletteCommand {
                id: "language-fonts".into(),
                title: "Language fonts".into(),
                subtitle: "Fontconfig defaults, language overrides and fallback order".into(),
                shortcut: None,
                icon: IconName::ALargeSmall,
                action: CommandAction::LanguageFonts,
            },
            PaletteCommand {
                id: "nav-fonts".into(),
                title: "Go to Fonts".into(),
                subtitle: "Preview, import & download Google Fonts and Nerd Fonts".into(),
                shortcut: Some(("Ctrl", "0")),
                icon: IconName::ALargeSmall,
                action: CommandAction::Navigate(NavSection::Fonts),
            },
            PaletteCommand {
                id: "nav-updates".into(),
                title: "Go to Updates".into(),
                subtitle: "Inspect and install pending updates".into(),
                shortcut: Some(("Ctrl", "4")),
                icon: IconName::RotateCw,
                action: CommandAction::Navigate(NavSection::Updates),
            },
            PaletteCommand {
                id: "nav-monitor".into(),
                title: "Go to Monitor".into(),
                subtitle: "CPU, memory, GPU, thermals, processes".into(),
                shortcut: Some(("Ctrl", "5")),
                icon: IconName::Cpu,
                action: CommandAction::Navigate(NavSection::Monitor),
            },
            PaletteCommand {
                id: "nav-services".into(),
                title: "Go to Services".into(),
                subtitle: "Systemd units and journal logs".into(),
                shortcut: Some(("Ctrl", "6")),
                icon: IconName::SquareTerminal,
                action: CommandAction::Navigate(NavSection::Services),
            },
            PaletteCommand {
                id: "nav-conn".into(),
                title: "Go to Connectivity".into(),
                subtitle: "Wi-Fi, saved networks, firewall, open sockets and Bluetooth".into(),
                shortcut: Some(("Ctrl", "7")),
                icon: IconName::Network,
                action: CommandAction::Navigate(NavSection::Connectivity),
            },
            PaletteCommand {
                id: "nav-dev".into(),
                title: "Go to Devices & Power".into(),
                subtitle: "Sound, volume, microphone, screen brightness, display and battery".into(),
                shortcut: Some(("Ctrl", "8")),
                icon: IconName::BatteryCharging,
                action: CommandAction::Navigate(NavSection::DevicesPower),
            },
            PaletteCommand {
                id: "nav-storage".into(),
                title: "Go to Storage & Clean".into(),
                subtitle: "USB drives, Btrfs snapshots, caches, orphans, cleanup".into(),
                shortcut: Some(("Ctrl", "9")),
                icon: IconName::HardDrive,
                action: CommandAction::Navigate(NavSection::StorageCleaner),
            },
            PaletteCommand {
                id: "nav-settings".into(),
                title: "Open Settings".into(),
                subtitle: "Veyra theme, accent, interface fonts and preferences".into(),
                shortcut: Some(("Ctrl", ",")),
                icon: IconName::Settings,
                action: CommandAction::Navigate(NavSection::Settings),
            },
            PaletteCommand {
                id: "nav-sys-input".into(),
                title: "System & Input settings".into(),
                subtitle: "Clock, NTP sync, timezone, keyboard layout, and hostname".into(),
                shortcut: None,
                icon: IconName::Globe,
                action: CommandAction::OpenSystemSettings,
            },
            PaletteCommand {
                id: "nav-default-apps".into(),
                title: "Default Apps".into(),
                subtitle: "Choose default browser, file manager, PDF, image, media & editor".into(),
                shortcut: None,
                icon: IconName::FolderOpen,
                action: CommandAction::OpenDefaultApps,
            },
            PaletteCommand {
                id: "nav-disk-analyzer".into(),
                title: "Disk Usage Analyzer".into(),
                subtitle: "Inspect folder sizes and find large files safely (read-only & Trash)".into(),
                shortcut: None,
                icon: IconName::HardDrive,
                action: CommandAction::OpenDiskAnalyzer,
            },
            PaletteCommand {
                id: "act-theme".into(),
                title: "Toggle Obsidian Dark / Paper Light".into(),
                subtitle: "Switch color theme immediately".into(),
                shortcut: None,
                icon: IconName::Moon,
                action: CommandAction::ToggleTheme,
            },
            PaletteCommand {
                id: "act-check-upd".into(),
                title: "Check all updates".into(),
                subtitle: "Poll official repos, AUR, Flatpak, Snap, and Veyra releases".into(),
                shortcut: None,
                icon: IconName::RotateCw,
                action: CommandAction::CheckUpdates,
            },
            PaletteCommand {
                id: "act-veyra-upd".into(),
                title: "Check for Veyra app updates".into(),
                subtitle: "Check GitHub Releases for a newer version of Veyra".into(),
                shortcut: None,
                icon: IconName::ArrowDown,
                action: CommandAction::CheckVeyraUpdate,
            },
            PaletteCommand {
                id: "act-rescan-ai".into(),
                title: "Scan AppImage folders".into(),
                subtitle: "Discover new AppImages and duplicate copies".into(),
                shortcut: None,
                icon: IconName::RefreshCw,
                action: CommandAction::RescanAppImages,
            },
            PaletteCommand {
                id: "act-organize-ai".into(),
                title: "Organize & migrate AppImages".into(),
                subtitle: "Hand over AppManager shortcuts, move Inbox apps, or clean duplicates"
                    .into(),
                shortcut: None,
                icon: IconName::Inbox,
                action: CommandAction::OpenOrganizeAppImages,
            },
            PaletteCommand {
                id: "act-import-fonts".into(),
                title: "Import local font files…".into(),
                subtitle: "Install .ttf, .otf, .zip or .tar.xz fonts into ~/.local/share/fonts".into(),
                shortcut: None,
                icon: IconName::Plus,
                action: CommandAction::ImportFonts,
            },
            PaletteCommand {
                id: "act-wifi".into(),
                title: "Toggle Wi-Fi".into(),
                subtitle: "Enable or disable wireless radio".into(),
                shortcut: None,
                icon: IconName::Network,
                action: CommandAction::ToggleWifi,
            },
            PaletteCommand {
                id: "act-bt".into(),
                title: "Toggle Bluetooth".into(),
                subtitle: "Power Bluetooth adapter on or off".into(),
                shortcut: None,
                icon: IconName::Globe,
                action: CommandAction::ToggleBluetooth,
            },
            PaletteCommand {
                id: "act-mute".into(),
                title: "Toggle audio mute".into(),
                subtitle: "Mute or unmute PipeWire output".into(),
                shortcut: None,
                icon: IconName::Mic,
                action: CommandAction::ToggleMute,
            },
        ];

        if self.sys_control.hyprland_keyboard_control {
            cmds.push(PaletteCommand {
                id: "act-kb-next".into(),
                title: "Switch keyboard layout".into(),
                subtitle: format!(
                    "Current: {} ({})",
                    self.sys_control.active_keymap, self.sys_control.keyboard_layouts
                ),
                shortcut: None,
                icon: IconName::Globe,
                action: CommandAction::SwitchKeyboardLayout,
            });
        }

        for ai in self.appimage_report.items.iter().take(24) {
            cmds.push(PaletteCommand {
                id: format!("launch-ai-{}", ai.id),
                title: format!("Launch {}", ai.display_name),
                subtitle: ai.path.to_string_lossy().to_string(),
                shortcut: None,
                icon: IconName::Play,
                action: CommandAction::LaunchAppImage(ai.id.clone()),
            });
        }

        cmds
    }

    fn execute_palette_action(
        &mut self,
        action: CommandAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.command_palette_open = false;
        match action {
            CommandAction::Navigate(sec) => self.navigate(sec, cx),
            CommandAction::ToggleTheme => self.toggle_dark_light(window, cx),
            CommandAction::RefreshAll => self.refresh_active(cx),
            CommandAction::CheckUpdates => {
                self.navigate(NavSection::Updates, cx);
                self.trigger_check_updates(cx);
            }
            CommandAction::CheckVeyraUpdate => {
                self.settings_tab = SettingsTab::About;
                self.navigate(NavSection::Settings, cx);
                self.check_veyra_self_update(cx);
            }
            CommandAction::RescanAppImages => {
                self.navigate(NavSection::AppImages, cx);
                self.rescan_appimages(cx);
            }
            CommandAction::OpenOrganizeAppImages => {
                self.navigate(NavSection::AppImages, cx);
                self.open_organize_modal(cx);
            }
            CommandAction::LanguageFonts => {
                self.navigate(NavSection::Fonts, cx);
                self.set_font_hub_tab(FontHubTab::Defaults, cx);
            }
            CommandAction::ImportFonts => {
                self.navigate(NavSection::Fonts, cx);
                self.import_local_fonts(cx);
            }
            CommandAction::OpenSystemSettings => {
                self.settings_tab = SettingsTab::System;
                self.navigate(NavSection::Settings, cx);
                self.reload_sys_control(cx);
            }
            CommandAction::OpenDefaultApps => {
                self.settings_tab = SettingsTab::DefaultApps;
                self.navigate(NavSection::Settings, cx);
                self.reload_default_apps(cx);
            }
            CommandAction::OpenDiskAnalyzer => {
                self.storage_tab = StorageTab::Analyzer;
                self.navigate(NavSection::StorageCleaner, cx);
                let root = self.disk_usage_root.clone();
                self.scan_disk_usage_path(root, false, cx);
            }
            CommandAction::SwitchKeyboardLayout => self.switch_keyboard_layout(cx),
            CommandAction::ToggleWifi => self.toggle_wifi(cx),
            CommandAction::ToggleBluetooth => self.toggle_bluetooth(cx),
            CommandAction::ToggleMute => self.toggle_audio_mute(cx),
            CommandAction::LaunchAppImage(id) => {
                if let Some(item) = self
                    .appimage_report
                    .items
                    .iter()
                    .find(|i| i.id == id)
                    .cloned()
                {
                    self.launch_appimage(&item, cx);
                }
            }
        }
    }

    // ---------- Unified Full-Width Lycoris-Caliber Chrome ----------

    fn busy_here(&self) -> bool {
        let section = self.active_section;
        self.loading_sections.contains(&section) || match section {
            NavSection::Discover => self.store_loading,
            NavSection::AppImages => !self.appimage_inventory_ready,
            NavSection::Applications => self.packages_loading,
            NavSection::Updates => self.checking_updates,
            NavSection::Fonts => match self.font_hub_tab {
                FontHubTab::Defaults => self.language_fonts.busy,
                FontHubTab::Google => self.google_fonts_loading || self.loading_preview_family.is_some(),
                _ => self.fonts_loading,
            },
            NavSection::Settings => self.default_apps_loading,
            NavSection::StorageCleaner => self.disk_usage_loading,
            NavSection::Health => self.health.busy,
            NavSection::Printers => self.printing.busy,
            NavSection::Appearance => self.personal.desktop_busy,
            NavSection::Backups => self.personal.busy,
            NavSection::Startup => self.startup.busy,
            NavSection::Displays => self.displays.busy,
            _ => false,
        }
    }

    fn render_unified_topbar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &self.palette;
        let sidebar_w = if self.sidebar_collapsed { 52.0 } else { 224.0 };
        let compact = window.viewport_size().width < px(1020.);
        let brand = veyra_brand_icon(24.0, window.scale_factor(), p);
        let related = match self.active_section {
            NavSection::Applications => Some(SettingsTab::DefaultApps),
            NavSection::Fonts => Some(SettingsTab::Typography),
            NavSection::DevicesPower => Some(SettingsTab::System),
            NavSection::Appearance => Some(SettingsTab::Appearance),
            _ => None,
        };

        h_flex()
            .w_full()
            .h(px(44.0))
            .bg(p.bg_chrome)
            .border_b_1()
            .border_color(p.hairline)
            .items_center()
            .flex_shrink_0()
            // Balance both sides of the command field until the toolbar needs more space.
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(sidebar_w + if compact { 130. } else { 170. }))
                    .h_full()
                    .items_center()
                    .child(
                        div()
                            .id("tb-brand")
                            .w(px(sidebar_w))
                            .h_full()
                            .px(px(14.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .flex_shrink_0()
                            .cursor_pointer()
                            .hover(|s| s.bg(p.bg_hover))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.navigate(NavSection::Overview, cx);
                            }))
                            .child(if self.sidebar_collapsed {
                                brand.into_any_element()
                            } else {
                                h_flex()
                                    .gap(px(8.0))
                                    .items_center()
                                    .overflow_hidden()
                                    .child(brand)
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text_primary)
                                            .child("Veyra"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_faint)
                                            .child("/"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .text_color(p.text_secondary)
                                            .truncate()
                                            .child(match self.active_section {
                                                NavSection::Printers => "Printers",
                                                NavSection::Backups => "Backups",
                                                section => section.title(),
                                            }),
                                    )
                                    .into_any_element()
                            }),
                    )
                    .when(matches!(self.active_section, NavSection::Overview | NavSection::Updates), |row| {
                        row.child(veyra_btn("tb-check-upd", if self.checking_updates { "Checking…" } else { "Check updates" },
                            Some(IconName::RotateCw), BtnTone::Ghost, p)
                            .on_click(cx.listener(|this, _, _, cx| this.trigger_check_updates(cx))))
                    })
                    .when(self.busy_here() && !self.config.general.reduce_motion, |row| {
                        row.child(gpui_kit::component::spinner::Spinner::new().color(p.accent))
                    })
                    .when_some(related, |row, tab| {
                        row.child(veyra_btn("tb-related", tab.label(), Some(IconName::Settings), BtnTone::Ghost, p)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings_tab = tab;
                                this.navigate(NavSection::Settings, cx);
                            })))
                    })
                    .when(self.active_section == NavSection::AppImages, |row| {
                        row.child(veyra_btn("tb-scan-ai", "Scan AppImages", Some(IconName::Inbox), BtnTone::Ghost, p)
                            .on_click(cx.listener(|this, _, _, cx| this.rescan_appimages(cx))))
                    }),
            )
            // Dead-center command palette trigger pill (zero pointer blocking!)
            .child(
                div()
                    .id("topbar-cmd-palette")
                    .w(px(if compact { 256. } else { 340. }))
                    .flex_shrink_0()
                    .h(px(30.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .bg(p.bg_input)
                    .border_1()
                    .border_color(p.border_control)
                    .text_color(p.text_muted)
                    .hover(|s| {
                        s.bg(p.bg_control)
                            .border_color(p.border_control_hover)
                            .text_color(p.text_secondary)
                    })
                    .active(|s| s.bg(p.bg_control_active))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_command_palette(window, cx);
                    }))
                    .child(
                        h_flex()
                            .gap(px(7.0))
                            .items_center()
                            .child(Icon::new(IconName::Search).size(px(13.0)))
                            .child(div().text_size(rems(0.82)).child(if compact { "Search commands" } else { "Search or run a command" })),
                    )
                    .child(keycap_pair("Ctrl", "K", p)),
            )
            // Right minimal icon actions (equal flex_1 balances left zone for true centering)
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(76.0))
                    .justify_end()
                    .px(px(10.0))
                    .gap(px(2.0))
                    .items_center()
                    .child(
                        veyra_icon_btn(
                            "tb-theme",
                            if p.is_dark {
                                IconName::Sun
                            } else {
                                IconName::Moon
                            },
                            if p.is_dark { "Switch to light mode" } else { "Switch to dark mode" },
                            false,
                            p,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.toggle_dark_light(window, cx);
                        })),
                    )
                    .child(
                        veyra_icon_btn(
                            "tb-drawer",
                            IconName::SquareTerminal,
                            "Toggle task output",
                            self.command_drawer.open || self.command_drawer.running,
                            p,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.command_drawer.open = !this.command_drawer.open;
                            cx.notify();
                        })),
                    ),
            )
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &self.palette;
        let collapsed = self.sidebar_collapsed;

        let nav_row = |section: NavSection, count: Option<usize>, cx: &mut Context<Self>| {
            let active = self.active_section == section;
            let row_bg = if active {
                p.accent_wash
            } else {
                hsla(0., 0., 0., 0.)
            };
            let hover_bg = if active { p.accent_wash } else { p.bg_hover };
            let icon_fg = if active { p.accent } else { p.text_muted };
            let text_fg = if active {
                p.text_primary
            } else {
                p.text_secondary
            };

            div()
                .id(SharedString::from(format!("nav-{}", section.title())))
                .role(Role::Button)
                .aria_label(section.title())
                .aria_selected(active)
                .tooltip(move |window, cx| {
                    Tooltip::new(if collapsed { section.title() } else { section.hint() }).build(window, cx)
                })
                .w_full()
                .h(px(30.0))
                .flex_shrink_0()
                .px(px(9.0))
                .rounded(px(6.0))
                .bg(row_bg)
                .border_1()
                .border_color(if active {
                    p.hairline
                } else {
                    hsla(0., 0., 0., 0.)
                })
                .text_color(text_fg)
                .hover(move |s| s.bg(hover_bg).text_color(p.text_primary))
                .active(move |s| s.bg(p.accent_wash))
                .cursor_pointer()
                .flex()
                .items_center()
                .when(collapsed, |d| d.justify_center())
                .when(!collapsed, |d| d.justify_between())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.navigate(section, cx);
                }))
                .child(
                    h_flex()
                        .gap(px(9.0))
                        .items_center()
                        .child(Icon::new(section.icon()).size(px(15.0)).text_color(icon_fg))
                        .when(!collapsed, |el| {
                            el.child(
                                div()
                                    .text_sm()
                                    .font_weight(if active {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .child(section.title()),
                            )
                        }),
                )
                .when(!collapsed, |el| {
                    el.when_some(count.filter(|&c| c > 0), |e, c| {
                        e.child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(c.to_string()),
                        )
                    })
                })
        };

        let group_label = |label: &'static str| {
            div()
                .px(px(9.0))
                .pt(px(7.0))
                .pb(px(1.0))
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text_muted)
                .child(label)
        };

        let upd_count = Some(self.pending_updates.len());

        v_flex()
            .w(px(if collapsed { 52.0 } else { 224.0 }))
            .h_full()
            .flex_shrink_0()
            .bg(p.bg_chrome)
            .border_r_1()
            .border_color(p.hairline)
            .justify_between()
            .child(
                v_flex()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .px(px(8.0))
                    .py(px(10.0))
                    .gap(px(1.0))
                    .overflow_y_scrollbar()
                    .id("nav-scroll")
                    .child(nav_row(NavSection::Overview, None, cx))
                    .child(nav_row(NavSection::Health, self.health.issue_count(), cx))
                    .child(nav_row(NavSection::Updates, upd_count, cx))
                    .when(!collapsed, |el| el.child(group_label("Apps")))
                    .child(nav_row(NavSection::Discover, None, cx))
                    .child(nav_row(NavSection::Applications, None, cx))
                    .child(nav_row(NavSection::AppImages, None, cx))
                    .child(nav_row(NavSection::Startup, None, cx))
                    .when(!collapsed, |el| el.child(group_label("Personalization")))
                    .child(nav_row(NavSection::Appearance, None, cx))
                    .child(nav_row(NavSection::Fonts, None, cx))
                    .when(!collapsed, |el| el.child(group_label("Connections & devices")))
                    .child(nav_row(NavSection::Connectivity, None, cx))
                    .child(nav_row(NavSection::Displays, None, cx))
                    .child(nav_row(NavSection::DevicesPower, None, cx))
                    .child(nav_row(NavSection::Printers, None, cx))
                    .when(!collapsed, |el| el.child(group_label("Storage & recovery")))
                    .child(nav_row(NavSection::Backups, None, cx))
                    .child(nav_row(NavSection::StorageCleaner, None, cx))
                    .when(!collapsed, |el| el.child(group_label("Advanced")))
                    .child(nav_row(NavSection::Monitor, None, cx))
                    .child(nav_row(NavSection::Services, None, cx)),
            )
            // Bottom Settings + quiet user/distro line (exact Lycoris bottom chrome)
            .child(
                v_flex()
                    .w_full()
                    .flex_shrink_0()
                    .px(px(8.0))
                    .py(px(10.0))
                    .gap(px(4.0))
                    .child(nav_row(NavSection::Settings, None, cx))
                    .when(!collapsed, |el| {
                        el.child(
                            h_flex()
                                .px(px(9.0))
                                .py(px(4.0))
                                .gap(px(7.0))
                                .items_center()
                                .child(status_dot(p.accent))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_secondary)
                                        .child(self.username.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .truncate()
                                        .child(self.distro.name.clone()),
                                ),
                        )
                    }),
            )
    }

    fn render_command_drawer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &self.palette;
        let mono = SharedString::from(self.resolved_mono_font.clone());
        let dr = &self.command_drawer;
        let line_count = dr.lines.len();
        let all_text = dr.full_text();
        let all_text_btn = all_text.clone();
        let all_text_ctx = all_text.clone();
        let drawer_h = if dr.expanded { 360.0 } else { 224.0 };
        let is_running = dr.running;
        let is_expanded = dr.expanded;
        let entity = cx.entity();

        let badge = if dr.running {
            tag("Running", p.accent_wash, p.accent)
        } else if dr.exit_code == Some(0) {
            tag("Done", p.success_wash, p.success)
        } else if let Some(code) = dr.exit_code {
            tag(format!("Exit {code}"), p.danger_wash, p.danger)
        } else {
            tag("Idle", p.bg_selected, p.text_muted)
        };

        let mut log_col = v_flex().w_full().gap(px(2.0));
        if dr.lines.is_empty() {
            log_col = log_col.child(
                div()
                    .py(px(18.0))
                    .text_xs()
                    .text_color(p.text_muted)
                    .child("No output yet. Task progress and command logs appear here and can be scrolled, selected, or right-clicked to copy."),
            );
        } else {
            for (idx, line) in dr.lines.iter().enumerate() {
                let line_copy = line.clone();
                let all_copy = all_text.clone();
                let ent_row = entity.clone();
                log_col = log_col.child(
                    div()
                        .id(SharedString::from(format!("drawer-line-{idx}")))
                        .w_full()
                        .px(px(4.0))
                        .py(px(1.5))
                        .rounded(px(4.0))
                        .hover(|s| s.bg(p.bg_hover))
                        .child(
                            Label::new(line.clone())
                                .id(SharedString::from(format!("drawer-lbl-{idx}")))
                                .selectable(true)
                                .text_xs()
                                .font_family(mono.clone())
                                .text_color(p.text_secondary),
                        )
                        .context_menu(move |menu, _, _| {
                            let lc = line_copy.clone();
                            let ac = all_copy.clone();
                            let e1 = ent_row.clone();
                            let e2 = ent_row.clone();
                            let e3 = ent_row.clone();
                            let e4 = ent_row.clone();
                            let e5 = ent_row.clone();
                            menu.item(
                                PopupMenuItem::new("Copy line")
                                    .icon(IconName::Copy)
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(lc.clone()));
                                        e1.update(cx, |this, cx| {
                                            this.status_message = "Copied line to clipboard".into();
                                            cx.notify();
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new("Copy all output")
                                    .icon(IconName::Copy)
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(ac.clone()));
                                        e2.update(cx, |this, cx| {
                                            this.status_message = format!(
                                                "Copied {line_count} log lines to clipboard"
                                            );
                                            cx.notify();
                                        });
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new("Scroll to bottom")
                                    .icon(IconName::ArrowDown)
                                    .on_click(move |_, _, cx| {
                                        e3.update(cx, |this, cx| {
                                            this.drawer_scroll.scroll_to_bottom();
                                            cx.notify();
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(if is_expanded {
                                    "Compact panel"
                                } else {
                                    "Expand panel"
                                })
                                .icon(if is_expanded {
                                    IconName::Minimize
                                } else {
                                    IconName::Maximize
                                })
                                .on_click(move |_, _, cx| {
                                    e4.update(cx, |this, cx| {
                                        this.command_drawer.expanded = !this.command_drawer.expanded;
                                        cx.notify();
                                    });
                                }),
                            )
                            .item(
                                PopupMenuItem::new("Clear output")
                                    .icon(IconName::Delete)
                                    .disabled(is_running)
                                    .on_click(move |_, _, cx| {
                                        e5.update(cx, |this, cx| {
                                            this.command_drawer.clear();
                                            cx.notify();
                                        });
                                    }),
                            )
                        }),
                );
            }
        }

        let ent_bg = entity.clone();

        v_flex()
            .w_full()
            .h(px(drawer_h))
            .flex_shrink_0()
            .bg(p.bg_secondary)
            .border_t_1()
            .border_color(p.hairline)
            .px(px(16.0))
            .py(px(10.0))
            .gap(px(8.0))
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        h_flex()
                            .gap(px(8.0))
                            .items_center()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text_primary)
                                    .truncate()
                                    .child(if dr.title.is_empty() {
                                        "Task output".to_string()
                                    } else {
                                        dr.title.clone()
                                    }),
                            )
                            .child(badge)
                            .when_some(dr.progress_percent, |el, pct| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .font_family(mono.clone())
                                        .text_color(p.accent)
                                        .child(format!("{pct:.0}%")),
                                )
                            })
                            .when(line_count > 0, |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(format!(
                                            "{line_count} {}",
                                            if line_count == 1 { "line" } else { "lines" }
                                        )),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .gap(px(4.0))
                            .items_center()
                            .flex_shrink_0()
                            .when(!all_text_btn.is_empty(), |el| {
                                el.child(
                                    veyra_btn_sm(
                                        "drawer-copy-all",
                                        "Copy all",
                                        Some(IconName::Copy),
                                        BtnTone::Subtle,
                                        p,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                all_text_btn.clone(),
                                            ));
                                            this.status_message = format!(
                                                "Copied {line_count} log lines to clipboard"
                                            );
                                            cx.notify();
                                        },
                                    )),
                                )
                            })
                            .child(
                                veyra_icon_btn(
                                    "drawer-bottom",
                                    IconName::ArrowDown,
                                    "Scroll to latest output",
                                    false,
                                    p,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.drawer_scroll.scroll_to_bottom();
                                    cx.notify();
                                })),
                            )
                            .when(!dr.running && line_count > 0, |el| {
                                el.child(
                                    veyra_icon_btn(
                                        "drawer-clear",
                                        IconName::Delete,
                                        "Clear log output",
                                        false,
                                        p,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.command_drawer.clear();
                                        cx.notify();
                                    })),
                                )
                            })
                            .child(
                                veyra_icon_btn(
                                    "drawer-expand",
                                    if dr.expanded {
                                        IconName::Minimize
                                    } else {
                                        IconName::Maximize
                                    },
                                    if dr.expanded {
                                        "Compact output panel"
                                    } else {
                                        "Expand output panel"
                                    },
                                    dr.expanded,
                                    p,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.command_drawer.expanded = !this.command_drawer.expanded;
                                    cx.notify();
                                })),
                            )
                            .child(
                                veyra_icon_btn(
                                    "drawer-close",
                                    IconName::Close,
                                    "Close task output",
                                    false,
                                    p,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.command_drawer.open = false;
                                    cx.notify();
                                })),
                            ),
                    ),
            )
            .when_some(dr.progress_percent.filter(|_| dr.running), |el, pct| {
                el.child(hairline_bar(pct, p.accent, p, 3.0))
            })
            .child(
                v_flex()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .rounded(px(6.0))
                    .bg(p.bg_input)
                    .border_1()
                    .border_color(p.hairline)
                    .overflow_hidden()
                    .child(
                        v_flex()
                            .id("drawer-log-scroll")
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .px(px(10.0))
                            .py(px(8.0))
                            .track_scroll(&self.drawer_scroll)
                            .overflow_y_scroll()
                            .context_menu(move |menu, _, _| {
                                let ac = all_text_ctx.clone();
                                let e1 = ent_bg.clone();
                                let e2 = ent_bg.clone();
                                let e3 = ent_bg.clone();
                                menu.item(
                                    PopupMenuItem::new("Copy all output")
                                        .icon(IconName::Copy)
                                        .disabled(ac.is_empty())
                                        .on_click(move |_, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                ac.clone(),
                                            ));
                                            e1.update(cx, |this, cx| {
                                                this.status_message = format!(
                                                    "Copied {line_count} log lines to clipboard"
                                                );
                                                cx.notify();
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new("Scroll to bottom")
                                        .icon(IconName::ArrowDown)
                                        .on_click(move |_, _, cx| {
                                            e2.update(cx, |this, cx| {
                                                this.drawer_scroll.scroll_to_bottom();
                                                cx.notify();
                                            });
                                        }),
                                )
                                .separator()
                                .item(
                                    PopupMenuItem::new("Clear output")
                                        .icon(IconName::Delete)
                                        .disabled(is_running || line_count == 0)
                                        .on_click(move |_, _, cx| {
                                            e3.update(cx, |this, cx| {
                                                this.command_drawer.clear();
                                                cx.notify();
                                            });
                                        }),
                                )
                            })
                            .child(log_col.flex_none()),
                    )
                    .child(Scrollbar::vertical(&self.drawer_scroll)),
            )
    }

    fn render_statusbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &self.palette;
        h_flex()
            .w_full()
            .h(px(30.0))
            .px(px(10.0))
            .bg(p.bg_chrome)
            .border_t_1()
            .border_color(p.hairline)
            .justify_between()
            .items_center()
            .flex_shrink_0()
            .child(
                h_flex()
                    .min_w_0()
                    .gap(px(10.0))
                    .items_center()
                    .child(
                        div()
                            .id("sb-toggle-sidebar")
                            .aria_label("Toggle sidebar")
                            .tooltip(|window, cx| Tooltip::new("Toggle sidebar  ·  Ctrl+B").build(window, cx))
                            .size(px(22.0))
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .text_color(p.text_muted)
                            .hover(|s| s.bg(p.bg_hover).text_color(p.text_primary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_sidebar(cx);
                            }))
                            .child(Icon::new(IconName::PanelLeft).size(px(13.0))),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .truncate()
                            .child(self.status_message.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(format!(
                                "CPU {:.0}%  ·  RAM {:.0}%",
                                self.telemetry_snapshot.cpu_usage,
                                self.telemetry_snapshot.memory_percent()
                            )),
                    ),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap(px(8.0))
                    .items_center()
                    .child(
                        div()
                            .id("sb-refresh")
                            .px(px(5.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .text_color(p.text_muted)
                            .hover(|s| s.bg(p.bg_hover).text_color(p.text_primary))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_active(cx);
                            }))
                            .child(
                                h_flex()
                                    .gap(px(5.0))
                                    .items_center()
                                    .child(keycap_pair("Ctrl", "R", p))
                                    .child(div().text_xs().child("Refresh")),
                            ),
                    )
                    .child(
                        div()
                            .id("sb-cmd")
                            .px(px(5.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .text_color(p.text_muted)
                            .hover(|s| s.bg(p.bg_hover).text_color(p.text_primary))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_command_palette(window, cx);
                            }))
                            .child(
                                h_flex()
                                    .gap(px(5.0))
                                    .items_center()
                                    .child(keycap_pair("Ctrl", "K", p))
                                    .child(div().text_xs().child("Commands")),
                            ),
                    ),
            )
    }

    fn filtered_palette_commands(&self, cx: &App) -> Vec<PaletteCommand> {
        let query = self.palette_input.read(cx).value().to_lowercase();
        self.build_palette_commands()
            .into_iter()
            .filter(|c| {
                let terms = format!("{} {}", c.title, c.subtitle).to_lowercase().replace('-', "");
                query.split_whitespace().all(|word| terms.contains(&word.replace('-', "")))
            })
            .take(10)
            .collect()
    }

    fn handle_overlay_key_down(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = ev.keystroke.key.as_str();
        let ctrl = ev.keystroke.modifiers.control;
        let shift = ev.keystroke.modifiers.shift;

        // 1. Confirmation dialog takes top priority
        if self.confirm_dialog.is_some() {
            match key {
                "escape" => {
                    self.cancel_confirm(cx);
                    cx.stop_propagation();
                }
                "enter" => {
                    self.execute_confirmed(cx);
                    cx.stop_propagation();
                }
                _ => {}
            }
            return;
        }

        // 1b. Organize AppImages modal
        if self.organize_modal_open {
            if key == "escape" && !self.organize_running {
                self.close_organize_modal(cx);
                cx.stop_propagation();
            }
            return;
        }

        // 2. Command Palette keyboard navigation (runs in capture phase before Input swallows arrows/Enter)
        if self.command_palette_open {
            let matches = self.filtered_palette_commands(cx);
            let len = matches.len();
            match key {
                "escape" => {
                    self.command_palette_open = false;
                    cx.notify();
                    cx.stop_propagation();
                }
                "down" => {
                    if len > 0 {
                        self.palette_selected_idx = (self.palette_selected_idx + 1) % len;
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
                "up" => {
                    if len > 0 {
                        self.palette_selected_idx =
                            (self.palette_selected_idx + len - 1) % len;
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
                "tab" => {
                    if len > 0 {
                        self.palette_selected_idx = if shift {
                            (self.palette_selected_idx + len - 1) % len
                        } else {
                            (self.palette_selected_idx + 1) % len
                        };
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
                "n" if ctrl => {
                    if len > 0 {
                        self.palette_selected_idx = (self.palette_selected_idx + 1) % len;
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
                "p" if ctrl => {
                    if len > 0 {
                        self.palette_selected_idx =
                            (self.palette_selected_idx + len - 1) % len;
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
                "enter" => {
                    if let Some(cmd) = matches.get(self.palette_selected_idx.min(len.saturating_sub(1))) {
                        let act = cmd.action.clone();
                        self.execute_palette_action(act, window, cx);
                    }
                    cx.stop_propagation();
                }
                _ => {}
            }
        }
    }

    fn render_command_palette(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &self.palette;
        let matches = self.filtered_palette_commands(cx);
        let selected_idx = if matches.is_empty() {
            0
        } else {
            self.palette_selected_idx.min(matches.len() - 1)
        };

        let mut list = v_flex().w_full().gap(px(2.0)).p(px(6.0));
        if matches.is_empty() {
            list = list.child(
                div()
                    .w_full()
                    .py(px(28.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child("No matching commands"),
            );
        } else {
            for (idx, cmd) in matches.into_iter().enumerate() {
                let act = cmd.action.clone();
                let is_sel = idx == selected_idx;
                let row_bg = if is_sel {
                    p.accent_wash
                } else {
                    hsla(0., 0., 0., 0.)
                };
                let row_border = if is_sel {
                    p.accent_border
                } else {
                    hsla(0., 0., 0., 0.)
                };
                let hover_bg = if is_sel {
                    p.accent_wash_hover
                } else {
                    p.bg_hover
                };
                let icon_fg = if is_sel { p.accent } else { p.text_muted };

                list = list.child(
                    div()
                        .id(SharedString::from(format!("pal-{}", cmd.id)))
                        .w_full()
                        .h(px(38.0))
                        .px(px(10.0))
                        .rounded(px(6.0))
                        .bg(row_bg)
                        .border_1()
                        .border_color(row_border)
                        .hover(move |s| s.bg(hover_bg))
                        .active(|s| s.bg(p.bg_selected))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_between()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.execute_palette_action(act.clone(), window, cx);
                        }))
                        .child(
                            h_flex()
                                .gap(px(10.0))
                                .items_center()
                                .min_w_0()
                                .child(Icon::new(cmd.icon).size(px(14.0)).text_color(icon_fg))
                                .child(
                                    h_flex()
                                        .gap(px(8.0))
                                        .items_center()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(p.text_primary)
                                                .child(cmd.title),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(if is_sel {
                                                    p.text_secondary
                                                } else {
                                                    p.text_muted
                                                })
                                                .truncate()
                                                .child(cmd.subtitle),
                                        ),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap(px(6.0))
                                .items_center()
                                .flex_shrink_0()
                                .when_some(cmd.shortcut, |el, (a, b)| {
                                    el.child(keycap_pair(a, b, p))
                                })
                                .when(is_sel, |el| el.child(keycap("↵", p))),
                        ),
                );
            }
        }

        let card = div()
            .id("palette-card")
            .w(px(600.0))
            .rounded(px(12.0))
            .bg(p.bg_elevated)
            .border_1()
            .border_color(p.border_control_hover)
            .shadow_lg()
            .overflow_hidden()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                v_flex()
                    .w_full()
                    .child(
                        h_flex()
                            .w_full()
                            .h(px(44.0))
                            .px(px(14.0))
                            .gap(px(10.0))
                            .items_center()
                            .border_b_1()
                            .border_color(p.hairline)
                            .child(Icon::new(IconName::Search).size(px(14.0)).text_color(p.text_muted))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.palette_input).appearance(false)),
                            )
                            .child(keycap("Esc", p)),
                    )
                    .child(
                        list.max_h(px(400.0))
                            .overflow_y_scrollbar()
                            .id("palette-list-scroll"),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .h(px(30.0))
                            .px(px(14.0))
                            .bg(p.bg_secondary)
                            .border_t_1()
                            .border_color(p.hairline)
                            .justify_between()
                            .items_center()
                            .child(
                                h_flex()
                                    .gap(px(12.0))
                                    .items_center()
                                    .child(
                                        h_flex()
                                            .gap(px(4.0))
                                            .items_center()
                                            .child(keycap("↑", p))
                                            .child(keycap("↓", p))
                                            .child(div().text_xs().text_color(p.text_muted).child("Navigate")),
                                    )
                                    .child(
                                        h_flex()
                                            .gap(px(4.0))
                                            .items_center()
                                            .child(keycap("↵", p))
                                            .child(div().text_xs().text_color(p.text_muted).child("Run")),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap(px(4.0))
                                    .items_center()
                                    .child(keycap("Esc", p))
                                    .child(div().text_xs().text_color(p.text_muted).child("Close")),
                            ),
                    ),
            )
            .with_animation(
                SharedString::from(format!("pal-anim-{}", self.palette_anim_epoch)),
                Animation::new(if self.config.general.reduce_motion { Duration::from_millis(1) } else { DIALOG_OPEN }).with_easing(ease_out),
                |el, delta| el.opacity(delta).mt(px((1.0 - delta) * 8.0)),
            );

        div()
            .id("palette-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x0000007A))
            .flex()
            .items_start()
            .justify_center()
            .pt(px(84.0))
            .on_click(cx.listener(|this, _, _, cx| {
                this.command_palette_open = false;
                cx.notify();
            }))
            .child(card)
    }

    fn render_confirm_dialog(
        &self,
        dialog: &ConfirmDialog,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = &self.palette;
        let mono = SharedString::from(self.resolved_mono_font.clone());
        let destructive = dialog.action.is_destructive();
        let confirm_bg: Hsla = if destructive {
            if p.is_dark {
                rgba(0xDC2626D8).into()
            } else {
                rgb(0xDC2626).into()
            }
        } else {
            p.accent
        };
        let confirm_hover: Hsla = if destructive {
            rgb(0xEF4444).into()
        } else {
            p.accent_hover
        };
        let confirm_fg: Hsla = if destructive {
            rgb(0xFFFFFF).into()
        } else {
            p.accent_fg
        };
        let icon_wash = if destructive {
            p.danger_wash
        } else {
            p.accent_wash
        };
        let icon_border = if destructive {
            p.danger
        } else {
            p.accent_border
        };
        let icon_fg = if destructive { p.danger } else { p.accent };
        let icon_name = if destructive {
            IconName::TriangleAlert
        } else {
            IconName::Info
        };

        let card = div()
            .id("confirm-card")
            .w(px(450.0))
            .rounded(px(12.0))
            .bg(p.bg_elevated)
            .border_1()
            .border_color(p.border_control_hover)
            .shadow_lg()
            .overflow_hidden()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                v_flex()
                    .w_full()
                    .child(
                        v_flex()
                            .w_full()
                            .p(px(20.0))
                            .gap(px(12.0))
                            .child(
                                h_flex()
                                    .gap(px(11.0))
                                    .items_center()
                                    .child(
                                        div()
                                            .size(px(30.0))
                                            .rounded(px(8.0))
                                            .bg(icon_wash)
                                            .border_1()
                                            .border_color(icon_border)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .flex_shrink_0()
                                            .child(
                                                Icon::new(icon_name)
                                                    .size(px(15.0))
                                                    .text_color(icon_fg),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(15.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text_primary)
                                            .child(dialog.title.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(p.text_secondary)
                                    .child(dialog.message.clone()),
                            )
                            .when_some(dialog.detail.clone(), |el, det| {
                                el.child(
                                    div()
                                        .w_full()
                                        .px(px(10.0))
                                        .py(px(8.0))
                                        .rounded(px(6.0))
                                        .bg(p.bg_input)
                                        .border_1()
                                        .border_color(p.hairline)
                                        .text_xs()
                                        .font_family(mono)
                                        .text_color(p.text_muted)
                                        .max_h(px(160.))
                                        .overflow_y_scrollbar()
                                        .id("confirm-details")
                                        .child(det),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .px(px(18.0))
                            .py(px(12.0))
                            .bg(p.bg_secondary)
                            .border_t_1()
                            .border_color(p.hairline)
                            .justify_between()
                            .items_center()
                            .child(
                                h_flex()
                                    .gap(px(5.0))
                                    .items_center()
                                    .child(keycap("Esc", p))
                                    .child(div().text_xs().text_color(p.text_muted).child("Cancel")),
                            )
                            .child(
                                h_flex()
                                    .gap(px(8.0))
                                    .items_center()
                                    .child(
                                        veyra_btn(
                                            "confirm-cancel",
                                            "Cancel",
                                            None,
                                            BtnTone::Subtle,
                                            p,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.cancel_confirm(cx);
                                        })),
                                    )
                                    .child(
                                        div()
                                            .id("confirm-ok")
                                            .h(px(28.0))
                                            .px(px(13.0))
                                            .rounded(px(6.0))
                                            .bg(confirm_bg)
                                            .hover(move |s| s.bg(confirm_hover))
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(confirm_fg)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.execute_confirmed(cx);
                                            }))
                                            .child(dialog.confirm_label.clone()),
                                    ),
                            ),
                    ),
            )
            .with_animation(
                SharedString::from(format!("cfm-anim-{}", self.confirm_anim_epoch)),
                Animation::new(if self.config.general.reduce_motion { Duration::from_millis(1) } else { DIALOG_OPEN }).with_easing(ease_out),
                |el, delta| el.opacity(delta).mt(px((1.0 - delta) * 8.0)),
            );

        div()
            .id("confirm-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000084))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.cancel_confirm(cx);
            }))
            .child(card)
    }
}

impl Render for VeyraShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.pending_slider_sync {
            self.pending_slider_sync = false;
            let vol = self.devices.audio.volume_percent as f32;
            self.volume_slider
                .update(cx, |s, cx| s.set_value(vol, window, cx));
            if let Some(br) = self.devices.brightness_percent {
                self.brightness_slider
                    .update(cx, |s, cx| s.set_value(br as f32, window, cx));
            }
        }

        let p = self.palette;
        let ui_font = SharedString::from(self.resolved_ui_font.clone());

        // Split-pane views manage their own full-height scrolling columns seamlessly edge-to-edge!
        let full_bleed = matches!(
            self.active_section,
            NavSection::Discover
                | NavSection::AppImages
                | NavSection::Applications
                | NavSection::Fonts
                | NavSection::Services
                | NavSection::Settings
        );

        let active_view: AnyElement = if self.loading_sections.contains(&self.active_section)
            && !self.loaded_sections.contains(&self.active_section) {
            crate::widgets::loading_rows("Reading system data…", &p, self.config.general.reduce_motion).into_any_element()
        } else { match self.active_section {
            NavSection::Overview => views::overview::render_overview(self, window, cx).into_any_element(),
            NavSection::Discover => {
                views::discover::render_discover(self, window, cx).into_any_element()
            }
            NavSection::AppImages => {
                views::appimages::render_appimages(self, window, cx).into_any_element()
            }
            NavSection::Applications => {
                views::packages::render_applications(self, window, cx).into_any_element()
            }
            NavSection::Displays => views::displays::render(self, window, cx).into_any_element(),
            NavSection::Startup => views::startup::render(self, window, cx).into_any_element(),
            NavSection::Appearance => views::personal::appearance(self, cx).into_any_element(),
            NavSection::Backups => views::personal::backups(self, cx).into_any_element(),
            NavSection::Health => views::health::render(self, cx).into_any_element(),
            NavSection::Printers => views::printing::render(self, window, cx).into_any_element(),
            NavSection::Fonts => views::fonts::render_fonts(self, window, cx).into_any_element(),
            NavSection::Updates => views::packages::render_updates(self, cx).into_any_element(),
            NavSection::Monitor => {
                views::monitor::render_monitor(self, window, cx).into_any_element()
            }
            NavSection::Services => {
                views::services::render_services(self, window, cx).into_any_element()
            }
            NavSection::Connectivity => {
                views::connectivity::render_connectivity(self, cx).into_any_element()
            }
            NavSection::DevicesPower => views::devices::render_devices(self, cx).into_any_element(),
            NavSection::StorageCleaner => {
                views::storage::render_storage(self, cx).into_any_element()
            }
            NavSection::Settings => {
                views::settings::render_settings(self, window, cx).into_any_element()
            }
        }};

        let active_view = if self.config.general.reduce_motion {
            active_view
        } else {
            div().w_full().flex().justify_center().when(full_bleed, |el| el.h_full())
                .child(active_view)
                .with_animation(
                    SharedString::from(format!("page-{}", self.active_section.title())),
                    Animation::new(Duration::from_millis(110)).with_easing(ease_out),
                    |el, t| el.opacity(0.7 + 0.3 * t),
                ).into_any_element()
        };

        div()
            .id("veyra-root")
            .track_focus(&self.focus_handle)
            .key_context("Veyra")
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                this.handle_overlay_key_down(ev, window, cx);
            }))
            .on_action(cx.listener(|_, _: &QuitApp, _, cx| cx.quit()))
            .on_action(cx.listener(|this, _: &ToggleCommandPalette, window, cx| {
                this.toggle_command_palette(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CloseOverlay, _, cx| {
                this.close_overlay(cx);
            }))
            .on_action(cx.listener(|this, _: &RefreshActive, _, cx| {
                this.refresh_active(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleTheme, window, cx| {
                this.toggle_dark_light(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                this.toggle_sidebar(cx);
            }))
            .on_action(cx.listener(|this, _: &GoOverview, _, cx| {
                this.navigate(NavSection::Overview, cx);
            }))
            .on_action(cx.listener(|this, _: &GoDiscover, _, cx| {
                this.navigate(NavSection::Discover, cx);
            }))
            .on_action(cx.listener(|this, _: &GoAppImages, _, cx| {
                this.navigate(NavSection::AppImages, cx);
            }))
            .on_action(cx.listener(|this, _: &GoApps, _, cx| {
                this.navigate(NavSection::Applications, cx);
            }))
            .on_action(cx.listener(|this, _: &GoFonts, _, cx| {
                this.navigate(NavSection::Fonts, cx);
            }))
            .on_action(cx.listener(|this, _: &GoUpdates, _, cx| {
                this.navigate(NavSection::Updates, cx);
            }))
            .on_action(cx.listener(|this, _: &GoMonitor, _, cx| {
                this.navigate(NavSection::Monitor, cx);
            }))
            .on_action(cx.listener(|this, _: &GoServices, _, cx| {
                this.navigate(NavSection::Services, cx);
            }))
            .on_action(cx.listener(|this, _: &GoConnectivity, _, cx| {
                this.navigate(NavSection::Connectivity, cx);
            }))
            .on_action(cx.listener(|this, _: &GoDevices, _, cx| {
                this.navigate(NavSection::DevicesPower, cx);
            }))
            .on_action(cx.listener(|this, _: &GoStorage, _, cx| {
                this.navigate(NavSection::StorageCleaner, cx);
            }))
            .on_action(cx.listener(|this, _: &GoSettings, _, cx| {
                this.navigate(NavSection::Settings, cx);
            }))
            .relative()
            .size_full()
            .text_color(p.text_primary)
            .font_family(ui_font)
            .flex()
            .flex_col()
            // Unified edge-to-edge top bar (just like Lycoris)
            .child(self.render_unified_topbar(window, cx))
            // Body: Sidebar + Active Canvas (+ optional live task drawer)
            .child(
                h_flex()
                    .flex_1()
                    .w_full()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.render_sidebar(cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_hidden()
                            .child(if full_bleed {
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .overflow_hidden()
                                    .child(active_view)
                                    .into_any_element()
                            } else {
                                div()
                                    .bg(p.bg_canvas)
                                    .flex_1()
                                    .min_h_0()
                                    .min_w_0()
                                    .w_full()
                                    .px(px(if window.viewport_size().width < px(1060.) { 22. } else { 36. }))
                                    .py(px(24.0))
                                    .overflow_y_scrollbar()
                                    .id(self.active_section.title())
                                    .child(
                                        div()
                                            .w_full()
                                            .flex()
                                            .justify_center()
                                            .child(active_view),
                                    )
                                    .into_any_element()
                            })
                            .when(self.command_drawer.open, |el| {
                                el.child(self.render_command_drawer(cx))
                            }),
                    ),
            )
            // Unified edge-to-edge bottom status bar
            .child(self.render_statusbar(cx))
            // Floating animated Command Palette
            .when(self.command_palette_open, |el| {
                el.child(self.render_command_palette(cx))
            })
            // Floating Organize & Migrate AppImages modal
            .when(self.organize_modal_open, |el| {
                el.child(views::appimages::render_organize_modal(self, window, cx))
            })
            // Floating Confirmation Modal for destructive actions
            .when_some(self.confirm_dialog.as_ref(), |el, dialog| {
                el.child(self.render_confirm_dialog(dialog, cx))
            })
    }
}

fn read_font_bytes_for_live_registration(paths: &[std::path::PathBuf]) -> Vec<Cow<'static, [u8]>> {
    paths
        .iter()
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "ttf" | "otf"))
        })
        .take(24)
        .filter_map(|p| {
            let meta = std::fs::metadata(p).ok()?;
            if meta.len() > 12 * 1024 * 1024 {
                return None;
            }
            std::fs::read(p).ok().map(Cow::Owned)
        })
        .collect()
}
