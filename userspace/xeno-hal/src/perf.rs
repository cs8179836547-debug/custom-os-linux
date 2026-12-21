use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct PerfSnapshot {
    pub cpu_driver: Option<String>,
    pub cpu_governor: Option<String>,
    pub cpu_cur_mhz: Option<u64>,
    pub cpu_max_mhz: Option<u64>,
    pub epp_current: Option<String>,
    pub epp_writable: bool,
    pub gpu_busy_pct: Option<u8>,
    pub swap_total_mib: u64,
    pub swap_used_mib: u64,
    pub zram_present: bool,
    pub mem_pressure: Option<String>,
    pub disk_read_sectors: u64,
    pub disk_write_sectors: u64,
    pub boot_uptime_secs: Option<f32>,
}

fn read_trim(path: &str) -> Option<String> {
    let s = fs::read_to_string(path).ok()?;
    let t = s.trim();
    if t.is_empty() { None } else { Some(t.to_string()) }
}

fn probe_gpu_busy() -> Option<u8> {
    let rd = fs::read_dir("/sys/class/drm").ok()?;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        let p = e.path().join("device/gpu_busy_percent");
        if let Ok(raw) = fs::read_to_string(p)
            && let Ok(v) = raw.trim().parse::<u8>()
        {
            return Some(v.min(100));
        }
    }
    None
}

fn probe_swap() -> (u64, u64) {
    let Ok(raw) = fs::read_to_string("/proc/meminfo") else {
        return (0, 0);
    };
    let mut total_kb = 0u64;
    let mut free_kb = 0u64;
    for l in raw.lines() {
        if let Some(v) = l.strip_prefix("SwapTotal:") {
            total_kb = v.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
        } else if let Some(v) = l.strip_prefix("SwapFree:") {
            free_kb = v.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
        }
    }
    (total_kb / 1024, total_kb.saturating_sub(free_kb) / 1024)
}

fn probe_disk_io() -> (u64, u64) {
    let Ok(raw) = fs::read_to_string("/proc/diskstats") else {
        return (0, 0);
    };
    let mut r = 0u64;
    let mut w = 0u64;
    for line in raw.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 10 {
            let dev = cols[2];
            // Sum whole block devices (skip loop/ram/partition duplicates)
            if dev.starts_with("sd") && dev.len() == 3
                || (dev.starts_with("nvme") && !dev.contains('p'))
                || (dev.starts_with("vd") && dev.len() == 3)
                || dev.starts_with("sr")
            {
                r = r.saturating_add(cols[5].parse().unwrap_or(0));
                w = w.saturating_add(cols[9].parse().unwrap_or(0));
            }
        }
    }
    (r, w)
}

fn probe_zram() -> bool {
    let Ok(rd) = fs::read_dir("/sys/block") else {
        return false;
    };
    rd.flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with("zram"))
}

pub fn probe_perf() -> PerfSnapshot {
    let base = "/sys/devices/system/cpu/cpu0/cpufreq";
    let epp_path = format!("{base}/energy_performance_preference");
    let epp_writable = Path::new(&epp_path).exists()
        && fs::OpenOptions::new().write(true).open(&epp_path).is_ok();
    let (swap_total_mib, swap_used_mib) = probe_swap();
    let (disk_read_sectors, disk_write_sectors) = probe_disk_io();

    let boot_uptime_secs = read_trim("/run/xeno/boot_time.txt")
        .or_else(|| read_trim("/proc/uptime"))
        .and_then(|s| s.split_whitespace().next()?.parse::<f32>().ok());

    PerfSnapshot {
        cpu_driver: read_trim(&format!("{base}/scaling_driver")),
        cpu_governor: read_trim(&format!("{base}/scaling_governor")),
        cpu_cur_mhz: read_trim(&format!("{base}/scaling_cur_freq"))
            .and_then(|s| s.parse::<u64>().ok().map(|khz| khz / 1000)),
        cpu_max_mhz: read_trim(&format!("{base}/cpuinfo_max_freq"))
            .and_then(|s| s.parse::<u64>().ok().map(|khz| khz / 1000)),
        epp_current: read_trim(&epp_path),
        epp_writable,
        gpu_busy_pct: probe_gpu_busy(),
        swap_total_mib,
        swap_used_mib,
        zram_present: probe_zram(),
        mem_pressure: read_trim("/proc/pressure/memory").map(|s| s.lines().next().unwrap_or("").to_string()),
        disk_read_sectors,
        disk_write_sectors,
        boot_uptime_secs,
    }
}

/// Safely apply a power profile (`power_saver`, `balanced`, `performance`) using standard
/// Linux `cpufreq` EPP interface — only when actually exposed and writable.
pub fn set_power_profile(profile: &str) -> Result<String, String> {
    let epp = match profile {
        "power_saver" | "power" => "power",
        "balanced" | "balance_performance" => "balance_performance",
        "performance" => "performance",
        other => return Err(format!("unknown profile '{other}'")),
    };
    let path = "/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference";
    if !Path::new(path).exists() {
        return Err("cpufreq EPP interface not exposed on this CPU/VM".into());
    }
    fs::write(path, format!("{epp}\n")).map_err(|e| format!("cannot write EPP: {e}"))?;
    Ok(epp.to_string())
}
