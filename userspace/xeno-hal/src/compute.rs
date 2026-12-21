use std::fs;
use xeno_core::{devices, mem};

#[derive(Debug, Clone)]
pub struct ComputeInfo {
    pub cpu_model: String,
    pub cpu_cores: usize,
    pub mem_total_mib: u64,
    pub mem_used_mib: u64,
    pub mem_avail_mib: u64,
    pub mem_used_pct: f32,
}

pub fn read_cpu_times() -> Option<(u64, u64)> {
    let raw = fs::read_to_string("/proc/stat").ok()?;
    let line = raw.lines().find(|l| l.starts_with("cpu "))?;
    let mut vals = line.split_whitespace().skip(1).filter_map(|s| s.parse::<u64>().ok());
    let user = vals.next()?;
    let nice = vals.next()?;
    let system = vals.next()?;
    let idle = vals.next()?;
    let iowait = vals.next().unwrap_or(0);
    let irq = vals.next().unwrap_or(0);
    let softirq = vals.next().unwrap_or(0);
    let steal = vals.next().unwrap_or(0);
    let total = user + nice + system + idle + iowait + irq + softirq + steal;
    Some((idle + iowait, total))
}

pub fn cpu_delta_percent(prev: (u64, u64), cur: (u64, u64)) -> f32 {
    let dt = cur.1.saturating_sub(prev.1);
    let di = cur.0.saturating_sub(prev.0);
    if dt == 0 {
        0.0
    } else {
        ((dt.saturating_sub(di)) as f32 / dt as f32 * 100.0).clamp(0.0, 100.0)
    }
}

pub fn probe_compute() -> ComputeInfo {
    let hw = devices::discover_hardware();
    let mi = mem::read_meminfo().unwrap_or_default();
    ComputeInfo {
        cpu_model: hw.cpu_model,
        cpu_cores: hw.cpu_count.max(1),
        mem_total_mib: mi.total_kb / 1024,
        mem_used_mib: mi.used_kb() / 1024,
        mem_avail_mib: mi.available_kb / 1024,
        mem_used_pct: mi.used_percent() as f32,
    }
}
