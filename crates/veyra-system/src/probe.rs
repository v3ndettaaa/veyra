//! Bounded, noninteractive queries for optional system tools.
use anyhow::{Result, bail, ensure};
use veyra_core::{run_capture, which};

pub(crate) fn quickshell(args: &[&str]) -> Result<String> {
    let tool = if which("quickshell").is_some() {
        "quickshell"
    } else {
        "qs"
    };
    // Qt writes a locale warning to stdout in the plain C locale, corrupting IPC paths.
    probe("env", &[&["LC_ALL=C.UTF-8", tool][..], args].concat(), "4")
}

pub(crate) fn probe(tool: &str, args: &[&str], seconds: &str) -> Result<String> {
    ensure!(which(tool).is_some(), "{tool} is not installed");
    let result = run_capture("timeout", &[&["-k", "2", seconds, tool][..], args].concat())?;
    if result.status == 124 || result.status == 137 {
        bail!("{tool} timed out")
    }
    if !result.success() {
        let message = if result.stderr.is_empty() {
            result.stdout
        } else {
            result.stderr
        };
        let message = message.trim().trim_start_matches(&format!("{tool}: "));
        bail!("{tool}: {message}")
    }
    Ok(result.stdout)
}
