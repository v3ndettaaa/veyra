use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use veyra_core::run_capture;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioSink {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AudioSnapshot {
    pub available: bool,
    pub volume_percent: u8,
    pub muted: bool,
    pub mic_muted: bool,
    pub sinks: Vec<AudioSink>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayOutput {
    pub name: String,
    pub resolution: String,
    pub refresh_hz: String,
    pub scale: String,
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerProfile {
    PowerSaver,
    Balanced,
    Performance,
}

impl PowerProfile {
    pub const ALL: [Self; 3] = [Self::PowerSaver, Self::Balanced, Self::Performance];

    pub fn label(self) -> &'static str {
        match self {
            Self::PowerSaver => "Power Saver",
            Self::Balanced => "Balanced",
            Self::Performance => "Performance",
        }
    }

    pub fn cli_name(self) -> &'static str {
        match self {
            Self::PowerSaver => "power-saver",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BatterySnapshot {
    pub present: bool,
    pub percentage: u8,
    pub status: String,
    pub health_percent: Option<f32>,
    pub power_watts: Option<f32>,
    pub cycle_count: Option<u32>,
    pub model: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DevicesSnapshot {
    pub audio: AudioSnapshot,
    pub brightness_percent: Option<u8>,
    pub displays: Vec<DisplayOutput>,
    pub battery: BatterySnapshot,
    pub power_profile: Option<PowerProfile>,
}

pub fn load_devices_snapshot() -> DevicesSnapshot {
    DevicesSnapshot {
        audio: load_audio_snapshot(),
        brightness_percent: read_brightness_percent(),
        displays: load_displays(),
        battery: read_battery_snapshot(),
        power_profile: read_power_profile(),
    }
}

fn load_audio_snapshot() -> AudioSnapshot {
    let mut snap = AudioSnapshot::default();
    if let Ok(out) = run_capture("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"])
        && out.success()
    {
        snap.available = true;
        snap.muted = out.stdout.contains("[MUTED]");
        if let Some(val_str) = out.stdout.split_whitespace().nth(1)
            && let Ok(v) = val_str.parse::<f32>()
        {
            snap.volume_percent = (v * 100.0).round().clamp(0.0, 150.0) as u8;
        }
    }
    if let Ok(mic) = run_capture("wpctl", &["get-volume", "@DEFAULT_AUDIO_SOURCE@"])
        && mic.success()
    {
        snap.mic_muted = mic.stdout.contains("[MUTED]");
    }

    if let Ok(pactl) = run_capture("pactl", &["list", "short", "sinks"])
        && pactl.success()
    {
        let default_sink = run_capture("pactl", &["get-default-sink"])
            .ok()
            .map(|o| o.stdout.trim().to_string())
            .unwrap_or_default();
        for line in pactl.stdout.lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() >= 2 {
                let sink_name = cols[1].trim().to_string();
                snap.sinks.push(AudioSink {
                    id: sink_name.clone(),
                    is_default: sink_name == default_sink,
                    name: prettify_sink_name(&sink_name),
                });
            }
        }
    }

    snap
}

fn prettify_sink_name(raw: &str) -> String {
    raw.trim_start_matches("alsa_output.")
        .trim_start_matches("bluez_output.")
        .replace(['.', '_', '-'], " ")
        .split_whitespace()
        .take(5)
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn set_volume_percent(pct: u8) -> Result<()> {
    let clamped = pct.min(100);
    let arg = format!("{clamped}%");
    let out = run_capture("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &arg])?;
    if !out.success() {
        bail!("wpctl set-volume failed: {}", out.stderr.trim());
    }
    Ok(())
}

pub fn toggle_volume_mute() -> Result<()> {
    let out = run_capture("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])?;
    if !out.success() {
        bail!("wpctl mute toggle failed");
    }
    Ok(())
}

pub fn toggle_mic_mute() -> Result<()> {
    let out = run_capture("wpctl", &["set-mute", "@DEFAULT_AUDIO_SOURCE@", "toggle"])?;
    if !out.success() {
        bail!("wpctl mic mute toggle failed");
    }
    Ok(())
}

pub fn set_default_audio_sink(sink_id: &str) -> Result<()> {
    let out = run_capture("pactl", &["set-default-sink", sink_id])?;
    if !out.success() {
        bail!("pactl set-default-sink failed: {}", out.stderr.trim());
    }
    Ok(())
}

fn read_brightness_percent() -> Option<u8> {
    if let Ok(out) = run_capture("brightnessctl", &["-m"])
        && out.success()
    {
        // Format: device,class,current,percent%,max
        let cols: Vec<&str> = out.stdout.trim().split(',').collect();
        if let Some(pct_str) = cols.get(3) {
            return pct_str.trim_end_matches('%').parse::<u8>().ok();
        }
    }
    None
}

pub fn set_brightness_percent(pct: u8) -> Result<()> {
    let arg = format!("{}%", pct.clamp(5, 100));
    let out = run_capture("brightnessctl", &["set", &arg])?;
    if !out.success() {
        bail!("brightnessctl failed: {}", out.stderr.trim());
    }
    Ok(())
}

fn load_displays() -> Vec<DisplayOutput> {
    if let Ok(out) = run_capture("hyprctl", &["monitors", "-j"])
        && out.success()
        && let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&out.stdout)
    {
        return arr
            .into_iter()
            .map(|m| DisplayOutput {
                name: m["name"].as_str().unwrap_or("Display").to_string(),
                resolution: format!(
                    "{}×{}",
                    m["width"].as_u64().unwrap_or(0),
                    m["height"].as_u64().unwrap_or(0)
                ),
                refresh_hz: format!("{:.1} Hz", m["refreshRate"].as_f64().unwrap_or(60.0)),
                scale: format!("{:.2}x", m["scale"].as_f64().unwrap_or(1.0)),
                description: m["description"].as_str().unwrap_or("").to_string(),
            })
            .collect();
    }

    if let Ok(out) = run_capture("xrandr", &["--current"])
        && out.success()
    {
        let mut list = Vec::new();
        for line in out.stdout.lines() {
            if line.contains(" connected") {
                let parts: Vec<&str> = line.split_whitespace().collect();
                let name = parts.first().copied().unwrap_or("Display").to_string();
                let res = parts
                    .iter()
                    .find(|p| p.contains('x') && p.contains('+'))
                    .and_then(|p| p.split('+').next())
                    .unwrap_or("Active")
                    .to_string();
                list.push(DisplayOutput {
                    name,
                    resolution: res,
                    refresh_hz: "Auto".to_string(),
                    scale: "1.0x".to_string(),
                    description: "X11 Output".to_string(),
                });
            }
        }
        return list;
    }
    Vec::new()
}

pub(crate) fn read_battery_snapshot() -> BatterySnapshot {
    let ps = Path::new("/sys/class/power_supply");
    let Ok(entries) = fs::read_dir(ps) else {
        return BatterySnapshot::default();
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("BAT") {
            continue;
        }
        let dir = entry.path();
        let read_str = |f: &str| {
            fs::read_to_string(dir.join(f))
                .ok()
                .map(|s| s.trim().to_string())
        };
        let read_f32 = |f: &str| read_str(f).and_then(|s| s.parse::<f32>().ok());

        let percentage = read_f32("capacity").unwrap_or(0.0).clamp(0.0, 100.0) as u8;
        let status = read_str("status").unwrap_or_else(|| "Unknown".to_string());
        let model = read_str("model_name").unwrap_or(name);
        let cycle_count = read_str("cycle_count").and_then(|s| s.parse::<u32>().ok());

        let health_percent = match (
            read_f32("energy_full").or_else(|| read_f32("charge_full")),
            read_f32("energy_full_design").or_else(|| read_f32("charge_full_design")),
        ) {
            (Some(full), Some(design)) if design > 0.0 => Some((full / design * 100.0).min(100.0)),
            _ => None,
        };

        let power_watts = read_f32("power_now")
            .map(|uw| uw / 1_000_000.0)
            .or_else(|| {
                match (read_f32("current_now"), read_f32("voltage_now")) {
                    (Some(ua), Some(uv)) => Some((ua * uv) / 1_000_000_000_000.0),
                    _ => None,
                }
            });

        return BatterySnapshot {
            present: true,
            percentage,
            status,
            health_percent,
            power_watts,
            cycle_count,
            model,
        };
    }
    BatterySnapshot::default()
}

fn read_power_profile() -> Option<PowerProfile> {
    let out = run_capture("powerprofilesctl", &["get"]).ok()?;
    if !out.success() {
        return None;
    }
    match out.stdout.trim() {
        "power-saver" => Some(PowerProfile::PowerSaver),
        "balanced" => Some(PowerProfile::Balanced),
        "performance" => Some(PowerProfile::Performance),
        _ => None,
    }
}

pub fn set_power_profile(profile: PowerProfile) -> Result<()> {
    let out = run_capture("powerprofilesctl", &["set", profile.cli_name()])?;
    if !out.success() {
        bail!("powerprofilesctl failed: {}", out.stderr.trim());
    }
    Ok(())
}
