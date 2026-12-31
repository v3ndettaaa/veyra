use crate::{
    shell::VeyraShell,
    state::{ConfirmAction, ConfirmDialog},
    widgets::*,
};
use gpui_kit::component::{IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_system::startup::{self, Action, Inventory, Item, Source};

#[derive(Default)]
pub struct Panel {
    pub busy: bool,
    data: Option<Inventory>,
    filter: usize,
    limit: usize,
    details: bool,
    notice: String,
    error: bool,
}
impl VeyraShell {
    pub fn startup_task(&mut self, change: Option<(Item, Action)>, cx: &mut Context<Self>) {
        if self.startup.busy {
            return;
        }
        self.startup.busy = true;
        self.startup.notice.clear();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (message, result) = smol::unblock(move || {
                let message = change.map(|(item, action)| {
                    startup::change(&item, action)
                        .map(|_| format!("Saved the XDG autostart entry for {}.", item.name))
                        .map_err(|e| format!("{e:#}"))
                });
                (message, startup::scan().map_err(|e| format!("{e:#}")))
            })
            .await;
            let _ = this.update(cx, |s, cx| {
                let state = &mut s.startup;
                state.busy = false;
                state.error = false;
                match result {
                    Ok(data) => {
                        s.distro.desktop_shell = data.shell.clone();
                        if data.blocked {
                            state.filter = 2;
                        }
                        state.data = Some(data);
                        if let Some(outcome) = message {
                            match outcome {
                                Ok(m) => {
                                    state.notice = m;
                                    state.filter = 0;
                                }
                                Err(e) => {
                                    state.notice = e;
                                    state.error = true;
                                }
                            }
                        }
                    }
                    Err(e) => {
                        state.notice = e;
                        state.error = true;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn ask_startup(&mut self, item: Item, action: Action, cx: &mut Context<Self>) {
        let path = item.path.display().to_string();
        let message = match action {
            Action::Remove => "Remove only this Veyra startup entry. The app stays installed.",
            Action::Add => {
                "Copy this installed launcher to your XDG autostart folder. Your session needs an XDG autostart runner. Only add apps you trust."
            }
            _ if item.source == Source::System => {
                "Create a per-user override. The system launcher stays unchanged."
            }
            _ => {
                "Update your XDG autostart entry for the next login. Running processes stay unchanged."
            }
        };
        self.request_confirm(
            ConfirmDialog {
                title: format!("{} {}?", action.label(), item.name),
                message: message.into(),
                detail: Some(format!("{}\n{path}", item.detail)),
                confirm_label: action.label().into(),
                action: ConfirmAction::Startup(Box::new(item), action),
            },
            cx,
        )
    }
}

pub fn render(shell: &VeyraShell, window: &Window, cx: &mut Context<VeyraShell>) -> Div {
    let p = &shell.palette;
    let state = &shell.startup;
    let mut view = v_flex()
        .w_full()
        .max_w(px(930.))
        .gap(px(14.))
        .child(
            h_flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(24.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Startup Apps"),
                )
                .child(
                    veyra_icon_btn(
                        "refresh-startup",
                        IconName::RefreshCw,
                        "Refresh startup apps",
                        false,
                        p,
                    )
                    .on_click(cx.listener(|s, _, _, cx| s.startup_task(None, cx))),
                )
                .when(
                    state.filter != 3 && state.data.as_ref().is_some_and(|d| !d.blocked),
                    |el| {
                        el.child(
                            veyra_btn(
                                "add-startup",
                                "Add app",
                                Some(IconName::Plus),
                                BtnTone::Accent,
                                p,
                            )
                            .on_click(cx.listener(|s, _, w, cx| {
                                s.startup_search.update(cx, |i, cx| i.set_value("", w, cx));
                                s.startup.filter = 3;
                                s.startup.limit = 0;
                                cx.notify();
                            })),
                        )
                    },
                ),
        )
        .child(
            div()
                .text_sm()
                .text_color(p.text_secondary)
                .child("Choose login apps for sessions that support XDG autostart."),
        );
    if !state.notice.is_empty() {
        view = view.child(
            div()
                .text_sm()
                .text_color(if state.error { p.warning } else { p.success })
                .child(state.notice.clone()),
        )
    }
    let Some(data) = &state.data else {
        return if state.busy {
            view.child(loading_rows(
                "Finding login apps…",
                p,
                shell.config.general.reduce_motion,
            ))
        } else {
            view
        };
    };
    let shell_name = data.shell.as_deref().unwrap_or(&shell.distro.desktop);
    let mut info = v_flex()
        .gap(px(7.))
        .p(px(14.))
        .rounded(px(10.))
        .border_1()
        .border_color(p.hairline)
        .bg(p.bg_surface)
        .child(
            h_flex()
                .items_center()
                .gap(px(8.))
                .child(status_dot(p.accent))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(shell_name.to_owned()),
                )
                .child(
                    div()
                        .flex_1()
                        .text_xs()
                        .text_color(p.text_secondary)
                        .child("Shell and dotfiles are read only"),
                )
                .child(
                    veyra_btn_sm(
                        "startup-files",
                        if state.details {
                            "Hide sources"
                        } else {
                            "View sources"
                        },
                        None,
                        BtnTone::Ghost,
                        p,
                    )
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.startup.details = !s.startup.details;
                        cx.notify()
                    })),
                ),
        );
    for w in &data.warnings {
        info = info.child(
            div()
                .text_xs()
                .text_color(p.text_secondary)
                .child(w.clone()),
        );
    }
    if state.details {
        info = info.child(
            div()
                .text_sm()
                .child("XDG autostart  ·  User entries take priority over system defaults."),
        );
        if !data.profiles.is_empty() {
            info = info.child(
                div()
                    .text_xs()
                    .text_color(p.text_secondary)
                    .child(format!("Found on disk  ·  {}", data.profiles.join("  ·  "))),
            )
        }
        for path in &data.files {
            info = info.child(
                div()
                    .text_xs()
                    .text_color(p.text_secondary)
                    .child(path.display().to_string()),
            )
        }
    }
    let mut toolbar =
        h_flex()
            .w_full()
            .gap(px(10.))
            .items_center()
            .child(div().flex_1().min_w_0().child(veyra_input(
                "startup-filter",
                &shell.startup_search,
                Some(IconName::Search),
                window,
                cx,
                p,
            )));
    let mut track = segmented_track(p);
    for (idx, label) in ["Login apps", "Disabled", "Managed", "Add app"]
        .into_iter()
        .enumerate()
    {
        if idx == 3 && data.blocked {
            break;
        }
        track = track.child(
            segment_item(("startup-tab", idx), label, state.filter == idx, p).on_click(
                cx.listener(move |s, _, w, cx| {
                    s.startup.filter = idx;
                    s.startup.limit = 0;
                    s.startup_search.update(cx, |i, cx| i.set_value("", w, cx));
                    cx.notify()
                }),
            ),
        );
    }
    toolbar = toolbar.child(track);
    view = view.child(info).child(toolbar);
    let q = shell.startup_search.read(cx).value().trim().to_lowercase();
    let source = if state.filter == 3 {
        &data.apps
    } else {
        &data.entries
    };
    let rows = source
        .iter()
        .filter(|it| match state.filter {
            0 => !it.protected,
            1 => !it.protected && !it.enabled,
            2 => it.protected,
            _ => true,
        })
        .filter(|it| {
            q.is_empty()
                || it.name.to_lowercase().contains(&q)
                || it.detail.to_lowercase().contains(&q)
        })
        .collect::<Vec<_>>();
    let subtitle = match state.filter {
        0 => "Login apps",
        1 => "Disabled apps",
        2 => "Managed by the desktop or another configuration",
        _ => "Installed apps available to add",
    };
    view = view.child(section_heading(format!("{subtitle}  ·  {}", rows.len()), p));
    if rows.is_empty() {
        return view.child(
            div()
                .text_sm()
                .text_color(p.text_secondary)
                .child(if !q.is_empty() {
                    "No matches. Try another name."
                } else if state.filter == 0 {
                    "No editable login apps. Choose Add app or check Managed."
                } else {
                    "No entries in this group."
                }),
        );
    }
    let limit = state.limit + 32;
    for (idx, item) in rows.iter().take(limit).enumerate() {
        let mut actions = h_flex().gap(px(8.)).items_center();
        if item.protected {
            actions = actions.child(tag(
                if item.source == Source::Hyprland {
                    "Hyprland"
                } else {
                    "Read only"
                },
                p.bg_selected,
                p.text_secondary,
            ));
        } else if !state.busy {
            let entry = (*item).clone();
            if state.filter == 3 {
                actions =
                    actions.child(
                        veyra_btn_sm(
                            ("startup-add", idx),
                            "Add",
                            Some(IconName::Plus),
                            BtnTone::Subtle,
                            p,
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.ask_startup(entry.clone(), Action::Add, cx)
                        })),
                    );
            } else {
                if item.source == Source::Added {
                    let it = entry.clone();
                    actions = actions.child(
                        veyra_btn_sm(("startup-remove", idx), "Remove", None, BtnTone::Danger, p)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.ask_startup(it.clone(), Action::Remove, cx)
                            })),
                    );
                }
                actions = actions.child(
                    veyra_toggle(("startup-toggle", idx), entry.enabled, p)
                        .aria_label(format!("Launch {} at login", entry.name))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.ask_startup(
                                entry.clone(),
                                if entry.enabled {
                                    Action::Disable
                                } else {
                                    Action::Enable
                                },
                                cx,
                            )
                        })),
                );
            }
        }
        let detail = if state.details {
            format!("{}   ·   {}", item.detail, item.path.display())
        } else {
            item.detail.clone()
        };
        view = view.child(setting_row(item.name.clone(), detail, actions, p));
    }
    if rows.len() > limit {
        view = view.child(
            veyra_btn("startup-more", "Show more", None, BtnTone::Subtle, p).on_click(cx.listener(
                |s, _, _, cx| {
                    s.startup.limit += 32;
                    cx.notify()
                },
            )),
        );
    }
    view
}
