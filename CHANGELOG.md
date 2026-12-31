# Veyra changelog

## Unreleased

## v3.6.0

- **Apps → Startup Apps** reads Hyprland Lua modules and legacy configuration files, distinguishes active shells from installed profiles and warns about duplicate launches or missing XDG autostart support.
- **Connections & devices → Displays** supports Lua-based Hyprland sessions through `hyprctl` without requiring a desktop shell. Layout changes last for the session. **Settings → Keyboard** switches layouts on the main keyboard.
- **Personalization → Appearance** can change wallpapers through a running Serpantinum instance using optional Quickshell IPC (`quickshell` or `qs`). Applying an image affects all displays and may trigger Matugen.
- **System Health** checks Hyprland config errors, the file chooser portal with optional `gdbus` and Qt version mismatches when Quickshell is running.
- **Fonts**, **AppImages**, cleanup tools and the installer protect more linked and Git-managed files, including during removal with `--purge`.

## v3.5.0

**Arrange your monitors and choose what opens when you sign in.** Veyra 3.5 adds two new pages and makes long lists quicker to open.

### 🖥️ Arrange your displays

Open **Connections & devices → Displays**. Drag screens to snap their edges together, drop one onto another to swap places, or stack them vertically. Select a screen to adjust resolution, refresh rate, rotation and supported Wayland scales.

![Veyra arranging two simulated Hyprland displays at different scales](docs/images/displays.png)

> [!TIP]
> Choose **Test layout**. You have 15 seconds to select **Keep layout** before Veyra rolls back the preview. Changes last for the current session and leave your compositor files untouched.

Display controls use GNU `timeout` with `hyprctl` on Hyprland, `xrandr` on X11 or `wlr-randr` on supported Wayland desktops. Mirrored layouts and some advanced modes are read-only.

### 🚀 Choose your startup apps

- Open **Apps → Startup Apps** to add installed apps, pause them at login or remove entries created by Veyra. Changes take effect at your next sign-in.
- Use **Managed → View sources** to trace Hyprland startup commands back to their configuration files. Veyra reads these commands without running or rewriting them.
- On Hyprland, login apps need an XDG autostart runner such as UWSM.

### 🛡️ Shells and dotfiles

Veyra distinguishes running shells such as Serpantinum from profiles found on disk. It protects linked and Git-managed settings paths, including startup entries, language font rules and Veyra preferences. If multiple Wayland wallpaper services are active, use your shell to change the background.

### ⚡ Faster navigation

**Installed Apps**, **Services** and **Fonts → Defaults** now render visible rows on demand. Large update lists load in groups. A spinner shows when a page is still fetching data, and **Settings → General → Reduce motion** turns off animated indicators.

## v3.0.0

**Make your desktop yours, then take your setup with you.** Veyra 3 puts four shortcuts on **Overview** so you can find apps, personalize your desktop, check system health or make a backup.

### 🎨 Desktop appearance

Open **Personalization → Appearance** to preview a wallpaper and choose a GTK theme, icons, cursor and color preference. To change only Veyra’s colors and density, choose **Veyra theme**.

GTK preferences use GSettings. Wallpaper support depends on your desktop or a running Wayland service such as awww, swww or hyprpaper. On Hyprland, a wallpaper change may last only for the current session.

### 📦 Backup & Restore

1. Open **Storage & recovery → Backup & Restore → Create backup** to save Veyra preferences, user fonts, language rules and a list of installed apps.
2. Choose **Review** to select what to restore. Veyra saves a safety copy first and checks font files before adding them.
3. Use **Find in Discover** to look up missing apps and choose which ones to reinstall.

> [!IMPORTANT]
> Backups are unencrypted. Keep the entire dated folder together and restore only trusted copies. App binaries, personal documents and desktop settings outside Veyra are excluded.

### 🧭 Find your way around

- **System Health** and **Updates** stay near the top. **Appearance** and **Fonts** now sit together. **Monitor** and **Services** live under **Advanced**.
- Press **Ctrl+K** to search by task. Try `wifi`, `wallpaper` or `backup`. Hover over a sidebar item for a hint.
- Switch on **Settings → General → Reduce motion** to skip page fades and animated loading placeholders.
- Fixed an intermittent lock error when saving language font rules in quick succession.
- The redesigned README includes a visual tour, update instructions for each installation method and a guide to **Fonts → Defaults → Update rules** for v2.0.0 users.

## v2.1.0

**Keep your Persian, Arabic and English fonts separate.** A desktop font rule or a secondary language could take priority over the language an app requested. Veyra now checks the first language and applies your choice before desktop font aliases.

> [!IMPORTANT]
> **Upgrading from 2.0.0?** Open **Fonts → Defaults → Update rules** and confirm once. Your selected families, fallback order and existing backup stay intact. Restart open apps to pick up the change.

### 🔤 Check your font choices

In **Fonts → Defaults**, select a language and check **Current match**. For example, with Vazirmatn set for Persian and Google Sans for English, these requests should resolve independently.

| Sans-serif request | Expected family |
| --- | --- |
| Persian · فارسی | Vazirmatn |
| Persian with the letter پ | Vazirmatn |
| English | Google Sans |

Apps need to supply a language and request a generic font family. An app that explicitly requests a named font can still use it.

## v2.0.0

**A desktop that speaks your languages.** Use different fonts for Persian and Arabic on the same desktop, check what needs attention, and manage print jobs without leaving Veyra.

### 🔤 Language fonts

Open **Fonts → Defaults** and try a line of your own text. Choose a primary family for each language, then put fallback fonts in the order you want. The preview shows multiple scripts side by side.

- Set separate sans-serif, serif and monospace preferences. Choose an emoji font for your account.
- See which installed families cover the language and compare your draft with the current Fontconfig match.
- Review all changes before saving. **Restore previous** brings back the last set of rules for review.

<details>
<summary>See the Persian preview and fallback order</summary>

![Veyra showing a Persian preview with Noto Kufi Arabic and Noto Naskh Arabic](docs/images/language-fonts.png)

Language overrides work when an app tells Fontconfig which language it is rendering. Apps that supply their own fonts can look different. Restart open apps after applying changes.

</details>

### 🩺 Veyra Doctor

**System Health** separates critical findings and warnings from checks that could not run. Select **Issues only** to narrow the list, then **Review** to open the relevant controls. For example, a paused print queue takes you straight to the printer panel. Scans are read-only.

### 🖨️ Printers & Scanners

Discover devices, add an IPP printer by address, manage individual jobs and print a test page. Supported drivers also expose paper, color, duplex and supply information. **Scan to PNG** saves a page in your Pictures folder.

> [!TIP]
> Press **Ctrl+K** and type **Language fonts**, **System Health** or **Printers** to jump directly to a new feature.

CUPS client tools enable printing. Some queue changes need administrator permission on the print server. Install SANE with `scanimage` for scanning.
