use crate::shell::VeyraShell;
use crate::state::{ConfirmAction, ConfirmDialog, NavSection};
use crate::widgets::{
    BtnTone, hairline_bar, section_heading, sparkline, tag, veyra_btn_sm, veyra_toggle,
};
use gpui_kit::component::{Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use veyra_core::{format_bytes, format_bytes_rate, format_duration};
use veyra_theme::VeyraPalette;

pub fn render_overview(
    shell: &VeyraShell,
    window: &Window,
    cx: &mut Context<VeyraShell>,
) -> impl IntoElement {
    let p = &shell.palette;
    let snap = &shell.telemetry_snapshot;
    let report = &shell.appimage_report;
    let narrow = !shell.sidebar_collapsed && window.viewport_size().width < px(1080.);
    let spacing = if narrow { 14. } else { 24. };
    let cpu: Vec<_> = shell.history.cpu.iter().copied().collect();
    let mem: Vec<_> = shell.history.mem.iter().copied().collect();
    let net: Vec<_> = shell.history.net_rx_kib.iter().copied().collect();
    let net_max = net.iter().copied().fold(1_f32, f32::max);

    let header = h_flex()
        .w_full()
        .items_end()
        .border_b_1()
        .border_color(p.hairline)
        .child(
            v_flex()
                .min_w_0()
                .flex_1()
                .gap(px(5.))
                .pb(px(17.))
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(26.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(shell.distro.pretty_name.clone()),
                        )
                        .child(tag(
                            shell.distro.desktop.clone(),
                            p.bg_selected,
                            p.text_secondary,
                        ))
                        .child(tag(
                            shell.distro.session.label(),
                            p.bg_selected,
                            p.text_secondary,
                        ))
                        .when_some(shell.distro.desktop_shell.clone(), |el, ds| {
                            el.child(tag(ds, p.bg_selected, p.text_secondary))
                        }),
                )
                .child(
                    div()
                        .text_size(rems(0.84))
                        .text_color(p.text_secondary)
                        .truncate()
                        .child(format!(
                            "Kernel {}   ·   Uptime {}",
                            shell.distro.kernel,
                            format_duration(snap.uptime_secs)
                        )),
                ),
        )
        .child(
            svg()
                .data(include_bytes!("../../../../assets/horizon.svg"))
                .w(px(if narrow { 270. } else { 424. }))
                .h(px(if narrow { 57. } else { 90. }))
                .flex_shrink_0()
                .text_color(p.accent.opacity(0.8)),
        );

    let metric = |icon, label: &'static str, value: String, detail: String, chart: Div, color| {
        v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(6.))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(7.))
                    .text_color(p.text_secondary)
                    .text_sm()
                    .child(Icon::new(icon).size(px(16.)).text_color(color))
                    .child(label),
            )
            .child(
                div()
                    .text_size(px(if narrow { 21. } else { 25. }))
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(value),
            )
            .child(chart)
            .child(
                div()
                    .text_size(rems(0.8))
                    .text_color(p.text_muted)
                    .truncate()
                    .child(detail),
            )
    };
    let telemetry = h_flex()
        .w_full()
        .gap(px(spacing))
        .pb(px(21.))
        .border_b_1()
        .border_color(p.hairline)
        .child(metric(
            IconName::Cpu,
            "Processor",
            format!("{:.1}%", snap.cpu_usage),
            format!(
                "{} cores  ·  Load {:.2}",
                snap.per_core_usage.len(),
                snap.load_avg.0
            ),
            sparkline(&cpu, 100., p.accent, 44.),
            p.accent,
        ))
        .child(metric(
            IconName::MemoryStick,
            "Memory",
            format!("{:.0}%", snap.memory_percent()),
            format!(
                "{} of {}",
                format_bytes(snap.memory_used),
                format_bytes(snap.memory_total)
            ),
            sparkline(&mem, 100., p.info, 44.),
            p.info,
        ))
        .child(metric(
            IconName::ArrowDown,
            "Download",
            format_bytes_rate(snap.net_rx_bytes_per_sec),
            format!("Upload  {}", format_bytes_rate(snap.net_tx_bytes_per_sec)),
            sparkline(&net, net_max, p.network, 44.),
            p.network,
        ));

    let duplicates = report.duplicates.len();
    let reclaim: u64 = report.duplicates.iter().map(|d| d.reclaimable_bytes).sum();
    let pending = shell.pending_updates.len();
    let software = v_flex()
        .w_full()
        .child(section_heading("Software", p))
        .child(
            row(Icon::new(IconName::Inbox), "AppImages",
                format!("{} integrated  ·  {} in inbox  ·  {}",
                    report.managed_count, report.inbox_count, format_bytes(report.total_bytes)), p)
                .child(veyra_btn_sm("ov-go-ai", "Manage", None, BtnTone::Subtle, p)
                    .on_click(cx.listener(|this, _, _, cx| this.navigate(NavSection::AppImages, cx)))),
        )
        .when(duplicates > 0, |col| {
            col.child(
                row(Icon::new(IconName::Copy).text_color(p.warning), "Duplicate AppImages",
                    format!("{} reclaimable", format_bytes(reclaim)), p)
                    .child(veyra_btn_sm("ov-clean-dups", "Clean up", None, BtnTone::Subtle, p)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.request_confirm(ConfirmDialog {
                                title: "Clean duplicate AppImage copies?".into(),
                                message: format!(
                                    "Older versions across {duplicates} duplicate groups will be deleted while keeping the newest managed copy."
                                ),
                                detail: Some(format!("Reclaims {} of disk space", format_bytes(reclaim))),
                                confirm_label: "Clean old copies".into(),
                                action: ConfirmAction::CleanDuplicateAppImages,
                            }, cx);
                        }))),
            )
        })
        .child(
            row(Icon::new(IconName::RefreshCw), "Packages & updates",
                if shell.packages_loading {
                    "Indexing packages…".into()
                } else {
                    let state = if shell.checking_updates {
                        "Checking…".to_string()
                    } else if pending > 0 {
                        format!("{pending} pending")
                    } else if shell.updates_checked {
                        "Up to date".into()
                    } else {
                        "Not checked".into()
                    };
                    format!("{} packages  ·  {} apps  ·  {state}", shell.packages.packages.len(), shell.packages.gui_app_count)
                }, p)
                .child(veyra_btn_sm("ov-go-upd", "Updates", None, BtnTone::Subtle, p)
                    .on_click(cx.listener(|this, _, _, cx| this.navigate(NavSection::Updates, cx)))),
        );

    let storage = v_flex()
        .w_full()
        .child(section_heading("Storage", p))
        .children(snap.disks.iter().take(4).map(|disk| {
            let pct = disk.usage_percent();
            let color = if pct > 88. {
                p.danger
            } else if pct > 74. {
                p.warning
            } else {
                p.accent
            };
            v_flex()
                .w_full()
                .py(px(8.))
                .gap(px(7.))
                .child(
                    h_flex()
                        .w_full()
                        .gap(px(8.))
                        .items_center()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .truncate()
                                .child(disk.mount_point.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(disk.fs_type.clone()),
                        )
                        .child(
                            div()
                                .text_size(rems(0.8))
                                .text_color(p.text_secondary)
                                .child(format!(
                                    "{} free of {}  ·  {:.0}%",
                                    format_bytes(disk.available_bytes),
                                    format_bytes(disk.total_bytes),
                                    pct
                                )),
                        ),
                )
                .child(hairline_bar(pct, color, p, 5.))
        }));

    let wifi = shell.network.wifi_enabled;
    let bt = shell.bluetooth.powered;
    let audio = &shell.devices.audio;
    let battery = &shell.devices.battery;
    let controls = v_flex()
        .w(relative(if narrow { 0.37 } else { 0.33 }))
        .flex_shrink_0()
        .child(section_heading("Quick controls", p))
        .child(
            row(
                Icon::empty().data(include_bytes!("../../../../assets/icons/wifi.svg")),
                "Wi-Fi",
                shell
                    .network
                    .active_ssid
                    .clone()
                    .unwrap_or_else(|| if wifi { "Enabled" } else { "Off" }.into()),
                p,
            )
            .child(
                veyra_toggle("qc-wifi", wifi, p)
                    .aria_label("Wi-Fi")
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_wifi(cx))),
            ),
        )
        .child(
            row(
                Icon::empty().data(include_bytes!("../../../../assets/icons/bluetooth.svg")),
                "Bluetooth",
                if bt {
                    let count = shell
                        .bluetooth
                        .devices
                        .iter()
                        .filter(|d| d.connected)
                        .count();
                    if count == 0 {
                        "No devices connected".into()
                    } else {
                        format!("{count} connected")
                    }
                } else {
                    "Off".into()
                },
                p,
            )
            .child(
                veyra_toggle("qc-bt", bt, p)
                    .aria_label("Bluetooth")
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_bluetooth(cx))),
            ),
        )
        .child(
            row(
                Icon::empty().data(include_bytes!("../../../../assets/icons/volume.svg")),
                "Audio output",
                if !audio.available {
                    "Unavailable".into()
                } else if audio.muted {
                    "Muted".into()
                } else {
                    format!("{}% volume", audio.volume_percent)
                },
                p,
            )
            .child(
                veyra_toggle("qc-audio", audio.available && !audio.muted, p)
                    .aria_label("Audio output")
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_audio_mute(cx))),
            ),
        )
        .child(
            row(
                Icon::new(if p.is_dark {
                    IconName::Moon
                } else {
                    IconName::Sun
                }),
                "Dark mode",
                if p.is_dark { "Obsidian" } else { "Paper" }.into(),
                p,
            )
            .child(
                veyra_toggle("qc-theme", p.is_dark, p)
                    .aria_label("Dark mode")
                    .on_click(
                        cx.listener(|this, _, window, cx| this.toggle_dark_light(window, cx)),
                    ),
            ),
        )
        .when(battery.present, |col| {
            col.child(
                row(
                    Icon::new(IconName::Battery),
                    "Battery",
                    format!(
                        "{}{}",
                        battery.status,
                        battery
                            .power_watts
                            .map(|w| format!("  ·  {w:.1} W"))
                            .unwrap_or_default()
                    ),
                    p,
                )
                .child(div().text_sm().child(format!("{}%", battery.percentage))),
            )
        })
        .when(!battery.present, |col| {
            col.child(
                row(
                    Icon::new(IconName::Cpu),
                    "Processes",
                    snap.cpu_brand.clone(),
                    p,
                )
                .child(div().text_sm().child(snap.total_processes.to_string())),
            )
        });

    v_flex()
        .w_full()
        .max_w(px(1080.))
        .gap(px(20.))
        .child(header)
        .child(
            h_flex().w_full().gap(px(10.)).children(
                [
                    (NavSection::Discover, "Find apps", "Search software"),
                    (NavSection::Appearance, "Personalize", "Wallpaper & themes"),
                    (NavSection::Health, "Check health", "Review issues"),
                    (NavSection::Backups, "Back up", "Settings & fonts"),
                ]
                .into_iter()
                .map(|(section, label, detail)| {
                    v_flex()
                        .id(SharedString::from(format!("quick-{label}")))
                        .role(Role::Button)
                        .aria_label(label)
                        .flex_1()
                        .min_w_0()
                        .gap(px(5.))
                        .p(px(12.))
                        .rounded(px(10.))
                        .bg(p.bg_surface)
                        .border_1()
                        .border_color(p.hairline)
                        .cursor_pointer()
                        .hover(|el| el.bg(p.accent_wash).border_color(p.accent))
                        .on_click(cx.listener(move |s, _, _, cx| s.navigate(section, cx)))
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(7.))
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(Icon::new(section.icon()).size(px(16.)).text_color(p.accent))
                                .child(label),
                        )
                        .when(!narrow, |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .truncate()
                                    .child(detail),
                            )
                        })
                }),
            ),
        )
        .child(telemetry)
        .child(
            h_flex()
                .w_full()
                .items_start()
                .gap(px(spacing * 1.65))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(20.))
                        .child(software)
                        .when(!snap.disks.is_empty(), |col| col.child(storage)),
                )
                .child(controls),
        )
}

fn row(icon: Icon, title: &'static str, detail: String, p: &VeyraPalette) -> Div {
    h_flex()
        .w_full()
        .items_center()
        .gap(px(12.))
        .py(px(10.))
        .border_b_1()
        .border_color(p.hairline)
        .child(div().text_color(p.text_secondary).child(icon.size(px(17.))))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(1.))
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title))
                .child(
                    div()
                        .text_size(rems(0.8))
                        .text_color(p.text_muted)
                        .truncate()
                        .child(detail),
                ),
        )
}
