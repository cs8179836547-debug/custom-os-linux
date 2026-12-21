pub mod backends;
pub mod manifest;
pub mod store;
pub mod verify;

pub use backends::{BackendInventory, is_valid_appimage_header};
pub use manifest::{PackageFormat, PackageManifest, compare_versions};
pub use store::{CatalogEntry, PackageStore, StorageReport, StorePaths};
pub use verify::VerificationReport;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn tmp_root(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("xeno_pkg_test_{}_{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(p.join("etc/xeno/repo")).unwrap();
        p
    }

    fn write_pkg(root: &PathBuf, id: &str, ver: &str, body: &str, deps: &str, script: &str, source: &str) -> String {
        let payload_name = format!("{id}-{ver}.xpkg");
        let payload_path = root.join("etc/xeno/repo").join(&payload_name);
        fs::write(&payload_path, body).unwrap();
        let hash = verify::compute_sha256(&payload_path).unwrap();
        let m = format!(
            "id={id}\nname=App {id}\nversion={ver}\ncategory=Utilities\ndescription=Test app\npublisher=Xeno OS\nsource={source}\nformat=xpkg\npayload={payload_name}\nsha256={hash}\nsize_kb=1\ndeps={deps}\npermissions=filesystem\ninstall_script={script}\n"
        );
        fs::write(root.join("etc/xeno/repo").join(format!("{id}-{ver}.manifest")), m).unwrap();
        let catalog = root.join("etc/xeno/trusted-repo.sha256");
        let mut cur = fs::read_to_string(&catalog).unwrap_or_default();
        cur.push_str(&format!("{hash}  {id}@{ver}\n"));
        fs::write(catalog, cur).unwrap();
        hash
    }

    #[test]
    fn install_update_rollback_and_remove_flow() {
        let root = tmp_root("flow");
        write_pkg(&root, "corelib", "1.0.0", "core v1", "", "", "repo.xeno-os.local");
        write_pkg(&root, "notes", "1.0.0", "notes v1", "corelib", "", "repo.xeno-os.local");

        let store = PackageStore::open_root(&root);
        let msg = store.install("notes").unwrap();
        assert!(msg.contains("corelib@1.0.0") && msg.contains("notes@1.0.0"));
        assert!(root.join("usr/share/applications/notes.desktop").is_file());

        // Reverse dependency protects corelib from accidental uninstall
        assert!(store.remove("corelib", false).is_err());

        // Publish notes 1.1.0 -> detect update -> apply -> rollback to 1.0.0
        write_pkg(&root, "notes", "1.1.0", "notes v2", "corelib", "", "repo.xeno-os.local");
        assert_eq!(store.available_updates().len(), 1);
        let upd = store.install("notes").unwrap();
        assert!(upd.contains("update notes@1.1.0"));
        assert_eq!(store.list_installed()["notes"].version, "1.1.0");

        let rb = store.rollback("notes").unwrap();
        assert!(rb.contains("1.0.0"));
        assert_eq!(store.list_installed()["notes"].version, "1.0.0");

        store.remove("notes", false).unwrap();
        assert!(!root.join("usr/share/applications/notes.desktop").exists());
        store.remove("corelib", false).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_tampered_payload_untrusted_source_and_scripts() {
        let root = tmp_root("sec");
        write_pkg(&root, "badhash", "1.0.0", "clean", "", "", "repo.xeno-os.local");
        fs::write(root.join("etc/xeno/repo/badhash-1.0.0.xpkg"), "TAMPERED!").unwrap();
        write_pkg(&root, "badsrc", "1.0.0", "x", "", "", "evil.example");
        write_pkg(&root, "badscript", "1.0.0", "x", "", "postinst.sh", "repo.xeno-os.local");

        let store = PackageStore::open_root(&root);
        assert!(store.install("badhash").unwrap_err().contains("SHA-256 mismatch"));
        assert!(store.install("badsrc").unwrap_err().contains("untrusted source"));
        assert!(store.install("badscript").unwrap_err().contains("untrusted install script"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn detects_missing_dep_cycle_and_recovers_interrupted_txn() {
        let root = tmp_root("deps");
        write_pkg(&root, "orphan", "1.0.0", "x", "nonexistent", "", "repo.xeno-os.local");
        write_pkg(&root, "cyca", "1.0.0", "a", "cycb", "", "repo.xeno-os.local");
        write_pkg(&root, "cycb", "1.0.0", "b", "cyca", "", "repo.xeno-os.local");

        let store = PackageStore::open_root(&root);
        assert!(store.install("orphan").unwrap_err().contains("missing dependency"));
        assert!(store.install("cyca").unwrap_err().contains("dependency cycle"));

        store.paths.ensure_dirs().unwrap();
        fs::write(&store.paths.txn_lock, "stale").unwrap();
        fs::create_dir_all(store.paths.staging_dir.join("half")).unwrap();
        assert!(store.recover_interrupted().unwrap() >= 2);
        assert!(!store.paths.txn_lock.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_invalid_appimage_header() {
        let root = tmp_root("ai");
        let fake = root.join("fake.AppImage");
        fs::write(&fake, b"not an appimage").unwrap();
        assert!(!is_valid_appimage_header(&fake));

        let real = root.join("valid.AppImage");
        let mut hdr = vec![0u8; 16];
        hdr[0..4].copy_from_slice(b"\x7fELF");
        hdr[8] = 0x41;
        hdr[9] = 0x49;
        hdr[10] = 0x02;
        fs::write(&real, hdr).unwrap();
        assert!(is_valid_appimage_header(&real));
        let _ = fs::remove_dir_all(&root);
    }
}
