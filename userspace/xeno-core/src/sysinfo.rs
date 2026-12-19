use std::fs;

#[derive(Debug, Clone)]
pub struct SysInfo {
    pub os_name: String,
    pub hostname: String,
    pub kernel_version: String,
    pub arch: &'static str,
    pub uptime_secs: f64,
    pub load_1m: String,
}

pub fn read_uptime_secs() -> Option<f64> {
    let raw = fs::read_to_string("/proc/uptime").ok()?;
    raw.split_whitespace().next()?.parse::<f64>().ok()
}

pub fn read_sysinfo() -> SysInfo {
    let os_release = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let os_name = parse_os_pretty_name(&os_release).unwrap_or_else(|| "Xeno OS".to_string());
    let hostname = fs::read_to_string("/proc/sys/kernel/hostname")
        .unwrap_or_else(|_| "xeno-os".to_string())
        .trim()
        .to_string();
    let kernel_version = fs::read_to_string("/proc/sys/kernel/osrelease")
        .unwrap_or_else(|_| "unknown".to_string())
        .trim()
        .to_string();
    let load_1m = fs::read_to_string("/proc/loadavg")
        .unwrap_or_default()
        .split_whitespace()
        .next()
        .unwrap_or("0.00")
        .to_string();

    SysInfo {
        os_name,
        hostname,
        kernel_version,
        arch: std::env::consts::ARCH,
        uptime_secs: read_uptime_secs().unwrap_or(0.0),
        load_1m,
    }
}

pub fn parse_os_pretty_name(raw: &str) -> Option<String> {
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("PRETTY_NAME=") {
            return Some(rest.trim_matches('"').to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_os_release_pretty_name() {
        let raw = "NAME=\"Xeno OS\"\nPRETTY_NAME=\"Xeno OS 0.4 (Rust + Linux 7.4.0-rc7)\"\n";
        assert_eq!(
            parse_os_pretty_name(raw).as_deref(),
            Some("Xeno OS 0.4 (Rust + Linux 7.4.0-rc7)")
        );
    }
}
