//! Resolve the running compositor, without loading its config into an interpreter.
use crate::probe::probe;
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Provider {
    Lua,
    Hyprlang,
}

pub(crate) fn has_config_errors() -> anyhow::Result<bool> {
    Ok(!probe("hyprctl", &["configerrors"], "3")?.trim().is_empty())
}

pub(crate) fn provider() -> Option<Provider> {
    let status: Value =
        serde_json::from_str(&probe("hyprctl", &["-j", "status"], "2").ok()?).ok()?;
    match status["configProvider"].as_str()? {
        "lua" => Some(Provider::Lua),
        "hyprlang" => Some(Provider::Hyprlang),
        _ => None,
    }
}

fn config_argument<'a>(args: &'a [&str]) -> Option<&'a Path> {
    let mut args = args.iter().copied();
    while let Some(arg) = args.next() {
        let value = match arg {
            "--config" | "-c" => args.next()?,
            _ => match arg.strip_prefix("--config=") {
                Some(value) => value,
                None => continue,
            },
        };
        return (!value.is_empty()).then(|| Path::new(value));
    }
    None
}

fn instance_config() -> Option<PathBuf> {
    let signature = env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    // Signatures contain a timestamp and random suffix, not the compositor PID.
    let instances: Vec<Value> =
        serde_json::from_str(&probe("hyprctl", &["-j", "instances"], "2").ok()?).ok()?;
    let pid = instances.iter().find(|v| v["instance"] == signature)?["pid"].as_u64()?;
    let base = PathBuf::from(format!("/proc/{pid}"));
    let cmd = fs::read_to_string(base.join("cmdline")).ok()?;
    let args: Vec<_> = cmd.split_terminator('\0').collect();
    let file = config_argument(&args)?;
    if file.is_absolute() {
        Some(file.to_owned())
    } else {
        Some(fs::read_link(base.join("cwd")).ok()?.join(file))
    }
}

fn resolve(
    config: &Path,
    custom: Option<PathBuf>,
    provider: Option<Provider>,
) -> (PathBuf, Provider) {
    let dir = config.join("hypr");
    let kind = provider.unwrap_or_else(|| {
        let lua = custom.as_ref().map_or_else(
            || dir.join("hyprland.lua").is_file(),
            |f| f.extension().is_some_and(|ext| ext == "lua"),
        );
        if lua {
            Provider::Lua
        } else {
            Provider::Hyprlang
        }
    });
    let path = custom.unwrap_or_else(|| {
        dir.join(match kind {
            Provider::Lua => "hyprland.lua",
            Provider::Hyprlang => "hyprland.conf",
        })
    });
    (path, kind)
}

pub(crate) fn active_config(config: &Path) -> (PathBuf, Provider) {
    let custom = instance_config().or_else(|| {
        env::var_os("HYPRLAND_CONFIG")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    });
    resolve(config, custom, provider())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_provider_wins_over_leftover_configs() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("hypr");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("hyprland.conf"), "").unwrap();
        assert_eq!(resolve(d.path(), None, None).1, Provider::Hyprlang);
        fs::write(dir.join("hyprland.lua"), "").unwrap();
        assert_eq!(resolve(d.path(), None, None).1, Provider::Lua);
        assert_eq!(
            resolve(d.path(), None, Some(Provider::Hyprlang)).0,
            dir.join("hyprland.conf")
        );
        let custom = dir.join("session");
        assert_eq!(
            resolve(d.path(), Some(custom.clone()), Some(Provider::Lua)),
            (custom, Provider::Lua)
        );
        assert_eq!(
            config_argument(&["Hyprland", "--config=/custom/session.lua"]),
            Some(Path::new("/custom/session.lua"))
        );
        assert_eq!(
            config_argument(&["Hyprland", "-c", "my config.conf"]),
            Some(Path::new("my config.conf"))
        );
    }
}
