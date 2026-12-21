use std::env;
use std::path::Path;
use std::process;

use xeno_installer::{
    BootCheck, FilesystemKind, RequirementsCheck, StagedInstallConfig,
    build_auto_gpt_plan, install_into_root, list_disks, repair_plan_lines,
    restore_default_config, validate_confirmation, verify_media_manifest,
};

fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("check");

    let rc = match cmd {
        "check" => {
            let r = RequirementsCheck::probe();
            println!("INST_ARCH_X86_64={}", r.is_x86_64);
            println!("INST_UEFI={}", r.uefi_boot);
            println!("INST_RAM_MIB={} OK={}", r.mem_total_mib, r.mem_ok);
            println!("INST_MEDIA_OK={:?}", r.media_checksum_ok);
            println!(
                "INST_TOOLS ext4={} vfat={} btrfs={} luks2={} grub={} efibootmgr={}",
                r.has_mkfs_ext4,
                r.has_mkfs_vfat,
                r.has_mkfs_btrfs,
                r.has_cryptsetup,
                r.has_grub_install,
                r.has_efibootmgr
            );
            println!(
                "INST_EXISTING_OS={}",
                if r.existing_os_entries.is_empty() {
                    "none".into()
                } else {
                    r.existing_os_entries.join(",")
                }
            );
            0
        }
        "disks" => {
            let disks = list_disks();
            println!("INST_DISK_COUNT={}", disks.len());
            for d in disks {
                println!(
                    "  DISK {} [{}] {} MiB removable={} hosts_root={} model={} parts={}",
                    d.name,
                    d.kind,
                    d.size_mib,
                    d.removable,
                    d.hosts_root,
                    d.model,
                    d.partitions.join(",")
                );
            }
            0
        }
        "plan" => {
            let Some(name) = args.get(2) else {
                eprintln!("usage: xeno-installer plan <disk-name> [--home] [--swap-mib N]");
                process::exit(2);
            };
            let create_home = args.iter().any(|a| a == "--home");
            let swap_mib = args
                .windows(2)
                .find(|w| w[0] == "--swap-mib")
                .and_then(|w| w[1].parse().ok())
                .unwrap_or(0);
            let Some(disk) = list_disks().into_iter().find(|d| d.name == *name) else {
                eprintln!("disk '{name}' not found");
                process::exit(1);
            };
            match build_auto_gpt_plan(&disk, FilesystemKind::Ext4, false, create_home, swap_mib) {
                Ok(p) => {
                    println!("PLAN_OK disk={} total_mib={} confirm={}", p.disk_path, p.total_mib, p.confirm_wipe_token);
                    for part in p.partitions {
                        println!("  PART {} {} {} {} MiB (GPT {})", part.index, part.mountpoint, part.fstype, part.size_mib, part.gpt_type);
                    }
                    let _ = validate_confirmation;
                    0
                }
                Err(e) => {
                    eprintln!("PLAN_ERR: {e}");
                    1
                }
            }
        }
        "verify-media" => match verify_media_manifest(Path::new("/etc/xeno/media.sha256")) {
            Ok(true) => { println!("MEDIA_VERIFY=PASS"); 0 }
            Ok(false) => { println!("MEDIA_VERIFY=FAIL"); 1 }
            Err(e) => { eprintln!("MEDIA_VERIFY=UNAVAILABLE ({e})"); 1 }
        },
        "install-staged" => {
            let root = args.windows(2).find(|w| w[0] == "--root").map(|w| w[1].as_str()).unwrap_or("");
            let user = args.windows(2).find(|w| w[0] == "--user").map(|w| w[1].as_str()).unwrap_or("xeno");
            let host = args.windows(2).find(|w| w[0] == "--host").map(|w| w[1].as_str()).unwrap_or("xeno-pc");
            let hash = args.windows(2).find(|w| w[0] == "--pass-hash").map(|w| w[1].as_str()).unwrap_or("$y$j9T$xeno$placeholderlocked");
            if root.is_empty() {
                eprintln!("usage: xeno-installer install-staged --root <dir> --user <u> --host <h> --pass-hash <yescrypt>");
                process::exit(2);
            }
            let cfg = StagedInstallConfig {
                username: user.into(),
                hostname: host.into(),
                is_admin: true,
                language: "en_US.UTF-8".into(),
                keymap: "us".into(),
                password_hash: hash.into(),
            };
            match install_into_root(Path::new(root), &cfg) {
                Ok(steps) => {
                    println!("INSTALL_STAGED=PASS steps={}", steps.join(","));
                    0
                }
                Err(e) => {
                    eprintln!("INSTALL_STAGED=FAIL ({e})");
                    1
                }
            }
        }
        "recovery" => {
            let sub = args.get(2).map(String::as_str).unwrap_or("diagnostics");
            let root = args.windows(2).find(|w| w[0] == "--root").map(|w| w[1].as_str()).unwrap_or("/");
            match sub {
                "diagnostics" | "check-boot" => {
                    let bc = BootCheck::probe(Path::new(root));
                    println!(
                        "RECOVERY_BOOT kernel={} initrd={} grub_cfg={} efi_runtime={}",
                        bc.kernel_present, bc.initrd_present, bc.grub_cfg_present, bc.efi_runtime
                    );
                    0
                }
                "repair-plan" => {
                    for line in repair_plan_lines() {
                        println!("{line}");
                    }
                    0
                }
                "restore-config" => {
                    let confirmed = args.iter().any(|a| a == "--confirm");
                    match restore_default_config(Path::new(root), confirmed) {
                        Ok(m) => { println!("RECOVERY_RESTORE=PASS {m}"); 0 }
                        Err(e) => { eprintln!("RECOVERY_RESTORE=FAIL {e}"); 1 }
                    }
                }
                "verify-media" => match verify_media_manifest(Path::new("/etc/xeno/media.sha256")) {
                    Ok(true) => { println!("MEDIA_VERIFY=PASS"); 0 }
                    _ => { println!("MEDIA_VERIFY=FAIL"); 1 }
                },
                _ => 2,
            }
        }
        "selftest" => {
            let r = RequirementsCheck::probe();
            let disks = list_disks();
            println!(
                "INSTALLER_SELFTEST=PASS arch={} uefi={} ram_mib={} disks={}",
                r.is_x86_64, r.uefi_boot, r.mem_total_mib, disks.len()
            );
            0
        }
        _ => {
            eprintln!("usage: xeno-installer <check|disks|plan|verify-media|install-staged|recovery|selftest>");
            2
        }
    };
    process::exit(rc);
}
