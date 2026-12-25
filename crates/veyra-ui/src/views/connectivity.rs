use crate::shell::VeyraShell;
use crate::widgets::{
    BtnTone, empty_state, hairline_bar, section_heading, status_dot, tag, veyra_btn_sm,
    veyra_icon_btn, veyra_toggle,
};
use gpui_kit::component::{IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_connectivity(shell: &VeyraShell, cx: &mut Context<VeyraShell>) -> impl IntoElement {
    let p = &shell.palette;
    let mono = SharedString::from(shell.resolved_mono_font.clone());

    v_flex()
        .w_full()
        .max_w(px(1020.0))
        .mx_auto()
        .gap(px(26.0))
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
                                .child("Connectivity"),
                        )
                        .child(
                            div()
                                .text_size(rems(0.82))
                                .text_color(p.text_muted)
                                .child("Network interfaces, Wi-Fi, open ports and Bluetooth devices"),
                        ),
                )
                .child(
                    veyra_icon_btn("net-refresh", IconName::RefreshCw, "Refresh connections", false, p).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.reload_connectivity(cx);
                        }),
                    ),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .gap(px(28.0))
                .items_start()
                // Left: Wi-Fi & NetworkManager
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(22.0))
                        .child(
                            h_flex()
                                .w_full()
                                .pb(px(12.0))
                                .border_b_1()
                                .border_color(p.hairline)
                                .justify_between()
                                .items_center()
                                .child(
                                    v_flex()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(p.text_primary)
                                                .child("Wi-Fi"),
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
                                                        .unwrap_or_else(|| "Not connected".into()),
                                                ),
                                        ),
                                )
                                .child(
                                    veyra_toggle("net-wifi-sw", shell.network.wifi_enabled, p)
                                        .aria_label("Wi-Fi")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_wifi(cx);
                                        })),
                                ),
                        )
                        // Interfaces
                        .child({
                            let mut col = v_flex().w_full().child(section_heading("Interfaces", p));
                            for iface in &shell.network.interfaces {
                                let active = iface.state.contains("connected")
                                    && !iface.state.contains("dis");
                                col = col.child(
                                    h_flex()
                                        .w_full()
                                        .px(px(6.0))
                                        .py(px(9.0))
                                        .rounded(px(6.0))
                                        .border_b_1()
                                        .border_color(p.hairline)
                                        .hover(|s| s.bg(p.bg_hover))
                                        .justify_between()
                                        .items_center()
                                        .gap(px(12.0))
                                        .child(
                                            h_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap(px(9.0))
                                                .items_center()
                                                .child(status_dot(if active {
                                                    p.success
                                                } else {
                                                    p.text_faint
                                                }))
                                                .child(
                                                    v_flex()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .child(
                                                            h_flex()
                                                                .gap(px(7.0))
                                                                .items_center()
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_weight(FontWeight::MEDIUM)
                                                                        .font_family(mono.clone())
                                                                        .text_color(p.text_primary)
                                                                        .truncate()
                                                                        .child(iface.device.clone()),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(p.text_muted)
                                                                        .flex_shrink_0()
                                                                        .child(iface.kind.clone()),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_family(mono.clone())
                                                                .text_color(p.text_muted)
                                                                .truncate()
                                                                .child(if iface.ip4.is_empty() {
                                                                    iface.state.clone()
                                                                } else {
                                                                    format!("{} · {}", iface.connection, iface.ip4)
                                                                }),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .text_xs()
                                                .text_color(if active {
                                                    p.success
                                                } else {
                                                    p.text_muted
                                                })
                                                .child(if active { "Up" } else { "Down" }),
                                        ),
                                );
                            }
                            col
                        })
                        // Nearby Wi-Fi
                        .child(
                            v_flex()
                                .w_full()
                                .child(section_heading("Nearby networks", p))
                                .child(if shell.network.wifi_networks.is_empty() {
                                    empty_state(
                                        "No Wi-Fi networks visible",
                                        "Enable Wi-Fi or refresh to query NetworkManager.",
                                        p,
                                    )
                                } else {
                                    let mut list = v_flex().w_full();
                                    for net in shell.network.wifi_networks.iter().take(10) {
                                        let ssid = net.ssid.clone();
                                        list = list.child(
                                            h_flex()
                                                .w_full()
                                                .px(px(6.0))
                                                .py(px(9.0))
                                                .rounded(px(6.0))
                                                .border_b_1()
                                                .border_color(p.hairline)
                                                .hover(|s| s.bg(p.bg_hover))
                                                .justify_between()
                                                .items_center()
                                                .child(
                                                    v_flex()
                                                        .gap(px(1.5))
                                                        .child(
                                                            h_flex()
                                                                .gap(px(7.0))
                                                                .items_center()
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_weight(FontWeight::MEDIUM)
                                                                        .text_color(p.text_primary)
                                                                        .child(net.ssid.clone()),
                                                                )
                                                                .when(net.in_use, |el| {
                                                                    el.child(tag("Active", p.accent_wash, p.accent))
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
                                                        .gap(px(10.0))
                                                        .items_center()
                                                        .child(div().w(px(52.0)).child(hairline_bar(
                                                            net.signal as f32,
                                                            p.accent,
                                                            p,
                                                            3.0,
                                                        )))
                                                        .when(!net.in_use, |el| {
                                                            el.child(
                                                                veyra_btn_sm(
                                                                    SharedString::from(format!("wifi-{}", net.ssid)),
                                                                    "Connect",
                                                                    None,
                                                                    BtnTone::Subtle,
                                                                    p,
                                                                )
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
                        )
                        // Listening ports
                        .when(!shell.network.listening_ports.is_empty(), |el| {
                            let mut box_el = v_flex().w_full().gap(px(3.0));
                            for line in shell.network.listening_ports.iter().take(10) {
                                box_el = box_el.child(
                                    div()
                                        .text_xs()
                                        .font_family(mono.clone())
                                        .text_color(p.text_muted)
                                        .truncate()
                                        .child(line.clone()),
                                );
                            }
                            el.child(
                                v_flex()
                                    .w_full()
                                    .gap(px(6.0))
                                    .child(section_heading("Listening sockets", p))
                                    .child(
                                        div()
                                            .p(px(10.0))
                                            .rounded(px(6.0))
                                            .bg(p.bg_input)
                                            .border_1()
                                            .border_color(p.hairline)
                                            .child(box_el),
                                    ),
                            )
                        }),
                )
                // Right: Bluetooth
                .child(
                    v_flex()
                        .w(relative(0.35))
                        .flex_shrink_0()
                        .gap(px(14.0))
                        .child(
                            h_flex()
                                .w_full()
                                .pb(px(12.0))
                                .border_b_1()
                                .border_color(p.hairline)
                                .justify_between()
                                .items_center()
                                .child(
                                    v_flex()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(p.text_primary)
                                                .child("Bluetooth"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(if !shell.bluetooth.available {
                                                    "No controller found"
                                                } else if shell.bluetooth.powered {
                                                    "Adapter on"
                                                } else {
                                                    "Adapter off"
                                                }),
                                        ),
                                )
                                .child(
                                    veyra_toggle("bt-power-sw", shell.bluetooth.powered, p)
                                        .aria_label("Bluetooth")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_bluetooth(cx);
                                        })),
                                ),
                        )
                        .child(if shell.bluetooth.devices.is_empty() {
                            empty_state(
                                "No paired devices",
                                "Paired BlueZ headphones, mice, and keyboards appear here.",
                                p,
                            )
                        } else {
                            let mut list = v_flex().w_full();
                            for dev in &shell.bluetooth.devices {
                                let mac = dev.mac.clone();
                                let connected = dev.connected;
                                list = list.child(
                                    h_flex()
                                        .w_full()
                                        .px(px(6.0))
                                        .py(px(10.0))
                                        .rounded(px(6.0))
                                        .border_b_1()
                                        .border_color(p.hairline)
                                        .hover(|s| s.bg(p.bg_hover))
                                        .justify_between()
                                        .gap(px(8.))
                                        .items_center()
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap(px(2.0))
                                                .child(
                                                    h_flex()
                                                        .gap(px(7.0))
                                                        .items_center()
                                                        .child(status_dot(if connected {
                                                            p.accent
                                                        } else {
                                                            p.text_faint
                                                        }))
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(p.text_primary)
                                                                .truncate()
                                                                .child(dev.name.clone()),
                                                        )
                                                        .when_some(dev.battery_percent, |el, bat| {
                                                            el.child(tag(
                                                                format!("{bat}%"),
                                                                p.accent_wash,
                                                                p.accent,
                                                            ))
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_family(mono.clone())
                                                        .text_color(p.text_muted)
                                                        .truncate()
                                                        .child(dev.mac.clone()),
                                                ),
                                        )
                                        .child(
                                            veyra_btn_sm(
                                                SharedString::from(format!("bt-{}", dev.mac)),
                                                if connected { "Disconnect" } else { "Connect" },
                                                None,
                                                BtnTone::Subtle,
                                                p,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_bluetooth_device(
                                                    mac.clone(),
                                                    !connected,
                                                    cx,
                                                );
                                            })),
                                        ),
                                );
                            }
                            list
                        }),
                ),
        )
}
