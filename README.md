<div align="center">

<p>
  <img src="assets/icons/veyra.svg" width="96" alt="Veyra icon" />
</p>

<h1>Veyra</h1>

<p>
  <strong>A modern, GPU-accelerated Linux Control Center &amp; AppImage Hub crafted with Rust and GPUI.</strong>
</p>

<p>
  <a href="#features"><img src="https://img.shields.io/badge/Rust-Edition_2024-18181D?style=for-the-badge&logo=rust&logoColor=EDEDF0" alt="Rust Edition 2024" /></a>
  <a href="https://gpui-kit.com"><img src="https://img.shields.io/badge/UI-GPUI_%2B_gpui--kit-18181D?style=for-the-badge&logo=wayland&logoColor=EDEDF0" alt="GPUI + gpui-kit" /></a>
  <a href="#distro-support"><img src="https://img.shields.io/badge/Platform-Linux_(Wayland_%2F_X11)-18181D?style=for-the-badge&logo=linux&logoColor=EDEDF0" alt="Linux Wayland and X11" /></a>
  <a href="#license"><img src="https://img.shields.io/badge/License-GPL--3.0-18181D?style=for-the-badge" alt="GPL-3.0 License" /></a>
</p>

<br />

<p align="center">
  <img src="docs/images/overview.png" alt="Veyra — Obsidian Dark Overview on Arch Linux + Hyprland" width="880" />
</p>

<p align="center">
  <img src="docs/images/appimages.png" alt="Veyra — AppImages Hub with zsync Binary Delta Updates" width="432" />
  &nbsp;
  <img src="docs/images/settings.png" alt="Veyra — Two-Pane Appearance & Typography Settings" width="432" />
</p>

> *Quiet Obsidian glass aesthetic, 120 FPS Vulkan rendering, keyboard-first `Ctrl+K` navigation, and true binary-delta (`zsync`) AppImage updates — all in one native Linux desktop app.*

</div>

---

## Why Veyra?

Managing a modern Linux desktop usually means juggling half a dozen disconnected tools: one app for AppImages, another for Flatpak permissions, terminal commands for `pacman`/AUR/`apt`/`dnf`, a separate process monitor, a systemd TUI, and separate applets for Wi-Fi, Bluetooth, audio, and disk cleanup.

**Veyra** brings them together into a single cohesive, ultra-fast control center designed around calm typography, crisp dark & light surfaces, and non-blocking native Rust backends.

---

## Features

### First-Class AppImage Hub (with Binary Delta Updates)
Replace separate AppImage managers completely — including seamless migration from existing `~/Applications` (AppManager) and `~/AppImages` (Gear Lever) setups:
- **True `zsync` Delta Updates** — parses embedded `.upd_info` ELF sections and `.zsync` control files (including GitHub/GitLab Release `.zsync` assets) and downloads **only changed byte ranges** via HTTP Range requests, reusing unchanged blocks from your local AppImage and verifying SHA-1 before atomic swap & rollback.
- **Smart Auto-Discovery & Inbox** — detects both `*.AppImage` files and extensionless ELF AppImages (Type 1 & Type 2), flags unorganized downloads, and groups older duplicate versions for one-click cleanup.
- **Native Desktop Integration** — extracts `.desktop` entries and high-res SVG/PNG icons directly from AppImage archives, integrates into your launcher, and performs clean, zero-leftover uninstalls.
- **Per-App Launch Inspector** — configure custom CLI flags (e.g. `--ozone-platform=wayland`, `--no-sandbox`), environment variables, `--appimage-extract-and-run` fallback, optional sandboxing, custom update URLs, and tags.

### Cross-Distro Apps & Unified Updates
- **Auto-Detected Package Backends** — supports **Pacman + AUR (`paru`/`yay`)** on Arch, **APT/dpkg** on Debian/Ubuntu, **DNF/RPM** on Fedora, **Zypper** on openSUSE, plus universal **Flatpak**, **Snap**, **AppImage**, and local `.desktop` apps.
- **Clear Source Attribution** — filter and inspect installed apps by origin, size, version, install reason (explicit vs dependency), and Flatpak sandbox permissions.
- **Unified Update Center** — checks updates across all active package sources in the background and executes upgrades safely via Polkit (`pkexec`) with a live streaming command drawer.

### Complete Linux Control Center
- **Overview Dashboard** — system identity, real-time CPU/RAM/Network sparklines, quick hardware toggles, pending updates badge, and AppImage inbox alerts.
- **System Monitor & Processes** — GPU-accelerated live charts for CPU, Memory, Swap, GPU telemetry, Disk I/O, Network throughput, temperatures, and a virtualized searchable Process Table (`SIGTERM` / `SIGKILL`).
- **Services & Startup** — inspect and manage `systemd` system & user units, stream `journalctl` unit logs, and toggle XDG Autostart entries.
- **Connectivity** — NetworkManager Wi-Fi / Ethernet / VPN overview, live link speeds, open ports, and BlueZ Bluetooth device management & battery levels.
- **Audio, Display & Power** — PipeWire/WirePlumber volume & device switching, per-app streams, screen brightness, display info, and UPower battery health & power profiles.
- **Storage & Smart Cleaner** — mounted partitions overview plus transparent one-click cleanup for package caches, orphaned packages, unused Flatpak runtimes, journal logs, and duplicate AppImages.

### Refined Craft & Customization
- **Obsidian Dark & Paper Light Themes** — deep carbon/charcoal surfaces with subtle 1px hairlines, optional frosted translucency for compositors like Hyprland, custom accent colors, and density presets.
- **Live System Font Picker** — discovers every installed font via Fontconfig with instant live preview; defaults cleanly to **Google Sans** (UI) and **JetBrainsMono Nerd Font** (monospace) when available.
- **Keyboard-First Workflow** — press `Ctrl+K` anywhere to open the global Command Palette and jump to any view, app, AppImage, service, or toggle.
- **Plain TOML Config** — all preferences live transparently in `~/.config/veyra/config.toml`.

---

## Distro Support

Veyra probes your system capabilities at runtime and automatically enables the matching backends:

| Environment / Backend | Support | Notes |
| :--- | :---: | :--- |
| **Arch Linux & Derivatives** (`pacman`, `paru`, `yay`) | Native | Official repos, AUR, `checkupdates`, orphans & cache cleaner |
| **Debian / Ubuntu** (`apt`, `dpkg`) | Native | Package listing, source origin, updates & autoremove |
| **Fedora / RHEL** (`dnf`, `rpm`) | Native | Package listing, repo origin & updates |
| **openSUSE** (`zypper`, `rpm`) | Native | Package listing & updates |
| **Universal Apps** (`AppImage`, `Flatpak`, `Snap`) | Native | Cross-distro AppImage hub (`zsync` delta), Flatpak & Snap |
| **Display Servers** (`Wayland`, `X11`) | Native | Hardware Vulkan rendering with Hyprland/KDE blur compatibility |

---

## Architecture

Veyra is organized as a modular Cargo workspace to keep Linux backend logic cleanly separated from the GPUI presentation layer:

```text
veyra/
├── crates/
│   ├── veyra-core       # Domain models, TOML config, distro detection, async jobs
│   ├── veyra-theme      # Obsidian Dark / Paper Light tokens, accents, Fontconfig discovery
│   ├── veyra-appimage   # Type 1/2 AppImage parser, desktop integration, pure-Rust zsync delta updater
│   ├── veyra-packages   # Cross-distro PackageProvider trait (Pacman/AUR, Flatpak, Snap, APT, DNF, Zypper)
│   ├── veyra-system     # Telemetry (sysinfo), systemd/NetworkManager/BlueZ/UPower, PipeWire, Cleaner
│   ├── veyra-ui         # GPUI views built on gpui-kit (Sidebar, Ctrl+K Palette, Inspector, Charts)
│   └── veyra-app        # Binary entry point, window lifecycle & keyboard bindings
└── Cargo.toml
```

---

## Getting Started

### Install or update (Linux x86_64)

Run as your regular user, without `sudo`:

```bash
curl -fsSL https://raw.githubusercontent.com/v3ndettaaa/veyra/main/install.sh | bash
```

The [installer](install.sh) downloads the latest stable release, verifies the archive against the published SHA-256 checksum, and installs `~/.local/bin/veyra`, a desktop launcher and an icon. It requires Bash, curl, GNU coreutils, sed, tar and gzip. To run Veyra, use a Wayland or X11 desktop with a Vulkan driver.

Open **Veyra** from your application menu or run `~/.local/bin/veyra`. To update, run the same command again and restart Veyra. Your settings and AppImages stay in place.

### Uninstall

Close Veyra first. For installations made with `install.sh`, remove the executable, launcher and icon while keeping your settings:

```bash
curl -fsSL https://raw.githubusercontent.com/v3ndettaaa/veyra/main/install.sh | bash -s -- --uninstall
```

To also delete Veyra's preferences and per-AppImage settings (including launch arguments, pins and custom update URLs), use `--purge` instead:

```bash
curl -fsSL https://raw.githubusercontent.com/v3ndettaaa/veyra/main/install.sh | bash -s -- --purge
```

Both options keep your AppImage files, their desktop launchers and their icons. You can also run `bash install.sh --uninstall` or `bash install.sh --purge` offline from a local checkout.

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

### Build & Run

```bash
git clone https://github.com/v3ndettaaa/veyra.git
cd veyra
cargo run --release
```

### Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+K` | Open global Command Palette |
| `Ctrl+1` – `Ctrl+8` | Switch directly between Control Center sections |
| `Ctrl+R` | Refresh active view data |
| `Ctrl+,` | Open Appearance & Settings |
| `Esc` | Close active overlay, inspector, or command palette |

---

## Configuration

Veyra writes human-readable settings to `~/.config/veyra/config.toml`:

```toml
[appearance]
theme = "dark"               # "dark" | "light" | "system"
accent = "slate"             # "slate" | "violet" | "sky" | "emerald" | "amber" | "mono"
translucent = true           # Subtle compositor blur translucency on Wayland/Hyprland
opacity = 0.92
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
