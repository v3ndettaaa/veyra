use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::Instant;
use sysinfo::{Components, Disks, Networks, Pid, Signal, System};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskSnapshot {
    pub name: String,
    pub mount_point: String,
    pub fs_type: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
}

impl DiskSnapshot {
    pub fn usage_percent(&self) -> f32 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        (self.used_bytes as f64 / self.total_bytes as f64 * 100.0) as f32
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    pub status: String,
    pub exe_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorReading {
    pub label: String,
    pub temp_c: f32,
    pub critical_c: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuSnapshot {
    pub name: String,
    pub busy_percent: Option<f32>,
    pub temp_c: Option<f32>,
    pub vram_used_bytes: Option<u64>,
    pub vram_total_bytes: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub cpu_brand: String,
    pub cpu_usage: f32,
    pub per_core_usage: Vec<f32>,
    pub memory_used: u64,
    pub memory_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub uptime_secs: u64,
    pub load_avg: (f64, f64, f64),
    pub net_rx_bytes_per_sec: f64,
    pub net_tx_bytes_per_sec: f64,
    pub total_processes: usize,
    pub disks: Vec<DiskSnapshot>,
    pub processes: Vec<ProcessEntry>,
    pub sensors: Vec<SensorReading>,
    pub gpu: Option<GpuSnapshot>,
}

impl SystemSnapshot {
    pub fn memory_percent(&self) -> f32 {
        if self.memory_total == 0 {
            return 0.0;
        }
        (self.memory_used as f64 / self.memory_total as f64 * 100.0) as f32
    }

    pub fn swap_percent(&self) -> f32 {
        if self.swap_total == 0 {
            return 0.0;
        }
        (self.swap_used as f64 / self.swap_total as f64 * 100.0) as f32
    }
}

pub struct SystemTelemetry {
    sys: System,
    disks: Disks,
    networks: Networks,
    components: Components,
    last_sample: Instant,
}

impl Default for SystemTelemetry {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemTelemetry {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_all();
        let disks = Disks::new_with_refreshed_list();
        let networks = Networks::new_with_refreshed_list();
        let components = Components::new_with_refreshed_list();
        Self {
            sys,
            disks,
            networks,
            components,
            last_sample: Instant::now(),
        }
    }

    pub fn sample(&mut self) -> SystemSnapshot {
        let elapsed = self.last_sample.elapsed().as_secs_f64().max(0.1);
        self.last_sample = Instant::now();

        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        self.disks.refresh(true);
        self.networks.refresh(true);
        self.components.refresh(true);

        let cpu_brand = self
            .sys
            .cpus()
            .first()
            .map(|c| c.brand().trim().to_string())
            .unwrap_or_else(|| "CPU".to_string());

        let cpu_usage = self.sys.global_cpu_usage();
        let per_core_usage: Vec<f32> = self.sys.cpus().iter().map(|c| c.cpu_usage()).collect();

        let mut net_rx = 0u64;
        let mut net_tx = 0u64;
        for (name, data) in self.networks.list() {
            if name == "lo" {
                continue;
            }
            net_rx = net_rx.saturating_add(data.received());
            net_tx = net_tx.saturating_add(data.transmitted());
        }

        let mut disks: Vec<DiskSnapshot> = Vec::new();
        let mut seen_mounts = std::collections::HashSet::new();
        for d in self.disks.list() {
            let mount = d.mount_point().to_string_lossy().to_string();
            if d.total_space() == 0
                || mount.starts_with("/snap")
                || mount.starts_with("/run/credentials")
                || mount.starts_with("/var/cache")
                || mount.starts_with("/var/log")
                || mount.starts_with("/var/tmp")
                || mount == "/swap"
                || !seen_mounts.insert(mount.clone())
            {
                continue;
            }
            let total = d.total_space();
            let avail = d.available_space();
            disks.push(DiskSnapshot {
                name: d.name().to_string_lossy().to_string(),
                mount_point: mount,
                fs_type: d.file_system().to_string_lossy().to_string(),
                total_bytes: total,
                used_bytes: total.saturating_sub(avail),
                available_bytes: avail,
            });
        }
        disks.sort_by(|a, b| a.mount_point.cmp(&b.mount_point));

        let mut processes: Vec<ProcessEntry> = self
            .sys
            .processes()
            .values()
            .map(|p| ProcessEntry {
                pid: p.pid().as_u32(),
                name: p.name().to_string_lossy().to_string(),
                cpu_percent: p.cpu_usage(),
                memory_bytes: p.memory(),
                status: format!("{:?}", p.status()),
                exe_path: p
                    .exe()
                    .map(|e| e.to_string_lossy().to_string())
                    .unwrap_or_default(),
            })
            .collect();

        let total_processes = processes.len();
        processes.sort_by(|a, b| {
            b.cpu_percent
                .partial_cmp(&a.cpu_percent)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.memory_bytes.cmp(&a.memory_bytes))
        });
        processes.truncate(200);

        let mut sensors: Vec<SensorReading> = self
            .components
            .list()
            .iter()
            .filter_map(|c| {
                let temp = c.temperature()?;
                if temp <= 0.0 || temp > 150.0 {
                    return None;
                }
                Some(SensorReading {
                    label: c.label().to_string(),
                    temp_c: temp,
                    critical_c: c.critical(),
                })
            })
            .collect();
        sensors.sort_by(|a, b| a.label.cmp(&b.label));

        let load = System::load_average();

        SystemSnapshot {
            cpu_brand,
            cpu_usage,
            per_core_usage,
            memory_used: self.sys.used_memory(),
            memory_total: self.sys.total_memory(),
            swap_used: self.sys.used_swap(),
            swap_total: self.sys.total_swap(),
            uptime_secs: System::uptime(),
            load_avg: (load.one, load.five, load.fifteen),
            net_rx_bytes_per_sec: net_rx as f64 / elapsed,
            net_tx_bytes_per_sec: net_tx as f64 / elapsed,
            total_processes,
            disks,
            processes,
            sensors,
            gpu: read_drm_gpu_snapshot(),
        }
    }
}

fn read_drm_gpu_snapshot() -> Option<GpuSnapshot> {
    let drm = Path::new("/sys/class/drm");
    let entries = fs::read_dir(drm).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        let dev = entry.path().join("device");
        let busy_path = dev.join("gpu_busy_percent");
        let vram_total_path = dev.join("mem_info_vram_total");
        let vram_used_path = dev.join("mem_info_vram_used");

        let busy_percent = fs::read_to_string(&busy_path)
            .ok()
            .and_then(|s| s.trim().parse::<f32>().ok());
        let vram_total_bytes = fs::read_to_string(&vram_total_path)
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok());
        let vram_used_bytes = fs::read_to_string(&vram_used_path)
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok());

        let mut temp_c = None;
        if let Ok(hwmons) = fs::read_dir(dev.join("hwmon")) {
            for h in hwmons.flatten() {
                if let Ok(t) = fs::read_to_string(h.path().join("temp1_input"))
                    && let Ok(mc) = t.trim().parse::<f32>()
                {
                    temp_c = Some(mc / 1000.0);
                    break;
                }
            }
        }

        if busy_percent.is_some() || vram_total_bytes.is_some() || temp_c.is_some() {
            let vendor = fs::read_to_string(dev.join("vendor"))
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let label = match vendor.as_str() {
                "0x1002" => "AMD Radeon GPU",
                "0x8086" => "Intel Graphics",
                "0x10de" => "NVIDIA GPU",
                _ => "Linux DRM GPU",
            };
            return Some(GpuSnapshot {
                name: label.to_string(),
                busy_percent,
                temp_c,
                vram_used_bytes,
                vram_total_bytes,
            });
        }
    }
    None
}

pub fn terminate_process(pid: u32) -> Result<()> {
    let mut sys = System::new();
    let target = Pid::from_u32(pid);
    sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[target]), false);
    let proc = sys
        .process(target)
        .with_context(|| format!("process {pid} not found"))?;
    proc.kill_with(Signal::Term);
    Ok(())
}

pub fn kill_process(pid: u32) -> Result<()> {
    let mut sys = System::new();
    let target = Pid::from_u32(pid);
    sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[target]), false);
    let proc = sys
        .process(target)
        .with_context(|| format!("process {pid} not found"))?;
    proc.kill_with(Signal::Kill);
    Ok(())
}
