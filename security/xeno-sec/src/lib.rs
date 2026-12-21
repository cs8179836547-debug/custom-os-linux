pub mod auth;
pub mod firewall;
pub mod fs_guard;
pub mod integrity;
pub mod monitor;
pub mod privacy;
pub mod sandbox;
pub mod users;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn privacy_policy_roundtrip_and_rejection() {
        let dir = std::env::temp_dir().join(format!("xeno_priv_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let cfg = dir.join("privacy.conf");
        privacy::set_privacy_policy(&cfg, "mic", true).unwrap();
        privacy::set_privacy_policy(&cfg, "camera", true).unwrap();
        assert!(privacy::set_privacy_policy(&cfg, "invalid", true).is_err());

        let snap = privacy::PrivacySnapshot::probe(&cfg, &dir.join("p.conf"), &dir.join("a.conf"));
        assert!(snap.mic_policy_blocked);
        assert!(snap.camera_policy_blocked);
        assert!(!snap.location_policy_blocked);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fim_detects_tampering_and_missing_file() {
        let dir = std::env::temp_dir().join(format!("xeno_fim_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let f1 = dir.join("a.conf");
        let f2 = dir.join("b.conf");
        fs::write(&f1, "alpha").unwrap();
        fs::write(&f2, "beta").unwrap();
        let base = dir.join("baseline.sha256");

        let s1 = f1.to_string_lossy().into_owned();
        let s2 = f2.to_string_lossy().into_owned();
        assert_eq!(integrity::create_baseline(&base, &[&s1, &s2]).unwrap(), 2);
        assert!(integrity::verify_baseline(&base).unwrap().clean());

        // Tamper f1 and remove f2
        fs::write(&f1, "TAMPERED").unwrap();
        fs::remove_file(&f2).unwrap();
        let rep = integrity::verify_baseline(&base).unwrap();
        assert!(!rep.clean());
        assert_eq!(rep.modified, vec![s1]);
        assert_eq!(rep.missing, vec![s2]);
        let _ = fs::remove_dir_all(&dir);
    }
}
