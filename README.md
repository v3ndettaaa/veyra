<div align="center">

<h1><a href="assets/icons/veyra.svg"><img src="docs/images/readme-header.svg" width="100%" alt="Veyra — Linux Control Center" /></a></h1>

<p><strong>Find an app, choose a font for each language, and see what needs attention on your Linux desktop.</strong></p>

<p>
  <a href="https://github.com/v3ndettaaa/veyra/releases/latest"><img src="https://img.shields.io/github/v/release/v3ndettaaa/veyra?style=for-the-badge&color=1BB5A6&labelColor=18181D" alt="Latest Release" /></a>
  <a href="#build-from-source"><img src="https://img.shields.io/badge/Rust-Edition_2024-18181D?style=for-the-badge&logo=rust&logoColor=EDEDF0" alt="Rust Edition 2024" /></a>
  <a href="https://gpui-kit.com"><img src="https://img.shields.io/badge/UI-GPUI_%2B_gpui--kit-18181D?style=for-the-badge&logo=wayland&logoColor=EDEDF0" alt="GPUI + gpui-kit" /></a>
  <a href="#distro-support"><img src="https://img.shields.io/badge/Platform-Linux_(Wayland_%2F_X11)-18181D?style=for-the-badge&logo=linux&logoColor=EDEDF0" alt="Linux Wayland and X11" /></a>
  <a href="#license"><img src="https://img.shields.io/badge/License-GPL--3.0-18181D?style=for-the-badge&color=18181D" alt="GPL-3.0 or later" /></a>
</p>

<p>
  <a href="#getting-started"><strong>Install</strong></a> &nbsp;·&nbsp;
  <a href="https://github.com/v3ndettaaa/veyra/releases/latest">Download AppImage</a> &nbsp;·&nbsp;
  <a href="#features">Tour</a> &nbsp;·&nbsp;
  <a href="#per-language-fonts">Language fonts</a> &nbsp;·&nbsp;
  <a href="#keyboard-shortcuts">Shortcuts</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.md">What's new</a>
</p>

<img src="docs/images/overview.png" width="100%" alt="Veyra Overview on Arch Linux with resource graphs, storage usage and hardware controls" />

<p><sub>Built with Rust and GPUI for Wayland and X11. Press <kbd>Ctrl</kbd> + <kbd>K</kbd> anywhere in Veyra to search for a command.</sub></p>

</div>

## Getting started

**Linux x86_64** · Wayland or X11 · A working Vulkan driver

### Install or update

Run this as your regular user, without `sudo`.

```bash
curl -fsSL https://raw.githubusercontent.com/v3ndettaaa/veyra/main/install.sh | bash
```

The [installer](install.sh) downloads the latest stable archive, checks its SHA-256 digest and adds a launcher and icon. Open **Veyra** from your application menu or run `~/.local/bin/veyra`. The script needs Bash, curl, GNU coreutils, sed, tar and gzip.

| How you installed Veyra | How to update |
| --- | --- |
| Installer above | Open **Settings → About → Check for updates**, choose **Update now** and restart. You can also run the installer again. |
| Portable AppImage | Replace your file with the [latest AppImage](https://github.com/v3ndettaaa/veyra/releases/latest) or use a compatible zsync manager. |
| Distribution package | Update through the package manager that installed Veyra. |

> [!IMPORTANT]
> **Coming from v2.0.0?** If you saved language fonts, open **Fonts → Defaults → Update rules** and confirm once. Veyra keeps your fonts, fallback order and existing backup. Restart open apps to pick up the new rules.

<details>
<summary><strong>Run the portable AppImage and verify your download</strong></summary>

Download the AppImage and `SHA256SUMS.txt` from the [same release](https://github.com/v3ndettaaa/veyra/releases/latest). In a folder containing just those two files, run

```bash
sha256sum --check --ignore-missing SHA256SUMS.txt
```

Check that the AppImage is listed as `OK`, then run

```bash
chmod +x Veyra-*-x86_64.AppImage
./Veyra-*-x86_64.AppImage
```

The release also includes a Linux tarball for manual installation. The small `.zsync` file is update metadata for AppImage managers.

</details>

## Features

**Overview** has four shortcuts for finding apps, personalizing the desktop, checking system health and making a backup. Hover over a sidebar item for a hint or use `Ctrl+K` to search by task. **Settings → General → Reduce motion** disables page fades and animated loading placeholders.

### One search across software sources

Open **Discover Apps** with <kbd>Ctrl</kbd> + <kbd>D</kbd>. Look up an app, compare its sources and check which package you’re about to install. **Updates** brings the available upgrades together. Open the task drawer to follow the output or copy an error.

| [**Discover**](docs/images/discover.png) | [**AppImages**](docs/images/appimages.png) |
| :--- | :--- |
| [![Firefox listing in Discover with publisher, source and installation controls](docs/images/discover.png)](docs/images/discover.png) | [![AppImage library with launch settings and update information](docs/images/appimages.png)](docs/images/appimages.png) |
| Browse distribution packages, the AUR and Flathub. In **Installed Apps**, review a Flatpak’s access to folders, devices and the network. | Scan your downloads, add a launcher and set per-app flags. Compatible zsync updates reuse unchanged blocks from your local copy. |

<details>
<summary><strong>Bringing over an existing AppImage collection?</strong></summary>

Veyra scans `~/Applications`, `~/AppImages` and `~/Downloads` by default. **Organize & Migrate** can import existing AppManager and Gear Lever launchers, including launch flags and update URLs. Review the proposed moves and duplicate copies before applying. Keep the launcher backups if you want to restore the previous integration.

Each app can have its own environment variables, update URL, sandbox and pinned version. Leave rollback backups enabled to keep the previous build after an update.

</details>

### Displays

Open **Connections & devices → Displays**. Drag a screen to line up its edges or drop it onto another screen to swap places. **Side by side** and **Stack vertically** arrange the whole desktop. Choose a numbered screen to adjust its resolution, refresh rate, orientation and supported Wayland scales.

[![Veyra display editor with two simulated monitors at different scales](docs/images/displays.png)](docs/images/displays.png)

Choose **Test layout** and then **Keep layout** within 15 seconds. Leaving the page or closing the app also requests a rollback. If a display disconnects or another tool takes over during a successful preview, Veyra avoids replaying the old layout over those changes.

**Display changes last for the current session.** Veyra leaves compositor files alone. Your shell may restore its defaults on reload or login. Mirrored layouts and detected advanced modes such as VRR or HDR are read-only. The example above uses simulated Hyprland outputs.

### Startup Apps

Open **Apps → Startup Apps** to add installed applications or enable and disable login entries. Changes take effect at the next login. Veyra writes user overrides for system entries and only offers removal for unchanged entries it created.

- **Managed** shows protected entries, including linked launchers and recognized shell components. **View sources** lists detected profiles separately from the running shell.
- On Hyprland, Veyra reads both [Lua startup commands](https://wiki.hypr.land/configuring/core/autostart/) and legacy `source`, `exec` and `exec-once` declarations. It follows local `require` and `dofile` includes and recognizes simple strings, variables and concatenation. Keybindings and shutdown callbacks stay out of the list. Veyra never runs the files. Commands generated by scripts, loops or conditions can be missing.
- Login apps need XDG autostart support. Veyra checks the systemd user target and common `dex` startup commands. A custom runner can go undetected. Check your session scripts before adding another runner. Veyra leaves your dotfiles alone.

### Desktop appearance

Open **Personalization → Appearance** to preview a wallpaper, change the color preference or pick an installed GTK, icon or cursor theme. **Veyra theme** controls the look of Veyra itself. **Fonts** is next to Appearance in the sidebar.

- Choose an image or preview a thumbnail from a wallpaper directory such as `~/Wallpapers`. Confirm **Apply** and keep the original file in place.
- Wallpaper support depends on your session. Veyra checks GNOME, Plasma, Xfce and running Wayland wallpaper services (Serpantinum, awww, swww or hyprpaper). If more than one service is detected, use your shell to change the background.
- Theme changes use GSettings. Apps that use their own styles or ignore GTK preferences can look different. The file picker requires a working desktop portal.

### Hyprland and Serpantinum

- **Startup Apps → View sources** shows the files Veyra read, including custom configs selected with `-c` or `--config`. **Managed** lists the startup commands. Installed profiles are listed separately from the active shell.
- **Appearance → Wallpaper** uses the running Serpantinum instance through Quickshell IPC. Choosing **Apply** updates all displays and can trigger Matugen if enabled. The shell can also override GTK colors and cursor themes. Veyra never starts or reloads the shell.
- **Displays** uses the running [Hyprland configuration provider](https://wiki.hypr.land/configuring/core/advanced-configuration/using-hyprctl/). Changes last for the session. **Settings** switches the main keyboard between its configured layouts.
- **System Health** checks Hyprland config errors and the file chooser interface of the desktop portal. When Quickshell is running, it also compares the build and runtime Qt versions reported by `quickshell --version --verbose`.
- From a source checkout, run `cargo run --locked -p veyra-system --example hyprland` inside the session for a read-only report. It includes local paths and app names. Review it before sharing.

### Per-language fonts

**Vazirmatn for فارسی, Google Sans for English, a different family for العربية.** Veyra 2.1 gives the first language requested by an app priority over secondary languages and resolves your choice before desktop font aliases.

[![Persian font preview with Noto Kufi Arabic first and Noto Naskh Arabic as fallback](docs/images/language-fonts.png)](docs/images/language-fonts.png)

1. Press <kbd>Ctrl</kbd> + <kbd>K</kbd> and search for **Language fonts**. Choose a language by name or code, such as `fa`, `ar` or `en`.
2. Pick **Sans serif**, **Serif** or **Monospace**. Select **Use** for the primary family and **Fallback** for the next choice. **Up** changes the order.
3. Try your own text. The preview shows your draft, while **Current match** shows what Fontconfig resolves now.
4. Choose **Apply changes** to review all edited languages together. Restart open apps after saving.

Missing a font? [Preview Google Fonts](docs/images/fonts.png), install a Nerd Font or import a local font in **Fonts**. **System defaults** sets general preferences, including emoji.

<details>
<summary><strong>Why does Persian text still look different?</strong></summary>

Compare the generic Persian request with one that requires the letter **پ** (U+067E), then check Arabic and English separately.

```bash
fc-match ':family=sans-serif:lang=fa'
fc-match ':family=sans-serif:lang=fa:charset=067e'
fc-match ':family=sans-serif:lang=ar'
fc-match ':family=sans-serif:lang=en'
```

If only the second result changes, check whether your primary font contains **پ**. If the results look right but an app differs, it may request a specific font, omit the language or use its own renderer. Other Fontconfig rules can also affect the match.

**Restore previous** stages the last choices for review. **Reset all rules** followed by **Apply changes** removes Veyra’s active overrides. Veyra checks for manual edits before writing.

| File under `~/.config/fontconfig/conf.d/` | Purpose |
| --- | --- |
| `00-veyra-fonts.conf` | Active rules since v2.1 |
| `99-veyra-fonts.conf` | Previous format, migrated by **Update rules** |
| `99-veyra-fonts.conf.bak` | Previous set of choices |

If you set `XDG_CONFIG_HOME`, look under its `fontconfig/conf.d/` directory instead.

</details>

### From a warning to a working printer

**System Health** runs read-only checks when you open it. If Veyra Doctor flags a paused print queue, choose **Review** to open **Printers & Scanners**. Check the printer, resume the queue when ready and print a test page. Return to **System Health → Scan again** to confirm the result.

A missing tool or inaccessible service appears as **Unavailable**. Checks for duplicate AppImages and cached files use the latest inventory.

<details>
<summary><strong>Add a printer or scan a page</strong></summary>

Use **Discover** in **Printers & Scanners** to find devices or add an IPP printer by address. For USB printers, use an installed model from `lpinfo -m` or the IPP address supplied by `ipp-usb`. Driver support determines which settings and supply levels you can see. Queue administration requires permission on the CUPS server.

With SANE installed, **Scan to PNG** saves one page to Pictures using the scanner’s defaults.

</details>

### Backup and restore

1. Choose **Storage & recovery → Backup & Restore → Create backup**. Veyra saves its preferences, active language rules, regular user font files and a list of apps, including AppImages.
2. Select **Show in Files** and copy the entire dated folder to another drive. The default location is `~/.local/share/veyra/backups/`. Copies are unencrypted. Only restore folders you trust.
3. Click **Review** or **Open backup folder** to select a copy from another device. Pick preferences, fonts or language rules. Veyra saves a safety copy before restoring. It adds missing fonts and refuses to overwrite conflicting files.
4. Check **All saved apps** or review missing entries by name and source. **Find in Discover** lets you choose what to reinstall. The backup excludes app binaries, documents, system fonts and desktop settings outside Veyra.

### Desktop controls

| [**Storage & Clean**](docs/images/storage.png) | [**Settings**](docs/images/settings.png) |
| :--- | :--- |
| [![Storage usage, mounted volumes and removable devices](docs/images/storage.png)](docs/images/storage.png) | [![Appearance settings with Obsidian Dark, Paper Light and system theme previews](docs/images/settings.png)](docs/images/settings.png) |
| Drill into large folders, review cleanup candidates, eject USB drives and inspect Btrfs snapshots. | Choose light, dark or system appearance. Adjust the accent, density, opacity and interface fonts. |

- **Monitor & Services** · Track a resource spike to a process, inspect a systemd unit or copy its journal entries.
- **Connectivity** · Manage saved Wi-Fi networks, Bluetooth devices and firewall settings. Check listening sockets.
- **Devices & Power** · Switch audio outputs, mute the microphone, adjust brightness and check battery health.
- **Settings** · Set default applications, change the time zone, configure clock sync and switch Hyprland keyboard layouts.

## Keyboard shortcuts

| Keys | Action | Keys | Action |
| --- | --- | --- | --- |
| `Ctrl+K` | Command palette | `Ctrl+D` | Discover |
| `Ctrl+1` | Overview | `Ctrl+2` | AppImages |
| `Ctrl+3` | Installed Apps | `Ctrl+4` | Updates |
| `Ctrl+5` | Monitor | `Ctrl+6` | Services |
| `Ctrl+7` | Connectivity | `Ctrl+8` | Devices & Power |
| `Ctrl+9` | Storage & Clean | `Ctrl+0` | Fonts |
| `Ctrl+,` | Settings | `Ctrl+B` | Toggle sidebar |
| `Ctrl+R` | Refresh | `Ctrl+Shift+T` | Switch theme |
| `Esc` | Close overlay | `Ctrl+Q` | Quit |

## Distro support

Veyra detects local tools at runtime. Available actions depend on your distribution, running services and permissions.

| Distribution | Package tools |
| --- | --- |
| Arch Linux and derivatives | `pacman`, `checkupdates` and optionally `paru` or `yay` for the AUR |
| Debian and Ubuntu | `apt`, `dpkg` |
| Fedora and RHEL family | `dnf`, `rpm` |
| openSUSE | `zypper`, `rpm` |

<details>
<summary><strong>Optional tools by feature</strong></summary>

| Feature | Tools and services |
| --- | --- |
| Software | Flatpak, Snap, Polkit for privileged operations |
| AppImages | SquashFS tools for extraction, Bubblewrap or Firejail for sandboxing |
| Hyprland integration | `hyprctl`, `gdbus` for portal checks, `quickshell` or `qs` with IPC for Serpantinum wallpaper controls |
| Displays | GNU `timeout` and `hyprctl` on Hyprland, `xrandr` on X11 or `wlr-randr` on compatible Wayland compositors |
| Fonts | Fontconfig, `iso-codes` for additional language names |
| Printers and scanners | GNU `timeout`, CUPS client tools, SANE `scanimage` |
| Storage | UDisks2, Btrfs tools, Snapper or Timeshift |
| Connectivity | NetworkManager, BlueZ, UFW or firewalld |
| Services, audio and power | systemd, PipeWire, WirePlumber, power-profiles-daemon |

</details>

## Configuration

Veyra stores preferences in `~/.config/veyra/config.toml` by default. Veyra treats linked settings paths and Git working trees as externally managed. These checks also cover startup entries, AppImage launchers, user font changes and font restore destinations. If preferences cannot be written, changes to the interface apply only to the running app. Interface fonts here affect Veyra itself. Use [language fonts](#per-language-fonts) for other applications.

<details>
<summary><strong>Appearance and AppImage defaults</strong></summary>

```toml
[appearance]
theme = "dark"               # "dark" | "light" | "system"
accent = "teal"              # "teal" | "slate" | "violet" | "sky" | "emerald" | "amber" | "rose" | "mono"
translucent = true
opacity = 0.87
density = "comfortable"      # "compact" | "comfortable" | "spacious"
ui_font = "Google Sans"
mono_font = "JetBrainsMono Nerd Font"
font_size = 13.5
mono_font_size = 12.0

[appimages]
managed_dir = "~/Applications"
scan_dirs = ["~/Applications", "~/AppImages", "~/Downloads"]
prefer_delta_updates = true
keep_rollback_backup = true
auto_extract_icons = true
```

</details>

## Uninstall

For an installer-based setup, close Veyra and run the command below. To remove language overrides too, first use **Fonts → Defaults → Reset all rules → Apply changes** while Veyra is still installed.

```bash
curl -fsSL https://raw.githubusercontent.com/v3ndettaaa/veyra/main/install.sh | bash -s -- --uninstall
```

This keeps your preferences. To delete preferences and per-AppImage settings too, replace `--uninstall` with `--purge`. Both options keep your AppImage files, launchers and icons. The installer preserves linked or Git-managed files during removal, including settings under a linked parent directory. From a local checkout, you can run `bash install.sh --uninstall` or `bash install.sh --purge` offline.

## Build from source

Use current stable Rust with Cargo (Edition 2024), Git, Clang and LLD. The [Linux CI workflow](.github/workflows/ci.yml) lists the development packages used for testing.

<details>
<summary><strong>Install build dependencies by distribution</strong></summary>

**Arch Linux**
```bash
sudo pacman -S --needed base-devel clang lld pkgconf fontconfig wayland libxkbcommon libxkbcommon-x11 libxcb vulkan-icd-loader openssl alsa-lib fuse2 fuse3 squashfs-tools
```

**Debian / Ubuntu**
```bash
sudo apt install build-essential clang lld pkg-config libfontconfig1-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libasound2-dev libvulkan-dev libssl-dev squashfs-tools
```

**Fedora**
```bash
sudo dnf install gcc clang lld pkgconf-pkg-config fontconfig-devel wayland-devel libxkbcommon-devel libxkbcommon-x11-devel libxcb-devel vulkan-loader-devel openssl-devel alsa-lib-devel squashfs-tools
```

</details>

```bash
git clone https://github.com/v3ndettaaa/veyra.git
cd veyra
cargo run --release --locked
```

### Architecture

The [app](crates/veyra-app) starts the window and binds shortcuts. [UI](crates/veyra-ui) and [theme](crates/veyra-theme) handle the GPUI views and appearance. [Core](crates/veyra-core) provides shared models, configuration and desktop detection.

| Backend | Where to start |
| --- | --- |
| [veyra-system](crates/veyra-system/src) | Health checks, fonts, printers, hardware and services |
| [veyra-packages](crates/veyra-packages/src) | Package providers, app discovery, permissions and self-updates |
| [veyra-appimage](crates/veyra-appimage/src) | Scanning, desktop integration and delta updates |

<details>
<summary><strong>Run the checks used in CI</strong></summary>

```bash
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
python3 tests/release_notes.py
bash tests/installer.sh
```

</details>

## License

GNU General Public License v3.0 or later ([GPL-3.0-or-later](https://www.gnu.org/licenses/gpl-3.0.html)).

<div align="center">

<a href="https://github.com/v3ndettaaa/veyra/releases/latest"><strong>Get Veyra</strong></a> &nbsp;·&nbsp;
<a href="CHANGELOG.md">Changelog</a> &nbsp;·&nbsp;
<a href="https://github.com/v3ndettaaa/veyra/issues/new">Report an issue</a> &nbsp;·&nbsp;
<a href="#getting-started">Back to installation ↑</a>

</div>
