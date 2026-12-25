use crate::shell::VeyraShell;
use crate::widgets::{card, empty_state, pill, progress_bar};
use gpui_kit::component::button::Button;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_connectivity(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let pad = shell.config.appearance.density.card_padding();
    let gap = shell.config.appearance.density.section_gap();
    let mono = SharedString::from(shell.resolved_mono_font.clone());

    h_flex()
        .w_full()
        .gap(px(gap))
        .items_start()
        // NetworkManager column
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(gap))
                .child(
                    card(p, pad).child(
                        v_flex()
                            .gap(px(12.0))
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
                                                    .child("Wi-Fi & NetworkManager"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.text_muted)
                                                    .child(
                                                        shell
                                                            .network
                                                            .active_ssid
                                                            .clone()
                                                            .map(|s| format!("Connected to {s}"))
                                                            .unwrap_or_else(|| "Not connected to Wi-Fi".into()),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .gap(px(8.0))
                                            .items_center()
                                            .child(
                                                Button::new("net-refresh")
                                                    .xsmall()
                                                    .outline()
                                                    .icon(IconName::RefreshCw)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.reload_connectivity(cx);
                                                    })),
                                            )
                                            .child(
                                                Switch::new("net-wifi-sw")
                                                    .checked(shell.network.wifi_enabled)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.toggle_wifi(cx);
                                                    })),
                                            ),
                                    ),
                            )
                            // Interfaces
                            .child({
                                let mut ifaces = v_flex().gap(px(6.0));
                                for iface in &shell.network.interfaces {
                                    let active = iface.state.contains("connected")
                                        && !iface.state.contains("dis");
                                    ifaces = ifaces.child(
                                        h_flex()
                                            .p(px(8.0))
                                            .rounded(px(7.0))
                                            .bg(p.surface_elevated)
                                            .justify_between()
                                            .items_center()
                                            .child(
                                                v_flex()
                                                    .child(
                                                        h_flex()
                                                            .gap(px(6.0))
                                                            .items_center()
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .font_family(mono.clone())
                                                                    .text_color(p.text_primary)
                                                                    .child(iface.device.clone()),
                                                            )
                                                            .child(pill(
                                                                iface.kind.clone(),
                                                                p.surface_active,
                                                                p.text_muted,
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_family(mono.clone())
                                                            .text_color(p.text_muted)
                                                            .child(if iface.ip4.is_empty() {
                                                                iface.state.clone()
                                                            } else {
                                                                format!("{} · {}", iface.connection, iface.ip4)
                                                            }),
                                                    ),
                                            )
                                            .child(pill(
                                                if active { "Up" } else { "Down" },
                                                if active { p.success_soft } else { p.surface_active },
                                                if active { p.success } else { p.text_muted },
                                            )),
                                    );
                                }
                                ifaces
                            })
                            // Nearby Wi-Fi networks
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text_muted)
                                    .child("NEARBY WI-FI NETWORKS"),
                            )
                            .child(if shell.network.wifi_networks.is_empty() {
                                empty_state(
                                    IconName::Network,
                                    "No Wi-Fi networks visible",
                                    "Turn Wi-Fi on or click refresh to query NetworkManager.",
                                    p,
                                )
                            } else {
                                let mut list = v_flex().gap(px(4.0));
                                for net in shell.network.wifi_networks.iter().take(12) {
                                    let ssid = net.ssid.clone();
                                    list = list.child(
                                        h_flex()
                                            .px(px(8.0))
                                            .py(px(6.0))
                                            .rounded(px(6.0))
                                            .justify_between()
                                            .items_center()
                                            .hover(|s| s.bg(p.surface_hover))
                                            .child(
                                                v_flex()
                                                    .gap(px(2.0))
                                                    .child(
                                                        h_flex()
                                                            .gap(px(6.0))
                                                            .items_center()
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(p.text_primary)
                                                                    .child(net.ssid.clone()),
                                                            )
                                                            .when(net.in_use, |el| {
                                                                el.child(pill("Active", p.success_soft, p.success))
                                                            }),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(p.text_muted)
                                                            .child(format!("{} · {}%", net.security, net.signal)),
                                                    ),
                                            )
                                            .child(
                                                h_flex()
                                                    .gap(px(8.0))
                                                    .items_center()
                                                    .child(div().w(px(54.0)).child(progress_bar(
                                                        net.signal as f32,
                                                        p.accent,
                                                        p,
                                                        5.0,
                                                    )))
                                                    .when(!net.in_use, |el| {
                                                        el.child(
                                                            Button::new(SharedString::from(format!(
                                                                "wifi-conn-{}",
                                                                net.ssid
                                                            )))
                                                            .xsmall()
                                                            .outline()
                                                            .label("Connect")
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                this.connect_wifi(ssid.clone(), cx);
                                                            })),
                                                        )
                                                    }),
                                            ),
                                    );
                                }
                                list
                            }),
                    ),
                )
                // Open listening ports
                .when(!shell.network.listening_ports.is_empty(), |el| {
                    let mut box_el = v_flex().gap(px(3.0));
                    for line in shell.network.listening_ports.iter().take(12) {
                        box_el = box_el.child(
                            div()
                                .text_xs()
                                .font_family(mono.clone())
                                .text_color(p.text_secondary)
                                .truncate()
                                .child(line.clone()),
                        );
                    }
                    el.child(
                        card(p, pad).child(
                            v_flex()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text_muted)
                                        .child("OPEN LISTENING SOCKETS (ss)"),
                                )
                                .child(box_el),
                        ),
                    )
                }),
        )
        // Bluetooth column
        .child(
            card(p, pad).w(px(370.0)).flex_shrink_0().child(
                v_flex()
                    .gap(px(12.0))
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
                                            .child("Bluetooth (BlueZ)"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(if !shell.bluetooth.available {
                                                "No controller detected"
                                            } else if shell.bluetooth.powered {
                                                "Adapter powered on"
                                            } else {
                                                "Adapter powered off"
                                            }),
                                    ),
                            )
                            .child(
                                Switch::new("bt-power-sw")
                                    .checked(shell.bluetooth.powered)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_bluetooth(cx);
                                    })),
                            ),
                    )
                    .child(if shell.bluetooth.devices.is_empty() {
                        empty_state(
                            IconName::Globe,
                            "No paired Bluetooth devices",
                            "Pair devices with bluetoothctl or your desktop tray to control them here.",
                            p,
                        )
                    } else {
                        let mut list = v_flex().gap(px(4.0));
                        for dev in &shell.bluetooth.devices {
                            let mac = dev.mac.clone();
                            let connected = dev.connected;
                            list = list.child(
                                h_flex()
                                    .px(px(8.0))
                                    .py(px(7.0))
                                    .rounded(px(7.0))
                                    .bg(if connected {
                                        p.surface_elevated
                                    } else {
                                        hsla(0., 0., 0., 0.)
                                    })
                                    .justify_between()
                                    .items_center()
                                    .hover(|s| s.bg(p.surface_hover))
                                    .child(
                                        v_flex()
                                            .gap(px(2.0))
                                            .child(
                                                h_flex()
                                                    .gap(px(6.0))
                                                    .items_center()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(p.text_primary)
                                                            .child(dev.name.clone()),
                                                    )
                                                    .when_some(dev.battery_percent, |el, bat| {
                                                        el.child(pill(
                                                            format!("{bat}%"),
                                                            p.success_soft,
                                                            p.success,
                                                        ))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_family(mono.clone())
                                                    .text_color(p.text_muted)
                                                    .child(dev.mac.clone()),
                                            ),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("bt-{}", dev.mac)))
                                            .xsmall()
                                            .outline()
                                            .label(if connected { "Disconnect" } else { "Connect" })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_bluetooth_device(mac.clone(), !connected, cx);
                                            })),
                                    ),
                            );
                        }
                        list
                    }),
            ),
        )
}
