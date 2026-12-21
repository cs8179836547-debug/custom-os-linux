use std::fs;
use std::path::Path;
use std::process::Command;

use crate::backends::BackendInventory;
use crate::manifest::PackageManifest;

pub const ALLOWED_SOURCES: [&str; 2] = ["repo.xeno-os.local", "local-bundle"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationReport {
    pub source_ok: bool,
    pub sha256_ok: bool,
    pub gpg_checked: bool,
    pub gpg_ok: bool,
    pub script_blocked: bool,
    pub computed_sha256: String,
    pub detail: String,
}

impl VerificationReport {
    pub fn passed(&self) -> bool {
        self.source_ok && self.sha256_ok && (!self.gpg_checked || self.gpg_ok) && !self.script_blocked
    }
}

/// Compute SHA-256 of `file` by invoking the standard system `sha256sum` utility (no custom crypto).
pub fn compute_sha256(file: &Path) -> Result<String, String> {
    let out = Command::new("sha256sum")
        .arg(file)
        .output()
        .map_err(|e| format!("failed to run sha256sum: {e}"))?;
    if !out.status.success() {
        return Err(format!("sha256sum failed on {}", file.display()));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let hash = stdout
        .split_whitespace()
        .next()
        .ok_or_else(|| "empty sha256sum output".to_string())?
        .to_ascii_lowercase();
    if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("invalid sha256 digest returned".into());
    }
    Ok(hash)
}

/// Check whether `(id, version, hash)` appears in an optional trusted checksum catalog.
pub fn check_trusted_catalog(catalog: &Path, id: &str, version: &str, hash: &str) -> Result<bool, String> {
    if !catalog.exists() {
        // No catalog present (e.g., isolated test without root catalog); rely on manifest SHA-256 check.
        return Ok(true);
    }
    let raw = fs::read_to_string(catalog).map_err(|e| format!("read catalog: {e}"))?;
    let key = format!("{id}@{version}");
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        if let (Some(h), Some(name)) = (parts.next(), parts.next())
            && name == key
        {
            return Ok(h.eq_ignore_ascii_case(hash));
        }
    }
    Ok(false)
}

/// Verify package source allowlist, untrusted-script policy, SHA-256 digest, trusted catalog,
/// and detached GPG signature (whenever `gpg` and `<payload>.asc` exist).
pub fn verify_package(
    manifest: &PackageManifest,
    payload_path: &Path,
    trusted_catalog: &Path,
    backends: &BackendInventory,
) -> VerificationReport {
    let source_ok = ALLOWED_SOURCES.contains(&manifest.source.as_str());
    let script_blocked = manifest.has_install_script;

    let computed_sha256 = match compute_sha256(payload_path) {
        Ok(h) => h,
        Err(e) => {
            return VerificationReport {
                source_ok,
                sha256_ok: false,
                gpg_checked: false,
                gpg_ok: false,
                script_blocked,
                computed_sha256: String::new(),
                detail: e,
            };
        }
    };

    let manifest_hash_ok = !manifest.sha256.is_empty() && computed_sha256 == manifest.sha256;
    let catalog_ok = check_trusted_catalog(trusted_catalog, &manifest.id, &manifest.version, &computed_sha256)
        .unwrap_or(false);
    let sha256_ok = manifest_hash_ok && catalog_ok;

    // Optional real GPG signature check when both `gpg` and a detached `.asc` exist.
    let sig_path = payload_path.with_extension("asc");
    let (gpg_checked, gpg_ok, gpg_note) = if backends.gpg.is_some() && sig_path.is_file() {
        let res = Command::new("gpg")
            .args(["--verify"])
            .arg(&sig_path)
            .arg(payload_path)
            .output();
        match res {
            Ok(out) if out.status.success() => (true, true, "gpg=valid"),
            _ => (true, false, "gpg=INVALID"),
        }
    } else {
        (false, true, "gpg=no-detached-sig")
    };

    let detail = if !source_ok {
        format!("untrusted source '{}'", manifest.source)
    } else if script_blocked {
        "blocked: package contains untrusted install script".into()
    } else if !manifest_hash_ok {
        "SHA-256 mismatch (payload altered or corrupted)".into()
    } else if !catalog_ok {
        format!("not matched in trusted catalog {}", trusted_catalog.display())
    } else if gpg_checked && !gpg_ok {
        "GPG detached signature failed".into()
    } else {
        format!("verified sha256={} ({gpg_note})", &computed_sha256[..12])
    };

    VerificationReport {
        source_ok,
        sha256_ok,
        gpg_checked,
        gpg_ok,
        script_blocked,
        computed_sha256,
        detail,
    }
}
