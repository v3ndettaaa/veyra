//! Own one user Fontconfig fragment. Keep the editable model inside it so
//! interrupted writes cannot leave XML and preferences out of sync.
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;
use veyra_core::run_capture;

pub const ROLES: &[&str] = &["sans-serif", "serif", "monospace", "emoji"];
pub type Rules = BTreeMap<String, Vec<String>>;

#[derive(Default)]
pub struct Catalog {
    pub families: BTreeMap<String, BTreeSet<String>>,
    pub mono: BTreeSet<String>,
    pub emoji: BTreeSet<String>,
    names: BTreeMap<String, String>,
}

impl Catalog {
    fn parse(data: &str) -> Self {
        let mut result = Self::default();
        for row in data.lines() {
            let mut fields = row.split('\t');
            let (Some(name), Some(langs), Some(spacing)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            if name.trim().is_empty() || name.contains(char::is_control) {
                continue;
            }
            let set = result.families.entry(name.into()).or_default();
            set.extend(
                langs
                    .split('|')
                    .filter(|s| valid_tag(s))
                    .map(str::to_lowercase),
            );
            if matches!(spacing, "100" | "110") {
                result.mono.insert(name.into());
            }
        }
        result
    }

    pub fn load() -> Result<Self> {
        let mut cat = Self::parse(&fc(
            "fc-list",
            &["-f", "%{family[0]}\\t%{lang}\\t%{spacing}\\n"],
        )?);
        ensure!(
            !cat.families.is_empty(),
            "No installed fonts reported by Fontconfig"
        );
        cat.emoji = fc("fc-list", &[":charset=1f600", "-f", "%{family[0]}\\n"])?
            .lines()
            .map(str::to_owned)
            .collect();
        // The optional distro iso-codes data provides human-readable names
        // for the hundreds of orthographies in Fontconfig's language sets.
        if let Ok(bytes) = fs::read("/usr/share/iso-codes/json/iso_639-3.json")
            && let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes)
            && let Some(languages) = json["639-3"].as_array()
        {
            let needed: BTreeSet<_> = cat
                .families
                .values()
                .flatten()
                .map(|tag| tag.split('-').next().unwrap_or_default())
                .collect();
            for entry in languages {
                let Some(name) = entry["name"].as_str() else {
                    continue;
                };
                for code in ["alpha_2", "alpha_3"] {
                    if let Some(tag) = entry[code].as_str()
                        && needed.contains(tag)
                    {
                        cat.names.insert(tag.into(), name.into());
                    }
                }
            }
        }
        Ok(cat)
    }

    pub fn label<'a>(&'a self, tag: &'a str) -> &'a str {
        let base = tag.split('-').next().unwrap_or(tag);
        self.names.get(base).map(String::as_str).unwrap_or(tag)
    }

    pub fn supports(&self, name: &str, lang: &str, role: &str) -> bool {
        self.families.get(name).is_some_and(|tags| {
            (lang == "*" || tags.contains(lang))
                && (role != "emoji" || self.emoji.contains(name))
                && (role != "monospace" || self.mono.contains(name))
        })
    }

    pub fn missing(&self, rules: &Rules) -> Vec<String> {
        rules
            .iter()
            .flat_map(|(key, names)| {
                let (lang, role) = key.split_once(':').unwrap_or_default();
                names
                    .iter()
                    .filter(move |name| !self.supports(name, lang, role))
                    .map(move |name| format!("{key} · {name}"))
            })
            .collect()
    }
}

fn fc(tool: &str, args: &[&str]) -> Result<String> {
    let out = run_capture(tool, args)?;
    ensure!(
        out.success() && !out.stderr.contains("Fontconfig error"),
        "{tool}: {}",
        out.stderr.trim()
    );
    Ok(out.stdout)
}

pub fn resolve(lang: &str, role: &str) -> Result<String> {
    let pattern = if lang == "*" {
        format!(":family={role}")
    } else {
        format!(":family={role}:lang={lang}")
    };
    let name = fc("fc-match", &["-f", "%{family[0]}", &pattern])?;
    ensure!(!name.trim().is_empty(), "No Fontconfig match");
    Ok(name)
}

fn valid_tag(s: &str) -> bool {
    (2..=20).contains(&s.len())
        && s.split('-')
            .all(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_alphanumeric()))
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

const HEADER: &str = "<!-- Veyra language fonts v1 ";
fn render(rules: &Rules) -> Result<String> {
    render_version(rules, false)
}

// Reproduce the original file exactly when checking ownership before migration.
fn render_version(rules: &Rules, legacy: bool) -> Result<String> {
    let header = if legacy {
        HEADER
    } else {
        "<!-- Veyra language fonts v2 "
    };
    let json = serde_json::to_string(rules)?
        .replace('-', r"\u002d")
        .replace('<', r"\u003c")
        .replace('>', r"\u003e");
    let mut doc = format!("{header}{json} -->\n<fontconfig>\n");
    // Resolve a specific language before a generic default. Replace only the
    // leading generic so later aliases cannot prepend a competing family.
    // Keep explicit family requests and any subsequent fallbacks intact.
    let mut ordered: Vec<_> = rules.iter().collect();
    ordered.sort_by_key(|(k, _)| (k.starts_with('*'), std::cmp::Reverse(k.len())));
    for (key, names) in ordered {
        let (lang, role) = key.split_once(':').context("Invalid font rule")?;
        ensure!(
            (lang == "*" || valid_tag(lang)) && ROLES.contains(&role) && !names.is_empty(),
            "Invalid font rule: {key}"
        );
        doc.push_str("  <match target=\"pattern\">\n");
        if lang != "*" {
            // Fontconfig can append the locale as a weak language even when
            // the application supplied an explicit language.
            let qualifier = if legacy { "" } else { " qual=\"first\"" };
            doc.push_str(&format!(
                "    <test name=\"lang\"{qualifier} compare=\"contains\"><string>{lang}</string></test>\n"
            ));
        }
        doc.push_str(&format!("    <test name=\"family\" qual=\"first\" compare=\"eq\"><string>{role}</string></test>\n"));
        let mode = if legacy || lang == "*" {
            "prepend_first"
        } else {
            "assign"
        };
        doc.push_str(&format!(
            "    <edit name=\"family\" mode=\"{mode}\" binding=\"strong\">\n"
        ));
        for name in names {
            ensure!(
                !name.is_empty()
                    && !name.contains(char::is_control)
                    && !ROLES.contains(&name.as_str()),
                "Invalid font family"
            );
            doc.push_str(&format!("      <string>{}</string>\n", xml(name)));
        }
        doc.push_str("    </edit>\n  </match>\n");
    }
    doc.push_str("</fontconfig>\n");
    Ok(doc)
}

fn path() -> Result<PathBuf> {
    Ok(dirs::config_dir()
        .context("No user config directory")?
        .join("fontconfig/conf.d/99-veyra-fonts.conf"))
}

const ACTIVE: &str = "00-veyra-fonts.conf";

fn read(file: &Path) -> Result<Option<Rules>> {
    match fs::symlink_metadata(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        meta => ensure!(
            meta?.is_file(),
            "Expected a regular file at {}",
            file.display()
        ),
    }
    let raw = fs::read_to_string(file)?;
    let conflict = || {
        format!(
            "External file or manual edits at {}. Veyra will not overwrite it.",
            file.display()
        )
    };
    let legacy = raw.starts_with(HEADER);
    let prefix = if legacy {
        HEADER
    } else {
        "<!-- Veyra language fonts v2 "
    };
    let json = raw
        .lines()
        .next()
        .and_then(|line| line.strip_prefix(prefix))
        .and_then(|line| line.strip_suffix(" -->"))
        .with_context(conflict)?;
    let rules: Rules = serde_json::from_str(json).with_context(conflict)?;
    ensure!(raw == render_version(&rules, legacy)?, "{}", conflict());
    Ok(Some(rules))
}

#[derive(Default, Clone, PartialEq, Debug)]
pub struct Saved {
    pub active: Rules,
    pub previous: Option<Rules>,
    pub needs_upgrade: bool,
}

impl Saved {
    fn at(file: &Path) -> Result<Self> {
        let current = read(&file.with_file_name(ACTIVE))?;
        let old = read(file)?;
        ensure!(
            current.is_none() || old.is_none(),
            "Conflicting Veyra rule files. Review 00-veyra-fonts.conf and 99-veyra-fonts.conf before saving."
        );
        Ok(Self {
            needs_upgrade: old.is_some(),
            active: current.or(old).unwrap_or_default(),
            previous: read(&file.with_extension("conf.bak"))?,
        })
    }
    pub fn load() -> Result<Self> {
        Self::at(&path()?)
    }

    pub fn apply(&self, rules: &Rules) -> Result<Self> {
        let missing = Catalog::load()?.missing(rules);
        ensure!(
            missing.is_empty(),
            "Missing or incompatible fonts: {}",
            missing.join(", ")
        );
        self.save_at(&path()?, rules)
    }

    fn save_at(&self, file: &Path, rules: &Rules) -> Result<Self> {
        let dir = file.parent().context("Invalid config path")?;
        for path in [file.to_owned(), file.with_file_name(ACTIVE), file.with_extension("conf.bak")] {
            ensure!(!veyra_core::config::managed_path(&path),
                "Fontconfig rules are linked or version controlled. Edit your dotfiles directly.");
        }
        fs::create_dir_all(dir)?;
        let lock = fs::File::open(dir)?;
        rustix::fs::flock(&lock, rustix::fs::FlockOperation::NonBlockingLockExclusive)
            .context("Another font change is in progress")?;
        let result = self.write_locked(file, dir, rules);
        // A concurrent fork can briefly keep the descriptor open after drop.
        // Release the lock before another save or restore checks this directory.
        rustix::fs::flock(&lock, rustix::fs::FlockOperation::Unlock)?;
        result
    }

    fn write_locked(&self, file: &Path, dir: &Path, rules: &Rules) -> Result<Self> {
        ensure!(
            Self::at(file)? == *self,
            "Font settings changed externally. Reload before applying."
        );
        if self.active == *rules && !self.needs_upgrade {
            return Ok(self.clone());
        }
        let doc = render(rules)?;
        let write = |target: &Path, content: String| -> Result<()> {
            let mut tmp = NamedTempFile::new_in(dir)?;
            tmp.write_all(content.as_bytes())?;
            tmp.as_file().sync_all()?;
            tmp.persist(target)?;
            Ok(())
        };
        let active = file.with_file_name(ACTIVE);
        // Keep the existing backup slot across upgrades. Recompiling an
        // unchanged rule set must not discard the user's previous choices.
        if self.active != *rules {
            write(&file.with_extension("conf.bak"), render(&self.active)?)?;
        }
        if rules.is_empty() {
            fs::remove_file(if self.needs_upgrade { file } else { &active })?;
        } else if self.needs_upgrade {
            let mut tmp = NamedTempFile::new_in(dir)?;
            tmp.write_all(doc.as_bytes())?;
            tmp.as_file().sync_all()?;
            tmp.persist_noclobber(&active)?;
            if let Err(err) = fs::remove_file(file) {
                fs::remove_file(&active)?;
                return Err(err.into());
            }
        } else {
            write(&active, doc)?;
        }
        Self::at(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage_requires_exact_tag_and_spacing() {
        let c = Catalog::parse("Book\tar|fa|zh-cn\t\nMono\ten|fa\t100\nOther\tar\t\n");
        assert!(c.supports("Book", "fa", "serif"));
        assert!(!c.supports("Book", "zh-tw", "serif"));
        assert!(!c.supports("Book", "fa", "monospace"));
        assert!(c.supports("Mono", "fa", "monospace"));
        assert!(!c.supports("Other", "fa", "sans-serif"));
    }
    #[test]
    fn linked_config_directory_is_read_only() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("dotfiles");
        fs::create_dir(&target).unwrap();
        let linked = dir.path().join("conf.d");
        std::os::unix::fs::symlink(&target, &linked).unwrap();
        let file = linked.join("99-veyra-fonts.conf");
        assert!(Saved::default().save_at(&file, &Rules::new()).is_err());
        assert_eq!(fs::read_dir(target).unwrap().count(), 0);
    }

    #[test]
    fn refuses_symlinks_and_concurrent_writers() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("99-veyra-fonts.conf");
        let rules = Rules::from([("fa:serif".into(), vec!["Book".into()])]);
        let lock = fs::File::open(dir.path()).unwrap();
        rustix::fs::flock(&lock, rustix::fs::FlockOperation::NonBlockingLockExclusive).unwrap();
        assert!(Saved::default().save_at(&file, &rules).is_err());
        drop(lock);
        std::os::unix::fs::symlink(dir.path().join("elsewhere"), &file).unwrap();
        assert!(Saved::default().save_at(&file, &rules).is_err());
    }

    #[test]
    fn safe_roundtrip_backup_reset_and_conflict() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("99-veyra-fonts.conf");
        let rules = Rules::from([(
            "fa:sans-serif".into(),
            vec!["A--B <&>".into(), "Second".into()],
        )]);
        let s = Saved::default().save_at(&file, &rules).unwrap();
        assert_eq!(s.active, rules);
        assert!(
            fs::read_to_string(file.with_file_name(ACTIVE))
                .unwrap()
                .contains("A--B &lt;&amp;&gt;")
        );
        assert!(Saved::default().save_at(&file, &rules).is_err());
        let reset = s.save_at(&file, &Rules::new()).unwrap();
        assert!(!file.with_file_name(ACTIVE).exists());
        assert_eq!(reset.previous.as_ref(), Some(&rules));
        reset
            .save_at(&file, reset.previous.as_ref().unwrap())
            .unwrap();
        fs::write(file.with_file_name(ACTIVE), "<fontconfig/>").unwrap();
        assert!(Saved::at(&file).is_err());
        assert!(s.save_at(&file, &Rules::new()).is_err());
    }
    #[test]
    fn upgrades_legacy_rules_without_losing_the_previous_set() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("99-veyra-fonts.conf");
        let rules = Rules::from([("fa:sans-serif".into(), vec!["Vazirmatn".into()])]);
        let old = render_version(&rules, true).unwrap();
        fs::write(&file, &old).unwrap();
        fs::write(
            file.with_extension("conf.bak"),
            render_version(&Rules::new(), true).unwrap(),
        )
        .unwrap();
        let saved = Saved::at(&file).unwrap();
        assert!(saved.needs_upgrade);
        let upgraded = saved.save_at(&file, &rules).unwrap();
        assert!(!upgraded.needs_upgrade && !file.exists());
        assert_eq!(upgraded.active, rules);
        assert_eq!(upgraded.previous, Some(Rules::new()));
        assert!(
            fs::read_to_string(dir.path().join(ACTIVE))
                .unwrap()
                .contains("mode=\"assign\"")
        );
        upgraded.save_at(&file, &Rules::new()).unwrap();
        assert!(!dir.path().join(ACTIVE).exists());
    }

    #[test]
    fn language_choice_survives_competing_desktop_defaults() {
        if veyra_core::which("fc-pattern").is_none() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("99-veyra-fonts.conf");
        let rules = Rules::from([
            ("ar:sans-serif".into(), vec!["Vazirmatn".into()]),
            ("fa:sans-serif".into(), vec!["Vazirmatn".into()]),
            ("en:sans-serif".into(), vec!["Google Sans".into()]),
        ]);
        fs::write(&file, render_version(&rules, true).unwrap()).unwrap();
        fs::write(
            dir.path().join("50-desktop.conf"),
            r#"<fontconfig>
          <match target="pattern"><test name="family"><string>sans-serif</string></test>
          <edit name="family" mode="prepend_first" binding="strong">
          <string>Google Sans</string><string>Vazirmatn NL</string></edit></match>
        </fontconfig>"#,
        )
        .unwrap();
        let config = dir.path().join("fonts.conf");
        fs::write(
            &config,
            format!(
                "<fontconfig><include>{}</include></fontconfig>",
                dir.path().display()
            ),
        )
        .unwrap();
        let pattern = |query: &str| {
            let out = std::process::Command::new("fc-pattern")
                .env("FONTCONFIG_FILE", &config)
                .env("FC_LANG", "en")
                .args(["-c", "-f", "%{family}", query])
                .output()
                .unwrap();
            assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
            String::from_utf8(out.stdout).unwrap()
        };
        assert!(pattern(":family=sans-serif:lang=fa").starts_with("Google Sans,Vazirmatn NL"));
        Saved::at(&file).unwrap().save_at(&file, &rules).unwrap();
        for lang in ["fa", "fa-ir", "ar", "fa:charset=067e"] {
            assert_eq!(
                pattern(&format!(":family=sans-serif:lang={lang}")),
                "Vazirmatn",
                "lang={lang}"
            );
        }
        assert_eq!(pattern(":family=sans-serif:lang=en"), "Google Sans");
        assert_eq!(
            pattern(":family=sans-serif,Another:lang=fa"),
            "Vazirmatn,Another"
        );
        assert_eq!(pattern(":family=Named:lang=fa"), "Named");
    }

    #[test]
    fn live_fontconfig_isolates_languages_roles_and_explicit_names() {
        if veyra_core::which("fc-pattern").is_none() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("fonts.conf");
        let rules = Rules::from([
            (
                "fa:sans-serif".into(),
                vec!["Persian".into(), "Backup".into()],
            ),
            ("ar:sans-serif".into(), vec!["Arabic".into()]),
            ("fa:monospace".into(), vec!["Code".into()]),
            ("zh-cn:serif".into(), vec!["Simplified".into()]),
            ("zh-tw:serif".into(), vec!["Traditional".into()]),
            ("*:sans-serif".into(), vec!["Default".into()]),
        ]);
        fs::write(&f, render(&rules).unwrap()).unwrap();
        let pattern = |query: &str| {
            let o = std::process::Command::new("fc-pattern")
                .env("FONTCONFIG_FILE", &f)
                .args(["-c", "-f", "%{family}", query])
                .output()
                .unwrap();
            assert!(o.status.success() && o.stderr.is_empty(), "{:?}", o);
            String::from_utf8(o.stdout).unwrap()
        };
        assert_eq!(pattern(":family=sans-serif:lang=fa-ir"), "Persian,Backup");
        assert_eq!(pattern(":family=sans-serif:lang=ar"), "Arabic");
        assert_eq!(pattern(":family=sans-serif:lang=en"), "Default,sans-serif");
        assert_eq!(pattern("serif:lang=fa"), "serif");
        assert_eq!(pattern("monospace:lang=fa"), "Code");
        assert_eq!(pattern("serif:lang=zh-cn"), "Simplified");
        assert_eq!(pattern("serif:lang=zh-tw"), "Traditional");
        assert_eq!(
            pattern(":family=Named,sans-serif:lang=fa"),
            "Named,sans-serif"
        );
    }
}
