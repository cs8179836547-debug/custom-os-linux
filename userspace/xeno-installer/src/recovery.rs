use std::fs;
use std::path::Path;

use crate::engine;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootCheck {
    pub kernel_present: bool,
    pub initrd_present: bool,
    pub grub_cfg_present: bool,
    pub efi_runtime: bool,
}

impl BootCheck {
    pub fn probe(root: &Path) -> Self {
        Self {
            kernel_present: root.join("boot/vmlinuz-xeno").is_file() || Path::new("/boot/vmlinuz-xeno").is_file(),
            initrd_present: root.join("boot/initramfs-xeno.cpio.gz").is_file() || Path::new("/boot/initramfs-xeno.cpio.gz").is_file(),
            grub_cfg_present: root.join("boot/grub/grub.cfg").is_file() || Path::new("/boot/grub/grub.cfg").is_file(),
            efi_runtime: Path::new("/sys/firmware/efi").is_dir(),
        }
    }
}

pub fn restore_default_config(root: &Path, confirmed: bool) -> Result<String, String> {
    if !confirmed {
        return Err("confirmation required (--confirm) before restoring configuration".into());
    }
    let bak = root.join("var/lib/xeno-installer/xeno.conf.bak");
    let dst = root.join("etc/xeno/xeno.conf");
    if !bak.is_file() {
        return Err(format!("backup not found: {}", bak.display()));
    }
    if let Some(p) = dst.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    fs::copy(&bak, &dst).map_err(|e| e.to_string())?;
    Ok(format!("restored {} from backup", dst.display()))
}

pub fn repair_plan_lines() -> Vec<&'static str> {
    let existing = engine::detect_existing_os();
    let _ = existing;
    vec![
        "1. Mount ESP at /boot/efi (keep other OS boot folders).",
        "2. Verify media: xeno-installer recovery verify-media",
        "3. Read-only check: fsck.ext4 -n /dev/<root-part>",
        "4. Repair GRUB: grub-install --efi-directory=/boot/efi",
        "5. Restore config: recovery restore-config --confirm",
    ]
}
