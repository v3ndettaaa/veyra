use gpui_kit::actions;
use gpui_kit::component::IconName;
use std::collections::VecDeque;
use std::path::PathBuf;
use veyra_appimage::AppImageItem;
use veyra_packages::{PackageSource, UpgradeAction, VeyraReleaseInfo};
use veyra_system::{
    BlockDisk, CleanupTarget, FirewallBackend, FontFamilyInfo, ServiceScope, SnapshotBackend,
};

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
        GoDiscover,
        GoAppImages,
        GoApps,
        GoFonts,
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
    Displays,
    Startup,
    Appearance,
    Backups,
    Overview,
    Health,
    Printers,
    Discover,
    Monitor,
    Services,
    AppImages,
    Applications,
    Fonts,
    Updates,
    Connectivity,
    DevicesPower,
    StorageCleaner,
    Settings,
}

impl NavSection {
    pub fn title(self) -> &'static str {
        match self {
            Self::Displays => "Displays",
            Self::Startup => "Startup Apps",
            Self::Appearance => "Appearance",
            Self::Backups => "Backup & Restore",
            Self::Overview => "Overview",
            Self::Health => "System Health",
            Self::Printers => "Printers & Scanners",
            Self::Discover => "Discover Apps",
            Self::Monitor => "Monitor",
            Self::Services => "Services",
            Self::AppImages => "AppImages",
            Self::Applications => "Installed Apps",
            Self::Fonts => "Fonts",
            Self::Updates => "Updates",
            Self::Connectivity => "Connectivity",
            Self::DevicesPower => "Devices & Power",
            Self::StorageCleaner => "Storage & Clean",
            Self::Settings => "Settings",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Displays => "Arrange monitors, resolution, scaling and refresh rate",
            Self::Startup => "Choose apps to launch when you sign in",
            Self::Overview => "Quick actions and usage charts",
            Self::Health => "Check for problems and review fixes",
            Self::Updates => "Update Veyra and installed packages",
            Self::Discover => "Find and install new software",
            Self::Applications => "Remove apps, manage permissions and choose defaults",
            Self::AppImages => "Organize and update portable apps",
            Self::Appearance => "Wallpaper, themes, icons and mouse cursor",
            Self::Fonts => "Install fonts and set language defaults",
            Self::Connectivity => "Wi-Fi, Bluetooth, networks and firewall",
            Self::DevicesPower => "Sound, microphone, display and battery",
            Self::Printers => "Print jobs, printers and scanners",
            Self::Backups => "Save or restore preferences and fonts",
            Self::StorageCleaner => "Free space, manage drives and view snapshots",
            Self::Monitor => "Inspect running processes and resource use",
            Self::Services => "Manage systemd units, logs and startup apps",
            Self::Settings => "Veyra preferences, default apps and system input",
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Self::Displays => IconName::Maximize,
            Self::Startup => IconName::Play,
            Self::Appearance => IconName::Palette,
            Self::Backups => IconName::Undo,
            Self::Overview => IconName::LayoutDashboard,
            Self::Health => IconName::Heart,
            Self::Printers => IconName::FileText,
            Self::Discover => IconName::Globe,
            Self::Monitor => IconName::Cpu,
            Self::Services => IconName::SquareTerminal,
            Self::AppImages => IconName::Inbox,
            Self::Applications => IconName::FolderOpen,
            Self::Fonts => IconName::ALargeSmall,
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
    System,
    DefaultApps,
    About,
}

impl SettingsTab {
    pub const ALL: [Self; 7] = [
        Self::General,
        Self::Appearance,
        Self::Typography,
        Self::AppImages,
        Self::System,
        Self::DefaultApps,
        Self::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Veyra theme",
            Self::Typography => "Veyra fonts",
            Self::AppImages => "AppImages",
            Self::System => "System & Input",
            Self::DefaultApps => "Default Apps",
            Self::About => "About",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageTab {
    Overview,
    Analyzer,
}

impl StorageTab {
    pub const ALL: [Self; 2] = [Self::Overview, Self::Analyzer];

    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview & Cleanup",
            Self::Analyzer => "Disk Analyzer",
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
}

impl ServiceTab {
    pub fn as_scope(self) -> Option<ServiceScope> {
        match self {
            Self::System => Some(ServiceScope::System),
            Self::User => Some(ServiceScope::User),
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
    pub expanded: bool,
    pub running: bool,
    pub title: String,
    pub lines: Vec<String>,
    pub exit_code: Option<i32>,
    pub progress_percent: Option<f32>,
}

impl CommandDrawerState {
    pub fn start(&mut self, title: impl Into<String>) {
        self.open = true;
        self.running = true;
        self.title = title.into();
        self.lines.clear();
        self.exit_code = None;
        self.progress_percent = None;
    }

    pub fn push_line(&mut self, line: String) {
        if let Some(pct) = extract_progress_percent(&line) {
            self.progress_percent = Some(pct);
        }
        self.lines.push(line);
        if self.lines.len() > 1000 {
            let drain = self.lines.len() - 1000;
            self.lines.drain(0..drain);
        }
    }

    pub fn finish(&mut self, code: i32) {
        self.running = false;
        self.exit_code = Some(code);
        if code == 0 {
            self.progress_percent = Some(100.0);
        }
    }

    pub fn clear(&mut self) {
        if !self.running {
            self.lines.clear();
            self.exit_code = None;
            self.progress_percent = None;
        }
    }

    pub fn full_text(&self) -> String {
        self.lines.join("\n")
    }
}

fn extract_progress_percent(line: &str) -> Option<f32> {
    let bytes = line.as_bytes();
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'%' && idx > 0 {
            let mut start = idx;
            while start > 0 && (bytes[start - 1].is_ascii_digit() || bytes[start - 1] == b'.') {
                start -= 1;
            }
            if start < idx
                && let Ok(val) = line[start..idx].parse::<f32>()
                && (0.0..=100.0).contains(&val)
            {
                return Some(val);
            }
        }
    }
    None
}

#[derive(Debug, Clone)]
pub enum CommandAction {
    Navigate(NavSection),
    ToggleTheme,
    RefreshAll,
    CheckUpdates,
    CheckVeyraUpdate,
    RescanAppImages,
    OpenOrganizeAppImages,
    ImportFonts,
    LanguageFonts,
    OpenSystemSettings,
    OpenDefaultApps,
    OpenDiskAnalyzer,
    SwitchKeyboardLayout,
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
    Startup(Box<veyra_system::startup::Item>, veyra_system::startup::Action),
    Desktop(veyra_system::appearance::Kind, String, veyra_system::appearance::Backend),
    RestoreSnapshot(Box<veyra_system::backup::Snapshot>, veyra_system::backup::Selection),
    UninstallAppImage(Box<AppImageItem>),
    Print(veyra_system::printing::Action),
    ApplyLanguageFonts,
    CleanDuplicateAppImages,
    RestoreMigrationBackup,
    InstallPackage(UpgradeAction),
    UninstallPackage(UpgradeAction),
    ResetFlatpakPermissions { app_id: String, display_name: String },
    InstallVeyraUpdate(Box<VeyraReleaseInfo>),
    RunCleanup(CleanupTarget),
    TrashDiskItem { path: PathBuf, label: String },
    RemoveArchOrphans,
    RemoveUserFont(Box<FontFamilyInfo>),
    ApplyGtkFont { family: String, mono: bool },
    EjectDisk(Box<BlockDisk>),
    CreateSnapshot { backend: SnapshotBackend, note: String },
    ToggleFirewall { backend: FirewallBackend, enable: bool },
    ForgetWifi(String),
    SetNtp(bool),
    SetTimezone(String),
    SetHostname(String),
    KillProcess { pid: u32, name: String },
}

impl ConfirmAction {
    pub fn is_destructive(&self) -> bool {
        match self {
            Self::Startup(_, action) => matches!(action, veyra_system::startup::Action::Remove),
            Self::Print(action) => matches!(
                action,
                veyra_system::printing::Action::Remove(_) | veyra_system::printing::Action::Cancel(_)
            ),
            Self::Desktop(..)
            | Self::ApplyLanguageFonts
            | Self::ApplyGtkFont { .. }
            | Self::InstallPackage(_)
            | Self::ResetFlatpakPermissions { .. }
            | Self::InstallVeyraUpdate(_)
            | Self::RestoreMigrationBackup
            | Self::EjectDisk(_)
            | Self::CreateSnapshot { .. }
            | Self::SetNtp(_)
            | Self::SetTimezone(_)
            | Self::SetHostname(_) => false,
            Self::ToggleFirewall { enable, .. } => !*enable,
            _ => true,
        }
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontHubTab {
    Installed,
    Google,
    NerdFonts,
    Defaults,
}

impl FontHubTab {
    pub const ALL: [Self; 4] = [Self::Installed, Self::Google, Self::NerdFonts, Self::Defaults];

    pub fn label(self) -> &'static str {
        match self {
            Self::Installed => "Installed",
            Self::Google => "Google",
            Self::NerdFonts => "Nerd",
            Self::Defaults => "Defaults",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstalledFontFilter {
    All,
    User,
    Mono,
    Variable,
    Disabled,
}

impl InstalledFontFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::User,
        Self::Mono,
        Self::Variable,
        Self::Disabled,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::User => "User",
            Self::Mono => "Mono",
            Self::Variable => "Variable",
            Self::Disabled => "Disabled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoogleFontCategory {
    Popular,
    Sans,
    Serif,
    Mono,
    Display,
    PersianArabic,
}

impl GoogleFontCategory {
    pub const ALL: [Self; 6] = [
        Self::Popular,
        Self::Sans,
        Self::Serif,
        Self::Mono,
        Self::Display,
        Self::PersianArabic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Popular => "Popular",
            Self::Sans => "Sans",
            Self::Serif => "Serif",
            Self::Mono => "Mono",
            Self::Display => "Display",
            Self::PersianArabic => "Persian",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NerdFontFilter {
    All,
    Installed,
    Available,
}

impl NerdFontFilter {
    pub const ALL: [Self; 3] = [Self::All, Self::Installed, Self::Available];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Installed => "Installed",
            Self::Available => "Available",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecimenPreset {
    Latin,
    Persian,
    Code,
    Glyphs,
}

impl SpecimenPreset {
    pub const ALL: [Self; 4] = [Self::Latin, Self::Persian, Self::Code, Self::Glyphs];

    pub fn label(self) -> &'static str {
        match self {
            Self::Latin => "Latin",
            Self::Persian => "فارسی",
            Self::Code => "Code",
            Self::Glyphs => "Glyphs",
        }
    }

    pub fn sample(self) -> &'static str {
        match self {
            Self::Latin => "Sphinx of black quartz, judge my vow.",
            Self::Persian => "تایپوگرافی دقیق، روح طراحی رابط کاربری لینوکس است.",
            Self::Code => "fn delta(a: usize, b: usize) -> bool { a != b && a >= 0 }",
            Self::Glyphs => "Aa Bb Cc Dd Ee Ff Gg 0123456789  != === => -> :: /* */",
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
