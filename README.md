<div align="center">

<p>
  <img src="assets/icons/veyra.svg" width="96" alt="Veyra icon" />
</p>

<h1>Veyra</h1>

<p>
  <strong>A modern, GPU-accelerated Linux Control Center, App Store, Fonts Hub &amp; AppImage Manager crafted with Rust and GPUI.</strong>
</p>

<p>
  <a href="https://github.com/v3ndettaaa/veyra/releases"><img src="https://img.shields.io/github/v/release/v3ndettaaa/veyra?style=for-the-badge&color=1BB5A6&labelColor=18181D" alt="Latest Release" /></a>
  <a href="#features"><img src="https://img.shields.io/badge/Rust-Edition_2024-18181D?style=for-the-badge&logo=rust&logoColor=EDEDF0" alt="Rust Edition 2024" /></a>
  <a href="https://gpui-kit.com"><img src="https://img.shields.io/badge/UI-GPUI_%2B_gpui--kit-18181D?style=for-the-badge&logo=wayland&logoColor=EDEDF0" alt="GPUI + gpui-kit" /></a>
  <a href="#distro-support"><img src="https://img.shields.io/badge/Platform-Linux_(Wayland_%2F_X11)-18181D?style=for-the-badge&logo=linux&logoColor=EDEDF0" alt="Linux Wayland and X11" /></a>
  <a href="#license"><img src="https://img.shields.io/badge/License-GPL--3.0-18181D?style=for-the-badge&color=18181D" alt="GPL-3.0 License" /></a>
</p>

<br />

<p align="center">
  <img src="docs/images/overview.png" alt="Veyra — Obsidian Dark Overview on Arch Linux + Hyprland + Serpantinum" width="900" />
</p>

<p align="center">
  <img src="docs/images/discover.png" alt="Veyra — Discover App Store across Pacman, AUR, and Flathub" width="442" />
  &nbsp;
  <img src="docs/images/appimages.png" alt="Veyra — AppImages Hub with zsync Binary Delta Updates" width="442" />
</p>

<p align="center">
  <img src="docs/images/fonts.png" alt="Veyra — Fonts Hub with Live Google Fonts Pre-Install Preview" width="442" />
  &nbsp;
  <img src="docs/images/storage.png" alt="Veyra — Storage, Drives, USB Eject & Btrfs Snapshots" width="442" />
</p>

<p align="center">
  <img src="docs/images/settings.png" alt="Veyra — Visual Theme Previews, Accents & System Controls" width="680" />
</p>

> *Quiet Obsidian glass aesthetic, 120 FPS Vulkan rendering, keyboard-first `Ctrl+K` navigation, unified multi-source app discovery, live Google Fonts preview, Btrfs &amp; hardware controls, and true binary-delta (`zsync`) AppImage updates — all in one native Linux desktop app.*

</div>

---

## Why Veyra?

Managing a modern Linux desktop usually means juggling a dozen disconnected tools: one app for AppImages, a software center for Flatpaks, terminal helpers for `pacman`/AUR/`apt`/`dnf`, a font viewer, a disk utility, a firewall GUI, a process monitor, a systemd TUI, and separate applets for Wi-Fi, Bluetooth, audio, and cleanup.

**Veyra** unifies them into a single cohesive, ultra-fast control center designed around calm typography, crisp dark &amp; light surfaces, transparent confirmation dialogs, and non-blocking native Rust backends.

---

## Features

[Release notes](CHANGELOG.md) · [Download the latest release](https://github.com/v3ndettaaa/veyra/releases/latest)

### Discover App Store &amp; Unified Software Management
- **Multi-Source App Store (Discover)** — browse and search across **Official distribution repositories** (`pacman`, `apt`, `dnf`, `zypper`), **AUR** (via AUR RPC v5 with non-interactive `paru`/`yay` + Polkit elevation), and **Flathub** (live v2 catalog with cached app icons, Verified publisher badges, categories, and popularity stats).
- **Clear Source Attribution &amp; Flatpak Sandbox Permissions** — inspect every installed app and package by origin, version, size, and install reason, plus toggle per-user **Flatpak sandbox permissions** directly inside Veyra (Network, Wayland, X11, PipeWire/Audio, GPU, Devices, Bluetooth, Home/Host/Downloads/Documents/Pictures folders, extra paths, and one-click `Reset defaults` via `flatpak override --user`).
- **Unified Update Center, Built-in Self-Updater &amp; Live Logs Drawer** — check pending updates across all active backends and **Veyra GitHub Releases** in parallel, apply SHA-256 verified atomic in-place self-updates with one-click restart (in **Settings → About** and **Updates**), and run system upgrades safely via Polkit (`pkexec`) with a scrollable, selectable, copyable, right-clickable live task output drawer.

### First-Class AppImage Hub (with Binary Delta Updates)
Replace separate AppImage managers completely — compatible out of the box with `~/Applications` (AppManager) and `~/AppImages` (Gear Lever) directories:
- **True `zsync` Delta Updates** — parses embedded `.upd_info` ELF sections and `.zsync` control files (including GitHub/GitLab Release `.zsync` assets) and downloads **only changed byte ranges** via HTTP Range requests, reusing unchanged local blocks and verifying SHA-1 before atomic swap &amp; one-click rollback.
- **Smart Organize &amp; Reversible Migration** — built-in **Organize &amp; Migrate** wizard detects existing AppManager / Gear Lever launchers, imports their launch flags and update URLs in place with automatic reversible backups (and one-click Restore), lets you selectively move new Inbox downloads, and optionally cleans older duplicate builds.
- **Smart Auto-Discovery &amp; Inbox** — detects both `*.AppImage` files and extensionless ELF AppImages (Type 1 &amp; Type 2), flags unorganized downloads, and groups older duplicate copies for one-click cleanup.
- **Native Desktop Integration** — extracts `.desktop` entries and crisp SVG/PNG icons safely via `unsquashfs`, integrates into your launcher, and performs clean uninstalls.
- **Per-App Launch Inspector** — configure custom CLI flags (e.g. `--ozone-platform=wayland`, `--no-sandbox`), environment variables, `--appimage-extract-and-run`, optional Bubblewrap/Firejail sandboxing, custom update URLs, and pins.

### Fonts Hub (Installed, Google Fonts, Nerd Fonts &amp; Defaults)
- **Virtualized High-Speed Library** — smoothly browse hundreds of installed Fontconfig families, toggle or remove user fonts, and import local `.ttf`, `.otf`, `.zip`, or `.tar.xz` font archives.
- **Live Google Fonts Pre-Install Preview** — explore 1,900+ Google Fonts across Sans, Serif, Monospace, Display, and Persian/Arabic categories, rendering real live specimens (**Latin, فارسی, Code, Glyphs**, or custom text at any size) *before* installing.
- **Nerd Fonts Installer** — one-click download and installation of popular patched developer Nerd Fonts directly into `~/.local/share/fonts`.
- **Non-Destructive System Safety** — never touches your custom Fontconfig rules; optional GTK font application uses an explicit confirmation dialog.

#### Per-language fonts

Open **Fonts → Defaults** or search for **Language fonts** with `Ctrl+K`. Choose **System defaults** for generic families and emoji, or search for a language by name or Fontconfig code. Choose Sans serif, Serif or Monospace. **Use** puts a family first, **Fallback** appends another and **Up** changes the order. The list uses installed Fontconfig language coverage and spacing information. Install missing families from the other Fonts tabs and return to Defaults.

Try custom text and inspect the mixed-language preview. **Current match** shows the live `fc-match` result. **Apply changes** lists all pending edits across languages before saving. For example, to check Persian and Arabic independently after applying, run

```bash
fc-match ':family=sans-serif:lang=fa'
fc-match ':family=sans-serif:lang=ar'
```

These rules affect applications using Fontconfig generic families. Applications must supply language information to distinguish shared scripts such as Persian and Arabic. Explicit fonts, application-specific rendering and other rules can affect results. Restart open apps after changes.

Veyra writes `00-veyra-fonts.conf` and keeps the previous choices in `99-veyra-fonts.conf.bak` under `$XDG_CONFIG_HOME/fontconfig/conf.d` (usually `~/.config/fontconfig/conf.d`). For configurations created in v2.0.0, choose **Update rules** to migrate `99-veyra-fonts.conf` ahead of desktop aliases without changing your selected families. Veyra refuses to overwrite manual edits. **Restore previous** stages the last version for review. Remove each family from a role to inherit its defaults again, or use **Reset all rules** and apply before uninstalling to remove all active Veyra overrides. The optional distribution package `iso-codes` provides extra language names.

### Complete Linux Control Center
- **System Health** — Veyra Doctor runs read-only checks when opened. Review service failures, boot events, package database findings, storage, memory, temperature, battery capacity, network, audio, firewall, language font coverage, print queues and application launchers. Missing tools and inaccessible services appear as unavailable. Cache and duplicate AppImage summaries use the latest inventory. **Review** opens the relevant page. Use **Scan again** after a change.
- **Printers & Scanners** — inspect CUPS queues and jobs, add an IPP printer by address, choose a default, print a test page, manage jobs and edit supported driver options. **Discover** queries CUPS and SANE for devices. **Scan to PNG** saves one page with the scanner defaults in Pictures. Uses GNU `timeout`, CUPS client tools and optional `scanimage` (SANE). Administrative actions require permission on the configured CUPS server. For USB printers, use an installed model from `lpinfo -m` or the IPP address provided by `ipp-usb`. Supply levels and available options depend on the driver.
- **Overview Dashboard** — system identity (including desktop shell detection such as **Hyprland + Serpantinum**), live CPU/RAM/Network sparklines, quick hardware toggles, pending updates badge, and AppImage inbox alerts.
- **Storage, Disk Usage Analyzer &amp; Btrfs Snapshots** — mounted volumes with one-click Open, physical drives &amp; removable **USB media mount / unmount / safe eject** (via `udisksctl`, with safety locks preventing unmounting root/boot/home), **Btrfs subvolume &amp; compression detection** (`zstd`, `lzo`, `zlib`) with **Snapper / Timeshift** snapshot integration, a live **streaming parallel Disk Usage Analyzer** (visual multi-segment breakdown bar, interactive folder drill-down, largest files finder, hard path protection blocking system/hidden/config/core folders, and reversible Trash-only actions), plus transparent cleanup for caches, trash, unused Flatpak runtimes, journal logs, and Arch orphans.
- **Connectivity &amp; Firewall** — Wi-Fi &amp; NetworkManager interface overview, nearby networks, **Saved Wi-Fi Profiles** (toggle Auto/Manual connect, copy saved password to clipboard, forget network), **Firewall control** (`UFW` &amp; `Firewalld`), listening sockets, and BlueZ Bluetooth devices with battery levels.
- **Default Apps &amp; System Settings** — graphical **Default Apps Manager** (browser, file manager, PDF viewer, image viewer, video/audio player, text/code editor, archive manager, email — saved cleanly via `xdg-mime` / `~/.config/mimeapps.list` with no root required), live local clock &amp; sync status, **NTP toggle**, **Timezone switcher**, active keyboard layout with live **Hyprland layout switching**, system locale, and **Hostname** management — every privileged change guarded by clear confirmation dialogs.
- **System Monitor &amp; Services** — GPU-accelerated live charts for CPU, Memory, Swap, GPU telemetry, Disk I/O, Network throughput, temperatures, searchable Process Table (`SIGTERM` / `SIGKILL`), `systemd` system/user units, copyable `journalctl` logs, and XDG Autostart management.
- **Audio, Display &amp; Power** — PipeWire/WirePlumber volume slider &amp; sink switching, mic mute, display brightness slider, monitor details, battery health, and `power-profiles-daemon` switching.

### Refined Craft &amp; Customization
- **Obsidian Dark &amp; Paper Light Themes** — visual live theme preview cards, 8 carefully tuned accent presets (**Teal**, Slate, Violet, Sky, Emerald, Amber, Rose, Mono), optional frosted translucency with adjustable opacity for compositors like Hyprland, and density presets.
- **Live System Typography** — discovers every installed font via Fontconfig with instant live switching; defaults cleanly to **Google Sans** (UI) and **JetBrainsMono Nerd Font** (monospace) when available.
- **Keyboard-First Workflow** — press `Ctrl+K` anywhere to open the global Command Palette and jump to any section, app, AppImage, system setting, or quick toggle.
- **Plain TOML Config** — all preferences live transparently in `~/.config/veyra/config.toml`.

---

## Distro Support

Veyra probes your system capabilities at runtime and automatically enables the matching backends:

| Environment / Backend | Support | Notes |
| :--- | :---: | :--- |
| **Arch Linux &amp; Derivatives** (`pacman`, `paru`, `yay`) | Native | Official repos, AUR Discover &amp; install, `checkupdates`, orphans &amp; cache cleaner |
| **Debian / Ubuntu** (`apt`, `dpkg`) | Native | Package discovery, listing, source origin, updates &amp; autoremove |
| **Fedora / RHEL** (`dnf`, `rpm`) | Native | Package discovery, listing, repo origin &amp; updates |
| **openSUSE** (`zypper`, `rpm`) | Native | Package discovery, listing &amp; updates |
| **Universal Apps** (`AppImage`, `Flatpak`, `Snap`) | Native | Cross-distro AppImage hub (`zsync` delta &amp; migration), Flathub v2 Store, Flatpak sandbox permissions &amp; Snap |
| **System &amp; Hardware** (`systemd`, `udisks2`, `Btrfs`, `UFW`/`Firewalld`, `NetworkManager`, `BlueZ`, `PipeWire`) | Native | USB safe eject, Btrfs subvolumes &amp; snapshots, firewall, saved Wi-Fi, NTP/timezone/input |
| **Display Servers** (`Wayland`, `X11`) | Native | Hardware Vulkan rendering with Hyprland/KDE blur &amp; live keyboard layout switching |

---

## Architecture

Veyra is organized as a modular Cargo workspace to keep Linux backend logic cleanly separated from the GPUI presentation layer:

```text
veyra/
├── crates/
│   ├── veyra-core       # Domain models, TOML config, distro & shell detection, async streaming
│   ├── veyra-theme      # Obsidian Dark / Paper Light palettes, 8 accents, Fontconfig discovery
│   ├── veyra-appimage   # Type 1/2 AppImage parser, desktop integration, pure-Rust zsync delta updater
│   ├── veyra-packages   # Cross-distro PackageProvider, Discover Store, Flatpak permissions & SHA-256 self-updater
│   ├── veyra-system     # Telemetry, systemd, NetworkManager, BlueZ, PipeWire, Disks/Btrfs, Disk Analyzer, Default Apps, Firewall, Fonts Hub, Cleaner
│   ├── veyra-ui         # GPUI views built on gpui-kit (Sidebar, Ctrl+K Palette, Virtualized Lists, Live Logs Drawer)
│   └── veyra-app        # Binary entry point, HiDPI brand assets, window lifecycle & keyboard bindings
└── Cargo.toml
```

---

## Getting Started

### Install or update (Linux x86_64)

Run as your regular user, without `sudo`:

```bash
curl -fsSL https://raw.githubusercontent.com/v3ndettaaa/veyra/main/install.sh | bash
```

The [installer](install.sh) downloads the latest stable release, verifies the archive against the published SHA-256 checksum, and installs `~/.local/bin/veyra`, a desktop launcher, and an icon. It requires Bash, curl, GNU coreutils, sed, tar, and gzip. To run Veyra, use a Wayland or X11 desktop with a Vulkan driver.

Open **Veyra** from your application menu or run `~/.local/bin/veyra`. To update, either use the built-in **Check for updates → Update now** button in **Settings → About** (or **Updates**), or run the install command again and restart Veyra. Your settings and AppImages stay in place.

### Uninstall

Close Veyra first. For installations made with `install.sh`, remove the executable, launcher, and icon while keeping your settings:

```bash
curl -fsSL https://raw.githubusercontent.com/v3ndettaaa/veyra/main/install.sh | bash -s -- --uninstall
```

To also delete Veyra's preferences and per-AppImage settings (including launch arguments, pins, and custom update URLs), use `--purge` instead:

```bash
curl -fsSL https://raw.githubusercontent.com/v3ndettaaa/veyra/main/install.sh | bash -s -- --purge
```

Both options keep your AppImage files, their desktop launchers, and their icons. You can also run `bash install.sh --uninstall` or `bash install.sh --purge` offline from a local checkout.

### Build prerequisites

- **Rust** `1.88+` (Edition 2024)
- **Linux** with Wayland or X11 and a Vulkan driver
- Development libraries: `pkg-config`, `fontconfig`, `wayland`, `libxkbcommon`, `libxcb`, `vulkan-icd-loader`, `openssl`

<details>
<summary><strong>Install build dependencies by distribution</strong></summary>

**Arch Linux**
```bash
sudo pacman -S --needed base-devel clang lld pkgconf fontconfig wayland libxkbcommon libxkbcommon-x11 libxcb vulkan-icd-loader openssl fuse2 fuse3 squashfs-tools
```

**Debian / Ubuntu**
```bash
sudo apt install build-essential clang lld pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libvulkan-dev libssl-dev squashfs-tools
```

**Fedora**
```bash
sudo dnf install gcc clang lld pkgconf-pkg-config fontconfig-devel wayland-devel libxkbcommon-devel libxkbcommon-x11-devel libxcb-devel vulkan-loader-devel openssl-devel squashfs-tools
```

</details>

### Build &amp; Run

```bash
git clone https://github.com/v3ndettaaa/veyra.git
cd veyra
cargo run --release
```

### Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+K` | Open global Command Palette |
| `Ctrl+D` | Open Discover App Store |
| `Ctrl+1` – `Ctrl+9` | Switch between Overview, AppImages, Applications, Updates, Monitor, Services, Connectivity, Devices, Storage |
| `Ctrl+0` | Open Fonts Hub |
| `Ctrl+,` | Open Settings (Appearance, Typography, System &amp; Input) |
| `Ctrl+B` | Collapse or expand navigation sidebar |
| `Ctrl+Shift+T` | Toggle Obsidian Dark / Paper Light theme |
| `Ctrl+R` | Refresh active view data |
| `Esc` | Close active overlay, confirmation dialog, or command palette |

---

## Configuration

Veyra writes human-readable settings to `~/.config/veyra/config.toml`:

```toml
[appearance]
theme = "dark"               # "dark" | "light" | "system"
accent = "teal"              # "teal" | "slate" | "violet" | "sky" | "emerald" | "amber" | "rose" | "mono"
translucent = true           # Subtle compositor blur translucency on Wayland/Hyprland
opacity = 0.87
density = "comfortable"      # "compact" | "comfortable" | "spacious"
ui_font = "Google Sans"
mono_font = "JetBrainsMono Nerd Font"
font_size = 14.0
mono_font_size = 12.5

[appimages]
managed_dir = "~/Applications"
scan_dirs = ["~/Applications", "~/AppImages", "~/Downloads"]
prefer_delta_updates = true
keep_rollback_backup = true
```

---

## License

Licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`).
