# Veyra changelog

## Unreleased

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
