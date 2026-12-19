use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct HardwareInventory {
    pub cpu_count: usize,
    pub cpu_model: String,
    pub mem_total_kb: u64,
    pub block_devices: Vec<String>,
    pub pci_devices: Vec<String>,
    pub usb_devices: Vec<String>,
    pub net_interfaces: Vec<String>,
    pub input_devices: Vec<String>,
    pub display_devices: Vec<String>,
}

pub fn discover_hardware() -> HardwareInventory {
    let (cpu_count, cpu_model) = parse_cpuinfo(
        &fs::read_to_string("/proc/cpuinfo").unwrap_or_default(),
    );
    let mem_total_kb = crate::mem::read_meminfo()
        .map(|m| m.total_kb)
        .unwrap_or(0);

    HardwareInventory {
        cpu_count,
        cpu_model,
        mem_total_kb,
        block_devices: discover_block_devices(Path::new("/sys/block")),
        pci_devices: discover_pci_devices(Path::new("/sys/bus/pci/devices")),
        usb_devices: discover_usb_devices(Path::new("/sys/bus/usb/devices")),
        net_interfaces: list_dir_names(Path::new("/sys/class/net")),
        input_devices: discover_input_devices(Path::new("/sys/class/input")),
        display_devices: discover_display_devices(),
    }
}

pub fn parse_cpuinfo(raw: &str) -> (usize, String) {
    let mut count = 0usize;
    let mut model = String::from("unknown");
    for line in raw.lines() {
        if line.starts_with("processor") {
            count += 1;
        } else if line.starts_with("model name")
            && model == "unknown"
            && let Some((_, val)) = line.split_once(':')
        {
            model = val.trim().to_string();
        }
    }
    (count, model)
}

fn list_dir_names(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            out.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    out.sort();
    out
}

fn discover_block_devices(sys_block: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for name in list_dir_names(sys_block) {
        if name.starts_with("loop") || name.starts_with("ram") {
            continue;
        }
        let sectors: u64 = fs::read_to_string(sys_block.join(&name).join("size"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
        if sectors > 0 {
            let mib = (sectors * 512) / (1024 * 1024);
            out.push(format!("{name} ({mib} MiB)"));
        } else {
            out.push(name);
        }
    }
    out
}

fn discover_pci_devices(sys_pci: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for slot in list_dir_names(sys_pci) {
        let p = sys_pci.join(&slot);
        let vendor = fs::read_to_string(p.join("vendor")).unwrap_or_default();
        let device = fs::read_to_string(p.join("device")).unwrap_or_default();
        let class = fs::read_to_string(p.join("class")).unwrap_or_default();
        out.push(format!(
            "{slot} [{} {} class={}]",
            vendor.trim(),
            device.trim(),
            class.trim()
        ));
    }
    out
}

fn discover_usb_devices(sys_usb: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for dev in list_dir_names(sys_usb) {
        if dev.contains(':') {
            continue;
        }
        let p = sys_usb.join(&dev);
        let prod = fs::read_to_string(p.join("product")).unwrap_or_default();
        let idv = fs::read_to_string(p.join("idVendor")).unwrap_or_default();
        let idp = fs::read_to_string(p.join("idProduct")).unwrap_or_default();
        let label = if prod.trim().is_empty() {
            format!("{dev} [{}:{}]", idv.trim(), idp.trim())
        } else {
            format!("{dev}: {} [{}:{}]", prod.trim(), idv.trim(), idp.trim())
        };
        out.push(label);
    }
    out
}

fn discover_input_devices(sys_input: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for dev in list_dir_names(sys_input) {
        if !dev.starts_with("input") {
            continue;
        }
        let name = fs::read_to_string(sys_input.join(&dev).join("name")).unwrap_or_default();
        if !name.trim().is_empty() {
            out.push(format!("{dev}: {}", name.trim()));
        }
    }
    out
}

fn discover_display_devices() -> Vec<String> {
    let mut out = Vec::new();
    for fb in list_dir_names(Path::new("/sys/class/graphics")) {
        if fb == "fbcon" {
            continue;
        }
        let name = fs::read_to_string(format!("/sys/class/graphics/{fb}/name"))
            .unwrap_or_default();
        out.push(if name.trim().is_empty() {
            fb
        } else {
            format!("{fb}: {}", name.trim())
        });
    }
    for drm in list_dir_names(Path::new("/sys/class/drm")) {
        if drm.starts_with("card") {
            out.push(format!("drm/{drm}"));
        }
    }
    if Path::new("/dev/tty0").exists() {
        out.push("vga-console (/dev/tty0)".to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_cpuinfo() {
        let sample = "processor\t: 0\nmodel name\t: AMD QEMU Virtual CPU\nprocessor\t: 1\nmodel name\t: AMD QEMU Virtual CPU\n";
        let (count, model) = parse_cpuinfo(sample);
        assert_eq!(count, 2);
        assert_eq!(model, "AMD QEMU Virtual CPU");
    }
}
