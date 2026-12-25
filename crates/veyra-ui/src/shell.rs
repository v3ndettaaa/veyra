use crate::state::*;
use crate::views;
use crate::widgets::{BtnTone, keycap, keycap_pair, status_dot, tag, veyra_btn, veyra_icon_btn};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use smol::Timer;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use veyra_appimage::{
    AppImageItem, AppImageManager, SandboxMode, ScanReport, UpdateAvailability, apply_update,
    check_for_update, extract_cached_preview_icon,
};
use veyra_core::{
    AccentPreset, DistroInfo, SystemCapabilities, ThemePreference, UiDensity, VeyraConfig,
    format_bytes, run_streaming, spawn_detached,
};
use veyra_packages::{
    InstalledPackage, PackageInventory, PackageSource, PendingUpdate, UpgradeAction,
    check_all_updates, inspect_flatpak_permissions, list_arch_orphans, load_package_inventory,
};
use veyra_system::{
    AutostartEntry, BluetoothSnapshot, CleanupTarget, DevicesSnapshot, NetworkSnapshot,
    PowerProfile, ServiceScope, SystemSnapshot, SystemTelemetry, SystemdUnit, bluetooth_connect,
    bluetooth_disconnect, bluetooth_set_power, control_unit, execute_cleanup, fetch_unit_logs,
    kill_process, list_autostart, list_systemd_units, load_bluetooth_snapshot,
    load_devices_snapshot, load_network_snapshot, scan_cleanup_targets, set_brightness_percent,
    set_default_audio_sink, set_power_profile, set_volume_percent, terminate_process,
    toggle_autostart, toggle_mic_mute, toggle_volume_mute, wifi_connect, wifi_set_enabled,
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
    pub appimage_filter: AppImageFilter,
    pub selected_appimage_id: Option<String>,
    pub appimage_updates: HashMap<String, UpdateAvailability>,

    // Packages & Updates
    pub packages: PackageInventory,
    pub packages_loading: bool,
    pub pkg_filter_mode: PackageFilterMode,
    pub pkg_source_filter: Option<PackageSource>,
    pub selected_pkg_id: Option<String>,
    pub selected_flatpak_perms: Vec<String>,
    pub pending_updates: Vec<PendingUpdate>,
    pub checking_updates: bool,
    pub updates_checked: bool,
    pub arch_orphans: Vec<String>,

    // Services & Startup
    pub service_tab: ServiceTab,
    pub service_filter: ServiceFilter,
    pub system_units: Vec<SystemdUnit>,
    pub user_units: Vec<SystemdUnit>,
    pub autostart_entries: Vec<AutostartEntry>,
    pub selected_unit_name: Option<String>,
    pub selected_unit_logs: Vec<String>,

    // Connectivity, Devices, Storage
    pub network: NetworkSnapshot,
    pub bluetooth: BluetoothSnapshot,
    pub devices: DevicesSnapshot,
    pub cleanup_targets: Vec<CleanupTarget>,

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
        let service_search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter units…"));
        let font_search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter system fonts…"));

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
        for inp in [
            &appimage_search,
            &ai_update_url_input,
            &ai_args_input,
            &ai_env_input,
            &pkg_search,
            &proc_search,
            &service_search,
            &font_search,
        ] {
            subs.push(cx.subscribe_in(inp, window, |this, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change | InputEvent::Focus | InputEvent::Blur) {
                    cx.notify();
                }
                let _ = this;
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

        let focus_handle = cx.focus_handle();

        // Allow optional initial section via VEYRA_INITIAL_VIEW env var (useful for QA screenshots!)
        let initial_section = match std::env::var("VEYRA_INITIAL_VIEW")
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "appimages" => NavSection::AppImages,
            "applications" | "apps" => NavSection::Applications,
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
            "about" => SettingsTab::About,
            _ => SettingsTab::Appearance,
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
            appimage_filter: AppImageFilter::All,
            selected_appimage_id: None,
            appimage_updates: HashMap::new(),
            packages: PackageInventory::default(),
            packages_loading: true,
            pkg_filter_mode: PackageFilterMode::GuiApps,
            pkg_source_filter: None,
            selected_pkg_id: None,
            selected_flatpak_perms: Vec::new(),
            pending_updates: Vec::new(),
            checking_updates: false,
            updates_checked: false,
            arch_orphans: Vec::new(),
            service_tab: ServiceTab::System,
            service_filter: ServiceFilter::All,
            system_units: Vec::new(),
            user_units: Vec::new(),
            autostart_entries: Vec::new(),
            selected_unit_name: None,
            selected_unit_logs: Vec::new(),
            network: NetworkSnapshot::default(),
            bluetooth: BluetoothSnapshot::default(),
            devices: DevicesSnapshot::default(),
            cleanup_targets: Vec::new(),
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
            command_drawer: CommandDrawerState::default(),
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
            focus_handle,
            _subscriptions: subs,
        };

        shell.start_telemetry_loop(cx);
        shell.rescan_appimages(cx);
        shell.reload_packages(cx);
        shell.reload_connectivity(cx);
        shell.reload_devices(cx);
        shell.reload_services(cx);
        shell.reload_cleaner(cx);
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
        self.active_section = section;
        self.command_palette_open = false;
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
            ConfirmAction::CleanDuplicateAppImages => self.clean_duplicate_appimages(cx),
            ConfirmAction::UninstallPackage(act) => self.run_upgrade_action(act, cx),
            ConfirmAction::RunCleanup(target) => self.run_cleanup(target, cx),
            ConfirmAction::RemoveArchOrphans => self.remove_arch_orphans(cx),
            ConfirmAction::KillProcess { pid, name } => {
                self.signal_process(pid, &name, true, cx);
            }
        }
    }

    pub fn close_overlay(&mut self, cx: &mut Context<Self>) {
        if self.confirm_dialog.take().is_some() {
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
            NavSection::AppImages => self.rescan_appimages(cx),
            NavSection::Applications => self.reload_packages(cx),
            NavSection::Updates => self.trigger_check_updates(cx),
            NavSection::Services => self.reload_services(cx),
            NavSection::Connectivity => self.reload_connectivity(cx),
            NavSection::DevicesPower => self.reload_devices(cx),
            NavSection::StorageCleaner => self.reload_cleaner(cx),
            NavSection::Monitor | NavSection::Settings => {}
        }
    }

    // ---------- Theme & Font Live Controls ----------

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
        let _ = self.config.save();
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
        let _ = self.config.save();
        self.status_message = "Changes apply immediately".to_string();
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
            let report = cx
                .background_executor()
                .spawn(async move { AppImageManager::new(cfg).scan() })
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
                        item.resolved_icon = Some(icon);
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
            let (inv, orphans) = cx
                .background_executor()
                .spawn(async move {
                    let inv = load_package_inventory(&caps);
                    let orphans = list_arch_orphans(&caps);
                    (inv, orphans)
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.packages = inv;
                shell.packages_loading = false;
                shell.arch_orphans = orphans;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_package(&mut self, id: &str, cx: &mut Context<Self>) {
        self.selected_pkg_id = Some(id.to_string());
        self.selected_flatpak_perms.clear();
        if let Some(pkg) = self.packages.packages.iter().find(|p| p.id == id).cloned()
            && pkg.source == PackageSource::Flatpak
        {
            let app_id = pkg.name.clone();
            cx.spawn(async move |this, cx| {
                let perms = cx
                    .background_executor()
                    .spawn(async move { inspect_flatpak_permissions(&app_id) })
                    .await;
                let _ = this.update(cx, |shell, cx| {
                    shell.selected_flatpak_perms = perms;
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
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
        cx.notify();

        let caps = self.capabilities.clone();
        cx.spawn(async move |this, cx| {
            let updates = cx
                .background_executor()
                .spawn(async move { check_all_updates(&caps) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.checking_updates = false;
                shell.updates_checked = true;
                let count = updates.len();
                shell.pending_updates = updates;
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
        cx.spawn(async move |this, cx| {
            let (sys, usr, auto) = cx
                .background_executor()
                .spawn(async move {
                    (
                        list_systemd_units(ServiceScope::System),
                        list_systemd_units(ServiceScope::User),
                        list_autostart(),
                    )
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.system_units = sys;
                shell.user_units = usr;
                shell.autostart_entries = auto;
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

    pub fn toggle_autostart_entry(
        &mut self,
        entry: AutostartEntry,
        enable: bool,
        cx: &mut Context<Self>,
    ) {
        match toggle_autostart(&entry, enable) {
            Ok(()) => {
                self.status_message = format!(
                    "{} {}",
                    if enable { "Enabled" } else { "Disabled" },
                    entry.name
                );
                self.reload_services(cx);
            }
            Err(e) => self.status_message = format!("Autostart update failed: {e}"),
        }
        cx.notify();
    }

    pub fn reload_connectivity(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let (net, bt) = cx
                .background_executor()
                .spawn(async move { (load_network_snapshot(), load_bluetooth_snapshot()) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.network = net;
                shell.bluetooth = bt;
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
        cx.spawn(async move |this, cx| {
            let dev = cx
                .background_executor()
                .spawn(async move { load_devices_snapshot() })
                .await;
            let _ = this.update(cx, |shell, cx| {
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
            let targets = cx
                .background_executor()
                .spawn(async move { scan_cleanup_targets(&caps) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.cleanup_targets = targets;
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
                id: "nav-appimages".into(),
                title: "Go to AppImages".into(),
                subtitle: "Organize, integrate & delta-update with zsync".into(),
                shortcut: Some(("Ctrl", "2")),
                icon: IconName::Inbox,
                action: CommandAction::Navigate(NavSection::AppImages),
            },
            PaletteCommand {
                id: "nav-apps".into(),
                title: "Go to Applications".into(),
                subtitle: "Browse Pacman, AUR, Flatpak, Snap, APT, DNF".into(),
                shortcut: Some(("Ctrl", "3")),
                icon: IconName::FolderOpen,
                action: CommandAction::Navigate(NavSection::Applications),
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
                subtitle: "Systemd units, journalctl logs, autostart".into(),
                shortcut: Some(("Ctrl", "6")),
                icon: IconName::SquareTerminal,
                action: CommandAction::Navigate(NavSection::Services),
            },
            PaletteCommand {
                id: "nav-conn".into(),
                title: "Go to Connectivity".into(),
                subtitle: "Wi-Fi, NetworkManager, open sockets, Bluetooth".into(),
                shortcut: Some(("Ctrl", "7")),
                icon: IconName::Network,
                action: CommandAction::Navigate(NavSection::Connectivity),
            },
            PaletteCommand {
                id: "nav-dev".into(),
                title: "Go to Devices & Power".into(),
                subtitle: "PipeWire audio, displays, brightness, battery".into(),
                shortcut: Some(("Ctrl", "8")),
                icon: IconName::BatteryCharging,
                action: CommandAction::Navigate(NavSection::DevicesPower),
            },
            PaletteCommand {
                id: "nav-storage".into(),
                title: "Go to Storage & Clean".into(),
                subtitle: "Disks, caches, orphans, cleanup".into(),
                shortcut: Some(("Ctrl", "9")),
                icon: IconName::HardDrive,
                action: CommandAction::Navigate(NavSection::StorageCleaner),
            },
            PaletteCommand {
                id: "nav-settings".into(),
                title: "Open Settings".into(),
                subtitle: "Theme, accent, translucency, Google Sans & system fonts".into(),
                shortcut: Some(("Ctrl", ",")),
                icon: IconName::Settings,
                action: CommandAction::Navigate(NavSection::Settings),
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
                subtitle: "Poll official repos, AUR, Flatpak, and Snap".into(),
                shortcut: None,
                icon: IconName::RotateCw,
                action: CommandAction::CheckUpdates,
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
            CommandAction::RescanAppImages => {
                self.navigate(NavSection::AppImages, cx);
                self.rescan_appimages(cx);
            }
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

    fn render_unified_topbar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &self.palette;
        let sidebar_w = if self.sidebar_collapsed { 52.0 } else { 224.0 };
        let compact = window.viewport_size().width < px(1020.);
        let brand = img(SharedString::from("icons/veyra-256.png")).size(px(23.)).flex_shrink_0();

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
                    .min_w(px(sidebar_w + if compact { 220. } else { 330. }))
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
                                            .child(self.active_section.title()),
                                    )
                                    .into_any_element()
                            }),
                    )
                    // Contextual borderless ghost toolbar actions
                    .child(
                        h_flex()
                            .px(px(8.0))
                            .gap(px(2.0))
                            .items_center()
                            .flex_shrink_0()
                            .child(
                                veyra_btn(
                                    "tb-check-upd",
                                    if self.checking_updates {
                                        "Checking…"
                                    } else if compact {
                                        "Updates"
                                    } else {
                                        "Check updates"
                                    },
                                    Some(IconName::RotateCw),
                                    BtnTone::Ghost,
                                    p,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.trigger_check_updates(cx);
                                })),
                            )
                            .child(
                                veyra_btn(
                                    "tb-scan-ai",
                                    if compact { "Scan" } else { "Scan AppImages" },
                                    Some(IconName::Inbox),
                                    BtnTone::Ghost,
                                    p,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.rescan_appimages(cx);
                                    this.navigate(NavSection::AppImages, cx);
                                })),
                            ),
                    ),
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
                p.bg_selected
            } else {
                hsla(0., 0., 0., 0.)
            };
            let hover_bg = if active { p.bg_selected } else { p.bg_hover };
            let icon_fg = if active { p.text_primary } else { p.text_muted };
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
                .when(collapsed, |el| el.tooltip(move |window, cx| Tooltip::new(section.title()).build(window, cx)))
                .w_full()
                .h(px(32.0))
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
                .active(move |s| s.bg(p.bg_selected))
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
                .pt(px(14.0))
                .pb(px(4.0))
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text_muted)
                .child(label)
        };

        let ai_count = Some(self.appimage_report.items.len());
        let app_count = if self.packages.gui_app_count > 0 {
            Some(self.packages.gui_app_count)
        } else {
            None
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
                    .id("nav-scroll")
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(8.0))
                    .py(px(10.0))
                    .gap(px(2.0))
                    // Top primary items (just like Lycoris Inbox / Search)
                    .child(nav_row(NavSection::Overview, None, cx))
                    .child(nav_row(NavSection::Updates, upd_count, cx))
                    // Software group
                    .when(!collapsed, |el| el.child(group_label("Software")))
                    .child(nav_row(NavSection::AppImages, ai_count, cx))
                    .child(nav_row(NavSection::Applications, app_count, cx))
                    // System group
                    .when(!collapsed, |el| el.child(group_label("System")))
                    .child(nav_row(NavSection::Monitor, None, cx))
                    .child(nav_row(NavSection::Services, None, cx))
                    .child(nav_row(NavSection::StorageCleaner, None, cx))
                    // Hardware group
                    .when(!collapsed, |el| el.child(group_label("Hardware")))
                    .child(nav_row(NavSection::Connectivity, None, cx))
                    .child(nav_row(NavSection::DevicesPower, None, cx)),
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
        for line in dr.lines.iter().rev().take(12).rev() {
            log_col = log_col.child(
                div()
                    .text_xs()
                    .font_family(mono.clone())
                    .text_color(p.text_secondary)
                    .truncate()
                    .child(line.clone()),
            );
        }

        v_flex()
            .w_full()
            .h(px(184.0))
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
                    .child(
                        h_flex()
                            .gap(px(8.0))
                            .items_center()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text_primary)
                                    .child(if dr.title.is_empty() {
                                        "Task output".to_string()
                                    } else {
                                        dr.title.clone()
                                    }),
                            )
                            .child(badge),
                    )
                    .child(
                        veyra_icon_btn("drawer-close", IconName::Close, "Close task output", false, p).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.command_drawer.open = false;
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(6.0))
                    .bg(p.bg_input)
                    .border_1()
                    .border_color(p.hairline)
                    .overflow_hidden()
                    .child(log_col),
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
                query.is_empty()
                    || c.title.to_lowercase().contains(&query)
                    || c.subtitle.to_lowercase().contains(&query)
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
                    .child(list)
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
                Animation::new(DIALOG_OPEN).with_easing(ease_out),
                |el, delta| el.opacity(delta).mt(px((1.0 - delta) * 8.0)),
            );

        div()
            .id("palette-backdrop")
            .absolute()
            .inset_0()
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
        let danger_btn_bg: Hsla = if p.is_dark {
            rgba(0xDC2626D8).into()
        } else {
            rgb(0xDC2626).into()
        };
        let danger_btn_hover: Hsla = rgb(0xEF4444).into();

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
                                            .bg(p.danger_wash)
                                            .border_1()
                                            .border_color(p.danger)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .flex_shrink_0()
                                            .child(
                                                Icon::new(IconName::TriangleAlert)
                                                    .size(px(15.0))
                                                    .text_color(p.danger),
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
                                        .truncate()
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
                                            .bg(danger_btn_bg)
                                            .hover(move |s| s.bg(danger_btn_hover))
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(0xFFFFFF))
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
                Animation::new(DIALOG_OPEN).with_easing(ease_out),
                |el, delta| el.opacity(delta).mt(px((1.0 - delta) * 8.0)),
            );

        div()
            .id("confirm-backdrop")
            .absolute()
            .inset_0()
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
            NavSection::AppImages
                | NavSection::Applications
                | NavSection::Services
                | NavSection::Settings
        );

        let active_view: AnyElement = match self.active_section {
            NavSection::Overview => views::overview::render_overview(self, window, cx).into_any_element(),
            NavSection::AppImages => {
                views::appimages::render_appimages(self, window, cx).into_any_element()
            }
            NavSection::Applications => {
                views::packages::render_applications(self, window, cx).into_any_element()
            }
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
            .on_action(cx.listener(|this, _: &GoAppImages, _, cx| {
                this.navigate(NavSection::AppImages, cx);
            }))
            .on_action(cx.listener(|this, _: &GoApps, _, cx| {
                this.navigate(NavSection::Applications, cx);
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
                                    .id(self.active_section.title())
                                    .bg(p.bg_canvas)
                                    .flex_1()
                                    .min_h_0()
                                    .min_w_0()
                                    .w_full()
                                    .overflow_y_scroll()
                                    .px(px(if window.viewport_size().width < px(1060.) { 22. } else { 36. }))
                                    .py(px(24.0))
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
            // Floating Confirmation Modal for destructive actions
            .when_some(self.confirm_dialog.as_ref(), |el, dialog| {
                el.child(self.render_confirm_dialog(dialog, cx))
            })
    }
}
