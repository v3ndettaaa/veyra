//! CUPS and SANE clients. Run as the current user, using the server's own
//! access policy. No shell expansion or implicit privilege escalation.
use crate::probe::probe;
use anyhow::{Context, Result, bail, ensure};
use std::io::Write;
use tempfile::NamedTempFile;

#[derive(Default, Debug)]
pub struct Printer {
    pub name: String,
    pub status: String,
    pub paused: bool,
    pub accepting: Option<bool>,
    pub default: bool,
}
#[derive(Default, Debug)]
pub struct Job {
    pub id: String,
    pub owner: String,
    pub size: u64,
    pub held: bool,
}
#[derive(Default)]
pub struct Overview {
    pub queues: Vec<Printer>,
    pub jobs: Vec<Job>,
    pub error: Option<String>,
}

fn parse_queues(data: &str, default: &str) -> Vec<Printer> {
    data.lines()
        .filter_map(|line| {
            let (name, state) = line.strip_prefix("printer ")?.split_once(' ')?;
            Some(Printer {
                name: name.into(),
                paused: state.starts_with("disabled"),
                accepting: None,
                default: default == name,
                status: state.to_string(),
            })
        })
        .collect()
}
// A paused device may still accept new jobs. CUPS reports the two
// states independently through lpstat -p and -a.
fn read_acceptance(data: &str, queues: &mut [Printer]) {
    for row in data.lines() {
        let Some((name, status)) = row.split_once(' ') else {
            continue;
        };
        if let Some(q) = queues.iter_mut().find(|q| q.name == name) {
            q.accepting = if status.starts_with("not accepting requests") {
                Some(false)
            } else if status.starts_with("accepting requests") {
                Some(true)
            } else {
                None
            };
        }
    }
}

fn parse_jobs(data: &str) -> Vec<Job> {
    let mut jobs: Vec<Job> = Vec::new();
    for line in data.lines() {
        if line.starts_with(char::is_whitespace) {
            if let Some(last) = jobs.last_mut()
                && line.contains("job-hold-until-specified")
            {
                last.held = true;
            }
            continue;
        }
        let mut fields = line.split_whitespace();
        if let (Some(id), Some(owner), Some(size)) = (fields.next(), fields.next(), fields.next())
            && id
                .rsplit_once('-')
                .is_some_and(|(_, n)| n.parse::<u32>().is_ok())
        {
            jobs.push(Job {
                id: id.into(),
                owner: owner.into(),
                size: size.parse().unwrap_or_default(),
                held: false,
            });
        }
    }
    jobs
}

pub fn queues() -> Result<Vec<Printer>> {
    let status = probe("lpstat", &["-r"], "6")?;
    ensure!(
        status.trim() == "scheduler is running",
        "CUPS scheduler unavailable. Check cups.service or the configured server."
    );
    let queues = match probe("lpstat", &["-p"], "6") {
        Ok(text) => text,
        Err(e) if e.to_string().contains("No destinations added") => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    let default = probe("lpstat", &["-d"], "5").unwrap_or_default();
    let mut printers = parse_queues(
        &queues,
        default
            .trim()
            .strip_prefix("system default destination: ")
            .unwrap_or(""),
    );
    if let Ok(acceptance) = probe("lpstat", &["-a"], "5") {
        read_acceptance(&acceptance, &mut printers);
    }
    Ok(printers)
}
pub fn overview() -> Overview {
    let mut status = Overview::default();
    match queues() {
        Ok(q) => {
            status.queues = q;
            match probe("lpstat", &["-l", "-o"], "8") {
                Ok(j) => status.jobs = parse_jobs(&j),
                Err(e) => status.error = Some(e.to_string()),
            }
        }
        Err(e) => status.error = Some(e.to_string()),
    }
    status
}

#[derive(Default)]
pub struct Discovery {
    pub devices: Vec<String>,
    pub scanners: Vec<(String, String)>,
    pub notes: Vec<String>,
}

pub fn discover() -> Discovery {
    let mut found = Discovery::default();
    match probe("lpinfo", &["--timeout", "5", "-v"], "15") {
        Ok(data) => {
            for row in data.lines() {
                if let Some(uri) = row.split_whitespace().nth(1)
                    && ["usb://", "ipp://", "ipps://", "dnssd://"]
                        .iter()
                        .any(|prefix| uri.starts_with(prefix))
                    && !uri.contains('@')
                    && !found.devices.iter().any(|d| d == uri)
                {
                    found.devices.push(uri.into());
                }
            }
        }
        Err(e) => found.notes.push(format!("Printer discovery: {e}")),
    }
    match probe("scanimage", &["-f", "%d|%v %m%n"], "20") {
        Ok(data) => {
            found.scanners = data
                .lines()
                .filter_map(|line| line.split_once('|'))
                .map(|(id, label)| (id.into(), label.trim().into()))
                .collect()
        }
        Err(e) => found.notes.push(format!(
            "Scanner discovery: {e}. Install SANE utilities to scan."
        )),
    }
    found
}

#[derive(Default)]
pub struct Details {
    pub queue: String,
    pub settings: Vec<(String, Vec<(String, bool)>)>,
    pub markers: Vec<String>,
    pub note: String,
}

fn options(data: &str) -> Vec<(String, Vec<(String, bool)>)> {
    data.lines()
        .filter_map(|line| {
            let (label, values) = line.split_once(':')?;
            let key = label.split('/').next()?;
            if !matches!(
                key,
                "PageSize"
                    | "MediaType"
                    | "ColorModel"
                    | "Duplex"
                    | "Resolution"
                    | "cupsPrintQuality"
                    | "OutputMode"
                    | "PrintQuality"
                    | "BRMonoColor"
            ) {
                return None;
            }
            Some((
                key.into(),
                values
                    .split_whitespace()
                    .map(|x| (x.trim_start_matches('*').into(), x.starts_with('*')))
                    .collect(),
            ))
        })
        .collect()
}

fn supplies(data: &str) -> Vec<String> {
    let attr = |key: &str| {
        data.split_whitespace()
            .find_map(|s| s.strip_prefix(key))
            .unwrap_or("")
            .trim_matches('\'')
            .split(',')
    };
    attr("marker-levels=")
        .zip(attr("marker-colors=").chain(std::iter::repeat("")))
        .enumerate()
        .filter_map(|(i, (value, color))| {
            let percent = value.parse::<u8>().ok()?;
            (percent <= 100).then(|| format!("Supply {} {color} · {percent}%", i + 1))
        })
        .collect()
}

pub fn details(queue: String) -> Details {
    let mut result = Details {
        queue,
        ..Default::default()
    };
    if let Ok(data) = probe("lpoptions", &["-p", &result.queue], "7") {
        result.markers = supplies(&data);
    }
    match probe("lpoptions", &["-p", &result.queue, "-l"], "8") {
        Ok(data) => result.settings = options(&data),
        Err(e) => result.note = e.to_string(),
    }
    result
}

#[derive(Clone, Debug)]
pub enum Action {
    Default(String),
    Pause(String, bool),
    Remove(String),
    Test(String),
    Cancel(String),
    Hold(String, bool),
    Option(String, String, String),
    Add {
        queue: String,
        uri: String,
        model: String,
    },
    Scan(String),
}

fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 127
        && !s.starts_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

pub fn printer_address(input: &str) -> Result<String> {
    let value = input.trim();
    ensure!(
        !value.is_empty()
            && !value.contains(char::is_whitespace)
            && !value.contains(['@', '\\', '#'])
            && !value.contains(char::is_control),
        "Enter an IP address or printer URI without credentials"
    );
    if let Ok(ip) = value.parse::<std::net::IpAddr>() {
        let host = if ip.is_ipv6() {
            format!("[{ip}]")
        } else {
            ip.to_string()
        };
        return Ok(format!("ipp://{host}/ipp/print"));
    }
    let (scheme, rest) = value
        .split_once("://")
        .context("Use an IP address or an ipp://, ipps://, dnssd:// or usb:// URI")?;
    ensure!(
        matches!(scheme, "ipp" | "ipps" | "dnssd" | "usb")
            && !rest.is_empty()
            && !rest.starts_with('/'),
        "Invalid printer address"
    );
    Ok(value.into())
}

impl Action {
    pub fn describe(&self) -> String {
        match self {
            Self::Default(q) => format!("Make {q} your default printer"),
            Self::Pause(q, pause) => {
                format!("{} queue {q}", if *pause { "Pause" } else { "Resume" })
            }
            Self::Remove(q) => format!("Remove printer {q} and its queue from CUPS"),
            Self::Test(q) => format!("Send one test page to {q}"),
            Self::Cancel(j) => format!("Cancel print job {j}"),
            Self::Hold(j, hold) => format!("{} job {j}", if *hold { "Hold" } else { "Release" }),
            Self::Option(q, k, v) => format!("Set {k} to {v} for {q}"),
            Self::Add { queue, uri, model } => format!("Add {queue} at {uri} using {model}"),
            Self::Scan(id) => format!("Scan one page with {id} and save a PNG in Pictures"),
        }
    }

    pub fn execute(&self) -> Result<String> {
        let run = |cmd: &str, args: &[&str]| -> Result<String> {
            let result = probe(cmd, args, "30");
            if let Err(e) = &result {
                let message = e.to_string();
                if message.contains("cups-authentication-canceled")
                    || message.contains("not-authorized")
                {
                    bail!(
                        "CUPS requires authorization for {cmd}. Check printer administration rights on the configured server."
                    );
                }
            }
            result
        };
        let text = match self {
            Self::Default(q) => run("lpoptions", &["-d", q])?,
            Self::Pause(q, pause) => run(if *pause { "cupsdisable" } else { "cupsenable" }, &[q])?,
            Self::Remove(q) => run("lpadmin", &["-x", q])?,
            Self::Test(q) => {
                let mut file = NamedTempFile::new()?;
                writeln!(
                    file,
                    "Veyra  |  Printer test\n\nQueue: {q}\n\nABCDEFGHIJKLMNOPQRSTUVWXYZ\nabcdefghijklmnopqrstuvwxyz\n0123456789\n\n----------------------------------------"
                )?;
                run(
                    "lp",
                    &[
                        "-d",
                        q,
                        "-t",
                        "Veyra test page",
                        file.path().to_str().context("Invalid test path")?,
                    ],
                )?
            }
            Self::Cancel(job) => run("cancel", &[job])?,
            Self::Hold(job, hold) => run(
                "lp",
                &["-i", job, "-H", if *hold { "hold" } else { "resume" }],
            )?,
            Self::Option(q, k, v) => run("lpoptions", &["-p", q, "-o", &format!("{k}={v}")])?,
            Self::Add { queue, uri, model } => {
                ensure!(
                    valid_name(queue),
                    "Use a queue name with letters, digits, dot, dash or underscore"
                );
                let uri = printer_address(uri)?;
                ensure!(
                    !queues()?.iter().any(|q| q.name.eq_ignore_ascii_case(queue)),
                    "A printer already uses this name"
                );
                ensure!(
                    !model.is_empty()
                        && !model.contains(char::is_whitespace)
                        && !model.starts_with('-')
                        && !model.contains(".."),
                    "Invalid CUPS model"
                );
                ensure!(
                    model != "everywhere" || !uri.starts_with("usb:"),
                    "USB needs a CUPS model from lpinfo -m, or use ipp-usb and the IPP address"
                );
                run("lpadmin", &["-p", queue, "-E", "-v", &uri, "-m", model])?
            }
            Self::Scan(id) => {
                let dir = dirs::picture_dir()
                    .or_else(|| dirs::home_dir().map(|d| d.join("Pictures")))
                    .context("No Pictures directory")?;
                std::fs::create_dir_all(&dir)?;
                let file = tempfile::Builder::new()
                    .prefix("Veyra-scan-")
                    .suffix(".png")
                    .tempfile_in(&dir)?;
                let path = file.path().to_str().context("Invalid Pictures path")?;
                probe("scanimage", &["-d", id, "--format=png", "-o", path], "120")?;
                ensure!(
                    file.as_file().metadata()?.len() > 8,
                    "Scanner returned an empty image"
                );
                let (_, saved) = file.keep()?;
                return Ok(format!("Scan saved to {}", saved.display()));
            }
        };
        Ok(if matches!(self, Self::Test(_)) {
            text.trim().into()
        } else {
            "CUPS settings refreshed.".into()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queues_jobs_and_held_state() {
        let queues = parse_queues(
            "printer Home-1 is idle. enabled\nprinter Office disabled since Fri\n\tpaper jam",
            "Office",
        );
        assert_eq!(queues.len(), 2);
        assert!(queues[1].paused && queues[1].default);
        let jobs = parse_jobs(
            "Home-1-42 user 512 Fri\n\tAlerts: job-hold-until-specified\nOffice-4 joe 1024 Fri",
        );
        assert!(jobs[0].held && !jobs[1].held);
        assert_eq!(jobs[0].id, "Home-1-42");
    }
    #[test]
    fn paused_and_rejecting_jobs_are_independent() {
        let mut queues = parse_queues("printer A disabled since Fri\nprinter B is idle.", "");
        read_acceptance(
            "A accepting requests since Fri\nB not accepting requests since Fri",
            &mut queues,
        );
        assert!(queues[0].paused && queues[0].accepting == Some(true));
        assert!(!queues[1].paused && queues[1].accepting == Some(false));
    }
    #[test]
    fn address_validation() {
        assert_eq!(
            printer_address("192.168.1.20").unwrap(),
            "ipp://192.168.1.20/ipp/print"
        );
        assert!(printer_address("ipp://u:pass@printer").is_err());
        assert!(printer_address("file:///tmp/x").is_err());
        assert!(!valid_name("-bad"));
    }
    #[test]
    fn driver_options_and_unknown_levels() {
        let v = options("Duplex/2-Sided: *None DuplexNoTumble\nRandom: ignored");
        assert_eq!(v.len(), 1);
        assert!(v[0].1[0].1);
        assert_eq!(
            supplies("marker-levels=42,-1 marker-colors=#000000,#FFFFFF"),
            ["Supply 1 #000000 · 42%"]
        );
    }
}
