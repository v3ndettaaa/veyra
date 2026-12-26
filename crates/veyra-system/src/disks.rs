use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use veyra_core::{run_capture, which};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockPartition {
    pub name: String,
    pub dev_path: String,
    pub label: Option<String>,
    pub fs_type: Option<String>,
    pub size: String,
    pub mount_points: Vec<String>,
    pub removable: bool,
}

impl BlockPartition {
    pub fn primary_mount(&self) -> Option<&str> {
        let valid: Vec<&str> = self
            .mount_points
            .iter()
            .map(String::as_str)
            .filter(|m| !m.is_empty() && *m != "[SWAP]")
            .collect();
        if valid.contains(&"/") {
            return Some("/");
        }
        if valid.contains(&"/home") {
            return Some("/home");
        }
        valid.into_iter().min_by_key(|m| m.len())
    }

    pub fn is_system_critical(&self) -> bool {
        self.mount_points.iter().any(|m| {
            matches!(m.as_str(), "/" | "/boot" | "/boot/efi" | "/home" | "[SWAP]")
                || m.starts_with("/var")
                || m.starts_with("/usr")
        })
    }

    pub fn is_mountable_fs(&self) -> bool {
        self.fs_type.as_deref().is_some_and(|fs| {
            !fs.is_empty() && !matches!(fs, "swap" | "crypto_LUKS" | "LVM2_member")
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockDisk {
    pub name: String,
    pub dev_path: String,
    pub model: String,
    pub transport: Option<String>,
    pub size: String,
    pub removable: bool,
    pub partitions: Vec<BlockPartition>,
}

impl BlockDisk {
    pub fn is_usb(&self) -> bool {
        self.removable
            || self
                .transport
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("usb"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SnapshotBackend {
    Snapper,
    Timeshift,
    BtrfsDirect,
    None,
}

impl SnapshotBackend {
    pub fn label(self) -> &'static str {
        match self {
            Self::Snapper => "Snapper",
            Self::Timeshift => "Timeshift",
            Self::BtrfsDirect => "Btrfs",
            Self::None => "Not available",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BtrfsSubvolume {
    pub target: String,
    pub subvol_name: String,
    pub device: String,
    pub compression: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSnapshotEntry {
    pub id: String,
    pub kind: String,
    pub date: String,
    pub description: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StorageHardwareSnapshot {
    pub disks: Vec<BlockDisk>,
    pub has_btrfs: bool,
    pub btrfs_subvolumes: Vec<BtrfsSubvolume>,
    pub snapshot_backend: Option<SnapshotBackend>,
    pub snapshots: Vec<SystemSnapshotEntry>,
    pub udisksctl_available: bool,
}

pub fn load_storage_hardware_snapshot() -> StorageHardwareSnapshot {
    let disks = load_block_disks();
    let btrfs_subvolumes = load_btrfs_subvolumes();
    let has_btrfs = !btrfs_subvolumes.is_empty();
    let (snapshot_backend, snapshots) = load_system_snapshots(has_btrfs);

    StorageHardwareSnapshot {
        disks,
        has_btrfs,
        btrfs_subvolumes,
        snapshot_backend: Some(snapshot_backend),
        snapshots,
        udisksctl_available: which("udisksctl").is_some(),
    }
}

// ---------- Block Devices & USB Mount / Unmount / Eject ----------

#[derive(Deserialize)]
struct LsblkRoot {
    #[serde(default)]
    blockdevices: Vec<LsblkNode>,
}

#[derive(Deserialize)]
struct LsblkNode {
    name: String,
    #[serde(default)]
    kname: String,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    fstype: Option<String>,
    #[serde(default)]
    size: Option<String>,
    #[serde(default)]
    mountpoints: Vec<Option<String>>,
    #[serde(default)]
    rm: bool,
    #[serde(default)]
    tran: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    children: Vec<LsblkNode>,
}

fn load_block_disks() -> Vec<BlockDisk> {
    let Ok(out) = run_capture(
        "lsblk",
        &[
            "-J",
            "-e",
            "7",
            "-o",
            "NAME,KNAME,LABEL,FSTYPE,SIZE,MOUNTPOINTS,RM,TRAN,MODEL,TYPE",
        ],
    ) else {
        return Vec::new();
    };
    if !out.success() {
        return Vec::new();
    }
    parse_lsblk_json(&out.stdout)
}

pub fn parse_lsblk_json(raw: &str) -> Vec<BlockDisk> {
    let Ok(root) = serde_json::from_str::<LsblkRoot>(raw) else {
        return Vec::new();
    };
    let mut disks = Vec::new();

    for node in root.blockdevices {
        if node.kind != "disk" || node.name.starts_with("zram") || node.name.starts_with("loop") {
            continue;
        }
        let disk_rem = node.rm
            || node
                .tran
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("usb"));

        let mut partitions = Vec::new();
        if node.children.is_empty() && node.fstype.is_some() {
            let kname = if node.kname.is_empty() {
                node.name.clone()
            } else {
                node.kname.clone()
            };
            partitions.push(BlockPartition {
                dev_path: format!("/dev/{kname}"),
                name: node.name.clone(),
                label: node.label.filter(|s| !s.trim().is_empty()),
                fs_type: node.fstype.filter(|s| !s.trim().is_empty()),
                size: node.size.clone().unwrap_or_default(),
                mount_points: node
                    .mountpoints
                    .into_iter()
                    .flatten()
                    .filter(|s| !s.is_empty())
                    .collect(),
                removable: disk_rem,
            });
        } else {
            collect_partitions(&node.children, disk_rem, &mut partitions);
        }

        let kname = if node.kname.is_empty() {
            node.name.clone()
        } else {
            node.kname.clone()
        };
        let model = node
            .model
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| node.name.clone());

        disks.push(BlockDisk {
            dev_path: format!("/dev/{kname}"),
            name: node.name,
            model,
            transport: node.tran.filter(|s| !s.trim().is_empty()),
            size: node.size.unwrap_or_default(),
            removable: disk_rem,
            partitions,
        });
    }

    // Show removable USB drives first so plugged-in flash drives pop right to the top!
    disks.sort_by(|a, b| b.is_usb().cmp(&a.is_usb()).then_with(|| a.name.cmp(&b.name)));
    disks
}

fn collect_partitions(nodes: &[LsblkNode], parent_rem: bool, out: &mut Vec<BlockPartition>) {
    for n in nodes {
        let kname = if n.kname.is_empty() {
            n.name.clone()
        } else {
            n.kname.clone()
        };
        let mps: Vec<String> = n
            .mountpoints
            .iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .cloned()
            .collect();
        if n.fstype.is_some() || !mps.is_empty() {
            out.push(BlockPartition {
                dev_path: format!("/dev/{kname}"),
                name: n.name.clone(),
                label: n.label.clone().filter(|s| !s.trim().is_empty()),
                fs_type: n.fstype.clone().filter(|s| !s.trim().is_empty()),
                size: n.size.clone().unwrap_or_default(),
                mount_points: mps,
                removable: parent_rem || n.rm,
            });
        }
        if !n.children.is_empty() {
            collect_partitions(&n.children, parent_rem || n.rm, out);
        }
    }
}

pub fn mount_block_device(dev_path: &str) -> Result<String> {
    let out = run_capture("udisksctl", &["mount", "-b", dev_path])
        .context("running udisksctl mount")?;
    if !out.success() {
        bail!("{}", first_err_line(&out.stderr, &out.stdout));
    }
    let msg = out.stdout.trim();
    Ok(if msg.is_empty() {
        format!("Mounted {dev_path}")
    } else {
        msg.to_string()
    })
}

pub fn unmount_block_device(dev_path: &str) -> Result<String> {
    let out = run_capture("udisksctl", &["unmount", "-b", dev_path])
        .context("running udisksctl unmount")?;
    if !out.success() {
        bail!("{}", first_err_line(&out.stderr, &out.stdout));
    }
    Ok(format!("Safely unmounted {dev_path}"))
}

pub fn eject_removable_disk(disk: &BlockDisk) -> Result<String> {
    if !disk.is_usb() {
        bail!("Only removable drives can be ejected");
    }
    for part in &disk.partitions {
        if part.primary_mount().is_some() && !part.is_system_critical() {
            unmount_block_device(&part.dev_path)?;
        }
    }
    let out = run_capture("udisksctl", &["power-off", "-b", &disk.dev_path])
        .context("running udisksctl power-off")?;
    if !out.success() {
        bail!("{}", first_err_line(&out.stderr, &out.stdout));
    }
    Ok(format!("Safe to remove {}", disk.model))
}

// ---------- Btrfs Subvolumes & System Snapshots ----------

fn load_btrfs_subvolumes() -> Vec<BtrfsSubvolume> {
    let Ok(out) = run_capture(
        "findmnt",
        &["-rn", "-t", "btrfs", "-o", "TARGET,SOURCE,OPTIONS"],
    ) else {
        return Vec::new();
    };
    if !out.success() {
        return Vec::new();
    }
    parse_btrfs_findmnt(&out.stdout)
}

pub fn parse_btrfs_findmnt(stdout: &str) -> Vec<BtrfsSubvolume> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 3 {
            continue;
        }
        let target = cols[0].to_string();
        let raw_source = cols[1];
        let options = cols[2];

        let (device, subvol_name) = if let Some((dev, rest)) = raw_source.split_once('[') {
            (dev.to_string(), rest.trim_end_matches(']').to_string())
        } else {
            (raw_source.to_string(), "/".to_string())
        };

        let compression = options
            .split(',')
            .find_map(|opt| opt.strip_prefix("compress="))
            .map(String::from);

        out.push(BtrfsSubvolume {
            target,
            subvol_name,
            device,
            compression,
        });
    }
    out
}

fn load_system_snapshots(has_btrfs: bool) -> (SnapshotBackend, Vec<SystemSnapshotEntry>) {
    if which("snapper").is_some()
        && let Ok(cfgs) = run_capture("snapper", &["list-configs"])
        && cfgs.success()
        && cfgs.stdout.lines().count() > 2
    {
        let mut snaps = Vec::new();
        if let Ok(out) = run_capture(
            "snapper",
            &[
                "--csvout",
                "list",
                "--columns",
                "number,type,date,description",
            ],
        ) && out.success()
        {
            for line in out.stdout.lines().skip(1) {
                let cols: Vec<&str> = line.split(',').collect();
                if cols.len() >= 4 {
                    let id = cols[0].trim();
                    if id == "0" || id.is_empty() {
                        continue;
                    }
                    snaps.push(SystemSnapshotEntry {
                        id: format!("#{id}"),
                        kind: cols[1].trim().to_string(),
                        date: cols[2].trim().to_string(),
                        description: cols[3..].join(",").trim().to_string(),
                    });
                }
            }
            snaps.reverse();
        }
        return (SnapshotBackend::Snapper, snaps);
    }

    if which("timeshift").is_some() {
        return (SnapshotBackend::Timeshift, Vec::new());
    }

    if has_btrfs {
        return (SnapshotBackend::BtrfsDirect, Vec::new());
    }

    (SnapshotBackend::None, Vec::new())
}

pub fn create_system_snapshot(backend: SnapshotBackend, note: &str) -> Result<String> {
    let label = if note.trim().is_empty() {
        "Veyra manual snapshot"
    } else {
        note.trim()
    };
    match backend {
        SnapshotBackend::Snapper => {
            let out = run_capture("pkexec", &["snapper", "create", "--description", label])?;
            if !out.success() {
                bail!("{}", first_err_line(&out.stderr, &out.stdout));
            }
            Ok(format!("Created Snapper snapshot: {label}"))
        }
        SnapshotBackend::Timeshift => {
            let out = run_capture("pkexec", &["timeshift", "--create", "--comments", label])?;
            if !out.success() {
                bail!("{}", first_err_line(&out.stderr, &out.stdout));
            }
            Ok(format!("Created Timeshift snapshot: {label}"))
        }
        _ => bail!("Install Snapper or Timeshift to create automatic system snapshots"),
    }
}

fn first_err_line(stderr: &str, stdout: &str) -> String {
    stderr
        .lines()
        .chain(stdout.lines())
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("Command failed")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lsblk_disks_and_usb_first() {
        let sample = r#"{
          "blockdevices": [
            {"name":"nvme0n1","kname":"nvme0n1","size":"953.9G","rm":false,"tran":"nvme","model":"SSD 1TB","type":"disk","children":[
              {"name":"nvme0n1p2","kname":"nvme0n1p2","fstype":"btrfs","size":"952.9G","mountpoints":["/var/log","/home","/"],"rm":false,"type":"part"}
            ]},
            {"name":"sda","kname":"sda","size":"32G","rm":true,"tran":"usb","model":"SanDisk Ultra","type":"disk","children":[
              {"name":"sda1","kname":"sda1","label":"BACKUP","fstype":"exfat","size":"32G","mountpoints":[null],"rm":true,"type":"part"}
            ]}
          ]
        }"#;
        let disks = parse_lsblk_json(sample);
        assert_eq!(disks.len(), 2);
        assert!(disks[0].is_usb());
        assert_eq!(disks[0].model, "SanDisk Ultra");
        assert!(disks[0].partitions[0].is_mountable_fs());
        assert!(!disks[0].partitions[0].is_system_critical());
        assert!(disks[1].partitions[0].is_system_critical());
        assert_eq!(disks[1].partitions[0].primary_mount(), Some("/"));
    }

    #[test]
    fn parses_btrfs_subvolumes_and_compression() {
        let sample = "\
/ /dev/nvme0n1p2[/@] rw,relatime,compress=zstd:3,ssd
/home /dev/nvme0n1p2[/@home] rw,relatime,compress=zstd:3,ssd
";
        let subvols = parse_btrfs_findmnt(sample);
        assert_eq!(subvols.len(), 2);
        assert_eq!(subvols[0].subvol_name, "/@");
        assert_eq!(subvols[0].compression.as_deref(), Some("zstd:3"));
        assert_eq!(subvols[1].target, "/home");
    }
}
