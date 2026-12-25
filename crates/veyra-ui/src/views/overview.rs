use crate::shell::VeyraShell;
use crate::state::NavSection;
use crate::widgets::{
    BtnTone, hairline_bar, section_heading, sparkline, status_dot, tag, veyra_btn_sm,
    veyra_toggle,
};
use gpui_kit::component::{Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_core::{format_bytes, format_bytes_rate, format_duration};

pub fn render_overview(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let mono = SharedString::from(shell.resolved_mono_font.clone());
    let snap = &shell.telemetry_snapshot;

    let cpu_vec: Vec<f32> = shell.history.cpu.iter().copied().collect();
    let mem_vec: Vec<f32> = shell.history.mem.iter().copied().collect();
    let net_vec: Vec<f32> = shell.history.net_rx_kib.iter().copied().collect();
    let net_max = net_vec.iter().copied().fold(64.0_f32, f32::max);

    let pending_count = shell.pending_updates.len();
    let inbox_count = shell.appimage_report.inbox_count;
    let dup_count = shell.appimage_report.duplicates.len();
    let dup_bytes: u64 = shell
        .appimage_report
        .duplicates
        .iter()
        .map(|d| d.reclaimable_bytes)
        .sum();

    let wifi_on = shell.network.wifi_enabled;
    let bt_on = shell.bluetooth.powered;
    let audio_active = !shell.devices.audio.muted && shell.devices.audio.available;
    let vol_pct = shell.devices.audio.volume_percent;

    v_flex()
        .w_full()
        .max_w(px(1060.0))
        .mx_auto()
        .gap(px(28.0))
        // 1. Open architectural header strip (clean, zero duplicate topbar buttons!)
        .child(
            v_flex()
                .w_full()
                .pb(px(18.0))
                .border_b_1()
                .border_color(p.hairline)
                .gap(px(6.0))
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(21.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text_primary)
                                .child(shell.distro.pretty_name.clone()),
                        )
                        .child(tag(shell.distro.session.label(), p.accent_wash, p.accent))
                        .child(tag(
                            shell.distro.desktop.clone(),
                            p.bg_control,
                            p.text_secondary,
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .truncate()
                        .child(format!(
                            "Kernel {}  ·  Up {}  ·  {}",
                            shell.distro.kernel,
                            format_duration(snap.uptime_secs),
                            snap.cpu_brand
                        )),
                ),
        )
        // 2. Hairline-divided 4-column Telemetry Strip (zero card clutter!)
        .child(
            h_flex()
                .w_full()
                .pb(px(24.0))
                .border_b_1()
                .border_color(p.hairline)
                .items_stretch()
                // CPU
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .pr(px(16.0))
                        .border_r_1()
                        .border_color(p.hairline)
                        .gap(px(10.0))
                        .child(
                            h_flex()
                                .h(px(22.0))
                                .justify_between()
                                .items_baseline()
                                .child(div().text_xs().text_color(p.text_muted).child("Processor"))
                                .child(
                                    div()
                                        .text_size(px(17.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .font_family(mono.clone())
                                        .text_color(p.text_primary)
                                        .child(format!("{:.1}%", snap.cpu_usage)),
                                ),
                        )
                        .child(sparkline(&cpu_vec, 100.0, p.accent, 34.0))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .truncate()
                                .child(format!(
                                    "{} cores · load {:.2}",
                                    snap.per_core_usage.len(),
                                    snap.load_avg.0
                                )),
                        ),
                )
                // Memory
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .px(px(16.0))
                        .border_r_1()
                        .border_color(p.hairline)
                        .gap(px(10.0))
                        .child(
                            h_flex()
                                .h(px(22.0))
                                .justify_between()
                                .items_baseline()
                                .child(div().text_xs().text_color(p.text_muted).child("Memory"))
                                .child(
                                    div()
                                        .text_size(px(17.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .font_family(mono.clone())
                                        .text_color(p.text_primary)
                                        .child(format!("{:.0}%", snap.memory_percent())),
                                ),
                        )
                        .child(sparkline(&mem_vec, 100.0, p.info, 34.0))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .truncate()
                                .child(format!(
                                    "{} of {}",
                                    format_bytes(snap.memory_used),
                                    format_bytes(snap.memory_total)
                                )),
                        ),
                )
                // Network
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .px(px(16.0))
                        .border_r_1()
                        .border_color(p.hairline)
                        .gap(px(10.0))
                        .child(
                            h_flex()
                                .h(px(22.0))
                                .gap(px(6.0))
                                .justify_between()
                                .items_baseline()
                                .child(div().text_xs().text_color(p.text_muted).child("Network"))
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .font_family(mono.clone())
                                        .text_color(p.text_primary)
                                        .truncate()
                                        .child(format_bytes_rate(snap.net_rx_bytes_per_sec)),
                                ),
                        )
                        .child(sparkline(&net_vec, net_max, p.success, 34.0))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .truncate()
                                .child(format!(
                                    "Up {} · {}",
                                    format_bytes_rate(snap.net_tx_bytes_per_sec),
                                    shell.network.active_ssid.as_deref().unwrap_or("Offline")
                                )),
                        ),
                )
                // Battery / Tasks
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .pl(px(16.0))
                        .gap(px(10.0))
                        .child(
                            h_flex()
                                .h(px(22.0))
                                .justify_between()
                                .items_baseline()
                                .child(div().text_xs().text_color(p.text_muted).child(
                                    if shell.devices.battery.present {
                                        "Battery"
                                    } else {
                                        "Tasks"
                                    },
                                ))
                                .child(
                                    div()
                                        .text_size(px(17.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .font_family(mono.clone())
                                        .text_color(p.text_primary)
                                        .child(if shell.devices.battery.present {
                                            format!("{}%", shell.devices.battery.percentage)
                                        } else {
                                            snap.total_processes.to_string()
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .h(px(34.0))
                                .w_full()
                                .flex()
                                .items_center()
                                .child(hairline_bar(
                                    if shell.devices.battery.present {
                                        shell.devices.battery.percentage as f32
                                    } else {
                                        (snap.total_processes as f32 / 5.0).min(100.0)
                                    },
                                    p.accent,
                                    p,
                                    4.0,
                                )),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .truncate()
                                .child(if shell.devices.battery.present {
                                    let watts = shell
                                        .devices
                                        .battery
                                        .power_watts
                                        .map(|w| format!(" · {:.1} W", w))
                                        .unwrap_or_default();
                                    format!("{}{}", shell.devices.battery.status, watts)
                                } else {
                                    format!("{} active processes", snap.total_processes)
                                }),
                        ),
                ),
        )
        // 3. Two-column Architectural Body: Software & Storage (left) | Quick Controls (right)
        .child(
            h_flex()
                .w_full()
                .gap(px(28.0))
                .items_start()
                // Left column: Software status + Storage volumes
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(24.0))
                        // Software section
                        .child(
                            v_flex()
                                .w_full()
                                .child(section_heading("Software", p))
                                // AppImages row
                                .child(
                                    h_flex()
                                        .w_full()
                                        .px(px(6.0))
                                        .py(px(13.0))
                                        .rounded(px(6.0))
                                        .border_b_1()
                                        .border_color(p.hairline)
                                        .hover(|s| s.bg(p.bg_hover))
                                        .justify_between()
                                        .items_center()
                                        .gap(px(12.0))
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap(px(2.0))
                                                .child(
                                                    h_flex()
                                                        .gap(px(8.0))
                                                        .items_center()
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .text_color(p.text_primary)
                                                                .child("AppImage library"),
                                                        )
                                                        .child(tag(
                                                            format!("{} apps", shell.appimage_report.items.len()),
                                                            p.bg_control,
                                                            p.text_secondary,
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(p.text_muted)
                                                        .child(format!(
                                                            "{} integrated · {} in inbox · {} total",
                                                            shell.appimage_report.managed_count,
                                                            inbox_count,
                                                            format_bytes(shell.appimage_report.total_bytes)
                                                        )),
                                                ),
                                        )
                                        .child(
                                            veyra_btn_sm(
                                                "ov-go-ai",
                                                "Manage",
                                                None,
                                                BtnTone::Subtle,
                                                p,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.navigate(NavSection::AppImages, cx);
                                            })),
                                        ),
                                )
                                // Duplicate AppImages row (only if duplicates exist!)
                                .when(dup_count > 0, |el| {
                                    el.child(
                                        h_flex()
                                            .w_full()
                                            .px(px(6.0))
                                            .py(px(13.0))
                                            .rounded(px(6.0))
                                            .border_b_1()
                                            .border_color(p.hairline)
                                            .hover(|s| s.bg(p.bg_hover))
                                            .justify_between()
                                            .items_center()
                                            .gap(px(12.0))
                                            .child(
                                                v_flex()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .gap(px(2.0))
                                                    .child(
                                                        h_flex()
                                                            .gap(px(7.0))
                                                            .items_center()
                                                            .child(status_dot(p.warning))
                                                            .child(
                                                                div()
                                                                    .text_sm()
                                                                    .text_color(p.text_primary)
                                                                    .child("Duplicate AppImage copies"),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(p.text_muted)
                                                            .child(format!(
                                                                "{dup_count} app group(s) — {} reclaimable",
                                                                format_bytes(dup_bytes)
                                                            )),
                                                    ),
                                            )
                                            .child(
                                                veyra_btn_sm(
                                                    "ov-clean-dups",
                                                    "Clean old",
                                                    None,
                                                    BtnTone::Subtle,
                                                    p,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.clean_duplicate_appimages(cx);
                                                })),
                                            ),
                                    )
                                })
                                // System Packages & Updates row
                                .child(
                                    h_flex()
                                        .w_full()
                                        .px(px(6.0))
                                        .py(px(13.0))
                                        .rounded(px(6.0))
                                        .border_b_1()
                                        .border_color(p.hairline)
                                        .hover(|s| s.bg(p.bg_hover))
                                        .justify_between()
                                        .items_center()
                                        .gap(px(12.0))
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap(px(2.0))
                                                .child(
                                                    h_flex()
                                                        .gap(px(8.0))
                                                        .items_center()
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .text_color(p.text_primary)
                                                                .child("Packages & updates"),
                                                        )
                                                        .child(tag(
                                                            if shell.checking_updates {
                                                                "Checking…".to_string()
                                                            } else if pending_count == 0 {
                                                                "Up to date".to_string()
                                                            } else {
                                                                format!("{pending_count} pending")
                                                            },
                                                            if pending_count == 0 {
                                                                p.accent_wash
                                                            } else {
                                                                p.warning_wash
                                                            },
                                                            if pending_count == 0 {
                                                                p.accent
                                                            } else {
                                                                p.warning
                                                            },
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(p.text_muted)
                                                        .truncate()
                                                        .child(if shell.packages_loading {
                                                            "Indexing system packages…".to_string()
                                                        } else {
                                                            format!(
                                                                "{} packages ({} GUI apps) · {}",
                                                                shell.packages.packages.len(),
                                                                shell.packages.gui_app_count,
                                                                shell
                                                                    .capabilities
                                                                    .active_package_backends()
                                                                    .join(", ")
                                                            )
                                                        }),
                                                ),
                                        )
                                        .child(
                                            veyra_btn_sm(
                                                "ov-go-upd",
                                                "Updates",
                                                None,
                                                BtnTone::Subtle,
                                                p,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.navigate(NavSection::Updates, cx);
                                            })),
                                        ),
                                ),
                        )
                        // Storage volumes (clean hairline rows)
                        .when(!snap.disks.is_empty(), |el| {
                            let mut col = v_flex().w_full().child(section_heading("Storage", p));
                            for disk in snap.disks.iter().take(4) {
                                let pct = disk.usage_percent();
                                let bar_fill = if pct > 88.0 {
                                    p.danger
                                } else if pct > 74.0 {
                                    p.warning
                                } else {
                                    p.accent
                                };
                                col = col.child(
                                    v_flex()
                                        .w_full()
                                        .py(px(10.0))
                                        .border_b_1()
                                        .border_color(p.hairline)
                                        .gap(px(6.0))
                                        .child(
                                            h_flex()
                                                .w_full()
                                                .justify_between()
                                                .items_center()
                                                .gap(px(12.0))
                                                .child(
                                                    h_flex()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .gap(px(8.0))
                                                        .items_center()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .font_family(mono.clone())
                                                                .text_color(p.text_primary)
                                                                .truncate()
                                                                .child(disk.mount_point.clone()),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(p.text_muted)
                                                                .flex_shrink_0()
                                                                .child(disk.fs_type.clone()),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_family(mono.clone())
                                                        .text_color(p.text_secondary)
                                                        .flex_shrink_0()
                                                        .child(format!(
                                                            "{} free / {}  ({:.0}%)",
                                                            format_bytes(disk.available_bytes),
                                                            format_bytes(disk.total_bytes),
                                                            pct
                                                        )),
                                                ),
                                        )
                                        .child(hairline_bar(pct, bar_fill, p, 3.0)),
                                );
                            }
                            el.child(col)
                        }),
                )
                // Right column: Quick Controls (Lycoris settings-row aesthetic with jewel toggles!)
                .child(
                    v_flex()
                        .w(px(276.0))
                        .flex_shrink_0()
                        .child(section_heading("Quick controls", p))
                        .child(quick_control_row(
                            "qc-wifi",
                            IconName::Network,
                            "Wi-Fi",
                            shell
                                .network
                                .active_ssid
                                .clone()
                                .unwrap_or_else(|| if wifi_on { "Enabled" } else { "Off" }.into()),
                            wifi_on,
                            p,
                            cx.listener(|this, _, _, cx| this.toggle_wifi(cx)),
                        ))
                        .child(quick_control_row(
                            "qc-bt",
                            IconName::Globe,
                            "Bluetooth",
                            if bt_on {
                                format!(
                                    "{} connected",
                                    shell
                                        .bluetooth
                                        .devices
                                        .iter()
                                        .filter(|d| d.connected)
                                        .count()
                                )
                            } else {
                                "Off".to_string()
                            },
                            bt_on,
                            p,
                            cx.listener(|this, _, _, cx| this.toggle_bluetooth(cx)),
                        ))
                        .child(quick_control_row(
                            "qc-audio",
                            IconName::Mic,
                            "Audio output",
                            if audio_active {
                                format!("{vol_pct}% volume")
                            } else {
                                "Muted".to_string()
                            },
                            audio_active,
                            p,
                            cx.listener(|this, _, _, cx| this.toggle_audio_mute(cx)),
                        ))
                        .child(quick_control_row(
                            "qc-theme",
                            if p.is_dark { IconName::Moon } else { IconName::Sun },
                            "Obsidian dark",
                            if p.is_dark {
                                "Dark appearance"
                            } else {
                                "Paper light"
                            }
                            .to_string(),
                            p.is_dark,
                            p,
                            cx.listener(|this, _, window, cx| this.toggle_dark_light(window, cx)),
                        )),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
fn quick_control_row(
    id: &'static str,
    icon: IconName,
    title: &'static str,
    subtitle: String,
    checked: bool,
    p: &veyra_theme::VeyraPalette,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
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
        .gap(px(12.0))
        .child(
            h_flex()
                .gap(px(10.0))
                .items_center()
                .flex_1()
                .min_w_0()
                .child(Icon::new(icon).size(px(14.0)).text_color(p.text_muted))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(1.5))
                        .child(div().text_size(px(13.0)).text_color(p.text_primary).child(title))
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .truncate()
                                .child(subtitle),
                        ),
                ),
        )
        .child(veyra_toggle(id, checked, p).on_click(on_toggle))
}
