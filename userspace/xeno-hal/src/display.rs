use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::{Capability, HalError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BacklightInfo {
    pub device: String,
    pub path: PathBuf,
    pub current: u32,
    pub max: u32,
    pub percent: u8,
    pub writable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmConnectorInfo {
    pub name: String,
    pub status: String,
    pub modes: Vec<String>,
}

pub fn probe_backlight() -> Capability<BacklightInfo> {
    probe_backlight_in(Path::new("/sys/class/backlight"))
}

pub fn probe_backlight_in(base: &Path) -> Capability<BacklightInfo> {
    let Ok(rd) = fs::read_dir(base) else {
        return Capability::Unavailable("backlight sysfs absent".into());
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let p = entry.path();
        let max = fs::read_to_string(p.join("max_brightness"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);
        if max == 0 {
            continue;
        }
        let cur = fs::read_to_string(p.join("brightness"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(max)
            .min(max);
        let br_path = p.join("brightness");
        let writable = fs::OpenOptions::new().write(true).open(&br_path).is_ok();
        let percent = ((cur as u64 * 100) / max as u64).min(100) as u8;
        return Capability::Available(BacklightInfo {
            device: entry.file_name().to_string_lossy().into_owned(),
            path: br_path,
            current: cur,
            max,
            percent,
            writable,
        });
    }
    Capability::Unavailable("No backlight device".into())
}

pub fn set_backlight_percent(info: &BacklightInfo, pct: u8) -> Result<u8, HalError> {
    if !info.writable {
        return Err(HalError::PermissionDenied("backlight brightness not writable".into()));
    }
    let clamped = pct.clamp(5, 100);
    let raw = ((info.max as u64 * clamped as u64) / 100).max(1) as u32;
    match fs::write(&info.path, format!("{raw}\n")) {
        Ok(()) => Ok(clamped),
        Err(e) if e.kind() == ErrorKind::PermissionDenied => {
            Err(HalError::PermissionDenied(e.to_string()))
        }
        Err(e) => Err(HalError::Io(e.to_string())),
    }
}

pub fn probe_drm_connectors() -> Vec<DrmConnectorInfo> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir("/sys/class/drm") else {
        return out;
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.contains('-') {
            continue;
        }
        let p = entry.path();
        let status = fs::read_to_string(p.join("status"))
            .unwrap_or_else(|_| "unknown".into())
            .trim()
            .to_string();
        let modes = fs::read_to_string(p.join("modes"))
            .unwrap_or_default()
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .take(8)
            .collect();
        out.push(DrmConnectorInfo { name, status, modes });
    }
    out
}
