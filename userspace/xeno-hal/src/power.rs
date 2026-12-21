use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::{Capability, HalError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatteryInfo {
    pub name: String,
    pub capacity_pct: u8,
    pub status: String,
    pub ac_online: bool,
}

pub fn probe_battery() -> Capability<BatteryInfo> {
    probe_battery_in(Path::new("/sys/class/power_supply"))
}

pub fn probe_battery_in(base: &Path) -> Capability<BatteryInfo> {
    let Ok(rd) = fs::read_dir(base) else {
        return Capability::Unavailable("power_supply sysfs absent".into());
    };
    let mut ac_online = false;
    let mut found: Option<(String, u8, String)> = None;

    for entry in rd.flatten() {
        let p = entry.path();
        let kind = fs::read_to_string(p.join("type")).unwrap_or_default();
        let kind = kind.trim();
        if kind == "Mains" || kind == "AC" {
            if fs::read_to_string(p.join("online")).unwrap_or_default().trim() == "1" {
                ac_online = true;
            }
        } else if kind == "Battery" && found.is_none() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let cap = fs::read_to_string(p.join("capacity"))
                .ok()
                .and_then(|s| s.trim().parse::<u8>().ok())
                .unwrap_or(0)
                .min(100);
            let status = fs::read_to_string(p.join("status"))
                .unwrap_or_else(|_| "Unknown".into())
                .trim()
                .to_string();
            found = Some((name, cap, status));
        }
    }

    match found {
        Some((name, capacity_pct, status)) => Capability::Available(BatteryInfo {
            name,
            capacity_pct,
            status,
            ac_online,
        }),
        None => Capability::Unavailable("No battery detected".into()),
    }
}

pub fn read_sleep_states() -> Vec<String> {
    fs::read_to_string("/sys/power/state")
        .unwrap_or_default()
        .split_whitespace()
        .map(|s| s.to_string())
        .collect()
}

/// Safely request suspend only if the state is advertised by the kernel and writable.
pub fn request_sleep(state: &str) -> Result<(), HalError> {
    let states = read_sleep_states();
    if !states.iter().any(|s| s == state) {
        return Err(HalError::Unavailable(format!("sleep state '{state}' not supported")));
    }
    match fs::write("/sys/power/state", format!("{state}\n")) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::PermissionDenied => {
            Err(HalError::PermissionDenied("requires root or sleep capability".into()))
        }
        Err(e) => Err(HalError::Io(e.to_string())),
    }
}
