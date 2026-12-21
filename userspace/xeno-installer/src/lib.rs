pub mod disks;
pub mod engine;
pub mod plan;
pub mod recovery;

pub use disks::{DiskInfo, list_disks, list_installable_disks};
pub use engine::{RequirementsCheck, StagedInstallConfig, install_into_root, verify_media_manifest};
pub use plan::{FilesystemKind, InstallPlan, build_auto_gpt_plan, validate_confirmation};
pub use recovery::{BootCheck, repair_plan_lines, restore_default_config};

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn sample_disk(name: &str, size_mib: u64, hosts_root: bool) -> DiskInfo {
        DiskInfo {
            name: name.into(),
            path: format!("/dev/{name}"),
            kind: "VirtIO",
            size_mib,
            removable: false,
            model: "QEMU Disposable Disk".into(),
            partitions: vec![],
            hosts_root,
        }
    }

    #[test]
    fn builds_auto_gpt_plan_and_blocks_host_root_or_tiny_disk() {
        let host = sample_disk("nvme0n1", 400_000, true);
        assert!(build_auto_gpt_plan(&host, FilesystemKind::Ext4, false, false, 0)
            .unwrap_err()
            .contains("SAFETY BLOCK"));

        let tiny = sample_disk("sda", 500, false);
        assert!(build_auto_gpt_plan(&tiny, FilesystemKind::Ext4, false, false, 0)
            .unwrap_err()
            .contains("too small"));

        let ok = sample_disk("sda", 16384, false);
        let plan = build_auto_gpt_plan(&ok, FilesystemKind::Ext4, false, true, 1024).unwrap();
        assert_eq!(plan.partitions.len(), 4); // ESP + swap + / + /home
        assert!(validate_confirmation(&plan, "wrong").is_err());
        assert!(validate_confirmation(&plan, "ERASE-sda").is_ok());
    }

    #[test]
    fn refuses_plaintext_password_and_root_target_then_installs_cleanly() {
        let bad = StagedInstallConfig {
            username: "alice".into(),
            hostname: "xeno-laptop".into(),
            is_admin: true,
            language: "en_US.UTF-8".into(),
            keymap: "us".into(),
            password_hash: "plain:secret".into(),
        };
        assert!(install_into_root(std::path::Path::new("/"), &bad).is_err());

        let tmp = std::env::temp_dir().join(format!("xeno_inst_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        assert!(install_into_root(&tmp, &bad).is_err());

        let good = StagedInstallConfig {
            password_hash: "$y$j9T$testsalt$testhash".into(),
            ..bad
        };
        let steps = install_into_root(&tmp, &good).unwrap();
        assert!(steps.contains(&"complete".to_string()));
        assert!(tmp.join("boot/grub/grub.cfg").is_file());
        assert!(tmp.join("var/log/xeno/installer.log").is_file());

        // Recovery config restore requires explicit confirm
        assert!(restore_default_config(&tmp, false).is_err());
        fs::write(tmp.join("etc/xeno/xeno.conf"), "corrupted").unwrap();
        restore_default_config(&tmp, true).unwrap();
        assert!(fs::read_to_string(tmp.join("etc/xeno/xeno.conf")).unwrap().contains("hyper_charcoal"));
        let _ = fs::remove_dir_all(&tmp);
    }
}
