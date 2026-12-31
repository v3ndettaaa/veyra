use crate::{
    shell::VeyraShell,
    state::{ConfirmAction, ConfirmDialog, NavSection, SettingsTab},
    widgets::{
        BtnTone, loading_rows, section_heading, setting_row, veyra_btn, veyra_btn_sm, veyra_toggle,
    },
};
use gpui_kit::component::{IconName, h_flex, v_flex};
use gpui_kit::*;
use std::{collections::HashSet, path::PathBuf};
use veyra_packages::PackageSource;
use veyra_system::{
    appearance::{self as desktop, Kind, Preference},
    backup::{self, AppEntry, Selection, Snapshot},
};
use veyra_theme::VeyraPalette;

#[derive(Default)]
pub struct Panel {
    preferences: Vec<Preference>,
    pub(crate) desktop_busy: bool,
    desktop_message: String,
    desktop_error: bool,
    expanded: Option<Kind>,
    image: Option<PathBuf>,
    applied_image: Option<PathBuf>,
    pub(crate) busy: bool,
    message: String,
    error: bool,
    items: Vec<Snapshot>,
    invalid: usize,
    review: Option<Snapshot>,
    settings: bool,
    fonts: bool,
    rules: bool,
    show_apps: usize,
    all_apps: bool,
}

impl Panel {
    fn review(&mut self, item: Snapshot) {
        self.settings = true;
        self.fonts = item.fonts > 0;
        self.rules = item.rules > 0;
        self.review = Some(item);
        self.show_apps = 0;
        self.all_apps = false;
        self.message.clear();
        self.error = false;
    }
}

impl VeyraShell {
    pub fn desktop_task(
        &mut self,
        change: Option<(Kind, String, desktop::Backend)>,
        cx: &mut Context<Self>,
    ) {
        if self.personal.desktop_busy {
            return;
        }
        self.personal.desktop_busy = true;
        self.personal.desktop_message.clear();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (prefs, result) = smol::unblock(move || {
                let result = change.map(|(kind, value, backend)| {
                    desktop::apply(kind, &value, backend)
                        .map(|_| kind)
                        .map_err(|e| format!("{e:#}"))
                });
                (desktop::scan(), result)
            })
            .await;
            let _ = this.update(cx, |s, cx| {
                let state = &mut s.personal;
                state.preferences = prefs;
                state.desktop_busy = false;
                state.desktop_error = false;
                if let Some(result) = result {
                    match result {
                        Ok(kind) => {
                            state.expanded = None;
                            state.desktop_message = if kind == Kind::Wallpaper {
                                state.applied_image = state.image.take();
                                "Wallpaper applied. Keep the image in its current location.".into()
                            } else {
                                format!("{} saved. Reopen apps if needed.", kind.name())
                            };
                        }
                        Err(e) => {
                            state.desktop_error = true;
                            state.desktop_message = e;
                        }
                    }
                }
                cx.notify()
            });
        })
        .detach();
    }

    fn choose_path(&mut self, folder: bool, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: false,
            prompt: Some(
                if folder {
                    "Open backup"
                } else {
                    "Preview wallpaper"
                }
                .into(),
            ),
        });
        cx.spawn(async move |this, cx| {
            let result = picker
                .await
                .map_err(|e| e.to_string())
                .and_then(|v| v.map_err(|e| e.to_string()));
            let _ = this.update(cx, |s, cx| {
                match result {
                    Ok(Some(paths)) => {
                        if let Some(path) = paths.into_iter().next() {
                            if folder {
                                s.backup_job(Job::Open(path), cx)
                            } else {
                                let state = &mut s.personal;
                                state.desktop_error = !desktop::image_path(&path);
                                if state.desktop_error {
                                    state.desktop_message =
                                        "Choose a PNG, JPEG or WebP file.".into();
                                } else {
                                    state.image = Some(path);
                                    state.desktop_message.clear();
                                }
                            }
                        }
                    }
                    Ok(None) => (),
                    Err(e) => {
                        let msg = format!(
                            "Could not open the file picker. Check your desktop portal. {e}"
                        );
                        if folder {
                            s.personal.error = true;
                            s.personal.message = msg
                        } else {
                            s.personal.desktop_error = true;
                            s.personal.desktop_message = msg
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn inventory(&self) -> Vec<AppEntry> {
        let mut entries: Vec<_> = self
            .packages
            .packages
            .iter()
            .filter(|p| {
                p.is_gui_app || matches!(p.source, PackageSource::Flatpak | PackageSource::Snap)
            })
            .map(|p| AppEntry {
                name: p.name.clone(),
                version: p.version.clone(),
                source: p.source.label().into(),
            })
            .collect();
        entries.extend(self.appimage_report.items.iter().map(|a| AppEntry {
            name: a.display_name.clone(),
            version: a.version.clone().unwrap_or_default(),
            source: "AppImage".into(),
        }));
        entries.sort();
        entries.dedup();
        entries
    }

    pub fn load_backups(&mut self, cx: &mut Context<Self>) {
        self.backup_job(Job::List, cx)
    }
    pub fn restore_snapshot(&mut self, item: Snapshot, options: Selection, cx: &mut Context<Self>) {
        self.backup_job(Job::Restore(item, options), cx)
    }
    fn backup_job(&mut self, job: Job, cx: &mut Context<Self>) {
        if self.personal.busy {
            return;
        }
        let mut apps = vec![];
        if matches!(job, Job::Create | Job::Restore(..)) {
            if self.packages_loading || !self.appimage_inventory_ready {
                self.personal.error = true;
                self.personal.message =
                    "Wait for the app inventory to finish, then try again.".into();
                cx.notify();
                return;
            }
            apps = self.inventory();
        }
        let config = self.config.clone();
        self.personal.busy = true;
        self.personal.error = false;
        self.personal.message = match job {
            Job::Create => "Copying preferences, fonts and app list…",
            Job::Restore(..) => "Making a safety copy and restoring your selection…",
            _ => "Reading backups…",
        }
        .into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (result, list) = smol::unblock(move || {
                let result = match job {
                    Job::List => Ok(Outcome::List),
                    Job::Create => backup::create(config, apps, false).map(|_| Outcome::Created),
                    Job::Open(path) => backup::inspect(&path).map(Outcome::Review),
                    Job::Restore(item, options) => backup::restore(&item, options, config, apps)
                        .map(|(config, n)| Outcome::Restored(config, n)),
                }
                .map_err(|e| format!("{e:#}"));
                (result, backup::list().map_err(|e| e.to_string()))
            })
            .await;
            let _ = this.update(cx, |s, cx| {
                s.finish_backup(result, cx);
                match list {
                    Ok((items, bad)) => {
                        s.personal.items = items;
                        s.personal.invalid = bad;
                    }
                    Err(e) => {
                        s.personal.error = true;
                        s.personal
                            .message
                            .push_str(&format!(" Could not list backups: {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn finish_backup(&mut self, result: Result<Outcome, String>, cx: &mut Context<Self>) {
        let state = &mut self.personal;
        state.busy = false;
        state.message.clear();
        match result {
            Ok(Outcome::List) => (),
            Ok(Outcome::Review(item)) => state.review(item),
            Ok(Outcome::Created) => {
                state.message =
                    "Backup saved. Copy its folder to another drive for safekeeping.".into();
            }
            Ok(Outcome::Restored(config, n)) => {
                state.review = None;
                state.message = format!(
                    "Restored your selection. Added {n} fonts. Your safety copy is in the list below."
                );
                if let Some(cfg) = config {
                    self.config = cfg;
                    self.resolved_ui_font = self
                        .system_fonts
                        .resolve_ui_font(&self.config.appearance.ui_font);
                    self.resolved_mono_font = self
                        .system_fonts
                        .resolve_mono_font(&self.config.appearance.mono_font);
                    self.palette = veyra_theme::apply_theme(
                        &self.config.appearance,
                        &self.resolved_ui_font,
                        &self.resolved_mono_font,
                        None,
                        cx,
                    );
                    self.rescan_appimages(cx);
                    cx.refresh_windows();
                }
                self.reload_fonts(cx);
                self.load_language_fonts(cx);
            }
            Err(e) => {
                state.error = true;
                state.message = e;
                self.reload_fonts(cx);
                self.load_language_fonts(cx);
            }
        }
    }
}

enum Job {
    List,
    Create,
    Open(PathBuf),
    Restore(Snapshot, Selection),
}
enum Outcome {
    List,
    Created,
    Review(Snapshot),
    Restored(Option<veyra_core::VeyraConfig>, usize),
}

fn page(title: &'static str, intro: &'static str, p: &VeyraPalette) -> Div {
    v_flex()
        .w_full()
        .max_w(px(880.))
        .gap(px(14.))
        .child(
            div()
                .text_size(px(24.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(div().text_sm().text_color(p.text_secondary).child(intro))
}
fn card(p: &VeyraPalette) -> Div {
    v_flex()
        .w_full()
        .gap(px(10.))
        .p(px(16.))
        .rounded(px(12.))
        .bg(p.bg_surface)
        .border_1()
        .border_color(p.hairline)
}
fn notice(message: &str, error: bool, p: &VeyraPalette) -> Div {
    div()
        .text_sm()
        .text_color(if error { p.warning } else { p.success })
        .child(message.to_owned())
}
fn confirm_desktop(
    kind: Kind,
    value: String,
    old: String,
    backend: desktop::Backend,
) -> ConfirmDialog {
    let wallpaper = kind == Kind::Wallpaper;
    ConfirmDialog {
        title: format!("Change {}?", kind.name().to_lowercase()),
        message: if wallpaper && backend.name == "Serpantinum" {
            "Ask Serpantinum to change all displays. This replaces per-display wallpapers and may regenerate app colors if Matugen is enabled.".into()
        } else if wallpaper {
            "Apply this image to all supported displays and workspaces. Keep the image in place."
                .into()
        } else {
            "This affects apps that follow your desktop settings. Some apps need a restart.".into()
        },
        detail: Some(if old.is_empty() {
            value.clone()
        } else {
            format!("{old} → {value}")
        }),
        confirm_label: "Apply".into(),
        action: ConfirmAction::Desktop(kind, value, backend),
    }
}

pub fn appearance(s: &VeyraShell, cx: &mut Context<VeyraShell>) -> Div {
    let p = &s.palette;
    let state = &s.personal;
    let mut view = page(
        "Desktop appearance",
        "Set the wallpaper and choose styles for apps that follow GTK settings. Veyra has its own theme.",
        p,
    );
    let serpantinum = state
        .preferences
        .iter()
        .any(|pref| pref.backend.name == "Serpantinum");
    if serpantinum {
        view = view.child(div().text_sm().text_color(p.text_secondary)
            .child("Serpantinum manages the wallpaper. Shell presets and Matugen can override GTK colors and styles."));
    } else if let Some(shell) = &s.distro.desktop_shell {
        view = view.child(div().text_sm().text_color(p.text_secondary).child(format!(
            "{shell} may restore its wallpaper or override GTK styles."
        )));
    }
    if state.desktop_busy && state.preferences.is_empty() {
        return view.child(loading_rows(
            "Reading desktop preferences…",
            p,
            s.config.general.reduce_motion,
        ));
    }
    if !state.desktop_message.is_empty() {
        view = view.child(notice(&state.desktop_message, state.desktop_error, p))
    }
    for pref in &state.preferences {
        let kind = pref.kind;
        let backend = pref.backend;
        let old = pref.current.clone();
        if kind == Kind::Wallpaper {
            let mut cover = card(p);
            let mut actions = h_flex()
                .gap(px(8.))
                .items_center()
                .child(div().flex_1().child(section_heading("Wallpaper", p)))
                .child(div().text_xs().text_color(p.text_muted).child(backend.name));
            if let Some(e) = &pref.error {
                cover = cover.child(actions).child(
                    div()
                        .text_sm()
                        .text_color(p.text_secondary)
                        .child(e.clone()),
                );
            } else {
                actions = actions.child(
                    veyra_btn_sm(
                        "pick-wallpaper",
                        "Choose image",
                        Some(IconName::FolderOpen),
                        BtnTone::Subtle,
                        p,
                    )
                    .on_click(cx.listener(|s, _, _, cx| s.choose_path(false, cx))),
                );
                let path = state
                    .image
                    .clone()
                    .or_else(|| {
                        if old.is_empty() {
                            state.applied_image.clone()
                        } else {
                            Some(PathBuf::from(&old))
                        }
                    })
                    .unwrap_or_default();
                if state.image.is_some() {
                    actions = actions.child(
                        veyra_btn_sm("discard-wallpaper", "Cancel", None, BtnTone::Ghost, p)
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.personal.image = None;
                                s.personal.desktop_message.clear();
                                cx.notify();
                            })),
                    );
                    let value = path.display().to_string();
                    actions = actions.child(
                        veyra_btn_sm("apply-wallpaper", "Apply", None, BtnTone::Accent, p)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.request_confirm(
                                    confirm_desktop(kind, value.clone(), old.clone(), backend),
                                    cx,
                                )
                            })),
                    );
                }
                cover = cover.child(actions);
                if path.is_absolute() {
                    cover = cover
                        .child(
                            div()
                                .w_full()
                                .h(px(156.))
                                .rounded(px(8.))
                                .overflow_hidden()
                                .bg(p.bg_canvas)
                                .child(img(path.clone()).size_full().object_fit(ObjectFit::Cover)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .truncate()
                                .text_color(p.text_secondary)
                                .child(path.display().to_string()),
                        );
                } else {
                    cover = cover
                        .child(
                            h_flex()
                                .w_full()
                                .bg(p.accent_wash)
                                .rounded(px(8.))
                                .justify_center()
                                .child(
                                    svg()
                                        .data(include_bytes!("../../../../assets/horizon.svg"))
                                        .w(px(396.))
                                        .h(px(90.))
                                        .text_color(p.accent),
                                ),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(p.text_secondary)
                                .child("Choose a PNG, JPEG or WebP image to preview it here."),
                        );
                }
                if !pref.choices.is_empty() {
                    let mut row = h_flex().gap(px(8.)).w_full();
                    for (index, name) in pref.choices.iter().enumerate() {
                        let candidate = PathBuf::from(name);
                        let selected = path == candidate;
                        row = row.child(
                            div()
                                .id(("background", index))
                                .role(Role::Button)
                                .aria_label(format!("Preview {name}"))
                                .cursor_pointer()
                                .flex_1()
                                .min_w_0()
                                .max_w(px(126.))
                                .h(px(62.))
                                .rounded(px(7.))
                                .overflow_hidden()
                                .border_2()
                                .border_color(if selected { p.accent } else { p.hairline })
                                .hover(|el| el.border_color(p.accent))
                                .child(
                                    img(candidate.clone())
                                        .size_full()
                                        .object_fit(ObjectFit::Cover),
                                )
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.personal.image = Some(candidate.clone());
                                    s.personal.desktop_message.clear();
                                    cx.notify();
                                })),
                        );
                    }
                    cover = cover.child(row);
                }
            }
            view = view.child(cover).child(section_heading("App styles", p));
            continue;
        }
        let detail = match kind {
            Kind::Gtk => "Windows and controls in GTK apps",
            Kind::Cursor
                if std::env::var_os("HYPRCURSOR_THEME").is_some()
                    || std::env::var_os("XCURSOR_THEME").is_some() =>
            {
                "GTK apps only. Your session sets its own cursor theme."
            }
            Kind::Cursor => "Mouse pointer in supported apps",
            Kind::Icons => "Folders, files and application icons",
            _ => "Light or dark mode in compatible apps",
        };
        if let Some(err) = &pref.error {
            view = view.child(setting_row(
                kind.name(),
                err.clone(),
                div()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child("Unavailable"),
                p,
            ));
            continue;
        }
        let open = state.expanded == Some(kind);
        view = view.child(setting_row(
            kind.name(),
            detail,
            veyra_btn(
                SharedString::from(format!("open-{kind:?}")),
                match old.as_str() {
                    "" => "Choose".into(),
                    "prefer-light" => "Light".into(),
                    "prefer-dark" => "Dark".into(),
                    "default" => "Default".into(),
                    _ => old.clone(),
                },
                Some(if open {
                    IconName::ArrowUp
                } else {
                    IconName::ArrowDown
                }),
                BtnTone::Subtle,
                p,
            )
            .on_click(cx.listener(move |s, _, _, cx| {
                s.personal.expanded = (!open).then_some(kind);
                cx.notify()
            })),
            p,
        ));
        if open {
            let mut choices = h_flex().w_full().gap(px(7.)).flex_wrap();
            if pref.choices.is_empty() {
                choices = choices.child("No installed themes found. Install one and press Ctrl+R.");
            }
            for (index, value) in pref.choices.iter().enumerate() {
                let value = value.clone();
                let old = old.clone();
                let active = value == old;
                let label = match value.as_str() {
                    "prefer-dark" => "Dark",
                    "prefer-light" => "Light",
                    "default" => "Default",
                    other => other,
                };
                choices = choices.child(
                    veyra_btn_sm(
                        ("desktop-option", index),
                        label.to_owned(),
                        active.then_some(IconName::Check),
                        if active {
                            BtnTone::Accent
                        } else {
                            BtnTone::Subtle
                        },
                        p,
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if !active {
                            s.request_confirm(
                                confirm_desktop(kind, value.clone(), old.clone(), backend),
                                cx,
                            )
                        }
                    })),
                );
            }
            view = view.child(choices);
        }
    }
    view.child(setting_row(
        "Veyra theme",
        "Change the accent, density and transparency of this app.",
        veyra_btn(
            "appearance-settings",
            "Customize Veyra",
            Some(IconName::Palette),
            BtnTone::Subtle,
            p,
        )
        .on_click(cx.listener(|s, _, _, cx| {
            s.settings_tab = SettingsTab::Appearance;
            s.navigate(NavSection::Settings, cx)
        })),
        p,
    ))
}

pub fn backups(s: &VeyraShell, cx: &mut Context<VeyraShell>) -> Div {
    let p = &s.palette;
    let state = &s.personal;
    let mut view = page(
        "Backup & Restore",
        "Save Veyra preferences, user fonts, language rules and a list of installed apps.",
        p,
    );
    if state.busy {
        return view
            .child(loading_rows(
                "Working on your backup…",
                p,
                s.config.general.reduce_motion,
            ))
            .child(
                div()
                    .text_sm()
                    .text_color(p.text_secondary)
                    .child(state.message.clone()),
            );
    }
    if !state.message.is_empty() {
        view = view.child(notice(&state.message, state.error, p))
    }
    if let Some(item) = &state.review {
        return view.child(review(s, item, cx));
    }
    let path = backup::directory();
    let mut hero = card(p).child(section_heading("Local backups", p)).child(
        div()
            .text_sm()
            .text_color(p.text_secondary)
            .child(path.display().to_string()),
    );
    let mut actions = h_flex().flex_wrap().gap(px(8.));
    if s.packages_loading || !s.appimage_inventory_ready {
        actions = actions.child("Reading installed apps…");
    } else {
        actions = actions.child(
            veyra_btn(
                "make-backup",
                "Create backup",
                Some(IconName::Plus),
                BtnTone::Accent,
                p,
            )
            .on_click(cx.listener(|s, _, _, cx| s.backup_job(Job::Create, cx))),
        );
    }
    actions = actions.child(
        veyra_btn(
            "choose-backup",
            "Open backup folder",
            Some(IconName::FolderOpen),
            BtnTone::Subtle,
            p,
        )
        .on_click(cx.listener(|s, _, _, cx| s.choose_path(true, cx))),
    );
    if !state.items.is_empty() || state.invalid > 0 {
        actions = actions.child(
            veyra_btn("show-backups", "Show in Files", None, BtnTone::Ghost, p)
                .on_click(cx.listener(move |s, _, _, cx| s.open_folder(&path, cx))),
        );
    }
    hero = hero
        .child(actions)
        .child(div().text_xs().text_color(p.text_muted).child(
        "Backups are unencrypted. Keep the whole folder together and only open copies you trust.",
    ));
    view = view.child(hero);
    if state.invalid > 0 {
        view = view.child(notice(
            &format!(
                "Could not read {} backup folders. Check their veyra.json files.",
                state.invalid
            ),
            true,
            p,
        ));
    }
    if state.items.is_empty() {
        return view.child(card(p).child(section_heading("Your first backup",p))
            .child(div().text_sm().text_color(p.text_secondary).child("Create a copy before changing fonts or moving to a new machine. You can review each copy and choose what to bring back.")));
    }
    view = view.child(section_heading("Backup history", p));
    for (index, item) in state.items.iter().enumerate() {
        let summary = format!(
            "{} font files   ·   {} language rules   ·   {} apps",
            item.fonts,
            item.rules,
            item.apps.len()
        );
        let label = if item.safety { "Safety copy" } else { "Backup" };
        view = view.child(setting_row(
            format!("{label}   ·   {}", item.date),
            summary,
            veyra_btn(
                ("review", index),
                "Review",
                Some(IconName::ArrowRight),
                BtnTone::Subtle,
                p,
            )
            .on_click(cx.listener(move |s, _, _, cx| {
                if let Some(item) = s.personal.items.get(index).cloned() {
                    s.personal.review(item);
                    cx.notify()
                }
            })),
            p,
        ))
    }
    view
}

fn review(s: &VeyraShell, item: &Snapshot, cx: &mut Context<VeyraShell>) -> Div {
    let p = &s.palette;
    let state = &s.personal;
    let mut view = card(p)
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(section_heading(format!("Review   ·   {}", item.date), p))
                .child(
                    veyra_btn_sm("backups-return", "Back to backups", None, BtnTone::Ghost, p)
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.personal.review = None;
                            s.personal.message.clear();
                            cx.notify()
                        })),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.text_muted)
                .child(item.dir.display().to_string()),
        );
    let mut selected = vec![];
    for (index, (name, detail, enabled)) in [
        (
            "Veyra preferences",
            "Replace app settings, including theme and scan folders.".to_owned(),
            state.settings,
        ),
        (
            "User fonts",
            format!(
                "Add missing files from this backup ({}). Keep existing files.",
                item.fonts
            ),
            state.fonts,
        ),
        (
            "Language rules",
            format!(
                "Replace all Veyra font rules with {} saved rules.",
                item.rules
            ),
            state.rules,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        if enabled {
            selected.push(name);
        }
        if index == 1 && item.fonts == 0 {
            continue;
        }
        view = view.child(setting_row(
            name,
            detail,
            veyra_toggle(("restore-option", index), enabled, p)
                .aria_label(name)
                .on_click(cx.listener(move |s, _, _, cx| {
                    let state = &mut s.personal;
                    let field = match index {
                        0 => &mut state.settings,
                        1 => &mut state.fonts,
                        _ => &mut state.rules,
                    };
                    *field = !*field;
                    cx.notify()
                })),
            p,
        ));
    }
    if !selected.is_empty() {
        let options = Selection {
            settings: state.settings,
            fonts: state.fonts,
            rules: state.rules,
        };
        let detail = format!("{}\n{}", item.date, selected.join("  ·  "));
        let item = item.clone();
        view=view.child(h_flex().child(veyra_btn("restore-selection","Restore selected",Some(IconName::Undo),BtnTone::Accent,p)
            .on_click(cx.listener(move|s,_,_,cx|s.request_confirm(ConfirmDialog{
                title:"Restore these items?".into(),
                message:"Veyra will save a safety copy first. Only restore trusted backups. Apps will not be installed.".into(),
                detail:Some(detail.clone()),confirm_label:"Restore".into(),
                action:ConfirmAction::RestoreSnapshot(Box::new(item.clone()),options)
            },cx)))));
    }
    if s.packages_loading || !s.appimage_inventory_ready {
        return view.child("Checking installed apps…");
    }
    let current: HashSet<_> = s
        .packages
        .packages
        .iter()
        .map(|a| (a.source.label(), a.name.as_str()))
        .chain(
            s.appimage_report
                .items
                .iter()
                .map(|a| ("AppImage", a.display_name.as_str())),
        )
        .collect();
    let missing: Vec<_> = item
        .apps
        .iter()
        .filter(|a| !current.contains(&(a.source.as_str(), a.name.as_str())))
        .collect();
    let title = format!(
        "App list   ·   {} saved   ·   {} missing",
        item.apps.len(),
        missing.len()
    );
    view = view.child(
        h_flex()
            .justify_between()
            .items_center()
            .child(section_heading(title, p))
            .child(
                veyra_btn_sm(
                    "saved-apps",
                    if state.all_apps {
                        "Missing only"
                    } else {
                        "All saved apps"
                    },
                    None,
                    BtnTone::Subtle,
                    p,
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    s.personal.all_apps = !s.personal.all_apps;
                    s.personal.show_apps = 20;
                    cx.notify();
                })),
            ),
    );
    view =
        view.child(div().text_sm().text_color(p.text_secondary).child(
            "Compared by source and name. Review each source in Discover before installing.",
        ));
    let entries = if state.all_apps {
        item.apps.iter().collect()
    } else {
        missing
    };
    for (i, entry) in entries.iter().take(state.show_apps).enumerate() {
        let query = entry.name.clone();
        let installed = current.contains(&(entry.source.as_str(), entry.name.as_str()));
        let control = if installed {
            div()
                .text_sm()
                .text_color(p.success)
                .child("Installed")
                .into_any_element()
        } else {
            veyra_btn_sm(
                ("find-app", i),
                "Find in Discover",
                None,
                BtnTone::Subtle,
                p,
            )
            .on_click(cx.listener(move |s, _, window, cx| {
                s.open_discover_with_query(query.clone(), window, cx)
            }))
            .into_any_element()
        };
        view = view.child(setting_row(
            entry.name.clone(),
            format!("{}   {}", entry.source, entry.version),
            control,
            p,
        ));
    }
    if entries.len() > state.show_apps {
        let label = if state.show_apps == 0 {
            "Review missing apps"
        } else {
            "Show more"
        };
        view = view.child(
            veyra_btn_sm("more-apps", label, None, BtnTone::Subtle, p).on_click(cx.listener(
                |s, _, _, cx| {
                    s.personal.show_apps += 20;
                    cx.notify();
                },
            )),
        );
    }
    view
}
