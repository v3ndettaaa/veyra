//! Live display topology. Never generate compositor configuration or restart a shell.
use crate::{
    hyprland::{self, Provider},
    probe::probe,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    env,
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    time::Duration,
};

pub const TIMEOUT: u64 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Backend {
    Hyprland,
    X11,
    Wayland,
}
impl Backend {
    pub fn name(self) -> &'static str {
        match self {
            Self::Hyprland => "Hyprland",
            Self::X11 => "X11 · RandR",
            Self::Wayland => "Wayland · wlroots",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mode {
    pub w: i32,
    pub h: i32,
    pub mhz: i32,
}
impl Mode {
    fn parse(size: &str, hz: &str) -> Option<Self> {
        let (w, h) = size.split_once('x')?;
        let mhz = (hz.trim_end_matches("Hz").parse::<f64>().ok()? * 1000.).round() as i32;
        let m = Self {
            w: w.parse().ok()?,
            h: h.parse().ok()?,
            mhz,
        };
        m.valid().then_some(m)
    }
    fn valid(self) -> bool {
        (1..=65536).contains(&self.w)
            && (1..=65536).contains(&self.h)
            && (0..=2000000).contains(&self.mhz)
    }
    pub fn size(self) -> String {
        format!("{} × {}", self.w, self.h)
    }
    pub fn hz(self) -> String {
        if self.mhz == 0 {
            return "Auto".into();
        }
        format!("{:.2} Hz", self.mhz as f64 / 1000.)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Output {
    pub name: String,
    pub model: String,
    pub mode: Mode,
    pub modes: Vec<Mode>,
    pub x: i32,
    pub y: i32,
    pub scale: f64,
    pub rotation: u8,
    pub locked: bool,
}
impl Output {
    pub fn size(&self) -> (i32, i32) {
        let dim = |v| (v as f64 / self.scale).round() as i32;
        let (w, h) = (dim(self.mode.w), dim(self.mode.h));
        if self.rotation % 2 == 1 {
            (h, w)
        } else {
            (w, h)
        }
    }
    pub fn scales(&self) -> Vec<f64> {
        let mut list: Vec<f64> = vec![1., 1.25, 1.5, 1.75, 2., 2.5, 3.];
        list.retain(|s| {
            (self.mode.w as f64 / s).fract() == 0. && (self.mode.h as f64 / s).fract() == 0.
        });
        if !list.contains(&self.scale) {
            list.push(self.scale)
        }
        list.sort_by(f64::total_cmp);
        list
    }
    fn overlaps(&self, other: &Self) -> bool {
        let (w, h) = self.size();
        let (a, b) = other.size();
        self.x < other.x + a && self.x + w > other.x && self.y < other.y + b && self.y + h > other.y
    }
    fn same(&self, b: &Self) -> bool {
        self.name == b.name
            && self.locked == b.locked
            && self.model == b.model
            && self.mode.w == b.mode.w
            && self.mode.h == b.mode.h
            && self.mode.mhz.abs_diff(b.mode.mhz) < 100
            && self.rotation == b.rotation
            && (self.scale - b.scale).abs() < 0.001
            && self.x == b.x
            && self.y == b.y
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub backend: Backend,
    pub screens: Vec<Output>,
}
impl Layout {
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        let mut x = i32::MAX;
        let mut y = i32::MAX;
        let mut r = i32::MIN;
        let mut b = i32::MIN;
        for o in &self.screens {
            let (w, h) = o.size();
            x = x.min(o.x);
            y = y.min(o.y);
            r = r.max(o.x + w);
            b = b.max(o.y + h);
        }
        (x, y, r - x, b - y)
    }
    pub fn align(&mut self, vertical: bool) {
        let mut ordered: Vec<_> = self.screens.iter_mut().collect();
        ordered.sort_by_key(|o| if vertical { (o.y, o.x) } else { (o.x, o.y) });
        let mut offset = 0;
        for o in ordered {
            let (w, h) = o.size();
            if vertical {
                (o.x, o.y) = (0, offset);
                offset += h;
            } else {
                (o.x, o.y) = (offset, 0);
                offset += w;
            }
        }
    }
    // Keep adjacent edges touching when a resolution, scale or rotation changes.
    pub fn resize(&mut self, i: usize, old: (i32, i32)) {
        let o = &self.screens[i];
        let (x, y) = (o.x, o.y);
        let (w, h) = o.size();
        if old == (w, h) {
            return;
        }
        let vertical = self.screens.iter().all(|s| s.x == x);
        for other in &mut self.screens {
            if other.x >= x + old.0 {
                other.x += w - old.0;
            }
            if other.y >= y + old.1 {
                other.y += h - old.1;
            }
        }
        if self.overlap() {
            self.align(vertical);
        }
    }
    pub fn normalize(&mut self) {
        if self.backend == Backend::X11 {
            let (x, y, ..) = self.bounds();
            for o in &mut self.screens {
                o.x -= x;
                o.y -= y;
            }
        }
    }
    // Snap to adjacent edges and aligned tops, bottoms or centers in logical pixels.
    pub fn place(&mut self, i: usize, x: i32, y: i32, tolerance: i32) {
        let (w, h) = self.screens[i].size();
        let mut nx = x;
        let mut ny = y;
        let mut dx = tolerance + 1;
        let mut dy = dx;
        for (j, o) in self.screens.iter().enumerate() {
            if i == j {
                continue;
            }
            let (a, b) = o.size();
            for edge in [o.x + a, o.x - w, o.x, o.x + a - w, o.x + (a - w) / 2] {
                if (edge - x).abs() < dx {
                    nx = edge;
                    dx = (edge - x).abs()
                }
            }
            for edge in [o.y + b, o.y - h, o.y, o.y + b - h, o.y + (b - h) / 2] {
                if (edge - y).abs() < dy {
                    ny = edge;
                    dy = (edge - y).abs()
                }
            }
        }
        self.screens[i].x = nx;
        self.screens[i].y = ny;
    }
    pub fn overlap(&self) -> bool {
        self.screens
            .iter()
            .enumerate()
            .any(|(i, o)| self.screens[..i].iter().any(|s| s.overlaps(o)))
    }
    pub fn locked(&self) -> bool {
        self.screens.iter().any(|o| o.locked)
    }
    fn check(&self) -> Result<()> {
        ensure!(
            !self.screens.is_empty() && self.screens.len() <= 32,
            "No active outputs or unsupported layout"
        );
        for (i, o) in self.screens.iter().enumerate() {
            ensure!(
                o.mode.valid()
                    && (0.25..=8.).contains(&o.scale)
                    && o.rotation < 8
                    && o.x.unsigned_abs() < 1_000_000
                    && o.y.unsigned_abs() < 1_000_000,
                "Invalid geometry for {}",
                o.name
            );
            ensure!(
                !o.name.is_empty()
                    && !o.name.starts_with('-')
                    && o.name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                    && !self.screens[..i].iter().any(|s| s.name == o.name),
                "Unsupported output name"
            );
        }
        Ok(())
    }
    fn agrees(&self, b: &Self) -> bool {
        self.backend == b.backend
            && self.screens.len() == b.screens.len()
            && self
                .screens
                .iter()
                .all(|o| b.screens.iter().any(|v| o.same(v)))
    }
    fn validate(&self, next: &Self) -> Result<()> {
        self.check()?;
        next.check()?;
        ensure!(
            !self.locked() && !next.locked() && !self.overlap() && !next.overlap(),
            "Separate the displays before applying"
        );
        ensure!(
            self.backend == next.backend && self.screens.len() == next.screens.len(),
            "Displays changed. Refresh first."
        );
        for o in &next.screens {
            let before = self
                .screens
                .iter()
                .find(|v| v.name == o.name)
                .context("Output disconnected")?;
            ensure!(
                before.modes.contains(&o.mode) && o.rotation < 4,
                "Unsupported mode or orientation"
            );
            ensure!(
                before.scale == o.scale
                    || (self.backend != Backend::X11
                        && o.scales().contains(&o.scale)
                        && [1., 1.25, 1.5, 1.75, 2., 2.5, 3.].contains(&o.scale)),
                "Unsupported scale"
            );
        }
        Ok(())
    }
}

fn json_layout(text: &str, backend: Backend) -> Result<Layout> {
    let mut screens = vec![];
    for m in serde_json::from_str::<Vec<Value>>(text)? {
        if m["disabled"] == true || m["enabled"] == false {
            continue;
        }
        let hypr = backend == Backend::Hyprland;
        let mut modes = vec![];
        let (mode, x, y, rotation, locked) = if hypr {
            for s in m["availableModes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if let Some(mode) = s
                    .split_once('@')
                    .and_then(|(size, hz)| Mode::parse(size, hz))
                {
                    modes.push(mode)
                }
            }
            let current = Mode {
                w: serde_json::from_value(m["width"].clone())?,
                h: serde_json::from_value(m["height"].clone())?,
                mhz: (m["refreshRate"].as_f64().context("No refresh rate")? * 1000.).round() as i32,
            };
            let mirror = m["mirrorOf"]
                .as_str()
                .is_some_and(|s| !matches!(s, "none" | "" | "null"));
            (
                current,
                &m["x"],
                &m["y"],
                m["transform"].as_u64().unwrap_or(0) as u8,
                mirror
                    || m["bitdepth"].as_u64().is_some_and(|d| d > 8)
                    || m["currentFormat"]
                        .as_str()
                        .is_some_and(|v| v.contains("30"))
                    || m["vrr"] == true
                    || m["hdr"] == true
                    || m["colorManagementPreset"]
                        .as_str()
                        .is_some_and(|s| !matches!(s, "" | "srgb" | "auto"))
                    || ["sdrBrightness", "sdrSaturation"]
                        .iter()
                        .any(|key| m[key].as_f64().is_some_and(|v| v != 1.0)),
            )
        } else {
            let mut current = None;
            for v in m["modes"].as_array().context("No modes")? {
                let mode = Mode {
                    w: serde_json::from_value(v["width"].clone())?,
                    h: serde_json::from_value(v["height"].clone())?,
                    mhz: {
                        let rate = v["refresh"].as_f64().context("Missing refresh rate")?;
                        if rate > 2000. {
                            rate.round() as i32
                        } else {
                            (rate * 1000.).round() as i32
                        }
                    },
                };
                if v["current"] == true {
                    current = Some(mode)
                }
                modes.push(mode);
            }
            let rotation = match m["transform"].as_str().unwrap_or("normal") {
                "normal" => 0,
                "90" => 1,
                "180" => 2,
                "270" => 3,
                _ => 4,
            };
            (
                current.context("Missing active mode")?,
                &m["position"]["x"],
                &m["position"]["y"],
                rotation,
                m["adaptive_sync"] == true,
            )
        };
        modes.retain(|v| {
            v.valid() && (v.w != mode.w || v.h != mode.h || v.mhz.abs_diff(mode.mhz) > 30)
        });
        modes.insert(0, mode);
        screens.push(Output {
            name: m["name"].as_str().context("Missing connector")?.into(),
            model: m["model"]
                .as_str()
                .or(m["description"].as_str())
                .unwrap_or("")
                .trim()
                .into(),
            x: serde_json::from_value(x.clone())?,
            y: serde_json::from_value(y.clone())?,
            rotation,
            scale: m["scale"].as_f64().unwrap_or(1.),
            mode,
            modes,
            locked: locked || rotation > 3,
        });
    }
    let layout = Layout { backend, screens };
    layout.check()?;
    Ok(layout)
}

fn randr(text: &str) -> Result<Layout> {
    let mut screens = vec![];
    let mut iter = text.lines().peekable();
    while let Some(line) = iter.next() {
        let mut cols = line.split_whitespace();
        let Some(name) = cols.next() else { continue };
        if cols.next() != Some("connected") {
            continue;
        }
        let Some(geometry) = cols.find(|s| s.contains('x') && s.contains('+')) else {
            continue;
        };
        let mut xy = geometry.split('+').skip(1);
        let x = xy.next().context("Missing X")?.parse()?;
        let y = xy.next().context("Missing Y")?.parse()?;
        let rotation = match cols.next() {
            Some("left") => 1,
            Some("inverted") => 2,
            Some("right") => 3,
            _ => 0,
        };
        let mut modes = vec![];
        let mut active = None;
        while let Some(row) = iter.next_if(|s| s.starts_with(' ')) {
            let mut parts = row.split_whitespace();
            let Some(size) = parts.next() else { continue };
            for rate in parts {
                if let Some(v) = Mode::parse(size, rate.trim_end_matches(['*', '+'])) {
                    if rate.contains('*') {
                        active = Some(v)
                    }
                    modes.push(v);
                }
            }
        }
        let mode = active
            .context("This X11 output uses a custom mode. Use your desktop display settings.")?;
        screens.push(Output {
            name: name.into(),
            model: String::new(),
            mode,
            modes,
            x,
            y,
            scale: 1.,
            rotation,
            locked: name.starts_with("XWAYLAND")
                || line.split('(').next().is_some_and(|s| s.contains(" axis")),
        });
    }
    let layout = Layout {
        backend: Backend::X11,
        screens,
    };
    layout.check()?;
    Ok(layout)
}
pub fn scan() -> Result<Layout> {
    let mut l = if veyra_core::distro::hyprland_session() {
        json_layout(
            &probe("hyprctl", &["-j", "monitors"], "4")?,
            Backend::Hyprland,
        )?
    } else if env::var_os("WAYLAND_DISPLAY").is_some()
        || env::var("XDG_SESSION_TYPE").is_ok_and(|s| s == "wayland")
    {
        let outputs = probe("wlr-randr", &["--json"], "4").context(
            "Wayland display controls require wlr-randr and a compositor supporting wlr-output-management",
        )?;
        json_layout(&outputs, Backend::Wayland)?
    } else {
        randr(&probe("xrandr", &["--current"], "4")?)?
    };
    if l.overlap() {
        for o in &mut l.screens {
            o.locked = true
        }
    }
    Ok(l)
}
fn lua_monitor_rules(layout: &Layout, from: &Layout) -> Result<String> {
    // Only validated connector names and numeric fields enter the generated Lua.
    layout.check()?;
    let mut rules = Vec::new();
    for o in &layout.screens {
        if !from.screens.iter().any(|v| v.same(o)) {
            rules.push(format!(
                r#"hl.monitor({{ output = "{}", mode = "{}x{}@{:.3}", position = "{}x{}", scale = {}, transform = {} }})"#,
                o.name, o.mode.w, o.mode.h, o.mode.mhz as f64 / 1000., o.x, o.y, o.scale, o.rotation,
            ));
        }
    }
    Ok(rules.join(" "))
}

fn apply(layout: &Layout, from: &Layout) -> Result<()> {
    if layout.backend == Backend::Hyprland && hyprland::provider() == Some(Provider::Lua) {
        let rules = lua_monitor_rules(layout, from)?;
        if !rules.is_empty() {
            let response = probe("hyprctl", &["eval", &rules], "4")?;
            ensure!(response.trim() == "ok", "Hyprland: {response}");
        }
        return Ok(());
    }
    let mut args = vec![];
    let tool = match layout.backend {
        Backend::Hyprland => "hyprctl",
        Backend::X11 => "xrandr",
        Backend::Wayland => "wlr-randr",
    };
    for o in &layout.screens {
        if from.screens.iter().any(|v| v.same(o)) {
            continue;
        }
        let size = format!("{}x{}", o.mode.w, o.mode.h);
        let rate = format!("{:.3}", o.mode.mhz as f64 / 1000.);
        match layout.backend {
            Backend::Hyprland => {
                let rule = format!(
                    "{},{size}@{rate},{}x{},{},transform,{}",
                    o.name, o.x, o.y, o.scale, o.rotation
                );
                let response = probe(tool, &["keyword", "monitor", &rule], "4")?;
                ensure!(response.trim() == "ok", "Hyprland: {response}");
            }
            Backend::X11 => {
                args.extend([
                    "--output".into(),
                    o.name.clone(),
                    "--mode".into(),
                    size,
                    "--pos".into(),
                    format!("{}x{}", o.x, o.y),
                    "--rotate".into(),
                    ["normal", "left", "inverted", "right"][o.rotation as usize].into(),
                ]);
                if o.mode.mhz > 0 {
                    args.extend(["--rate".into(), rate])
                }
            }
            Backend::Wayland => args.extend([
                "--output".into(),
                o.name.clone(),
                "--mode".into(),
                format!("{size}@{rate}Hz"),
                "--pos".into(),
                format!("{},{}", o.x, o.y),
                "--scale".into(),
                o.scale.to_string(),
                "--transform".into(),
                ["normal", "90", "180", "270"][o.rotation as usize].into(),
            ]),
        }
    }
    if !args.is_empty() {
        probe(
            tool,
            &args.iter().map(String::as_str).collect::<Vec<_>>(),
            "6",
        )?;
    }
    Ok(())
}

fn verify(layout: &Layout) -> Result<()> {
    for _ in 0..5 {
        std::thread::sleep(Duration::from_millis(160));
        if scan()?.agrees(layout) {
            return Ok(());
        }
    }
    bail!("The desktop did not accept this layout")
}

// The helper owns the countdown. It survives a closed window or a stalled UI.
// Only apply a validated change against the actual current hardware.
pub const GUARD: &str = "--veyra-display-preview";
fn guard() -> Result<()> {
    let mut request = String::new();
    std::io::stdin().read_line(&mut request)?;
    let (expected, next): (Layout, Layout) = serde_json::from_str(&request)?;
    let original = scan()?;
    ensure!(
        original.agrees(&expected),
        "Displays changed. Refresh and try again."
    );
    original.validate(&next)?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut msg = String::new();
        let _ = std::io::stdin().read_line(&mut msg);
        let _ = tx.send(msg);
    });
    let test = apply(&next, &original).and_then(|_| verify(&next));
    if test.is_ok() {
        let mut out = std::io::stdout();
        if writeln!(out, "ready").and_then(|_| out.flush()).is_ok()
            && rx
                .recv_timeout(Duration::from_secs(TIMEOUT))
                .is_ok_and(|msg| msg.trim() == "keep")
        {
            ensure!(
                scan()?.agrees(&next),
                "Layout changed during preview. Check the current settings."
            );
            writeln!(out, "kept")?;
            return Ok(());
        }
    }
    let live = scan().ok();
    if let Some(l) = &live {
        ensure!(
            original.screens.len() == l.screens.len()
                && original.screens.iter().all(|o| l
                    .screens
                    .iter()
                    .any(|v| v.name == o.name && v.model == o.model)),
            "Display connections changed. Check your desktop settings."
        );
        if (test.is_ok() || l.locked() && !l.overlap()) && !l.agrees(&next) && !l.agrees(&original)
        {
            bail!("Another display manager changed the layout. Its settings were left in place.")
        }
    }
    apply(&original, live.as_ref().unwrap_or(&next))
        .and_then(|_| verify(&original))
        .context("Could not confirm rollback. Check your desktop display settings")?;
    test.context("Preview failed. Previous layout restored")
}
pub fn guard_main() {
    if let Err(e) = guard() {
        eprintln!("{e:#}");
        std::process::exit(1);
    }
}
pub struct Preview(Child);
impl Preview {
    pub fn begin(before: &Layout, after: &Layout) -> Result<Self> {
        before.validate(after)?;
        let mut child = Command::new(env::current_exe()?)
            .arg(GUARD)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        writeln!(
            child.stdin.as_mut().unwrap(),
            "{}",
            serde_json::to_string(&(before, after))?
        )?;
        let mut reply = String::new();
        BufReader::new(child.stdout.as_mut().unwrap()).read_line(&mut reply)?;
        if reply.trim() != "ready" {
            let out = child.wait_with_output()?;
            bail!(
                "Display preview failed: {}",
                String::from_utf8_lossy(&out.stderr)
            )
        }
        Ok(Self(child))
    }
    pub fn finish(mut self, keep: bool) -> Result<()> {
        let sent = writeln!(
            self.0.stdin.take().unwrap(),
            "{}",
            if keep { "keep" } else { "revert" }
        );
        let out = self.0.wait_with_output()?;
        ensure!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        ensure!(
            !keep || (sent.is_ok() && out.stdout == b"kept\n"),
            "Preview expired. Check the current layout."
        );
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn dual() -> Layout {
        json_layout(r#"[{"name":"eDP-1","width":2880,"height":1800,"scale":1.5,"refreshRate":120.0,"x":0,"y":0,"availableModes":["1920x1200@60.00Hz"]},{"name":"DP-2","width":1920,"height":1080,"x":1920,"y":0,"refreshRate":60}]"#,Backend::Hyprland).unwrap()
    }
    #[test]
    fn snap_scale_rotate() {
        let mut l = dual();
        assert_eq!(l.screens[0].size(), (1920, 1200));
        l.screens[1].rotation = 1;
        l.place(1, -1070, 15, 20);
        assert_eq!(l.screens[1].x, -1080);
        assert_eq!(l.screens[1].y, 0);
        dual().validate(&l).unwrap();
        l.place(1, 10, 5, 30);
        assert!(dual().validate(&l).is_err());
    }
    #[test]
    fn refuses_unsupported_mode_and_untrusted_connector() {
        let mut l = dual();
        l.screens[0].mode.mhz = 9000;
        assert!(dual().validate(&l).is_err());
        l.screens[0].name = "DP-1,disable".into();
        assert!(l.check().is_err());
    }
    #[test]
    fn lua_rules_validate_connectors_and_only_change_edited_screens() {
        let before = dual();
        let mut next = before.clone();
        next.screens[1].rotation = 1;
        next.screens[1].x = -1080;
        assert_eq!(
            lua_monitor_rules(&next, &before).unwrap(),
            r#"hl.monitor({ output = "DP-2", mode = "1920x1080@60.000", position = "-1080x0", scale = 1, transform = 1 })"#
        );
        assert!(lua_monitor_rules(&before, &before).unwrap().is_empty());
        let mut locked = next.clone();
        locked.screens[1].locked = true;
        assert!(!next.agrees(&locked));
        assert!(before.validate(&locked).is_err());
        next.screens[1].name = "DP-2\"".into();
        assert!(lua_monitor_rules(&next, &before).is_err());
    }

    #[test]
    fn custom_hyprland_color_profiles_are_read_only() {
        let data = r#"[{"name":"DP-1","width":1920,"height":1080,"x":0,"y":0,"refreshRate":60,"colorManagementPreset":"hdr","hardwareDetails":{"hdr":true}}]"#;
        assert!(json_layout(data, Backend::Hyprland).unwrap().locked());
        assert!(
            !json_layout(&data.replace(":\"hdr\"", ":\"srgb\""), Backend::Hyprland)
                .unwrap()
                .locked()
        );
    }

    #[test]
    fn wayland_modes_and_hotplug() {
        let json = r#"[{"name":"DP-1","position":{"x":0,"y":0},"modes":[{"width":1920,"height":1080,"refresh":59940,"current":true}],"transform":"90","scale":1.0},{"name":"DP-2","enabled":false}]"#;
        let l = json_layout(json, Backend::Wayland).unwrap();
        assert_eq!(l.screens.len(), 1);
        assert_eq!(l.screens[0].mode.mhz, 59940);
        assert_eq!(l.screens[0].size(), (1080, 1920));
        let mut changed = l.clone();
        changed.screens[0].model = "Replacement".into();
        assert!(!l.agrees(&changed));
    }
    #[test]
    fn resizing_keeps_neighbors_and_ids_stable() {
        let mut l = dual();
        let prev = l.screens[0].size();
        l.screens[0].scale = 2.;
        l.resize(0, prev);
        assert_eq!(l.screens[1].x, 1440);
        l.align(true);
        assert_eq!(l.screens[1].y, 900);
        let prev = l.screens[0].size();
        l.screens[0].rotation = 1;
        l.resize(0, prev);
        assert_eq!(l.screens[1].y, 1440);
        assert!(!l.overlap());
        l.screens[1].y = -1200;
        l.align(true);
        assert_eq!(l.screens[0].name, "eDP-1");
        assert_eq!(l.screens[1].y, 0);
    }
    #[test]
    fn x11_reads_current_mode() {
        let l=randr("DP-1 connected primary 1920x1080+0+0 (normal left inverted right x axis y axis)\n   1920x1080     59.94*+  50.00\nDP-2 disconnected\n").unwrap();
        assert_eq!(l.screens[0].mode.mhz, 59940);
        assert_eq!(l.screens[0].modes.len(), 2);
    }
}
