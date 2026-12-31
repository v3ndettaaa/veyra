use crate::shell::VeyraShell;
use crate::state::{ConfirmAction, ConfirmDialog, NavSection};
use crate::widgets::{BtnTone, section_heading, veyra_btn, veyra_btn_sm, veyra_input};
use gpui_kit::component::{IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_system::printing::{self, Action, Details, Discovery, Overview};

#[derive(Default)]
pub struct Panel {
    overview: Overview,
    discovery: Option<Discovery>,
    details: Option<Details>,
    pub(crate) busy: bool,
    adding: bool,
    message: String,
    failed: bool,
}

impl VeyraShell {
    fn print_task<T: Send + 'static>(
        &mut self,
        label: &str,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut Panel, T) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.printing.busy {
            return;
        }
        self.printing.busy = true;
        self.printing.message = label.into();
        self.printing.failed = false;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = smol::unblock(work).await;
            let _ = this.update(cx, |shell, cx| {
                shell.printing.busy = false;
                shell.printing.message.clear();
                done(&mut shell.printing, result);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn update_printers(&mut self, action: Option<Action>, cx: &mut Context<Self>) {
        let selected = self.printing.details.as_ref().map(|d| d.queue.clone());
        let adding = matches!(action, Some(Action::Add { .. }));
        let label = action
            .as_ref()
            .map(Action::describe)
            .unwrap_or_else(|| "Checking CUPS…".into());
        self.print_task(
            &label,
            move || {
                let result = action.map(|a| a.execute().map_err(|e| e.to_string()));
                let report = printing::overview();
                let details = selected
                    .filter(|name| report.queues.iter().any(|q| q.name == *name))
                    .map(printing::details);
                (report, result, details)
            },
            move |p, (report, result, details)| {
                p.overview = report;
                p.details = details;
                match result {
                    Some(Ok(msg)) => {
                        p.message = msg;
                        if adding {
                            p.adding = false;
                        }
                    }
                    Some(Err(msg)) => {
                        p.message = msg;
                        p.failed = true;
                    }
                    None => {}
                }
            },
            cx,
        )
    }

    fn print_confirm(&mut self, action: Action, cx: &mut Context<Self>) {
        if self.printing.busy {
            return;
        }
        self.request_confirm(
            ConfirmDialog {
                title: "Confirm device action".into(),
                message: action.describe(),
                detail: None,
                confirm_label: "Continue".into(),
                action: ConfirmAction::Print(action),
            },
            cx,
        );
    }
}

fn action_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    action: Action,
    p: &veyra_theme::VeyraPalette,
    cx: &mut Context<VeyraShell>,
) -> Stateful<Div> {
    let tone = if matches!(action, Action::Remove(_) | Action::Cancel(_)) {
        BtnTone::Danger
    } else {
        BtnTone::Subtle
    };
    veyra_btn_sm(id, label, None, tone, p)
        .on_click(cx.listener(move |s, _, _, cx| s.print_confirm(action.clone(), cx)))
}

fn add_form(shell: &VeyraShell, window: &Window, cx: &mut Context<VeyraShell>) -> Div {
    let p = &shell.palette;
    let hint = "Use IPP Everywhere for network printers. For USB use ipp-usb or enter the installed model identifier from lpinfo -m.";
    v_flex()
        .gap(px(10.))
        .p(px(16.))
        .rounded(px(9.))
        .bg(p.bg_surface)
        .border_1()
        .border_color(p.hairline)
        .child(section_heading("New printer", p))
        .child(div().text_xs().text_color(p.text_secondary).child(hint))
        .child(
            h_flex()
                .gap(px(8.))
                .child(div().w(px(160.)).child(veyra_input(
                    "printer-name",
                    &shell.printer_name,
                    None,
                    window,
                    cx,
                    p,
                )))
                .child(div().flex_1().min_w_0().child(veyra_input(
                    "printer-uri",
                    &shell.printer_address,
                    None,
                    window,
                    cx,
                    p,
                ))),
        )
        .child(
            h_flex()
                .gap(px(8.))
                .child(div().flex_1().min_w_0().child(veyra_input(
                    "printer-model",
                    &shell.printer_model,
                    None,
                    window,
                    cx,
                    p,
                )))
                .child(
                    veyra_btn("save-printer", "Add printer", None, BtnTone::Accent, p).on_click(
                        cx.listener(|s, _, _, cx| {
                            let queue = s.printer_name.read(cx).value().trim().to_owned();
                            let model = s.printer_model.read(cx).value().trim().to_owned();
                            let input = s.printer_address.read(cx).value();
                            match printing::printer_address(&input) {
                                Ok(uri) if !queue.is_empty() => {
                                    let model = if model.is_empty() {
                                        "everywhere".to_string()
                                    } else {
                                        model
                                    };
                                    s.print_confirm(Action::Add { queue, uri, model }, cx);
                                }
                                error => {
                                    s.printing.failed = true;
                                    s.printing.message = error
                                        .err()
                                        .map(|e| e.to_string())
                                        .unwrap_or_else(|| "Enter a queue name.".into());
                                    cx.notify();
                                }
                            }
                        }),
                    ),
                ),
        )
}

pub fn render(
    shell: &VeyraShell,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let state = &shell.printing;
    let p = &shell.palette;
    let data = &state.overview;
    let intro = "Manage CUPS printers and jobs. Discover checks local and network devices, including SANE scanners.";
    let mut page = v_flex()
        .w_full()
        .max_w(px(840.))
        .gap(px(14.))
        .child(
            h_flex()
                .flex_wrap()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(23.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Printers & Scanners"),
                )
                .when(!state.busy, |el| {
                    el.child(
                        veyra_btn(
                            "print-refresh",
                            "Refresh",
                            Some(IconName::RefreshCw),
                            BtnTone::Ghost,
                            p,
                        )
                        .on_click(cx.listener(|s, _, _, cx| s.update_printers(None, cx))),
                    )
                    .child(
                        veyra_btn(
                            "print-discover",
                            "Discover",
                            Some(IconName::Search),
                            BtnTone::Subtle,
                            p,
                        )
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.print_task(
                                "Looking for printers and scanners…",
                                printing::discover,
                                |p, d| p.discovery = Some(d),
                                cx,
                            )
                        })),
                    )
                    .child(
                        veyra_btn(
                            "print-add",
                            if state.adding { "Close" } else { "Add printer" },
                            Some(if state.adding {
                                IconName::Close
                            } else {
                                IconName::Plus
                            }),
                            BtnTone::Accent,
                            p,
                        )
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.printing.adding = !s.printing.adding;
                            cx.notify();
                        })),
                    )
                }),
        )
        .child(div().text_sm().text_color(p.text_secondary).child(intro))
        .when(!state.message.is_empty(), |el| {
            el.child(
                div()
                    .text_sm()
                    .text_color(if state.failed { p.danger } else { p.accent })
                    .child(state.message.clone()),
            )
        })
        .when(state.adding, |el| el.child(add_form(shell, window, cx)));
    if state.busy && data.queues.is_empty() && state.discovery.is_none() {
        return page.child(crate::widgets::loading_rows(
            "Checking print queues…",
            p,
            shell.config.general.reduce_motion,
        ));
    }
    if let Some(found) = &state.discovery {
        page = page.child(section_heading("Discovered devices", p));
        for note in &found.notes {
            page = page.child(div().text_xs().text_color(p.warning).child(note.clone()));
        }
        if found.devices.is_empty() && found.scanners.is_empty() {
            page =
                page.child(div().text_sm().child(
                    "No devices found. Check the connection or add a printer by IP address.",
                ));
        }
        for (i, uri) in found.devices.iter().enumerate() {
            let address = uri.clone();
            page = page.child(
                h_flex()
                    .gap(px(12.))
                    .child(div().text_sm().truncate().flex_1().child(uri.clone()))
                    .child(
                        veyra_btn_sm(("use-device", i), "Set up", None, BtnTone::Subtle, p)
                            .on_click(cx.listener(move |s, _, win, cx| {
                                s.printer_address.update(cx, |input, cx| {
                                    input.set_value(address.clone(), win, cx)
                                });
                                s.printing.adding = true;
                                cx.notify();
                            })),
                    ),
            );
        }
        for (i, (id, name)) in found.scanners.iter().enumerate() {
            page = page.child(
                h_flex()
                    .justify_between()
                    .child(div().text_sm().child(format!("{name} · {id}")))
                    .child(action_button(
                        ("scan", i),
                        "Scan to PNG",
                        Action::Scan(id.clone()),
                        p,
                        cx,
                    )),
            );
        }
    }
    page = page.child(section_heading(
        format!("Printers  ·  {}", data.queues.len()),
        p,
    ));
    if let Some(err) = &data.error {
        let help = "Install CUPS client tools and check the CUPS service or remote server. Queue changes may require printer administrator rights.";
        page = page.child(
            v_flex()
                .gap(px(8.))
                .rounded(px(8.))
                .bg(p.bg_surface)
                .p(px(16.))
                .child(div().text_sm().text_color(p.warning).child(err.clone()))
                .child(div().text_xs().text_color(p.text_secondary).child(help))
                .child(
                    h_flex().child(
                        veyra_btn_sm(
                            "printer-services",
                            "Open services",
                            None,
                            BtnTone::Subtle,
                            p,
                        )
                        .on_click(cx.listener(|s, _, _, cx| s.navigate(NavSection::Services, cx))),
                    ),
                ),
        );
    } else if data.queues.is_empty() && !state.busy {
        page = page.child(
            div()
                .text_sm()
                .child("No configured printers. Choose Discover or Add printer to get started."),
        );
    }
    for (i, q) in data.queues.iter().enumerate() {
        let name = q.name.clone();
        let details = state.details.as_ref().filter(|d| d.queue == q.name);
        let mut card = v_flex()
            .p(px(16.))
            .gap(px(10.))
            .rounded(px(9.))
            .bg(p.bg_surface)
            .border_1()
            .border_color(p.hairline)
            .child(
                h_flex()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(q.name.clone()),
                    )
                    .when(q.accepting == Some(false), |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(p.warning)
                                .child("Not accepting jobs"),
                        )
                    })
                    .when(q.default, |el| {
                        el.child(div().text_xs().text_color(p.accent).child("Default"))
                    }),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(if q.paused {
                        p.warning
                    } else {
                        p.text_secondary
                    })
                    .child(q.status.clone()),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .when(q.accepting != Some(false), |r| {
                        r.child(action_button(
                            ("test", i),
                            "Print test page",
                            Action::Test(q.name.clone()),
                            p,
                            cx,
                        ))
                    })
                    .when(!q.default, |r| {
                        r.child(action_button(
                            ("default", i),
                            "Make default",
                            Action::Default(q.name.clone()),
                            p,
                            cx,
                        ))
                    })
                    .child(action_button(
                        ("pause", i),
                        if q.paused {
                            "Resume queue"
                        } else {
                            "Pause queue"
                        },
                        Action::Pause(q.name.clone(), !q.paused),
                        p,
                        cx,
                    ))
                    .child(
                        veyra_btn_sm(
                            ("driver", i),
                            if details.is_some() {
                                "Hide settings"
                            } else {
                                "Settings & ink"
                            },
                            None,
                            BtnTone::Subtle,
                            p,
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if s.printing.details.as_ref().is_some_and(|d| d.queue == name) {
                                s.printing.details = None;
                                cx.notify();
                                return;
                            }
                            let queue = name.clone();
                            s.print_task(
                                "Reading printer options…",
                                move || printing::details(queue),
                                |p, d| p.details = Some(d),
                                cx,
                            );
                        })),
                    )
                    .child(action_button(
                        ("remove-q", i),
                        "Remove",
                        Action::Remove(q.name.clone()),
                        p,
                        cx,
                    )),
            );
        if let Some(d) = details {
            card = card.child(div().text_sm().text_color(p.text_secondary).child(
                if d.markers.is_empty() {
                    "No ink or toner levels reported.".into()
                } else {
                    d.markers.join("   ")
                },
            ));
            if !d.note.is_empty() {
                card = card.child(div().text_xs().text_color(p.warning).child(d.note.clone()));
            }
            if d.settings.is_empty() {
                card = card.child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("No supported driver settings reported."),
                );
            }
            for (key, choices) in &d.settings {
                let mut row = h_flex().flex_wrap().gap(px(5.));
                for (j, (value, selected)) in choices.iter().enumerate() {
                    if *selected {
                        row = row.child(
                            div()
                                .text_sm()
                                .text_color(p.accent)
                                .px(px(6.))
                                .child(format!("✓ {value}")),
                        );
                    } else {
                        row = row.child(action_button(
                            SharedString::from(format!("opt-{key}-{j}")),
                            value.clone(),
                            Action::Option(d.queue.clone(), key.clone(), value.clone()),
                            p,
                            cx,
                        ));
                    }
                }
                card = card.child(section_heading(key.clone(), p)).child(row);
            }
        }
        page = page.child(card);
    }
    page = page.child(section_heading(
        format!("Active jobs  ·  {}", data.jobs.len()),
        p,
    ));
    if data.jobs.is_empty() && data.error.is_none() && !state.busy {
        page = page.child(
            div()
                .text_sm()
                .text_color(p.text_muted)
                .child("The print queue is empty."),
        );
    }
    for (i, job) in data.jobs.iter().enumerate() {
        page = page.child(
            h_flex()
                .gap(px(8.))
                .border_b_1()
                .border_color(p.hairline)
                .pb(px(10.))
                .child(
                    v_flex()
                        .flex_1()
                        .gap(px(4.))
                        .child(div().text_sm().child(job.id.clone()))
                        .child(div().text_xs().text_color(p.text_muted).child(format!(
                            "{} · {}{}",
                            job.owner,
                            veyra_core::format_bytes(job.size),
                            if job.held { " · Held" } else { "" }
                        ))),
                )
                .child(action_button(
                    ("hold", i),
                    if job.held { "Release" } else { "Hold" },
                    Action::Hold(job.id.clone(), !job.held),
                    p,
                    cx,
                ))
                .child(action_button(
                    ("cancel", i),
                    "Cancel job",
                    Action::Cancel(job.id.clone()),
                    p,
                    cx,
                )),
        );
    }
    page
}
