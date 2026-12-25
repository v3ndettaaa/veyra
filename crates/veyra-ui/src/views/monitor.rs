use crate::shell::VeyraShell;
use crate::state::ProcessSort;
use crate::widgets::{card, filter_chip, pill, progress_bar, sparkline};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_core::{format_bytes, format_bytes_rate};

pub fn render_monitor(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let pad = shell.config.appearance.density.card_padding();
    let gap = shell.config.appearance.density.section_gap();
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let snap = &shell.telemetry_snapshot;

    let cpu_hist: Vec<f32> = shell.history.cpu.iter().copied().collect();
    let mem_hist: Vec<f32> = shell.history.mem.iter().copied().collect();

    let query = shell.proc_search.read(cx).value().to_lowercase();
    let mut procs: Vec<_> = snap
        .processes
        .iter()
        .filter(|pr| {
            query.is_empty()
                || pr.name.to_lowercase().contains(&query)
                || pr.pid.to_string().contains(&query)
        })
        .cloned()
        .collect();

    match shell.proc_sort {
        ProcessSort::Cpu => procs.sort_by(|a, b| {
            b.cpu_percent
                .partial_cmp(&a.cpu_percent)
                .unwrap_or(std::cmp::Ordering::Equal)
        }),
        ProcessSort::Memory => procs.sort_by_key(|a| std::cmp::Reverse(a.memory_bytes)),
        ProcessSort::Name => procs.sort_by_key(|a| a.name.to_lowercase()),
        ProcessSort::Pid => procs.sort_by_key(|a| a.pid),
    }

    v_flex()
        .w_full()
        .gap(px(gap))
        // CPU + Memory & GPU top row
        .child(
            h_flex()
                .w_full()
                .gap(px(gap))
                .items_stretch()
                .child(
                    card(p, pad).flex_1().min_w_0().overflow_hidden().child(
                        v_flex()
                            .gap(px(10.0))
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        v_flex()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text_primary)
                                                    .child("Processor"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.text_muted)
                                                    .child(snap.cpu_brand.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .font_family(mono.clone())
                                            .text_color(p.text_primary)
                                            .child(format!("{:.1}%", snap.cpu_usage)),
                                    ),
                            )
                            .child(sparkline(&cpu_hist, 100.0, p.accent, 52.0))
                            // Per-core mini bar grid
                            .child({
                                let mut grid = h_flex().w_full().flex_wrap().gap(px(6.0));
                                for (idx, &usage) in snap.per_core_usage.iter().enumerate() {
                                    grid = grid.child(
                                        v_flex()
                                            .w(px(62.0))
                                            .gap(px(3.0))
                                            .child(
                                                h_flex()
                                                    .justify_between()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_family(mono.clone())
                                                            .text_color(p.text_muted)
                                                            .child(format!("C{idx}")),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_family(mono.clone())
                                                            .text_color(p.text_secondary)
                                                            .child(format!("{:.0}%", usage)),
                                                    ),
                                            )
                                            .child(progress_bar(usage, p.accent, p, 4.0)),
                                    );
                                }
                                grid
                            }),
                    ),
                )
                .child(
                    card(p, pad).flex_1().min_w_0().overflow_hidden().child(
                        v_flex()
                            .gap(px(10.0))
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        v_flex()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text_primary)
                                                    .child("Memory & GPU"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_family(mono.clone())
                                                    .text_color(p.text_muted)
                                                    .child(format!(
                                                        "{} / {} RAM · Swap {}",
                                                        format_bytes(snap.memory_used),
                                                        format_bytes(snap.memory_total),
                                                        format_bytes(snap.swap_used)
                                                    )),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .font_family(mono.clone())
                                            .text_color(p.text_primary)
                                            .child(format!("{:.0}%", snap.memory_percent())),
                                    ),
                            )
                            .child(sparkline(&mem_hist, 100.0, p.info, 52.0))
                            .when_some(snap.gpu.clone(), |el, gpu| {
                                let busy = gpu.busy_percent.unwrap_or(0.0);
                                el.child(
                                    v_flex()
                                        .gap(px(4.0))
                                        .p(px(8.0))
                                        .rounded(px(7.0))
                                        .bg(p.surface_elevated)
                                        .border_1()
                                        .border_color(p.border_subtle)
                                        .child(
                                            h_flex()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(p.text_primary)
                                                        .child(gpu.name),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_family(mono.clone())
                                                        .text_color(p.text_secondary)
                                                        .child(format!(
                                                            "{:.0}%{}",
                                                            busy,
                                                            gpu.temp_c
                                                                .map(|t| format!(" · {:.0}°C", t))
                                                                .unwrap_or_default()
                                                        )),
                                                ),
                                        )
                                        .child(progress_bar(busy, p.success, p, 5.0)),
                                )
                            })
                            .child(
                                h_flex()
                                    .justify_between()
                                    .text_xs()
                                    .font_family(mono.clone())
                                    .text_color(p.text_muted)
                                    .child(format!("Net ↓ {}", format_bytes_rate(snap.net_rx_bytes_per_sec)))
                                    .child(format!("Net ↑ {}", format_bytes_rate(snap.net_tx_bytes_per_sec))),
                            ),
                    ),
                ),
        )
        // Temperature Sensors Strip
        .when(!snap.sensors.is_empty(), |el| {
            let mut row = h_flex().w_full().flex_wrap().gap(px(8.0));
            for s in snap.sensors.iter().take(10) {
                let (bg, fg) = if s.temp_c >= 82.0 {
                    (p.danger_soft, p.danger)
                } else if s.temp_c >= 68.0 {
                    (p.warning_soft, p.warning)
                } else {
                    (p.surface_elevated, p.text_secondary)
                };
                row = row.child(pill(format!("{}  {:.0}°C", s.label, s.temp_c), bg, fg));
            }
            el.child(
                card(p, 12.0).child(
                    v_flex()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_muted)
                                .child("THERMAL SENSORS"),
                        )
                        .child(row),
                ),
            )
        })
        // Process Table
        .child(
            card(p, pad).w_full().child(
                v_flex()
                    .gap(px(10.0))
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .child(
                                h_flex()
                                    .gap(px(6.0))
                                    .items_center()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text_primary)
                                            .child(format!("Processes ({})", snap.total_processes)),
                                    )
                                    .child(
                                        filter_chip(
                                            "ps-sort-cpu",
                                            "Sort: CPU",
                                            shell.proc_sort == ProcessSort::Cpu,
                                            p,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.proc_sort = ProcessSort::Cpu;
                                            cx.notify();
                                        })),
                                    )
                                    .child(
                                        filter_chip(
                                            "ps-sort-mem",
                                            "Sort: Memory",
                                            shell.proc_sort == ProcessSort::Memory,
                                            p,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.proc_sort = ProcessSort::Memory;
                                            cx.notify();
                                        })),
                                    )
                                    .child(
                                        filter_chip(
                                            "ps-sort-name",
                                            "Sort: Name",
                                            shell.proc_sort == ProcessSort::Name,
                                            p,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.proc_sort = ProcessSort::Name;
                                            cx.notify();
                                        })),
                                    ),
                            )
                            .child(div().w(px(220.0)).child(Input::new(&shell.proc_search).small())),
                    )
                    // Column headers
                    .child(
                        h_flex()
                            .w_full()
                            .px(px(8.0))
                            .py(px(4.0))
                            .border_b_1()
                            .border_color(p.border_subtle)
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_muted)
                            .child(div().w(px(72.0)).child("PID"))
                            .child(div().flex_1().child("PROCESS"))
                            .child(div().w(px(76.0)).text_right().child("CPU"))
                            .child(div().w(px(96.0)).text_right().child("MEMORY"))
                            .child(div().w(px(136.0)).text_right().child("ACTION")),
                    )
                    .child({
                        let mut rows = v_flex().w_full().gap(px(2.0));
                        for proc in procs.iter().take(60) {
                            let pid = proc.pid;
                            let pname = proc.name.clone();
                            let pname2 = proc.name.clone();
                            rows = rows.child(
                                h_flex()
                                    .w_full()
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .rounded(px(5.0))
                                    .items_center()
                                    .hover(|s| s.bg(p.surface_hover))
                                    .child(
                                        div()
                                            .w(px(72.0))
                                            .text_xs()
                                            .font_family(mono.clone())
                                            .text_color(p.text_muted)
                                            .child(pid.to_string()),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text_primary)
                                            .truncate()
                                            .child(proc.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .w(px(76.0))
                                            .text_right()
                                            .text_xs()
                                            .font_family(mono.clone())
                                            .text_color(if proc.cpu_percent > 35.0 {
                                                p.warning
                                            } else {
                                                p.text_secondary
                                            })
                                            .child(format!("{:.1}%", proc.cpu_percent)),
                                    )
                                    .child(
                                        div()
                                            .w(px(96.0))
                                            .text_right()
                                            .text_xs()
                                            .font_family(mono.clone())
                                            .text_color(p.text_secondary)
                                            .child(format_bytes(proc.memory_bytes)),
                                    )
                                    .child(
                                        h_flex()
                                            .w(px(136.0))
                                            .justify_end()
                                            .gap(px(4.0))
                                            .child(
                                                Button::new(SharedString::from(format!("term-{pid}")))
                                                    .xsmall()
                                                    .ghost()
                                                    .label("Term")
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.signal_process(pid, &pname, false, cx);
                                                    })),
                                            )
                                            .child(
                                                Button::new(SharedString::from(format!("kill-{pid}")))
                                                    .xsmall()
                                                    .ghost()
                                                    .label("Kill")
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.signal_process(pid, &pname2, true, cx);
                                                    })),
                                            ),
                                    ),
                            );
                        }
                        rows
                    }),
            ),
        )
}
