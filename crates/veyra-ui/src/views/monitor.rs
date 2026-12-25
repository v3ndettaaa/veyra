use crate::shell::VeyraShell;
use crate::state::{ConfirmAction, ConfirmDialog, ProcessSort};
use crate::widgets::{
    BtnTone, hairline_bar, section_heading, segment_item, segmented_track, sparkline, tag,
    veyra_btn_sm, veyra_input,
};
use gpui_kit::component::{IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_core::{format_bytes, format_bytes_rate};

pub fn render_monitor(
    shell: &VeyraShell,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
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
        .max_w(px(1080.0))
        .mx_auto()
        .gap(px(26.0))
        // Page title
        .child(
            h_flex()
                .w_full()
                .pb(px(14.0))
                .border_b_1()
                .border_color(p.hairline)
                .justify_between()
                .items_end()
                .child(
                    v_flex()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(23.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_primary)
                                .child("System Monitor"),
                        )
                        .child(
                            div()
                                .text_size(rems(0.82))
                                .text_color(p.text_muted)
                                .child(format!(
                                    "{} · Load {:.2} {:.2} {:.2}",
                                    snap.cpu_brand, snap.load_avg.0, snap.load_avg.1, snap.load_avg.2
                                )),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(mono.clone())
                        .text_color(p.text_muted)
                        .child(format!(
                            "Net ↓ {}  ·  ↑ {}",
                            format_bytes_rate(snap.net_rx_bytes_per_sec),
                            format_bytes_rate(snap.net_tx_bytes_per_sec)
                        )),
                ),
        )
        // Hairline-split CPU | Memory & GPU telemetry strip
        .child(
            h_flex()
                .w_full()
                .pb(px(22.0))
                .border_b_1()
                .border_color(p.hairline)
                .items_start()
                // Processor
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .pr(px(24.0))
                        .border_r_1()
                        .border_color(p.hairline)
                        .gap(px(12.0))
                        .child(
                            h_flex()
                                .justify_between()
                                .items_baseline()
                                .child(section_heading("Processor", p))
                                .child(
                                    div()
                                        .text_size(px(18.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .font_family(mono.clone())
                                        .text_color(p.text_primary)
                                        .child(format!("{:.1}%", snap.cpu_usage)),
                                ),
                        )
                        .child(sparkline(&cpu_hist, 100.0, p.accent, 48.0))
                        .child({
                            let mut grid = h_flex().w_full().flex_wrap().gap(px(8.0));
                            for (idx, &usage) in snap.per_core_usage.iter().enumerate() {
                                grid = grid.child(
                                    v_flex()
                                        .w(px(64.0))
                                        .gap(px(3.0))
                                        .child(
                                            h_flex()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_size(px(11.5))
                                                        .font_family(mono.clone())
                                                        .text_color(p.text_muted)
                                                        .child(format!("C{idx}")),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(11.5))
                                                        .font_family(mono.clone())
                                                        .text_color(p.text_secondary)
                                                        .child(format!("{:.0}%", usage)),
                                                ),
                                        )
                                        .child(hairline_bar(usage, p.accent, p, 3.0)),
                                );
                            }
                            grid
                        }),
                )
                // Memory & GPU
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .pl(px(24.0))
                        .gap(px(12.0))
                        .child(
                            h_flex()
                                .justify_between()
                                .items_baseline()
                                .child(section_heading("Memory & GPU", p))
                                .child(
                                    div()
                                        .text_size(px(18.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .font_family(mono.clone())
                                        .text_color(p.text_primary)
                                        .child(format!("{:.0}%", snap.memory_percent())),
                                ),
                        )
                        .child(sparkline(&mem_hist, 100.0, p.info, 48.0))
                        .child(
                            div()
                                .text_xs()
                                .font_family(mono.clone())
                                .text_color(p.text_muted)
                                .child(format!(
                                    "{} / {} RAM  ·  Swap {} / {}",
                                    format_bytes(snap.memory_used),
                                    format_bytes(snap.memory_total),
                                    format_bytes(snap.swap_used),
                                    format_bytes(snap.swap_total)
                                )),
                        )
                        .when_some(snap.gpu.clone(), |el, gpu| {
                            let busy = gpu.busy_percent.unwrap_or(0.0);
                            el.child(
                                v_flex()
                                    .pt(px(8.0))
                                    .border_t_1()
                                    .border_color(p.hairline)
                                    .gap(px(5.0))
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_xs()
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
                                    .child(hairline_bar(busy, p.success, p, 3.0)),
                            )
                        }),
                ),
        )
        // Thermal sensors inline strip
        .when(!snap.sensors.is_empty(), |el| {
            let mut row = h_flex().w_full().flex_wrap().gap(px(6.0));
            for s in snap.sensors.iter().take(10) {
                let (bg, fg) = if s.temp_c >= 82.0 {
                    (p.danger_wash, p.danger)
                } else if s.temp_c >= 68.0 {
                    (p.warning_wash, p.warning)
                } else {
                    (p.bg_control, p.text_secondary)
                };
                row = row.child(tag(format!("{}  {:.0}°C", s.label, s.temp_c), bg, fg));
            }
            el.child(
                v_flex()
                    .w_full()
                    .gap(px(6.0))
                    .child(section_heading("Thermals", p))
                    .child(row),
            )
        })
        // Processes table
        .child(
            v_flex()
                .w_full()
                .gap(px(10.0))
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            h_flex()
                                .gap(px(12.0))
                                .items_center()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_primary)
                                        .child(format!("Processes ({})", snap.total_processes)),
                                )
                                .child(
                                    segmented_track(p)
                                        .child(
                                            segment_item(
                                                "ps-cpu",
                                                "CPU",
                                                shell.proc_sort == ProcessSort::Cpu,
                                                p,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.proc_sort = ProcessSort::Cpu;
                                                cx.notify();
                                            })),
                                        )
                                        .child(
                                            segment_item(
                                                "ps-mem",
                                                "Memory",
                                                shell.proc_sort == ProcessSort::Memory,
                                                p,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.proc_sort = ProcessSort::Memory;
                                                cx.notify();
                                            })),
                                        )
                                        .child(
                                            segment_item(
                                                "ps-name",
                                                "Name",
                                                shell.proc_sort == ProcessSort::Name,
                                                p,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.proc_sort = ProcessSort::Name;
                                                cx.notify();
                                            })),
                                        ),
                                ),
                        )
                        .child(div().w(px(230.0)).child(veyra_input(
                            "proc-search-box",
                            &shell.proc_search,
                            Some(IconName::Search),
                            window,
                            cx,
                            p,
                        ))),
                )
                .child(
                    h_flex()
                        .w_full()
                        .px(px(6.0))
                        .py(px(6.0))
                        .border_b_1()
                        .border_color(p.hairline)
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(div().w(px(72.0)).child("PID"))
                        .child(div().flex_1().child("Process"))
                        .child(div().w(px(72.0)).text_right().child("CPU"))
                        .child(div().w(px(92.0)).text_right().child("Memory"))
                        .child(div().w(px(124.0)).text_right().child("Action")),
                )
                .child({
                    let mut rows = v_flex().w_full();
                    for proc in procs.iter().take(60) {
                        let pid = proc.pid;
                        let pname = proc.name.clone();
                        let pname2 = proc.name.clone();
                        rows = rows.child(
                            h_flex()
                                .w_full()
                                .px(px(6.0))
                                .py(px(shell.config.appearance.density.row_padding_y() - 2.))
                                .border_b_1()
                                .border_color(p.hairline)
                                .items_center()
                                .hover(|s| s.bg(p.bg_hover))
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
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(p.text_primary)
                                        .truncate()
                                        .child(proc.name.clone()),
                                )
                                .child(
                                    div()
                                        .w(px(72.0))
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
                                        .w(px(92.0))
                                        .text_right()
                                        .text_xs()
                                        .font_family(mono.clone())
                                        .text_color(p.text_secondary)
                                        .child(format_bytes(proc.memory_bytes)),
                                )
                                .child(
                                    h_flex()
                                        .w(px(124.0))
                                        .justify_end()
                                        .gap(px(4.0))
                                        .child(
                                            veyra_btn_sm(
                                                SharedString::from(format!("term-{pid}")),
                                                "Term",
                                                None,
                                                BtnTone::Ghost,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.signal_process(pid, &pname, false, cx);
                                            })),
                                        )
                                        .child(
                                            veyra_btn_sm(
                                                SharedString::from(format!("kill-{pid}")),
                                                "Kill",
                                                None,
                                                BtnTone::Danger,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.request_confirm(
                                                    ConfirmDialog {
                                                        title: format!("Force kill {pname2}?"),
                                                        message: "Sending SIGKILL terminates the process immediately without letting it save open files or state.".into(),
                                                        detail: Some(format!("PID {pid} · {pname2}")),
                                                        confirm_label: "Kill process".into(),
                                                        action: ConfirmAction::KillProcess {
                                                            pid,
                                                            name: pname2.clone(),
                                                        },
                                                    },
                                                    cx,
                                                );
                                            })),
                                        ),
                                ),
                        );
                    }
                    rows
                }),
        )
}
