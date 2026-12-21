use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Command;

use crate::plan::tool_exists;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequirementsCheck {
    pub is_x86_64: bool,
    pub uefi_boot: bool,
    pub mem_total_mib: u64,
    pub mem_ok: bool,
    pub media_checksum_ok: Option<bool>,
    pub has_mkfs_ext4: bool,
    pub has_mkfs_vfat: bool,
    pub has_mkfs_btrfs: bool,
    pub has_cryptsetup: bool,
    pub has_grub_install: bool,
    pub has_efibootmgr: bool,
    pub existing_os_entries: Vec<String>,
}

impl RequirementsCheck {
    pub fn probe() -> Self {
        let is_x86_64 = cfg!(target_arch = "x86_64");
        let uefi_boot = Path::new("/sys/firmware/efi").is_dir();
        let mem_total_mib = fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|raw| {
                raw.lines()
                    .find(|l| l.starts_with("MemTotal:"))
                    .and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
                    .map(|kb| kb / 1024)
            })
            .unwrap_or(0);
        let mem_ok = mem_total_mib >= 1024;
        let media_checksum_ok = verify_media_manifest(Path::new("/etc/xeno/media.sha256")).ok();
        Self {
            is_x86_64,
            uefi_boot,
            mem_total_mib,
            mem_ok,
            media_checksum_ok,
            has_mkfs_ext4: tool_exists("mkfs.ext4"),
            has_mkfs_vfat: tool_exists("mkfs.vfat"),
            has_mkfs_btrfs: tool_exists("mkfs.btrfs"),
            has_cryptsetup: tool_exists("cryptsetup"),
            has_grub_install: tool_exists("grub-install"),
            has_efibootmgr: tool_exists("efibootmgr"),
            existing_os_entries: detect_existing_os(),
        }
    }
}

/// Detect existing EFI bootloaders read-only without modifying any partition or NVRAM entry.
pub fn detect_existing_os() -> Vec<String> {
    let mut found = Vec::new();
    for root in ["/boot/efi/EFI", "/efi/EFI"] {
        let Ok(rd) = fs::read_dir(root) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.eq_ignore_ascii_case("BOOT") {
                continue;
            }
            found.push(name);
        }
    }
    found.sort();
    found
}

/// Verify installation media checksum file using standard system `sha256sum`.
pub fn verify_media_manifest(manifest: &Path) -> Result<bool, String> {
    if !manifest.is_file() {
        return Err("media checksum manifest not present".into());
    }
    let raw = fs::read_to_string(manifest).map_err(|e| e.to_string())?;
    let mut checked = 0usize;
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(expected), Some(path_str)) = (parts.next(), parts.next()) else {
            continue;
        };
        let target = Path::new(path_str);
        if !target.is_file() {
            return Ok(false);
        }
        let out = Command::new("sha256sum")
            .arg(target)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Ok(false);
        }
        let actual = String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if !actual.eq_ignore_ascii_case(expected) {
            return Ok(false);
        }
        checked += 1;
    }
    Ok(checked > 0)
}

#[derive(Debug, Clone)]
pub struct StagedInstallConfig {
    pub username: String,
    pub hostname: String,
    pub is_admin: bool,
    pub language: String,
    pub keymap: String,
    pub password_hash: String, // Pre-hashed via yescrypt; NEVER plaintext!
}

pub fn validate_username(u: &str) -> Result<(), String> {
    if u.is_empty()
        || u.len() > 32
        || !u
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        || !u.chars().next().is_some_and(|c| c.is_ascii_lowercase())
    {
        return Err(format!("invalid username '{u}' (use lowercase a-z, 0-9, _ or -)"));
    }
    Ok(())
}

pub fn validate_hostname(h: &str) -> Result<(), String> {
    if h.is_empty()
        || h.len() > 63
        || !h
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
        || h.starts_with('-')
        || h.ends_with('-')
    {
        return Err(format!("invalid hostname '{h}'"));
    }
    Ok(())
}

fn log_step(log_path: &Path, msg: &str) {
    if let Some(p) = log_path.parent() {
        let _ = fs::create_dir_all(p);
    }
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
    {
        let _ = writeln!(f, "[xeno-installer] {msg}");
    }
}

/// Perform a safe, restartable, logged installation into a target directory (e.g., mounted
/// disposable virtual disk or test staging root). Never touches host `/`.
pub fn install_into_root(target_root: &Path, cfg: &StagedInstallConfig) -> Result<Vec<String>, String> {
    if target_root == Path::new("/") {
        return Err("SAFETY BLOCK: refusing to overwrite running root '/'".into());
    }
    validate_username(&cfg.username)?;
    validate_hostname(&cfg.hostname)?;
    if cfg.password_hash.starts_with("plain:") || cfg.password_hash.is_empty() {
        return Err("SAFETY BLOCK: refusing plaintext or empty password hash".into());
    }

    let log_path = target_root.join("var/log/xeno/installer.log");
    let journal = target_root.join("var/lib/xeno-installer/state");
    let mut steps = Vec::new();

    for d in [
        "etc", "etc/xeno", "boot/grub", "var/log/xeno",
        "var/lib/xeno-installer", "usr/bin", "usr/share/applications",
        "home", "root", "proc", "sys", "dev", "tmp", "run",
    ] {
        fs::create_dir_all(target_root.join(d)).map_err(|e| format!("mkdir {d}: {e}"))?;
    }
    let home_dir = target_root.join("home").join(&cfg.username);
    fs::create_dir_all(&home_dir).map_err(|e| format!("mkdir home: {e}"))?;
    log_step(&log_path, "created base directory hierarchy");
    steps.push("dirs_created".into());
    fs::write(&journal, "stage=dirs_created\n").map_err(|e| e.to_string())?;

    // OS identity, locale, keymap, hostname, fstab
    fs::write(
        target_root.join("etc/os-release"),
        "NAME=\"Xeno OS\"\nID=xeno\nVERSION_ID=\"1.3-phase13\"\nPRETTY_NAME=\"Xeno OS 1.3 (Installed)\"\n",
    )
    .map_err(|e| e.to_string())?;
    fs::write(target_root.join("etc/hostname"), format!("{}\n", cfg.hostname))
        .map_err(|e| e.to_string())?;
    fs::write(
        target_root.join("etc/xeno/locale.conf"),
        format!("LANG={}\nKEYMAP={}\n", cfg.language, cfg.keymap),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        target_root.join("etc/fstab"),
        "LABEL=XENO_ROOT  /          ext4  defaults,noatime  0 1\nLABEL=XENO_EFI   /boot/efi  vfat  umask=0077        0 2\n",
    )
    .map_err(|e| e.to_string())?;
    log_step(&log_path, "wrote os-release, hostname, locale.conf, fstab");
    steps.push("config_written".into());

    // User account + hashed password entry (no plaintext!)
    let group_extra = if cfg.is_admin { "wheel" } else { "users" };
    fs::write(
        target_root.join("etc/passwd"),
        format!(
            "root:x:0:0:root:/root:/bin/sh\nxenosvc:x:1000:1000:Xeno Service:/var/log/xeno:/bin/false\n{}:x:1001:1001:{}:/home/{}:/bin/sh\n",
            cfg.username, cfg.username, cfg.username
        ),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        target_root.join("etc/group"),
        format!("root:x:0:\nxenosvc:x:1000:\n{group_extra}:x:1001:{}\n", cfg.username),
    )
    .map_err(|e| e.to_string())?;
    let shadow_path = target_root.join("etc/xeno/shadow.db");
    fs::write(
        &shadow_path,
        format!("{}:{}:active:0\n", cfg.username, cfg.password_hash),
    )
    .map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&shadow_path, fs::Permissions::from_mode(0o600));
    }
    log_step(&log_path, &format!("configured user '{}' (admin={}) with hashed credentials", cfg.username, cfg.is_admin));
    steps.push("user_created".into());

    // GRUB bootloader config (preserving recovery entry!)
    let grub_cfg = "set timeout=3\nset default=0\n\nmenuentry \"Xeno OS\" {\n    linux /boot/vmlinuz-xeno quiet loglevel=0 console=tty0\n    initrd /boot/initramfs-xeno.cpio.gz\n}\n\nmenuentry \"Xeno OS (Recovery Mode)\" {\n    linux /boot/vmlinuz-xeno console=tty0 loglevel=4 single xeno_recovery=1\n    initrd /boot/initramfs-xeno.cpio.gz\n}\n";
    fs::write(target_root.join("boot/grub/grub.cfg"), grub_cfg).map_err(|e| e.to_string())?;
    log_step(&log_path, "installed GRUB configuration with recovery entry");
    steps.push("bootloader_cfg".into());

    // Backup snapshot of default config for XENO Recovery restore
    let _ = fs::write(
        target_root.join("var/lib/xeno-installer/xeno.conf.bak"),
        "theme=hyper_charcoal\nwallpaper=hyper_minimal\n",
    );
    fs::write(
        target_root.join("etc/xeno/xeno.conf"),
        "theme=hyper_charcoal\nwallpaper=hyper_minimal\n",
    )
    .map_err(|e| e.to_string())?;
    fs::write(&journal, "stage=complete\n").map_err(|e| e.to_string())?;
    log_step(&log_path, "installation completed cleanly");
    steps.push("complete".into());

    Ok(steps)
}
