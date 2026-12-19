use std::fs;
use std::io;

#[derive(Debug, Clone, Default)]
pub struct MemInfo {
    pub total_kb: u64,
    pub free_kb: u64,
    pub available_kb: u64,
    pub buffers_kb: u64,
    pub cached_kb: u64,
    pub swap_total_kb: u64,
    pub swap_free_kb: u64,
}

impl MemInfo {
    pub fn used_kb(&self) -> u64 {
        self.total_kb.saturating_sub(self.available_kb)
    }

    pub fn used_percent(&self) -> f64 {
        if self.total_kb == 0 {
            0.0
        } else {
            (self.used_kb() as f64 / self.total_kb as f64) * 100.0
        }
    }
}

pub fn read_meminfo() -> io::Result<MemInfo> {
    let raw = fs::read_to_string("/proc/meminfo")?;
    Ok(parse_meminfo(&raw))
}

pub fn parse_meminfo(raw: &str) -> MemInfo {
    let mut info = MemInfo::default();
    for line in raw.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let val: u64 = rest
            .split_whitespace()
            .next()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        match key.trim() {
            "MemTotal" => info.total_kb = val,
            "MemFree" => info.free_kb = val,
            "MemAvailable" => info.available_kb = val,
            "Buffers" => info.buffers_kb = val,
            "Cached" => info.cached_kb = val,
            "SwapTotal" => info.swap_total_kb = val,
            "SwapFree" => info.swap_free_kb = val,
            _ => {}
        }
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_meminfo_values() {
        let sample = "\
MemTotal:        4016204 kB
MemFree:         3800000 kB
MemAvailable:    3900000 kB
Buffers:           10000 kB
Cached:            90000 kB
SwapTotal:             0 kB
SwapFree:              0 kB
";
        let m = parse_meminfo(sample);
        assert_eq!(m.total_kb, 4016204);
        assert_eq!(m.used_kb(), 116204);
        assert!(m.used_percent() > 2.0 && m.used_percent() < 3.5);
    }
}
