use crate::shell::VeyraShell;
use crate::state::{ServiceFilter, ServiceTab};
use crate::widgets::{card, empty_state, filter_chip, pill};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_services(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let pad = shell.config.appearance.density.card_padding();
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let query = shell.service_search.read(cx).value().to_lowercase();

    let scope_bar = h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap(px(10.0))
        .child(
            h_flex()
                .gap(px(6.0))
                .child(
                    filter_chip(
                        "svc-tab-sys",
                        format!("System Units ({})", shell.system_units.len()),
                        shell.service_tab == ServiceTab::System,
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.service_tab = ServiceTab::System;
                        cx.notify();
                    })),
                )
                .child(
                    filter_chip(
                        "svc-tab-usr",
                        format!("User Units ({})", shell.user_units.len()),
                        shell.service_tab == ServiceTab::User,
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.service_tab = ServiceTab::User;
                        cx.notify();
                    })),
                )
                .child(
                    filter_chip(
                        "svc-tab-auto",
                        format!("Autostart ({})", shell.autostart_entries.len()),
                        shell.service_tab == ServiceTab::Autostart,
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.service_tab = ServiceTab::Autostart;
                        cx.notify();
                    })),
                ),
        )
        .child(
            h_flex()
                .gap(px(8.0))
                .child(div().w(px(210.0)).child(Input::new(&shell.service_search).small()))
                .child(
                    Button::new("svc-reload")
                        .small()
                        .outline()
                        .icon(IconName::RefreshCw)
                        .label("Refresh")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.reload_services(cx);
                        })),
                ),
        );

    if shell.service_tab == ServiceTab::Autostart {
        let filtered: Vec<_> = shell
            .autostart_entries
            .iter()
            .filter(|e| {
                query.is_empty()
                    || e.name.to_lowercase().contains(&query)
                    || e.exec.to_lowercase().contains(&query)
            })
            .cloned()
            .collect();

        return v_flex()
            .w_full()
            .gap(px(12.0))
            .child(scope_bar)
            .child(card(p, 8.0).w_full().child(if filtered.is_empty() {
                empty_state(
                    IconName::SquareTerminal,
                    "No autostart entries found",
                    "XDG autostart files live in ~/.config/autostart and /etc/xdg/autostart.",
                    p,
                )
            } else {
                let mut rows = v_flex().w_full().gap(px(2.0));
                for entry in filtered {
                    let e_clone = entry.clone();
                    rows = rows.child(
                        h_flex()
                            .w_full()
                            .px(px(10.0))
                            .py(px(8.0))
                            .rounded(px(6.0))
                            .justify_between()
                            .items_center()
                            .hover(|s| s.bg(p.surface_hover))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .overflow_hidden()
                                    .gap(px(2.0))
                                    .child(
                                        h_flex()
                                            .gap(px(6.0))
                                            .items_center()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(p.text_primary)
                                                    .child(entry.name.clone()),
                                            )
                                            .when(entry.is_system_wide, |el| {
                                                el.child(pill("System", p.surface_active, p.text_muted))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(mono.clone())
                                            .text_color(p.text_muted)
                                            .truncate()
                                            .child(entry.exec.clone()),
                                    ),
                            )
                            .child(
                                Switch::new(SharedString::from(format!("auto-{}", entry.filename)))
                                    .checked(entry.enabled)
                                    .on_click(cx.listener(move |this, checked, _, cx| {
                                        this.toggle_autostart_entry(e_clone.clone(), *checked, cx);
                                    })),
                            ),
                    );
                }
                rows
            }))
            .into_any_element();
    }

    let units_source = match shell.service_tab {
        ServiceTab::System => &shell.system_units,
        ServiceTab::User => &shell.user_units,
        ServiceTab::Autostart => unreachable!(),
    };

    let filtered: Vec<_> = units_source
        .iter()
        .filter(|u| {
            let state_ok = match shell.service_filter {
                ServiceFilter::All => true,
                ServiceFilter::Active => u.is_active(),
                ServiceFilter::Failed => u.is_failed(),
                ServiceFilter::Inactive => !u.is_active() && !u.is_failed(),
            };
            if !state_ok {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            u.name.to_lowercase().contains(&query)
                || u.description.to_lowercase().contains(&query)
        })
        .take(150)
        .cloned()
        .collect();

    let selected = shell
        .selected_unit_name
        .as_ref()
        .and_then(|n| filtered.iter().find(|u| &u.name == n))
        .or_else(|| filtered.first())
        .cloned();

    v_flex()
        .w_full()
        .gap(px(12.0))
        .child(scope_bar)
        .child(
            h_flex().gap(px(6.0)).children([
                ("All", ServiceFilter::All),
                ("Active", ServiceFilter::Active),
                ("Failed", ServiceFilter::Failed),
                ("Inactive", ServiceFilter::Inactive),
            ].into_iter().map(|(lbl, f)| {
                filter_chip(
                    SharedString::from(format!("svc-f-{lbl}")),
                    lbl,
                    shell.service_filter == f,
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.service_filter = f;
                    cx.notify();
                }))
            })),
        )
        .child(
            h_flex()
                .w_full()
                .gap(px(14.0))
                .items_start()
                .child(card(p, 6.0).flex_1().min_w_0().child(if filtered.is_empty() {
                    empty_state(
                        IconName::SquareTerminal,
                        "No matching systemd services",
                        "Adjust the state filter or search query.",
                        p,
                    )
                } else {
                    let mut rows = v_flex().w_full().gap(px(2.0));
                    for unit in &filtered {
                        let is_sel = selected.as_ref().is_some_and(|s| s.name == unit.name);
                        let (st_bg, st_fg) = if unit.is_failed() {
                            (p.danger_soft, p.danger)
                        } else if unit.is_active() {
                            (p.success_soft, p.success)
                        } else {
                            (p.surface_active, p.text_muted)
                        };
                        let uname = unit.name.clone();
                        let scope = unit.scope;

                        rows = rows.child(
                            div()
                                .id(SharedString::from(format!("unit-{}", unit.name)))
                                .w_full()
                                .px(px(10.0))
                                .py(px(7.0))
                                .rounded(px(6.0))
                                .bg(if is_sel {
                                    p.surface_active
                                } else {
                                    hsla(0., 0., 0., 0.)
                                })
                                .hover(|s| s.bg(p.surface_hover))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_systemd_unit(uname.clone(), scope, cx);
                                }))
                                .child(
                                    h_flex()
                                        .w_full()
                                        .justify_between()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .font_family(mono.clone())
                                                        .text_color(p.text_primary)
                                                        .truncate()
                                                        .child(unit.name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(p.text_muted)
                                                        .truncate()
                                                        .child(unit.description.clone()),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .gap(px(6.0))
                                                .flex_shrink_0()
                                                .child(pill(
                                                    unit.unit_file_state.clone(),
                                                    p.surface_elevated,
                                                    p.text_muted,
                                                ))
                                                .child(pill(unit.active_state.clone(), st_bg, st_fg)),
                                        ),
                                ),
                        );
                    }
                    rows
                }))
                .when_some(selected, |this, unit| {
                    let u_start = unit.name.clone();
                    let u_stop = unit.name.clone();
                    let u_restart = unit.name.clone();
                    let u_toggle = unit.name.clone();
                    let scope = unit.scope;
                    let enabled = unit.is_enabled();

                    let mut log_box = v_flex()
                        .w_full()
                        .p(px(8.0))
                        .rounded(px(6.0))
                        .bg(p.input_bg)
                        .border_1()
                        .border_color(p.border_subtle)
                        .gap(px(3.0));
                    for line in shell.selected_unit_logs.iter().take(28) {
                        log_box = log_box.child(
                            div()
                                .text_xs()
                                .font_family(mono.clone())
                                .text_color(p.text_secondary)
                                .truncate()
                                .child(line.clone()),
                        );
                    }

                    this.child(
                        card(p, pad).w(px(390.0)).flex_shrink_0().child(
                            v_flex()
                                .gap(px(10.0))
                                .child(
                                    v_flex()
                                        .gap(px(3.0))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .font_family(mono.clone())
                                                .text_color(p.text_primary)
                                                .child(unit.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(unit.description.clone()),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap(px(6.0))
                                        .flex_wrap()
                                        .child(
                                            Button::new("unit-start")
                                                .xsmall()
                                                .primary()
                                                .icon(IconName::Play)
                                                .label("Start")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.run_systemd_action(&u_start, scope, "start", cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("unit-stop")
                                                .xsmall()
                                                .outline()
                                                .icon(IconName::Square)
                                                .label("Stop")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.run_systemd_action(&u_stop, scope, "stop", cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("unit-restart")
                                                .xsmall()
                                                .outline()
                                                .icon(IconName::RotateCw)
                                                .label("Restart")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.run_systemd_action(&u_restart, scope, "restart", cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("unit-en")
                                                .xsmall()
                                                .outline()
                                                .label(if enabled { "Disable" } else { "Enable" })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let act = if enabled { "disable" } else { "enable" };
                                                    this.run_systemd_action(&u_toggle, scope, act, cx);
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text_muted)
                                        .child("RECENT JOURNAL LOGS"),
                                )
                                .child(log_box),
                        ),
                    )
                }),
        )
        .into_any_element()
}
