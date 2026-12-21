use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskInfo {
    pub name: String,
    pub path: String,
    pub kind: &'static str,
    pub size_mib: u64,
    pub removable: bool,
    pub model: String,
    pub partitions: Vec<String>,
    pub hosts_root: bool,
}

fn read_trim(p: &Path) -> Option<String> {
    let raw = fs::read_to_string(p).ok()?;
    let t = raw.trim();
    if t.is_empty() { None } else { Some(t.to_string()) }
}

fn protected_mount_sources() -> Vec<String> {
    let Ok(mounts) = fs::read_to_string("/proc/mounts") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in mounts.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 2 {
            let src = cols[0];
            let mnt = cols[1];
            if src.starts_with("/dev/")
                && (mnt == "/"
                    || mnt == "/etc"
                    || mnt == "/usr"
                    || mnt == "/var"
                    || mnt == "/boot"
                    || mnt == "/boot/efi"
                    || mnt.starts_with("/home"))
            {
                out.push(src.to_string());
            }
        }
    }
    out
}

pub fn list_disks_in(sys_block: &Path, protected_devs: &[String]) -> Vec<DiskInfo> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(sys_block) else {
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
            "USB"
        } else {
            "SATA/Disk"
        };
        let model = read_trim(&p.join("device/model")).unwrap_or_else(|| name.clone());
        let mut partitions = Vec::new();
        if let Ok(prd) = fs::read_dir(&p) {
            for pe in prd.flatten() {
                let pn = pe.file_name().to_string_lossy().into_owned();
                if pn.starts_with(&name) && pn != name && pe.path().join("partition").exists() {
                    partitions.push(pn);
                }
            }
        }
        partitions.sort();
        let dev_path = format!("/dev/{name}");
        let hosts_root = protected_devs
            .iter()
            .any(|src| src == &dev_path || src.starts_with(&dev_path));
        out.push(DiskInfo {
            name,
            path: dev_path,
            kind,
            size_mib: sectors / 2048,
            removable,
            model,
            partitions,
            hosts_root,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn list_disks() -> Vec<DiskInfo> {
    let protected = protected_mount_sources();
    list_disks_in(Path::new("/sys/block"), &protected)
}

pub fn list_installable_disks() -> Vec<DiskInfo> {
    list_disks()
        .into_iter()
        .filter(|d| d.kind != "Optical")
        .collect()
}
