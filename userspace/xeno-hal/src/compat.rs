use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompatStatus {
    Supported,
    Fallback,
    MissingDriver,
}

impl CompatStatus {
    pub fn label(self) -> &'static str {
        match self {
            CompatStatus::Supported => "OK",
            CompatStatus::Fallback => "Fallback",
            CompatStatus::MissingDriver => "Missing",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PciDeviceCompat {
    pub slot: String,
    pub category: &'static str,
    pub vendor_id: String,
    pub device_id: String,
    pub manufacturer: &'static str,
    pub driver: Option<String>,
    pub status: CompatStatus,
    pub recommendation: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockDeviceInfo {
    pub name: String,
    pub kind: &'static str,
    pub size_mib: u64,
    pub removable: bool,
    pub model: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaptopFeatures {
    pub lid_state: Option<String>,
    pub kbd_backlight_name: Option<String>,
    pub kbd_backlight_pct: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuCaps {
    pub vendor: String,
    pub flags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatReport {
    pub pci_devices: Vec<PciDeviceCompat>,
    pub block_devices: Vec<BlockDeviceInfo>,
    pub laptop: LaptopFeatures,
    pub cpu_caps: CpuCaps,
}

impl CompatReport {
    pub fn missing_driver_count(&self) -> usize {
        self.pci_devices
            .iter()
            .filter(|d| d.status == CompatStatus::MissingDriver)
            .count()
    }

    pub fn fallback_count(&self) -> usize {
        self.pci_devices
            .iter()
            .filter(|d| d.status == CompatStatus::Fallback)
            .count()
    }
}

pub fn manufacturer_name(vendor_id: &str) -> &'static str {
    match vendor_id.to_ascii_lowercase().as_str() {
        "0x1002" | "0x1022" => "AMD",
        "0x8086" => "Intel",
        "0x10de" => "NVIDIA",
        "0x10ec" => "Realtek",
        "0x14e4" => "Broadcom",
        "0x168c" | "0x17cb" => "Qualcomm",
        "0x14c3" => "MediaTek",
        "0x1344" => "Micron",
        "0x144d" => "Samsung",
        "0x1af4" => "VirtIO (Red Hat)",
        "0x1234" | "0x1b36" => "QEMU",
        _ => "Unknown",
    }
}

pub fn classify_pci_class(class_hex: &str) -> Option<&'static str> {
    if class_hex.starts_with("0x03") {
        Some("GPU")
    } else if class_hex.starts_with("0x0280") {
        Some("Wi-Fi")
    } else if class_hex.starts_with("0x0200") {
        Some("Ethernet")
    } else if class_hex.starts_with("0x04") {
        Some("Audio")
    } else if class_hex.starts_with("0x0108") {
        Some("NVMe")
    } else if class_hex.starts_with("0x01") {
        Some("Storage")
    } else if class_hex.starts_with("0x0c03") {
        Some("USB xHCI")
    } else {
        None
    }
}

pub fn evaluate_driver(category: &str, vendor_id: &str, driver: Option<&str>) -> (CompatStatus, &'static str) {
    match driver {
        None => {
            let rec = match (category, vendor_id.to_ascii_lowercase().as_str()) {
                ("GPU", "0x1002") => "enable amdgpu",
                ("GPU", "0x8086") => "enable i915/xe",
                ("GPU", "0x10de") => "nouveau or proprietary nvidia",
                ("Wi-Fi", "0x8086") => "enable iwlwifi + firmware",
                ("Wi-Fi", "0x10ec") => "enable rtw89/rtw88 + firmware",
                ("Ethernet", _) => "enable e1000e/r8169/virtio_net",
                ("Audio", _) => "enable snd_hda_intel/sof",
                ("NVMe", _) => "enable nvme",
                _ => "check kernel driver config",
            };
            (CompatStatus::MissingDriver, rec)
        }
        Some(d) => {
            if matches!(d, "nouveau" | "simpledrm" | "vesafb" | "efifb" | "bochs-drm") {
                (CompatStatus::Fallback, "fallback active (ok for desktop)")
            } else {
                (CompatStatus::Supported, "kernel driver bound")
            }
        }
    }
}

fn read_trim(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let t = raw.trim();
    if t.is_empty() { None } else { Some(t.to_string()) }
}

pub fn probe_pci_in(dir: &Path) -> Vec<PciDeviceCompat> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        let Some(class_hex) = read_trim(&p.join("class")) else {
            continue;
        };
        let Some(category) = classify_pci_class(&class_hex) else {
            continue;
        };
        let vendor_id = read_trim(&p.join("vendor")).unwrap_or_else(|| "0x0000".into());
        let device_id = read_trim(&p.join("device")).unwrap_or_else(|| "0x0000".into());
        let driver = fs::read_link(p.join("driver"))
            .ok()
            .and_then(|t| t.file_name().map(|n| n.to_string_lossy().into_owned()));
        let (status, recommendation) = evaluate_driver(category, &vendor_id, driver.as_deref());
        out.push(PciDeviceCompat {
            slot: e.file_name().to_string_lossy().into_owned(),
            category,
            manufacturer: manufacturer_name(&vendor_id),
            vendor_id,
            device_id,
            driver,
            status,
            recommendation,
        });
    }
    out.sort_by(|a, b| a.category.cmp(b.category).then_with(|| a.slot.cmp(&b.slot)));
    out
}

pub fn probe_block_in(dir: &Path) -> Vec<BlockDeviceInfo> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("zram") {
            continue;
        }
        let p = e.path();
        let sectors = read_trim(&p.join("size"))
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        if sectors == 0 {
            continue;
        }
        let removable = read_trim(&p.join("removable")).is_some_and(|v| v == "1");
        let kind = if name.starts_with("nvme") {
            "NVMe"
        } else if name.starts_with("sr") {
            "Optical"
        } else if name.starts_with("vd") {
            "VirtIO"
        } else if removable {
            "USB/Removable"
        } else {
            "SATA/Disk"
        };
        let model = read_trim(&p.join("device/model")).unwrap_or_else(|| name.clone());
        out.push(BlockDeviceInfo {
            name,
            kind,
            size_mib: sectors / 2048,
            removable,
            model,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn probe_laptop_features() -> LaptopFeatures {
    let mut lid_state = None;
    if let Ok(rd) = fs::read_dir("/proc/acpi/button/lid") {
        for e in rd.flatten() {
            if let Some(raw) = read_trim(&e.path().join("state")) {
                lid_state = Some(raw.replace("state:", "").trim().to_string());
                break;
            }
        }
    }
    let mut kbd_backlight_name = None;
    let mut kbd_backlight_pct = None;
    if let Ok(rd) = fs::read_dir("/sys/class/leds") {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.contains("kbd_backlight") {
                let cur = read_trim(&e.path().join("brightness"))
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                let max = read_trim(&e.path().join("max_brightness"))
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                kbd_backlight_name = Some(n);
                if max > 0 {
                    kbd_backlight_pct = Some(((cur * 100) / max).min(100) as u8);
                }
                break;
            }
        }
    }
    LaptopFeatures {
        lid_state,
        kbd_backlight_name,
        kbd_backlight_pct,
    }
}

pub fn probe_cpu_caps() -> CpuCaps {
    let mut vendor = String::from("Unknown");
    let mut flags = Vec::new();
    if let Ok(raw) = fs::read_to_string("/proc/cpuinfo") {
        for line in raw.lines() {
            if vendor == "Unknown"
                && let Some(v) = line.strip_prefix("vendor_id")
                && let Some((_, val)) = v.split_once(':')
            {
                vendor = val.trim().to_string();
            }
            if flags.is_empty()
                && let Some(f) = line.strip_prefix("flags")
                && let Some((_, val)) = f.split_once(':')
            {
                for want in ["aes", "avx", "avx2", "sse4_2", "vmx", "svm", "fma"] {
                    if val.split_whitespace().any(|tok| tok == want) {
                        flags.push(want.to_string());
                    }
                }
            }
        }
    }
    CpuCaps { vendor, flags }
}

pub fn probe_compat() -> CompatReport {
    CompatReport {
        pci_devices: probe_pci_in(Path::new("/sys/bus/pci/devices")),
        block_devices: probe_block_in(Path::new("/sys/block")),
        laptop: probe_laptop_features(),
        cpu_caps: probe_cpu_caps(),
    }
}
