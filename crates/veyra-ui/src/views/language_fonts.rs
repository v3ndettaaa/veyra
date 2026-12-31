use crate::shell::VeyraShell;
use crate::state::{ConfirmAction, ConfirmDialog, FontHubTab, GoogleFontCategory};
use crate::widgets::{
    BtnTone, section_heading, segment_item, segmented_track, veyra_btn, veyra_btn_sm, veyra_input,
};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::{IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_system::language_fonts::{Catalog, ROLES, Rules, Saved, resolve};

// Every other language reported by installed fonts remains searchable by tag.
const LANGUAGES: &[(&str, &str, &str)] = &[
    (
        "*",
        "System defaults",
        "The quick brown fox jumps over the lazy dog.",
    ),
    ("fa", "Persian", "پژواکِ زیبایی در کوچه‌های شهر ۱۲۳۴۵"),
    ("ar", "Arabic", "أهلاً وسهلاً بكم في عالم الخطوط"),
    ("en", "English", "Sphinx of black quartz, judge my vow."),
    ("ur", "Urdu", "خوبصورت دنیا میں خوش آمدید"),
    (
        "zh-cn",
        "Chinese · Simplified",
        "你好，世界。欢迎使用字体预览。",
    ),
    (
        "zh-tw",
        "Chinese · Traditional",
        "你好，世界。歡迎使用字型預覽。",
    ),
    ("ja", "Japanese", "こんにちは、世界。美しい文字の見本です。"),
    ("ko", "Korean", "안녕하세요. 아름다운 글꼴입니다."),
    ("hi", "Hindi", "नमस्ते दुनिया"),
    ("bn", "Bengali", "স্বাগতম পৃথিবী"),
    ("he", "Hebrew", "שלום וברוכים הבאים"),
    ("tr", "Turkish", "İstanbul’un güzel sokakları"),
    ("ru", "Russian", "Съешь ещё этих мягких французских булок."),
    ("uk", "Ukrainian", "Привіт, світе!"),
    (
        "de",
        "German",
        "Zwölf Boxkämpfer jagen Viktor quer über den großen Sylter Deich.",
    ),
    ("fr", "French", "Déjà l’été à Paris."),
    ("es", "Spanish", "¡Qué día más bonito!"),
    ("pt", "Portuguese", "Amanhã será um ótimo dia."),
    ("it", "Italian", "La bellezza è nella semplicità."),
    ("nl", "Dutch", "Welkom in de wereld van letters."),
    ("pl", "Polish", "Zażółć gęślą jaźń."),
    ("el", "Greek", "Καλημέρα κόσμε"),
    ("vi", "Vietnamese", "Xin chào thế giới"),
    ("th", "Thai", "สวัสดีชาวโลก"),
    ("ta", "Tamil", "வணக்கம் உலகம்"),
    ("ka", "Georgian", "გამარჯობა მსოფლიო"),
    ("hy", "Armenian", "Բարեւ աշխարհ"),
    ("ps", "Pashto", "سلام نړۍ"),
    ("ku-ir", "Kurdish · Iran", "سڵاو جیهان"),
];

#[derive(Default)]
pub struct Editor {
    saved: Saved,
    draft: Rules,
    catalog: Catalog,
    tags: Vec<String>,
    tag: String,
    role: usize,
    current: String,
    notice: String,
    pub(crate) busy: bool,
    ready: bool,
    generation: u64,
    configured_only: bool,
    visible: usize,
}

impl Editor {
    fn loaded(&mut self, saved: Saved, cat: Catalog) {
        let dirty = self.draft != self.saved.active;
        if !dirty {
            self.draft = saved.active.clone();
        }
        self.notice = if dirty && self.saved != saved {
            "External changes detected. Discard your draft to use the latest settings.".into()
        } else {
            String::new()
        };
        self.ready = true;
        self.saved = saved;
        self.catalog = cat;
        let mut other: std::collections::BTreeSet<_> =
            self.catalog.families.values().flatten().cloned().collect();
        for key in self
            .draft
            .keys()
            .chain(self.saved.active.keys())
            .chain(self.saved.previous.iter().flat_map(|r| r.keys()))
        {
            if let Some((tag, _)) = key.split_once(':') {
                other.insert(tag.into());
            }
        }
        for (tag, _, _) in LANGUAGES {
            other.remove(*tag);
        }
        self.tags = other.into_iter().collect();
        self.tags
            .sort_by(|a, b| self.catalog.label(a).cmp(self.catalog.label(b)));
        if self.tag.is_empty() {
            self.select("*".into(), 0);
        }
    }

    fn changes(&self) -> Vec<String> {
        let keys: std::collections::BTreeSet<_> =
            self.draft.keys().chain(self.saved.active.keys()).collect();
        keys.into_iter()
            .filter(|k| self.draft.get(*k) != self.saved.active.get(*k))
            .map(|k| {
                format!(
                    "{k} → {}",
                    self.draft
                        .get(k)
                        .map(|v| v.join(", "))
                        .unwrap_or_else(|| "inherit".into())
                )
            })
            .collect()
    }
    fn key(&self) -> String {
        format!("{}:{}", self.tag, ROLES[self.role])
    }
    fn select(&mut self, tag: String, role: usize) {
        self.visible = 40;
        self.tag = tag;
        self.role = role;
        self.current.clear();
    }
    fn edit(&mut self, change: impl FnOnce(&mut Vec<String>)) {
        if self.busy || !self.ready {
            return;
        }
        let key = self.key();
        let names = self.draft.entry(key.clone()).or_default();
        change(names);
        if names.is_empty() {
            self.draft.remove(&key);
        }
        self.notice.clear();
    }
}

impl VeyraShell {
    pub fn load_language_fonts(&mut self, cx: &mut Context<Self>) {
        let e = &mut self.language_fonts;
        if e.busy {
            return;
        }
        e.busy = true;
        e.notice = "Reading Fontconfig…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = smol::unblock(move || {
                Saved::load().and_then(|saved| Catalog::load().map(|cat| (saved, cat)))
            })
            .await;
            let _ = this.update(cx, |shell, cx| {
                let e = &mut shell.language_fonts;
                e.busy = false;
                match result {
                    Ok((saved, cat)) => {
                        e.loaded(saved, cat);
                        shell.resolve_language_font(cx);
                    }
                    Err(err) => {
                        e.ready = false;
                        e.notice = err.to_string();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn resolve_language_font(&mut self, cx: &mut Context<Self>) {
        let e = &mut self.language_fonts;
        e.generation += 1;
        let token = e.generation;
        let tag = e.tag.clone();
        let role = ROLES[e.role];
        e.current.clear();
        cx.spawn(async move |this, cx| {
            let found = smol::unblock(move || resolve(&tag, role)).await;
            let _ = this.update(cx, |shell, cx| {
                let e = &mut shell.language_fonts;
                if token == e.generation {
                    e.current = found.unwrap_or_else(|err| err.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub fn apply_language_fonts(&mut self, cx: &mut Context<Self>) {
        let e = &mut self.language_fonts;
        if e.busy || !e.ready {
            return;
        }
        let saved = e.saved.clone();
        let draft = e.draft.clone();
        e.busy = true;
        e.notice = "Saving font rules…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = smol::unblock(move || saved.apply(&draft)).await;
            let _ = this.update(cx, |shell, cx| {
                let e = &mut shell.language_fonts;
                e.busy = false;
                match result {
                    Ok(saved) => {
                        e.saved = saved;
                        e.notice =
                            "Saved for this user. Restart open apps to pick up font changes."
                                .into();
                        shell.resolve_language_font(cx);
                    }
                    Err(err) => e.notice = err.to_string(),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn panes(
    shell: &VeyraShell,
    query: &str,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> (AnyElement, AnyElement, String, AnyElement) {
    let p = &shell.palette;
    let e = &shell.language_fonts;
    let filter = shell.language_search.read(cx).value().trim().to_lowercase();
    let mut entries = Vec::new();
    for (tag, label, sample) in LANGUAGES
        .iter()
        .copied()
        .chain(e.tags.iter().map(|s| (s.as_str(), e.catalog.label(s), "")))
    {
        if !filter.is_empty()
            && !label.to_lowercase().contains(&filter)
            && !tag.contains(&filter)
            && !sample.contains(&filter)
            && !(filter == "فارسی" && tag == "fa")
        {
            continue;
        }

        let selected = e.tag == tag;

        let configured = e
            .draft
            .keys()
            .any(|k| k.split_once(':').is_some_and(|(t, _)| t == tag));
        if e.configured_only && !configured {
            continue;
        }
        entries.push((tag.to_owned(), label.to_owned(), selected, configured));
    }
    let count = entries.len();
    let entity = cx.entity();
    let rail = div().size_full().p(px(8.)).relative();
    let rail = if count == 0 {
        rail.child(
            div()
                .p(px(12.))
                .text_sm()
                .child("No matching language. Try a language code."),
        )
    } else {
        let list = uniform_list(
            "languages",
            count,
            move |range: std::ops::Range<usize>, _: &mut Window, cx: &mut App| {
                let p = &entity.read(cx).palette;
                let mut rows = Vec::with_capacity(range.len());
                for idx in range {
                    let (tag, label, selected, configured) = &entries[idx];
                    let code = tag.clone();
                    let ent = entity.clone();
                    rows.push(
                        h_flex()
                            .id(SharedString::from(format!("lang-{tag}")))
                            .w_full()
                            .gap(px(8.))
                            .rounded(px(6.))
                            .px(px(10.))
                            .h(px(33.))
                            .flex_shrink_0()
                            .cursor_pointer()
                            .when(*selected, |row| row.bg(p.bg_selected))
                            .hover(|s| s.bg(p.bg_hover))
                            .justify_between()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .text_color(if *selected { p.accent } else { p.text_primary })
                                    .child(label.to_owned()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if *configured { p.accent } else { p.text_muted })
                                    .child(format!(
                                        "{}{}",
                                        if *configured { "●  " } else { "" },
                                        tag.to_uppercase()
                                    )),
                            )
                            .on_click(move |_, _, cx| {
                                ent.update(cx, |s, cx| {
                                    let e = &mut s.language_fonts;
                                    e.select(code.clone(), e.role.min(2));
                                    s.resolve_language_font(cx);
                                })
                            }),
                    );
                }
                rows
            },
        )
        .size_full()
        .track_scroll(&shell.language_scroll);
        rail.child(list)
            .child(Scrollbar::vertical(&shell.language_scroll))
    };
    let footer = format!("{} languages & scopes  ·  {} rules", count, e.draft.len());
    let left = h_flex()
        .w_full()
        .justify_between()
        .child(section_heading("Language fonts", p))
        .child(
            veyra_btn_sm(
                "configured",
                if e.configured_only {
                    "Show all"
                } else {
                    "Configured"
                },
                None,
                BtnTone::Ghost,
                p,
            )
            .on_click(cx.listener(|s, _, _, cx| {
                s.language_fonts.configured_only = !s.language_fonts.configured_only;
                cx.notify();
            })),
        );
    let (label, sample) = LANGUAGES
        .iter()
        .find(|r| r.0 == e.tag)
        .map(|r| (r.1, r.2))
        .unwrap_or((
            e.catalog.label(&e.tag),
            "Enter text in your language below.",
        ));
    let key = e.key();
    let role = ROLES[e.role];
    let chain = e.draft.get(&key).map(Vec::as_slice).unwrap_or_default();
    let dirty = e.saved.active != e.draft;
    let mut content = v_flex().w_full().gap(px(12.));
    let mut actions = h_flex().flex_wrap().gap(px(5.));
    if e.ready && !e.busy {
        if dirty {
            let discard = veyra_btn_sm("discard-lang", "Discard", None, BtnTone::Ghost, p);
            actions = actions.child(discard.on_click(cx.listener(|s, _, _, cx| {
                let editor = &mut s.language_fonts;
                editor.draft = editor.saved.active.clone();
                editor.notice.clear();
                cx.notify();
            })));
            let apply = veyra_btn("apply-lang", "Apply changes", None, BtnTone::Accent, p);
            actions = actions.child(apply.on_click(cx.listener(|s, _, _, cx| {
                let changes = s.language_fonts.changes();
                let title = if changes.len() == 1 {
                    "Apply this font change?".into()
                } else {
                    format!("Apply {} font changes?", changes.len())
                };
                let dialog = ConfirmDialog {
                    title,
                    message: "Save user font rules and back up the previous set?".into(),
                    detail: Some(changes.join("\n")),
                    confirm_label: "Apply".into(),
                    action: ConfirmAction::ApplyLanguageFonts,
                };
                s.request_confirm(dialog, cx);
            })));
        } else if e.saved.needs_upgrade {
            let upgrade = veyra_btn("upgrade-fonts", "Update rules", None, BtnTone::Accent, p);
            actions = actions.child(upgrade.on_click(cx.listener(|s, _, _, cx| {
                let dialog = ConfirmDialog {
                    title: "Update language font rules?".into(),
                    message: "Give language choices priority over desktop aliases. Your fonts, fallback order and existing backup will stay the same.".into(),
                    detail: Some("99-veyra-fonts.conf → 00-veyra-fonts.conf".into()),
                    confirm_label: "Update rules".into(),
                    action: ConfirmAction::ApplyLanguageFonts,
                };
                s.request_confirm(dialog, cx);
            })));
        } else if e.saved.previous.is_some() {
            actions = actions.child(
                veyra_btn_sm(
                    "restore-lang",
                    "Restore previous",
                    Some(IconName::Undo),
                    BtnTone::Subtle,
                    p,
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    let e = &mut s.language_fonts;
                    if let Some(previous) = &e.saved.previous {
                        e.draft = previous.clone();
                        e.notice = "Previous rules loaded for review. Apply to restore.".into();
                        cx.notify();
                    }
                })),
            );
        }
    }
    content = content.child(
        h_flex()
            .flex_wrap()
            .gap(px(6.))
            .justify_between()
            .child(
                div()
                    .text_size(px(23.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(label.to_string()),
            )
            .child(actions),
    );
    if !e.notice.is_empty() {
        content = content.child(
            div()
                .text_sm()
                .text_color(p.text_secondary)
                .child(e.notice.clone()),
        );
    }
    if !e.ready {
        return (
            left.into_any_element(),
            rail.into_any_element(),
            footer,
            content.into_any_element(),
        );
    }
    let explanation = "Per-user Fontconfig rules. Language overrides need an app that tags text by language. Explicit font choices can take priority.";
    content = content.child(div().text_xs().text_color(p.text_muted).child(explanation));
    let mut roles = segmented_track(p).w_full();
    for (i, title) in ["Sans serif", "Serif", "Monospace", "Emoji"]
        .iter()
        .enumerate()
    {
        if i == 3 && e.tag != "*" {
            continue;
        }
        let k = format!("{}:{}", e.tag, ROLES[i]);
        roles = roles.child(
            segment_item(
                ("role", i),
                format!(
                    "{}{}",
                    title,
                    if e.draft.contains_key(&k) { " •" } else { "" }
                ),
                i == e.role,
                p,
            )
            .flex_1()
            .on_click(cx.listener(move |s, _, _, cx| {
                s.language_fonts.visible = 40;
                s.language_fonts.role = i;
                s.resolve_language_font(cx);
            })),
        );
    }
    content = content.child(roles);
    let actual = if e.current.is_empty() {
        "Checking…"
    } else {
        &e.current
    };
    content = content.child(
        div()
            .text_xs()
            .text_color(p.text_secondary)
            .child(format!("Current match   ·   {actual}")),
    );
    if let Some(primary) = e.saved.active.get(&key).and_then(|v| v.first())
        && !e.current.is_empty()
        && primary != actual
    {
        let message = if e.saved.needs_upgrade && !dirty {
            "An earlier font rule may have priority. Choose Update rules to apply the new matching order."
        } else {
            "Fontconfig resolved a different family. Check coverage and other font rules."
        };
        content = content.child(div().text_xs().text_color(p.warning).child(message));
    }
    let preview_chain = e
        .draft
        .get(&key)
        .or_else(|| e.draft.get(&format!("*:{role}")));
    let family = preview_chain.and_then(|v| v.first()).unwrap_or(&e.current);
    let preview_font = |families: &[String]| {
        let mut face = font(SharedString::from(families[0].clone()));
        if families.len() > 1 {
            face.fallbacks = Some(FontFallbacks::from_fonts(families[1..].to_vec()));
        }
        face
    };
    if chain.is_empty() && e.saved.active.contains_key(&key) && preview_chain.is_none() {
        content = content.child(
            div()
                .text_xs()
                .text_color(p.warning)
                .child("Reset pending. The current font is shown until you apply."),
        );
    } else if !e.current.is_empty() && !e.catalog.supports(family, &e.tag, role) {
        content = content.child(
            div()
                .text_xs()
                .text_color(p.warning)
                .child("Coverage is incomplete. Some glyphs may come from fallback fonts."),
        );
    }
    let custom = shell.font_preview_input.read(cx).value();
    let text = if !custom.trim().is_empty() {
        custom.to_string()
    } else if role == "emoji" {
        "😀  🌿  🚀  ✨  ❤️".into()
    } else {
        sample.to_string()
    };
    let mut mixed = h_flex()
        .flex_wrap()
        .gap(px(10.))
        .text_size(px(16.))
        .text_color(p.text_secondary);
    for (tag, word) in [
        ("en", "Hello"),
        ("fa", "سلام دنیا"),
        ("ar", "مرحباً"),
        ("ja", "こんにちは"),
    ] {
        let face = e
            .draft
            .get(&format!("{tag}:{role}"))
            .or_else(|| e.draft.get(&format!("*:{role}")));
        mixed = mixed.child(
            div()
                .when_some(face, |d, f| d.font(preview_font(f)))
                .child(word),
        );
    }
    content = content.child(
        v_flex()
            .p(px(16.))
            .gap(px(10.))
            .bg(p.bg_surface)
            .border_1()
            .border_color(p.hairline)
            .rounded(px(10.))
            .child(
                div()
                    .text_xs()
                    .text_color(p.accent)
                    .child(format!("Preview  ·  {family}")),
            )
            .child(
                div()
                    .text_size(px(24.))
                    .line_height(relative(1.6))
                    .font_family(SharedString::from(family.clone()))
                    .when_some(preview_chain, |d, v| d.font(preview_font(v)))
                    .when(
                        matches!(e.tag.as_str(), "fa" | "ar" | "he" | "ur" | "ps"),
                        |d| d.text_right(),
                    )
                    .child(text),
            )
            .when(role != "emoji", |el| el.child(mixed))
            .child(veyra_input(
                "lang-text",
                &shell.font_preview_input,
                None,
                window,
                cx,
                p,
            )),
    );
    content = content.child(section_heading("Fallback order", p));
    if chain.is_empty() {
        content = content.child(
            div()
                .text_sm()
                .text_color(p.text_muted)
                .child("Inherited. Pick a family below to override this default."),
        );
    }
    for (i, name) in chain.iter().enumerate() {
        let ok = e.catalog.supports(name, &e.tag, role);
        content = content.child(
            h_flex()
                .gap(px(5.))
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .text_color(if ok { p.text_primary } else { p.danger })
                        .child(format!(
                            "{}.  {}{}",
                            i + 1,
                            name,
                            if ok { "" } else { " · unavailable" }
                        )),
                )
                .when(i > 0, |r| {
                    r.child(
                        veyra_btn_sm(("up", i), "Up", Some(IconName::ArrowUp), BtnTone::Ghost, p)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.language_fonts.edit(|v| v.swap(i - 1, i));
                                cx.notify();
                            })),
                    )
                })
                .child(
                    veyra_btn_sm(("remove", i), "Remove", None, BtnTone::Ghost, p).on_click(
                        cx.listener(move |s, _, _, cx| {
                            s.language_fonts.edit(|v| {
                                v.remove(i);
                            });
                            cx.notify();
                        }),
                    ),
                ),
        );
    }
    let compatible: Vec<_> = e
        .catalog
        .families
        .keys()
        .filter(|n| e.catalog.supports(n, &e.tag, role) && n.to_lowercase().contains(query))
        .collect();
    content = content
        .child(section_heading(
            format!("Compatible families  ·  {}", compatible.len()),
            p,
        ))
        .child(veyra_input(
            "language-family",
            &shell.font_hub_search,
            Some(IconName::Search),
            window,
            cx,
            p,
        ));
    if compatible.is_empty() {
        content = content.child(div().text_sm().text_color(p.text_muted).child(
            if query.is_empty() {
                "No installed family with this coverage and style."
            } else {
                "No matches. Clear the font filter to see all compatible families."
            },
        ));
    }
    let remaining = compatible.len().saturating_sub(e.visible);
    for (i, name) in compatible.into_iter().take(e.visible).enumerate() {
        let chosen = chain.contains(name);
        let primary = chain.first() == Some(name);
        let pick = name.clone();
        let fallback = name.clone();
        content = content.child(
            h_flex()
                .py(px(4.))
                .gap(px(5.))
                .border_b_1()
                .border_color(p.hairline)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .text_color(if chosen { p.accent } else { p.text_primary })
                        .child(name.clone()),
                )
                .when(!chain.is_empty() && !chosen, |r| {
                    r.child(
                        veyra_btn_sm(
                            ("append", i),
                            "Fallback",
                            Some(IconName::Plus),
                            BtnTone::Ghost,
                            p,
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.language_fonts.edit(|v| v.push(fallback.clone()));
                            cx.notify();
                        })),
                    )
                })
                .when(!primary, |r| {
                    r.child(
                        veyra_btn_sm(("pick", i), "Use", None, BtnTone::Subtle, p).on_click(
                            cx.listener(move |s, _, _, cx| {
                                s.language_fonts.edit(|v| {
                                    v.retain(|n| n != &pick);
                                    v.insert(0, pick.clone());
                                });
                                cx.notify();
                            }),
                        ),
                    )
                })
                .when(primary, |r| {
                    r.child(div().text_xs().text_color(p.accent).child("Primary"))
                }),
        );
    }
    if remaining > 0 {
        content = content.child(
            veyra_btn_sm(
                "more-families",
                format!("Show more · {remaining} remaining"),
                None,
                BtnTone::Subtle,
                p,
            )
            .on_click(cx.listener(|s, _, _, cx| {
                s.language_fonts.visible += 40;
                cx.notify();
            })),
        );
    }
    content = content.child(
        h_flex()
            .flex_wrap()
            .gap(px(6.))
            .child(
                veyra_btn_sm(
                    "language-google",
                    "Browse Google Fonts",
                    None,
                    BtnTone::Subtle,
                    p,
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    s.font_hub_search
                        .update(cx, |input, cx| input.set_value("", w, cx));
                    if matches!(s.language_fonts.tag.as_str(), "fa" | "ar" | "ur") {
                        s.set_google_font_category(GoogleFontCategory::PersianArabic, cx);
                    }
                    s.set_font_hub_tab(FontHubTab::Google, cx);
                })),
            )
            .when(!e.draft.is_empty() && !e.busy, |el| {
                el.child(
                    veyra_btn_sm("reset-lang", "Reset all rules", None, BtnTone::Danger, p)
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.language_fonts.draft.clear();
                            s.language_fonts.notice =
                                "All rules cleared in the draft. Apply to reset.".into();
                            cx.notify();
                        })),
                )
            }),
    );
    (
        left.into_any_element(),
        rail.into_any_element(),
        footer,
        content.into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::{Catalog, Editor, Saved};
    #[test]
    fn draft_survives_language_and_role_changes_and_refresh() {
        let mut e = Editor::default();
        e.loaded(Saved::default(), Catalog::default());
        e.select("fa".into(), 0);
        e.edit(|v| v.extend(["Primary".into(), "Backup".into()]));
        e.select("ar".into(), 0);
        e.edit(|v| v.push("Arabic".into()));
        e.select("fa".into(), 1);
        e.edit(|v| v.push("Book".into()));
        e.loaded(Saved::default(), Catalog::default());
        assert_eq!(e.changes().len(), 3);
        e.edit(|v| v.clear());
        assert!(!e.draft.contains_key("fa:serif"));
        assert_eq!(e.draft["fa:sans-serif"], ["Primary", "Backup"]);
        assert_eq!(e.draft["ar:sans-serif"], ["Arabic"]);
        assert!(e.saved.active.is_empty());
    }
}
