//! Read-only session report for troubleshooting Hyprland dotfile compatibility.
use anyhow::{Result, ensure};
use veyra_system::{appearance, displays, health, load_system_control_snapshot, startup};

fn main() -> Result<()> {
    ensure!(
        veyra_core::distro::hyprland_session(),
        "Run this check inside Hyprland."
    );
    let inv = startup::scan()?;
    println!(
        "Running shell    {}",
        inv.shell.as_deref().unwrap_or("Unknown")
    );
    if !inv.profiles.is_empty() {
        println!("Found on disk    {}", inv.profiles.join(", "));
    }
    for file in inv.files {
        println!("Config           {}", file.display());
    }
    for entry in inv
        .entries
        .iter()
        .filter(|item| item.source == startup::Source::Hyprland)
    {
        println!("Startup          {} · {}", entry.name, entry.detail);
    }
    for note in inv.warnings {
        println!("Autostart        {note}");
    }
    for check in health::hyprland_checks() {
        println!("{:<16} {:?} · {}", check.name, check.level, check.detail);
    }
    match displays::scan() {
        Ok(layout) => {
            for screen in &layout.screens {
                let access = if layout.locked() {
                    "read only"
                } else {
                    "session only"
                };
                println!(
                    "Display          {} · {} · {} · {}× · {access}",
                    screen.name,
                    screen.mode.size(),
                    screen.mode.hz(),
                    screen.scale
                );
            }
        }
        Err(e) => println!("Displays         {e:#}"),
    }
    let kb = load_system_control_snapshot();
    println!(
        "Keyboard         {} · {}",
        kb.keyboard_layouts, kb.active_keymap
    );
    for pref in appearance::scan() {
        let status = match pref.error {
            Some(error) => error,
            None if pref.current.is_empty() => "No current selection reported".into(),
            None if pref.kind == appearance::Kind::Wallpaper => "Image available".into(),
            None => pref.current,
        };
        println!("{:<16} {} · {status}", pref.kind.name(), pref.backend.name);
    }
    Ok(())
}
