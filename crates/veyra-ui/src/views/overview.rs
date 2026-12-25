use crate::shell::VeyraShell;
use crate::state::NavSection;
use crate::widgets::{card, pill, progress_bar, sparkline};
use gpui_kit::component::button::Button;
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_core::{format_bytes, format_bytes_rate, format_duration};

pub fn render_overview(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let pad = shell.config.appearance.density.card_padding();
    let gap = shell.config.appearance.density.section_gap();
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
    let vol_muted = shell.devices.audio.muted;
    let vol_pct = shell.devices.audio.volume_percent;

    v_flex()
        .w_full()
        .gap(px(gap))
        // Hero system identity banner
        .child(
            card(p, pad).w_full().overflow_hidden().child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(4.0))
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .flex_wrap()
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text_primary)
                                            .child(shell.distro.pretty_name.clone()),
                                    )
                                    .child(pill(
                                        shell.distro.session.label(),
                                        p.accent_soft,
                                        p.accent,
                                    ))
                                    .child(pill(
                                        shell.distro.desktop.clone(),
                                        p.surface_active,
                                        p.text_secondary,
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .font_family(mono.clone())
                                    .truncate()
                                    .child(format!(
                                        "{} · Kernel {} · Up {} · {}",
                                        shell.distro.hostname,
                                        shell.distro.kernel,
                                        format_duration(snap.uptime_secs),
                                        snap.cpu_brand
                                    )),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .gap(px(6.0))
                            .child(
                                Button::new("ov-check-updates")
                                    .small()
                                    .outline()
                                    .icon(IconName::RotateCw)
                                    .label(if shell.checking_updates {
                                        "Checking…"
                                    } else {
                                        "Check Updates"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.trigger_check_updates(cx);
                                    })),
                            )
                            .child(
                                Button::new("ov-rescan-ai")
                                    .small()
                                    .outline()
                                    .icon(IconName::Inbox)
                                    .label("AppImages")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.navigate(NavSection::AppImages, cx);
                                    })),
                            ),
                    ),
            ),
        )
        // 4 Live Telemetry Cards (equal height stretch)
        .child(
            h_flex()
                .w_full()
                .items_stretch()
                .gap(px(gap))
                .child(
                    card(p, pad).flex_1().min_w_0().overflow_hidden().child(
                        v_flex()
                            .gap(px(8.0))
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        h_flex()
                                            .gap(px(6.0))
                                            .items_center()
                                            .child(Icon::new(IconName::Cpu).size(px(14.0)).text_color(p.text_muted))
                                            .child(div().text_xs().text_color(p.text_secondary).child("CPU")),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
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
                                    .font_family(mono.clone())
                                    .child(format!(
                                        "{} cores · load {:.2}",
                                        snap.per_core_usage.len(),
                                        snap.load_avg.0
                                    )),
                            ),
                    ),
                )
                .child(
                    card(p, pad).flex_1().min_w_0().overflow_hidden().child(
                        v_flex()
                            .gap(px(8.0))
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        h_flex()
                                            .gap(px(6.0))
                                            .items_center()
                                            .child(Icon::new(IconName::MemoryStick).size(px(14.0)).text_color(p.text_muted))
                                            .child(div().text_xs().text_color(p.text_secondary).child("Memory")),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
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
                                    .font_family(mono.clone())
                                    .child(format!(
                                        "{} / {}",
                                        format_bytes(snap.memory_used),
                                        format_bytes(snap.memory_total)
                                    )),
                            ),
                    ),
                )
                .child(
                    card(p, pad).flex_1().min_w_0().overflow_hidden().child(
                        v_flex()
                            .gap(px(8.0))
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        h_flex()
                                            .gap(px(6.0))
                                            .items_center()
                                            .child(Icon::new(IconName::Network).size(px(14.0)).text_color(p.text_muted))
                                            .child(div().text_xs().text_color(p.text_secondary).child("Network")),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .font_family(mono.clone())
                                            .text_color(p.text_primary)
                                            .child(format_bytes_rate(snap.net_rx_bytes_per_sec)),
                                    ),
                            )
                            .child(sparkline(&net_vec, net_max, p.success, 34.0))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .font_family(mono.clone())
                                    .truncate()
                                    .child(format!(
                                        "↑ {} · {}",
                                        format_bytes_rate(snap.net_tx_bytes_per_sec),
                                        shell
                                            .network
                                            .active_ssid
                                            .as_deref()
                                            .unwrap_or("Offline")
                                    )),
                            ),
                    ),
                )
                .child(
                    card(p, pad).flex_1().min_w_0().overflow_hidden().child(
                        v_flex()
                            .gap(px(8.0))
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        h_flex()
                                            .gap(px(6.0))
                                            .items_center()
                                            .child(
                                                Icon::new(IconName::BatteryCharging)
                                                    .size(px(14.0))
                                                    .text_color(p.text_muted),
                                            )
                                            .child(div().text_xs().text_color(p.text_secondary).child(
                                                if shell.devices.battery.present {
                                                    "Battery"
                                                } else {
                                                    "Processes"
                                                },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .font_family(mono.clone())
                                            .text_color(p.text_primary)
                                            .child(if shell.devices.battery.present {
                                                format!("{}%", shell.devices.battery.percentage)
                                            } else {
                                                snap.total_processes.to_string()
                                            }),
                                    ),
                            )
                            .child(progress_bar(
                                if shell.devices.battery.present {
                                    shell.devices.battery.percentage as f32
                                } else {
                                    (snap.total_processes as f32 / 5.0).min(100.0)
                                },
                                p.success,
                                p,
                                8.0,
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .font_family(mono.clone())
                                    .child(if shell.devices.battery.present {
                                        let watts = shell
                                            .devices
                                            .battery
                                            .power_watts
                                            .map(|w| format!(" · {:.1}W", w))
                                            .unwrap_or_default();
                                        format!("{}{}", shell.devices.battery.status, watts)
                                    } else {
                                        format!("{} active tasks", snap.total_processes)
                                    }),
                            ),
                    ),
                ),
        )
        // Quick Hardware Controls Row
        .child(
            card(p, pad).child(
                v_flex()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_muted)
                            .child("QUICK CONTROLS"),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .gap(px(10.0))
                            .child(quick_toggle_tile(
                                "qc-wifi",
                                IconName::Network,
                                "Wi-Fi",
                                shell
                                    .network
                                    .active_ssid
                                    .clone()
                                    .unwrap_or_else(|| {
                                        if wifi_on { "On" } else { "Off" }.to_string()
                                    }),
                                wifi_on,
                                p,
                                cx.listener(|this, _, _, cx| this.toggle_wifi(cx)),
                            ))
                            .child(quick_toggle_tile(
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
                            .child(quick_toggle_tile(
                                "qc-audio",
                                IconName::Mic,
                                "Audio",
                                if vol_muted {
                                    "Muted".to_string()
                                } else {
                                    format!("{}% volume", vol_pct)
                                },
                                !vol_muted && shell.devices.audio.available,
                                p,
                                cx.listener(|this, _, _, cx| this.toggle_audio_mute(cx)),
                            ))
                            .child(quick_toggle_tile(
                                "qc-theme",
                                if p.is_dark {
                                    IconName::Moon
                                } else {
                                    IconName::Sun
                                },
                                "Theme",
                                if p.is_dark {
                                    "Obsidian Dark".to_string()
                                } else {
                                    "Paper Light".to_string()
                                },
                                true,
                                p,
                                cx.listener(|this, _, window, cx| this.toggle_dark_light(window, cx)),
                            )),
                    ),
            ),
        )
        // Actionable Insights: AppImage Hub + Software Updates
        .child(
            h_flex()
                .w_full()
                .items_stretch()
                .gap(px(gap))
                .child(
                    card(p, pad).flex_1().min_w_0().overflow_hidden().child(
                        v_flex()
                            .gap(px(10.0))
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text_primary)
                                            .child("AppImage Hub"),
                                    )
                                    .child(pill(
                                        format!("{} total", shell.appimage_report.items.len()),
                                        p.accent_soft,
                                        p.accent,
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .child(format!(
                                        "{} managed/integrated · {} waiting in Inbox · {} total on disk",
                                        shell.appimage_report.managed_count,
                                        inbox_count,
                                        format_bytes(shell.appimage_report.total_bytes),
                                    )),
                            )
                            .when(dup_count > 0, |this| {
                                this.child(
                                    h_flex()
                                        .p(px(8.0))
                                        .rounded(px(6.0))
                                        .bg(p.warning_soft)
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.warning)
                                                .child(format!(
                                                    "{dup_count} duplicate version group(s) — {} reclaimable",
                                                    format_bytes(dup_bytes)
                                                )),
                                        ),
                                )
                            })
                            .child(
                                h_flex().gap(px(8.0)).child(
                                    Button::new("ov-open-ai")
                                        .small()
                                        .outline()
                                        .label("Manage AppImages")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.navigate(NavSection::AppImages, cx);
                                        })),
                                ),
                            ),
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
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text_primary)
                                            .child("Software & Updates"),
                                    )
                                    .child(pill(
                                        if shell.checking_updates {
                                            "Checking…".to_string()
                                        } else if pending_count == 0 {
                                            "Up to date".to_string()
                                        } else {
                                            format!("{pending_count} pending")
                                        },
                                        if pending_count == 0 {
                                            p.success_soft
                                        } else {
                                            p.warning_soft
                                        },
                                        if pending_count == 0 {
                                            p.success
                                        } else {
                                            p.warning
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .child(if shell.packages_loading {
                                        format!(
                                            "Indexing packages across {}…",
                                            shell.capabilities.active_package_backends().join(", ")
                                        )
                                    } else {
                                        format!(
                                            "{} packages indexed ({} GUI apps) across {}",
                                            shell.packages.packages.len(),
                                            shell.packages.gui_app_count,
                                            shell.capabilities.active_package_backends().join(", ")
                                        )
                                    }),
                            )
                            .child(
                                h_flex()
                                    .gap(px(8.0))
                                    .child(
                                        Button::new("ov-open-apps")
                                            .small()
                                            .outline()
                                            .label("Browse Apps")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.navigate(NavSection::Applications, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("ov-open-updates")
                                            .small()
                                            .outline()
                                            .label("Update Center")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.navigate(NavSection::Updates, cx);
                                            })),
                                    ),
                            ),
                    ),
                ),
        )
        // Mounted Disks Strip
        .when(!snap.disks.is_empty(), |this| {
            let mut row = h_flex().w_full().gap(px(gap));
            for disk in snap.disks.iter().take(3) {
                let pct = disk.usage_percent();
                let bar_color = if pct > 88.0 {
                    p.danger
                } else if pct > 72.0 {
                    p.warning
                } else {
                    p.accent
                };
                row = row.child(
                    card(p, pad).flex_1().min_w_0().overflow_hidden().child(
                        v_flex()
                            .gap(px(6.0))
                            .child(
                                h_flex()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .font_family(mono.clone())
                                            .text_color(p.text_primary)
                                            .child(disk.mount_point.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .font_family(mono.clone())
                                            .child(format!("{:.0}%", pct)),
                                    ),
                            )
                            .child(progress_bar(pct, bar_color, p, 6.0))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(format!(
                                        "{} free of {} ({})",
                                        format_bytes(disk.available_bytes),
                                        format_bytes(disk.total_bytes),
                                        disk.fs_type
                                    )),
                            ),
                    ),
                );
            }
            this.child(row)
        })
}

#[allow(clippy::too_many_arguments)]
fn quick_toggle_tile(
    id: &'static str,
    icon: IconName,
    title: &'static str,
    subtitle: String,
    active: bool,
    p: &veyra_theme::VeyraPalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let bg = if active { p.surface_elevated } else { p.surface };
    let border = if active { p.border_strong } else { p.border_subtle };
    let icon_bg = if active { p.accent_soft } else { p.surface_active };
    let icon_fg = if active { p.accent } else { p.text_muted };

    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .p(px(10.0))
        .rounded(px(8.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .cursor_pointer()
        .hover(|s| s.bg(p.surface_hover))
        .on_click(on_click)
        .child(
            h_flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .size(px(30.0))
                        .rounded(px(7.0))
                        .bg(icon_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .child(Icon::new(icon).size(px(15.0)).text_color(icon_fg)),
                )
                .child(
                    v_flex()
                        .overflow_hidden()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text_primary)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .truncate()
                                .child(subtitle),
                        ),
                ),
        )
}
