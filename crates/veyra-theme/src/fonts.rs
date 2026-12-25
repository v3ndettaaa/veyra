use std::collections::BTreeSet;
use veyra_core::run_capture;

#[derive(Debug, Clone)]
pub struct SystemFonts {
    pub all_families: Vec<String>,
    pub mono_families: Vec<String>,
}

impl Default for SystemFonts {
    fn default() -> Self {
        Self {
            all_families: vec![
                "Google Sans".to_string(),
                "Inter".to_string(),
                "Adwaita Sans".to_string(),
                "Noto Sans".to_string(),
            ],
            mono_families: vec![
                "JetBrainsMono Nerd Font".to_string(),
                "JetBrains Mono".to_string(),
                "DejaVu Sans Mono".to_string(),
            ],
        }
    }
}

impl SystemFonts {
    pub fn resolve_ui_font(&self, preferred: &str) -> String {
        if !preferred.is_empty() && self.has_family(preferred) {
            return preferred.to_string();
        }
        const FALLBACKS: &[&str] = &[
            "Google Sans",
            "Google Sans Flex",
            "Inter",
            "Adwaita Sans",
            "Noto Sans",
            "Liberation Sans",
            "DejaVu Sans",
        ];
        for candidate in FALLBACKS {
            if self.has_family(candidate) {
                return (*candidate).to_string();
            }
        }
        self.all_families
            .first()
            .cloned()
            .unwrap_or_else(|| ".SystemUIFont".to_string())
    }

    pub fn resolve_mono_font(&self, preferred: &str) -> String {
        if !preferred.is_empty() && self.has_family(preferred) {
            return preferred.to_string();
        }
        const FALLBACKS: &[&str] = &[
            "JetBrainsMono Nerd Font",
            "JetBrainsMono Nerd Font Mono",
            "JetBrains Mono",
            "Fira Code",
            "Cascadia Code",
            "Adwaita Mono",
            "Noto Sans Mono",
            "DejaVu Sans Mono",
        ];
        for candidate in FALLBACKS {
            if self.has_family(candidate) {
                return (*candidate).to_string();
            }
        }
        self.mono_families
            .first()
            .cloned()
            .unwrap_or_else(|| "DejaVu Sans Mono".to_string())
    }

    pub fn has_family(&self, name: &str) -> bool {
        self.all_families
            .iter()
            .any(|f| f.eq_ignore_ascii_case(name))
    }
}

pub fn discover_system_fonts() -> SystemFonts {
    let all = parse_fc_list(&[":", "family"]);
    let mono = parse_fc_list(&[":spacing=100", "family"]);

    if all.is_empty() {
        return SystemFonts::default();
    }

    let mono_families = if mono.is_empty() {
        all.iter()
            .filter(|f| {
                let lower = f.to_lowercase();
                lower.contains("mono") || lower.contains("code") || lower.contains("nerd")
            })
            .cloned()
            .collect()
    } else {
        mono
    };

    SystemFonts {
        all_families: all,
        mono_families,
    }
}

fn parse_fc_list(args: &[&str]) -> Vec<String> {
    let Ok(out) = run_capture("fc-list", args) else {
        return Vec::new();
    };
    if !out.success() {
        return Vec::new();
    }

    const STYLE_SUFFIXES: &[&str] = &[
        " Thin",
        " ExtraLight",
        " UltraLight",
        " Light",
        " SemiLight",
        " Regular",
        " Medium",
        " SemiBold",
        " DemiBold",
        " Bold",
        " ExtraBold",
        " UltraBold",
        " Black",
        " Heavy",
        " Condensed",
        " Italic",
    ];

    const SKIP_SUBSTRINGS: &[&str] = &[
        "symbol",
        "emoji",
        "dingbat",
        "signwriting",
        "d050000l",
        "standard symbols",
        "webdings",
        "wingdings",
    ];

    let mut set = BTreeSet::new();
    for line in out.stdout.lines() {
        // Primary family name is the first comma-separated entry from fc-list.
        if let Some(primary) = line.split(',').next() {
            let trimmed = primary.trim();
            if trimmed.is_empty() {
                continue;
            }
            let lower = trimmed.to_lowercase();
            if SKIP_SUBSTRINGS.iter().any(|s| lower.contains(s)) {
                continue;
            }
            // Filter out per-weight duplicate entries so the picker stays crisp and scannable
            if STYLE_SUFFIXES.iter().any(|suf| trimmed.ends_with(suf)) {
                continue;
            }
            set.insert(trimmed.to_string());
        }
    }
    set.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_google_sans_when_available() {
        let fonts = SystemFonts {
            all_families: vec![
                "DejaVu Sans".into(),
                "Google Sans".into(),
                "JetBrainsMono Nerd Font".into(),
            ],
            mono_families: vec!["JetBrainsMono Nerd Font".into()],
        };
        assert_eq!(fonts.resolve_ui_font("NonExistentFont"), "Google Sans");
        assert_eq!(fonts.resolve_ui_font("DejaVu Sans"), "DejaVu Sans");
        assert_eq!(
            fonts.resolve_mono_font("MissingMono"),
            "JetBrainsMono Nerd Font"
        );
    }
}
