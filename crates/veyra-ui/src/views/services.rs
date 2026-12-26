use crate::shell::VeyraShell;
use crate::state::{ServiceFilter, ServiceTab};
use crate::widgets::{
    BtnTone, empty_state, section_heading, segment_item, segmented_track, status_dot, tag,
    veyra_btn, veyra_btn_sm, veyra_icon_btn, veyra_input, veyra_toggle,
};
use gpui_kit::component::label::Label;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_services(
    shell: &VeyraShell,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
    let (list_width, inset) = crate::widgets::split_widths(window);
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let query = shell.service_search.read(cx).value().to_lowercase();

    let header = v_flex()
        .w_full()
        .px(px(12.0))
        .py(px(10.0))
        .gap(px(8.0))
        .border_b_1()
        .border_color(p.hairline)
        .flex_shrink_0()
        .child(
            h_flex()
                .w_full()
                .gap(px(6.0))
                .items_center()
                .child(div().flex_1().min_w_0().child(veyra_input(
                    "svc-search-box",
                    &shell.service_search,
                    Some(IconName::Search),
                    window,
                    cx,
                    p,
                )))
                .child(
                    veyra_icon_btn(
                        "svc-reload",
                        IconName::RefreshCw,
                        "Refresh services",
                        false,
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.reload_services(cx);
                    })),
                ),
        )
        .child(
            segmented_track(p)
                .w_full()
                .child(
                    segment_item(
                        "svc-sys",
                        format!("System {}", shell.system_units.len()),
                        shell.service_tab == ServiceTab::System,
                        p,
                    )
                    .flex_1()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.service_tab = ServiceTab::System;
                        cx.notify();
                    })),
                )
                .child(
                    segment_item(
                        "svc-usr",
                        format!("User {}", shell.user_units.len()),
                        shell.service_tab == ServiceTab::User,
                        p,
                    )
                    .flex_1()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.service_tab = ServiceTab::User;
                        cx.notify();
                    })),
                )
                .child(
                    segment_item(
                        "svc-auto",
                        format!("Autostart {}", shell.autostart_entries.len()),
                        shell.service_tab == ServiceTab::Autostart,
                        p,
                    )
                    .flex_1()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.service_tab = ServiceTab::Autostart;
                        cx.notify();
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
            .size_full()
            .bg(p.bg_canvas)
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .px(px(36.0))
                    .py(px(28.0))
                    .overflow_y_scrollbar()
                    .id("auto-scroll")
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .justify_center()
                            .child(if filtered.is_empty() {
                                empty_state(
                                    "No autostart entries",
                                    "Desktop autostart items live in ~/.config/autostart and /etc/xdg/autostart.",
                                    p,
                                )
                            } else {
                                let mut rows = v_flex().w_full().max_w(px(780.0));
                                for entry in filtered {
                                    let e_clone = entry.clone();
                                    let enabled = entry.enabled;
                                    rows = rows.child(
                                        h_flex()
                                            .w_full()
                                            .px(px(6.0))
                                            .py(px(12.0))
                                            .rounded(px(6.0))
                                            .border_b_1()
                                            .border_color(p.hairline)
                                            .hover(|s| s.bg(p.bg_hover))
                                            .justify_between()
                                            .items_center()
                                            .gap(px(16.0))
                                            .child(
                                                v_flex()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .gap(px(2.0))
                                                    .child(
                                                        h_flex()
                                                            .gap(px(7.0))
                                                            .items_center()
                                                            .child(
                                                                div()
                                                                    .text_sm()
                                                                    .text_color(p.text_primary)
                                                                    .child(entry.name.clone()),
                                                            )
                                                            .when(entry.is_system_wide, |el| {
                                                                el.child(tag("System", p.bg_control, p.text_muted))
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
                                                veyra_toggle(
                                                    SharedString::from(format!("auto-{}", entry.filename)),
                                                    enabled,
                                                    p,
                                                )
                                                .aria_label(entry.name.clone())
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.toggle_autostart_entry(e_clone.clone(), !enabled, cx);
                                                })),
                                            ),
                                    );
                                }
                                rows
                            }),
                    ),
            )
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
            u.name.to_lowercase().contains(&query) || u.description.to_lowercase().contains(&query)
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

    h_flex()
        .size_full()
        .overflow_hidden()
        // LEFT UNIT LIST PANE (Lycoris 3-column proportion)
        .child(
            v_flex()
                .w(px(list_width))
                .h_full()
                .flex_shrink_0()
                .overflow_hidden()
                .bg(p.bg_secondary)
                .border_r_1()
                .border_color(p.hairline)
                .child(header)
                .child(
                    h_flex()
                        .w_full()
                        .px(px(14.0))
                        .py(px(7.0))
                        .border_b_1()
                        .border_color(p.hairline)
                        .gap(px(4.0))
                        .flex_shrink_0()
                        .children(
                            [
                                ("All", ServiceFilter::All),
                                ("Active", ServiceFilter::Active),
                                ("Failed", ServiceFilter::Failed),
                                ("Inactive", ServiceFilter::Inactive),
                            ]
                            .into_iter()
                            .map(|(lbl, f)| {
                                let active = shell.service_filter == f;
                                div()
                                    .id(SharedString::from(format!("svcf-{lbl}")))
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(5.0))
                                    .bg(if active {
                                        p.bg_selected
                                    } else {
                                        hsla(0., 0., 0., 0.)
                                    })
                                    .text_xs()
                                    .text_color(if active { p.text_primary } else { p.text_muted })
                                    .cursor_pointer()
                                    .hover(|s| s.bg(p.bg_hover).text_color(p.text_primary))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.service_filter = f;
                                        cx.notify();
                                    }))
                                    .child(lbl)
                            }),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .p(px(8.0))
                        .overflow_y_scrollbar()
                        .id("svc-list-scroll")
                        .child(if filtered.is_empty() {
                            empty_state("No matching units", "Try changing the state filter.", p)
                        } else {
                            let mut rows = v_flex().w_full().gap(px(1.0));
                            for unit in &filtered {
                                let is_sel = selected.as_ref().is_some_and(|s| s.name == unit.name);
                                let dot = if unit.is_failed() {
                                    p.danger
                                } else if unit.is_active() {
                                    p.success
                                } else {
                                    p.text_faint
                                };
                                let uname = unit.name.clone();
                                let scope = unit.scope;

                                rows = rows.child(
                                    div()
                                        .id(SharedString::from(format!("unit-{}", unit.name)))
                                        .w_full()
                                        .px(px(10.0))
                                        .py(px(shell.config.appearance.density.row_padding_y()))
                                        .rounded(px(6.0))
                                        .bg(if is_sel {
                                            p.accent_wash
                                        } else {
                                            hsla(0., 0., 0., 0.)
                                        })
                                        .hover(|s| {
                                            s.bg(if is_sel {
                                                p.accent_wash_hover
                                            } else {
                                                p.bg_hover
                                            })
                                        })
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
                                                    h_flex()
                                                        .gap(px(9.0))
                                                        .items_center()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .child(status_dot(dot))
                                                        .child(
                                                            v_flex()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_weight(
                                                                            FontWeight::MEDIUM,
                                                                        )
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
                                                                        .child(
                                                                            unit.description
                                                                                .clone(),
                                                                        ),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(p.text_muted)
                                                        .flex_shrink_0()
                                                        .child(unit.unit_file_state.clone()),
                                                ),
                                        ),
                                );
                            }
                            rows
                        }),
                ),
        )
        // RIGHT OPEN WIDE JOURNAL & CONTROL CANVAS
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .bg(p.bg_canvas)
                .px(px(inset))
                .py(px(28.0))
                .overflow_y_scrollbar()
                .id("svc-ins-scroll")
                .child(div().w_full().flex().child(if let Some(unit) = selected {
                    let u_start = unit.name.clone();
                    let u_stop = unit.name.clone();
                    let u_restart = unit.name.clone();
                    let u_toggle = unit.name.clone();
                    let scope = unit.scope;
                    let enabled = unit.is_enabled();

                    let all_logs_text = shell.selected_unit_logs.join("\n");
                    let all_logs_for_btn = all_logs_text.clone();
                    let log_count = shell.selected_unit_logs.len();
                    let entity = cx.entity();

                    let mut log_box = v_flex().w_full().gap(px(3.0));
                    for (idx, line) in shell.selected_unit_logs.iter().enumerate() {
                        let line_copy = line.clone();
                        let all_copy = all_logs_text.clone();
                        let ent_line = entity.clone();
                        let ent_all = entity.clone();
                        log_box = log_box.child(
                            div()
                                .id(SharedString::from(format!("svc-log-line-{idx}")))
                                .w_full()
                                .px(px(4.0))
                                .py(px(1.5))
                                .rounded(px(4.0))
                                .hover(|s| s.bg(p.bg_hover))
                                .child(
                                    Label::new(line.clone())
                                        .id(SharedString::from(format!("svc-log-lbl-{idx}")))
                                        .selectable(true)
                                        .text_xs()
                                        .font_family(mono.clone())
                                        .text_color(p.text_secondary),
                                )
                                .context_menu(move |menu, _, _| {
                                    let lc = line_copy.clone();
                                    let ac = all_copy.clone();
                                    let el = ent_line.clone();
                                    let ea = ent_all.clone();
                                    menu.item(
                                        PopupMenuItem::new("Copy line")
                                            .icon(IconName::Copy)
                                            .on_click(move |_, _, cx| {
                                                cx.write_to_clipboard(ClipboardItem::new_string(
                                                    lc.clone(),
                                                ));
                                                el.update(cx, |this, cx| {
                                                    this.status_message =
                                                        "Copied log line to clipboard".into();
                                                    cx.notify();
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("Copy all logs")
                                            .icon(IconName::Copy)
                                            .on_click(move |_, _, cx| {
                                                cx.write_to_clipboard(ClipboardItem::new_string(
                                                    ac.clone(),
                                                ));
                                                ea.update(cx, |this, cx| {
                                                    this.status_message = format!(
                                                        "Copied {log_count} log lines to clipboard"
                                                    );
                                                    cx.notify();
                                                });
                                            }),
                                    )
                                }),
                        );
                    }

                    v_flex()
                        .w_full()
                        .max_w(px(860.0))
                        .gap(px(20.0))
                        .child(
                            v_flex()
                                .gap(px(8.0))
                                .pb(px(16.0))
                                .border_b_1()
                                .border_color(p.hairline)
                                .child(
                                    div()
                                        .text_size(px(18.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .truncate()
                                        .text_color(p.text_primary)
                                        .child(unit.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(unit.description.clone()),
                                )
                                .child(
                                    h_flex()
                                        .gap(px(6.0))
                                        .pt(px(4.0))
                                        .flex_wrap()
                                        .child(
                                            veyra_btn(
                                                "unit-start",
                                                "Start",
                                                Some(IconName::Play),
                                                BtnTone::Accent,
                                                p,
                                            )
                                            .on_click(
                                                cx.listener(move |this, _, _, cx| {
                                                    this.run_systemd_action(
                                                        &u_start, scope, "start", cx,
                                                    );
                                                }),
                                            ),
                                        )
                                        .child(
                                            veyra_btn(
                                                "unit-stop",
                                                "Stop",
                                                Some(IconName::Square),
                                                BtnTone::Subtle,
                                                p,
                                            )
                                            .on_click(
                                                cx.listener(move |this, _, _, cx| {
                                                    this.run_systemd_action(
                                                        &u_stop, scope, "stop", cx,
                                                    );
                                                }),
                                            ),
                                        )
                                        .child(
                                            veyra_btn(
                                                "unit-restart",
                                                "Restart",
                                                Some(IconName::RotateCw),
                                                BtnTone::Subtle,
                                                p,
                                            )
                                            .on_click(
                                                cx.listener(move |this, _, _, cx| {
                                                    this.run_systemd_action(
                                                        &u_restart, scope, "restart", cx,
                                                    );
                                                }),
                                            ),
                                        )
                                        .child(
                                            veyra_btn(
                                                "unit-en",
                                                if enabled { "Disable" } else { "Enable" },
                                                None,
                                                BtnTone::Subtle,
                                                p,
                                            )
                                            .on_click(
                                                cx.listener(move |this, _, _, cx| {
                                                    let act =
                                                        if enabled { "disable" } else { "enable" };
                                                    this.run_systemd_action(
                                                        &u_toggle, scope, act, cx,
                                                    );
                                                }),
                                            ),
                                        ),
                                ),
                        )
                        .child(
                            v_flex()
                                .w_full()
                                .gap(px(8.0))
                                .child(
                                    h_flex()
                                        .w_full()
                                        .justify_between()
                                        .items_center()
                                        .child(section_heading("Journal logs", p))
                                        .when(!all_logs_for_btn.is_empty(), |el| {
                                            let txt = all_logs_for_btn.clone();
                                            el.child(
                                                veyra_btn_sm(
                                                    "svc-copy-logs",
                                                    "Copy logs",
                                                    Some(IconName::Copy),
                                                    BtnTone::Subtle,
                                                    p,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(txt.clone()),
                                                    );
                                                    this.status_message = format!(
                                                        "Copied {log_count} log lines to clipboard"
                                                    );
                                                    cx.notify();
                                                })),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .max_h(px(360.0))
                                        .p(px(10.0))
                                        .rounded(px(6.0))
                                        .bg(p.bg_input)
                                        .border_1()
                                        .border_color(p.hairline)
                                        .overflow_y_scrollbar()
                                        .id("svc-log-scroll")
                                        .child(log_box),
                                ),
                        )
                        .into_any_element()
                } else {
                    empty_state(
                        "No service selected",
                        "Select a systemd unit on the left to inspect its logs and controls.",
                        p,
                    )
                    .into_any_element()
                })),
        )
        .into_any_element()
}
