use crate::disks::DiskInfo;
use std::path::Path;

pub const MIN_DISK_MIB: u64 = 1024;
pub const ESP_SIZE_MIB: u64 = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilesystemKind {
    Ext4,
    Btrfs,
}

impl FilesystemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ext4 => "ext4",
            Self::Btrfs => "btrfs",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartitionSpec {
    pub index: u8,
    pub mountpoint: &'static str,
    pub fstype: &'static str,
    pub gpt_type: &'static str,
    pub size_mib: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPlan {
    pub disk_name: String,
    pub disk_path: String,
    pub total_mib: u64,
    pub mode: &'static str,
    pub filesystem: FilesystemKind,
    pub encrypt_luks2: bool,
    pub create_home_part: bool,
    pub create_swap_mib: u64,
    pub partitions: Vec<PartitionSpec>,
    pub confirm_wipe_token: String,
}

pub fn tool_exists(name: &str) -> bool {
    ["/usr/sbin", "/sbin", "/usr/bin", "/bin"]
        .iter()
        .any(|d| Path::new(d).join(name).is_file())
}

pub fn build_auto_gpt_plan(
    disk: &DiskInfo,
    fs: FilesystemKind,
    encrypt_luks2: bool,
    create_home: bool,
    swap_mib: u64,
) -> Result<InstallPlan, String> {
    if disk.kind == "Optical" {
        return Err(format!("refusing optical read-only media '{}'", disk.path));
    }
    if disk.hosts_root {
        return Err(format!(
            "SAFETY BLOCK: '{}' hosts the active running root filesystem (/)",
            disk.path
        ));
    }
    if disk.size_mib < MIN_DISK_MIB {
        return Err(format!(
            "disk '{}' is too small ({} MiB < minimum {MIN_DISK_MIB} MiB)",
            disk.path, disk.size_mib
        ));
    }
    if fs == FilesystemKind::Btrfs && !tool_exists("mkfs.btrfs") {
        return Err("btrfs requested, but mkfs.btrfs is not installed".into());
    }
    if encrypt_luks2 && !tool_exists("cryptsetup") {
        return Err("LUKS2 requested, but cryptsetup is not installed".into());
    }

    let mut remaining = disk.size_mib.saturating_sub(ESP_SIZE_MIB);
    let mut parts = vec![PartitionSpec {
        index: 1,
        mountpoint: "/boot/efi",
        fstype: "vfat",
        gpt_type: "EF00",
        size_mib: ESP_SIZE_MIB,
    }];
    let mut idx = 2u8;
    let actual_swap = if swap_mib > 0 && remaining >= swap_mib + 512 {
        remaining -= swap_mib;
        parts.push(PartitionSpec {
            index: idx,
            mountpoint: "swap",
            fstype: "swap",
            gpt_type: "8200",
            size_mib: swap_mib,
        });
        idx += 1;
        swap_mib
    } else {
        0
    };
    if create_home && remaining >= 2048 {
        let root_mib = remaining / 2;
        let home_mib = remaining - root_mib;
        parts.push(PartitionSpec {
            index: idx,
            mountpoint: "/",
            fstype: fs.as_str(),
            gpt_type: "8300",
            size_mib: root_mib,
        });
        parts.push(PartitionSpec {
            index: idx + 1,
            mountpoint: "/home",
            fstype: fs.as_str(),
            gpt_type: "8300",
            size_mib: home_mib,
        });
    } else {
        parts.push(PartitionSpec {
            index: idx,
            mountpoint: "/",
            fstype: fs.as_str(),
            gpt_type: "8300",
            size_mib: remaining,
        });
    }

    Ok(InstallPlan {
        disk_name: disk.name.clone(),
        disk_path: disk.path.clone(),
        total_mib: disk.size_mib,
        mode: "auto-gpt",
        filesystem: fs,
        encrypt_luks2,
        create_home_part: create_home,
        create_swap_mib: actual_swap,
        partitions: parts,
        confirm_wipe_token: format!("ERASE-{}", disk.name),
    })
}

pub fn validate_confirmation(plan: &InstallPlan, token: &str) -> Result<(), String> {
    if token.trim() != plan.confirm_wipe_token {
        return Err(format!(
            "confirmation mismatch: pass exact token '{}'",
            plan.confirm_wipe_token
        ));
    }
    Ok(())
}
