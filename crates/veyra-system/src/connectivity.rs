use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use veyra_core::run_capture;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiNetwork {
    pub ssid: String,
    pub signal: u8,
    pub security: String,
    pub in_use: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInterface {
    pub device: String,
    pub kind: String,
    pub state: String,
    pub connection: String,
    pub ip4: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkSnapshot {
    pub available: bool,
    pub wifi_enabled: bool,
    pub active_ssid: Option<String>,
    pub interfaces: Vec<NetworkInterface>,
    pub wifi_networks: Vec<WifiNetwork>,
    pub listening_ports: Vec<String>,
}

pub fn load_network_snapshot() -> NetworkSnapshot {
    let mut snap = NetworkSnapshot::default();

    let Ok(radio) = run_capture("nmcli", &["radio", "wifi"]) else {
        return snap;
    };
    snap.available = radio.success();
    snap.wifi_enabled = radio.stdout.trim().eq_ignore_ascii_case("enabled");

    if let Ok(devs) = run_capture("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "dev"])
        && devs.success()
    {
        for line in devs.stdout.lines() {
            let cols: Vec<&str> = line.split(':').collect();
            if cols.len() < 4 || cols[1] == "loopback" {
                continue;
            }
            let dev_name = cols[0].to_string();
            let ip4 = run_capture(
                "nmcli",
                &["-g", "IP4.ADDRESS", "dev", "show", &dev_name],
            )
            .ok()
            .map(|o| o.stdout.lines().next().unwrap_or("").trim().to_string())
            .unwrap_or_default();

            snap.interfaces.push(NetworkInterface {
                device: dev_name,
                kind: cols[1].to_string(),
                state: cols[2].to_string(),
                connection: cols[3].to_string(),
                ip4,
            });
        }
    }

    if snap.wifi_enabled
        && let Ok(wifi) = run_capture(
            "nmcli",
            &[
                "-t",
                "-f",
                "IN-USE,SSID,SIGNAL,SECURITY",
                "dev",
                "wifi",
                "list",
                "--rescan",
                "no",
            ],
        )
        && wifi.success()
    {
        let mut seen = std::collections::HashSet::new();
        for line in wifi.stdout.lines() {
            let cols: Vec<&str> = line.split(':').collect();
            if cols.len() < 4 {
                continue;
            }
            let ssid = cols[1].trim().to_string();
            if ssid.is_empty() || !seen.insert(ssid.clone()) {
                continue;
            }
            let in_use = cols[0].trim() == "*";
            if in_use {
                snap.active_ssid = Some(ssid.clone());
            }
            snap.wifi_networks.push(WifiNetwork {
                ssid,
                signal: cols[2].trim().parse().unwrap_or(0),
                security: if cols[3].trim().is_empty() {
                    "Open".to_string()
                } else {
                    cols[3].trim().to_string()
                },
                in_use,
            });
        }
        snap.wifi_networks.sort_by(|a, b| {
            b.in_use
                .cmp(&a.in_use)
                .then_with(|| b.signal.cmp(&a.signal))
        });
    }

    if let Ok(ss) = run_capture("ss", &["-tuln"])
        && ss.success()
    {
        snap.listening_ports = ss
            .stdout
            .lines()
            .skip(1)
            .take(18)
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join("  "))
            .collect();
    }

    snap
}

pub fn wifi_set_enabled(enabled: bool) -> Result<()> {
    let arg = if enabled { "on" } else { "off" };
    let out = run_capture("nmcli", &["radio", "wifi", arg])?;
    if !out.success() {
        bail!("failed to toggle Wi-Fi: {}", out.stderr.trim());
    }
    Ok(())
}

pub fn wifi_connect(ssid: &str) -> Result<()> {
    let out = run_capture("nmcli", &["dev", "wifi", "connect", ssid])?;
    if !out.success() {
        bail!("failed to connect to {ssid}: {}", out.stderr.trim());
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BluetoothDevice {
    pub mac: String,
    pub name: String,
    pub connected: bool,
    pub battery_percent: Option<u8>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BluetoothSnapshot {
    pub available: bool,
    pub powered: bool,
    pub devices: Vec<BluetoothDevice>,
}

pub fn load_bluetooth_snapshot() -> BluetoothSnapshot {
    let mut snap = BluetoothSnapshot::default();
    let Ok(show) = run_capture("bluetoothctl", &["show"]) else {
        return snap;
    };
    if !show.success() || show.stdout.contains("No default controller") {
        return snap;
    }
    snap.available = true;
    snap.powered = show
        .stdout
        .lines()
        .any(|l| l.trim().starts_with("Powered:") && l.contains("yes"));

    let connected_macs: std::collections::HashSet<String> =
        run_capture("bluetoothctl", &["devices", "Connected"])
            .ok()
            .map(|o| {
                o.stdout
                    .lines()
                    .filter_map(|l| l.split_whitespace().nth(1).map(String::from))
                    .collect()
            })
            .unwrap_or_default();

    if let Ok(devs) = run_capture("bluetoothctl", &["devices"]) {
        for line in devs.stdout.lines() {
            let mut parts = line.splitn(3, ' ');
            if parts.next() != Some("Device") {
                continue;
            }
            let Some(mac) = parts.next() else { continue };
            let name = parts.next().unwrap_or(mac).trim().to_string();
            let connected = connected_macs.contains(mac);

            let battery_percent = if connected {
                run_capture("bluetoothctl", &["info", mac])
                    .ok()
                    .and_then(|o| {
                        o.stdout.lines().find_map(|l| {
                            if l.contains("Battery Percentage:") {
                                l.split('(')
                                    .nth(1)
                                    .and_then(|s| s.split(')').next())
                                    .and_then(|n| n.trim().parse::<u8>().ok())
                            } else {
                                None
                            }
                        })
                    })
            } else {
                None
            };

            snap.devices.push(BluetoothDevice {
                mac: mac.to_string(),
                name,
                connected,
                battery_percent,
            });
        }
    }

    snap.devices.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then_with(|| a.name.cmp(&b.name))
    });
    snap
}

pub fn bluetooth_set_power(on: bool) -> Result<()> {
    let arg = if on { "on" } else { "off" };
    let out = run_capture("bluetoothctl", &["power", arg])?;
    if !out.success() {
        bail!("failed to toggle Bluetooth: {}", out.stderr.trim());
    }
    Ok(())
}

pub fn bluetooth_connect(mac: &str) -> Result<()> {
    let out = run_capture("bluetoothctl", &["connect", mac])?;
    if !out.success() {
        bail!("Bluetooth connect failed: {}", out.stderr.trim());
    }
    Ok(())
}

pub fn bluetooth_disconnect(mac: &str) -> Result<()> {
    let out = run_capture("bluetoothctl", &["disconnect", mac])?;
    if !out.success() {
        bail!("Bluetooth disconnect failed: {}", out.stderr.trim());
    }
    Ok(())
}
