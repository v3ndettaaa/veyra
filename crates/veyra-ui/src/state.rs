use gpui_kit::actions;
use gpui_kit::component::IconName;
use std::collections::VecDeque;
use veyra_appimage::AppImageItem;
use veyra_packages::{PackageSource, UpgradeAction};
use veyra_system::{CleanupTarget, ServiceScope};

actions!(
    veyra,
    [
        QuitApp,
        ToggleCommandPalette,
        CloseOverlay,
        RefreshActive,
        ToggleTheme,
        ToggleSidebar,
        GoOverview,
        GoAppImages,
        GoApps,
        GoUpdates,
        GoMonitor,
        GoServices,
        GoConnectivity,
        GoDevices,
        GoStorage,
        GoSettings,
    ]
);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NavSection {
    Overview,
    Monitor,
    Services,
    AppImages,
    Applications,
    Updates,
    Connectivity,
    DevicesPower,
    StorageCleaner,
    Settings,
}

impl NavSection {
    pub fn title(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Monitor => "Monitor",
            Self::Services => "Services",
            Self::AppImages => "AppImages",
            Self::Applications => "Applications",
            Self::Updates => "Updates",
            Self::Connectivity => "Connectivity",
            Self::DevicesPower => "Devices & Power",
            Self::StorageCleaner => "Storage & Clean",
            Self::Settings => "Settings",
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Self::Overview => IconName::LayoutDashboard,
            Self::Monitor => IconName::Cpu,
            Self::Services => IconName::SquareTerminal,
            Self::AppImages => IconName::Inbox,
            Self::Applications => IconName::FolderOpen,
            Self::Updates => IconName::RotateCw,
            Self::Connectivity => IconName::Network,
            Self::DevicesPower => IconName::BatteryCharging,
            Self::StorageCleaner => IconName::HardDrive,
            Self::Settings => IconName::Settings,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Appearance,
    Typography,
    AppImages,
    About,
}

impl SettingsTab {
    pub const ALL: [Self; 5] = [
        Self::General,
        Self::Appearance,
        Self::Typography,
        Self::AppImages,
        Self::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Typography => "Typography",
            Self::AppImages => "AppImages",
            Self::About => "About",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppImageFilter {
    All,
    Managed,
    Inbox,
    Duplicates,
}

impl AppImageFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Managed, Self::Inbox, Self::Duplicates];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Managed => "Managed",
            Self::Inbox => "Inbox",
            Self::Duplicates => "Duplicates",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceTab {
    System,
    User,
    Autostart,
}

impl ServiceTab {
    pub fn as_scope(self) -> Option<ServiceScope> {
        match self {
            Self::System => Some(ServiceScope::System),
            Self::User => Some(ServiceScope::User),
            Self::Autostart => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceFilter {
    All,
    Active,
    Failed,
    Inactive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessSort {
    Cpu,
    Memory,
    Name,
    Pid,
}

#[derive(Debug, Clone, Default)]
pub struct TelemetryHistory {
    pub cpu: VecDeque<f32>,
    pub mem: VecDeque<f32>,
    pub net_rx_kib: VecDeque<f32>,
}

impl TelemetryHistory {
    const CAP: usize = 48;

    pub fn push(&mut self, cpu: f32, mem: f32, net_rx_bytes: f64) {
        if self.cpu.len() >= Self::CAP {
            self.cpu.pop_front();
        }
        if self.mem.len() >= Self::CAP {
            self.mem.pop_front();
        }
        if self.net_rx_kib.len() >= Self::CAP {
            self.net_rx_kib.pop_front();
        }
        self.cpu.push_back(cpu.clamp(0.0, 100.0));
        self.mem.push_back(mem.clamp(0.0, 100.0));
        self.net_rx_kib.push_back((net_rx_bytes / 1024.0) as f32);
    }
}

#[derive(Debug, Clone, Default)]
pub struct CommandDrawerState {
    pub open: bool,
    pub running: bool,
    pub title: String,
    pub lines: Vec<String>,
    pub exit_code: Option<i32>,
}

impl CommandDrawerState {
    pub fn start(&mut self, title: impl Into<String>) {
        self.open = true;
        self.running = true;
        self.title = title.into();
        self.lines.clear();
        self.exit_code = None;
    }

    pub fn push_line(&mut self, line: String) {
        self.lines.push(line);
        if self.lines.len() > 400 {
            let drain = self.lines.len() - 400;
            self.lines.drain(0..drain);
        }
    }

    pub fn finish(&mut self, code: i32) {
        self.running = false;
        self.exit_code = Some(code);
    }
}

#[derive(Debug, Clone)]
pub enum CommandAction {
    Navigate(NavSection),
    ToggleTheme,
    RefreshAll,
    CheckUpdates,
    RescanAppImages,
    ToggleWifi,
    ToggleBluetooth,
    ToggleMute,
    LaunchAppImage(String),
}

#[derive(Clone)]
pub struct PaletteCommand {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub shortcut: Option<(&'static str, &'static str)>,
    pub icon: IconName,
    pub action: CommandAction,
}

#[derive(Clone)]
pub enum ConfirmAction {
    UninstallAppImage(Box<AppImageItem>),
    CleanDuplicateAppImages,
    UninstallPackage(UpgradeAction),
    RunCleanup(CleanupTarget),
    RemoveArchOrphans,
    KillProcess { pid: u32, name: String },
}

#[derive(Clone)]
pub struct ConfirmDialog {
    pub title: String,
    pub message: String,
    pub detail: Option<String>,
    pub confirm_label: String,
    pub action: ConfirmAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageFilterMode {
    GuiApps,
    AllPackages,
    ExplicitOnly,
}

impl PackageFilterMode {
    pub const ALL: [Self; 3] = [Self::GuiApps, Self::ExplicitOnly, Self::AllPackages];

    pub fn label(self) -> &'static str {
        match self {
            Self::GuiApps => "GUI Apps",
            Self::ExplicitOnly => "Explicit",
            Self::AllPackages => "All Packages",
        }
    }
}

pub fn source_badge_tint(
    source: PackageSource,
    p: &veyra_theme::VeyraPalette,
) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    match source {
        PackageSource::PacmanOfficial => (p.info_wash, p.info),
        PackageSource::ArchAur => (p.warning_wash, p.warning),
        PackageSource::Flatpak => (p.accent_wash, p.accent),
        PackageSource::Snap => (p.danger_wash, p.danger),
        PackageSource::Apt => (p.warning_wash, p.warning),
        PackageSource::Dnf => (p.info_wash, p.info),
        PackageSource::Zypper => (p.success_wash, p.success),
        PackageSource::LocalDesktop => (p.bg_selected, p.text_secondary),
    }
}
