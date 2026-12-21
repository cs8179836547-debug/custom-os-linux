use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

pub const DEFAULT_BASELINE_PATH: &str = "/var/lib/xeno-sec/fim-baseline.sha256";

pub const CRITICAL_FILES: [&str; 7] = [
    "/etc/passwd",
    "/etc/group",
    "/etc/xeno/xeno.conf",
    "/etc/xeno/firewall/xeno.nft",
    "/etc/xeno/trusted-repo.sha256",
    "/etc/dbus-1/system.d/org.xeno.SystemBus.conf",
    "/usr/share/polkit-1/actions/org.xeno.desktop.policy",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FimReport {
    pub checked: usize,
    pub ok: usize,
    pub modified: Vec<String>,
    pub missing: Vec<String>,
}

impl FimReport {
    pub fn clean(&self) -> bool {
        self.modified.is_empty() && self.missing.is_empty() && self.checked > 0
    }
}

/// Compute SHA-256 via standard system `sha256sum` utility (no custom cryptography).
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let out = Command::new("sha256sum")
        .arg(path)
        .output()
        .map_err(|e| format!("sha256sum exec failed: {e}"))?;
    if !out.status.success() {
        return Err(format!("sha256sum failed on {}", path.display()));
    }
    let s = String::from_utf8_lossy(&out.stdout);
    let digest = s.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
    if digest.len() != 64 || !digest.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("invalid sha256 output".into());
    }
    Ok(digest)
}

pub fn create_baseline(baseline_path: &Path, files: &[&str]) -> Result<usize, String> {
    if let Some(parent) = baseline_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir: {e}"))?;
    }
    let mut lines = Vec::new();
    for f in files {
        let p = Path::new(f);
        if p.is_file() {
            let h = sha256_file(p)?;
            lines.push(format!("{h}  {f}\n"));
        }
    }
    fs::write(baseline_path, lines.join("")).map_err(|e| format!("write baseline: {e}"))?;
    Ok(lines.len())
}

pub fn verify_baseline(baseline_path: &Path) -> Result<FimReport, String> {
    let raw = fs::read_to_string(baseline_path)
        .map_err(|e| format!("read baseline {}: {e}", baseline_path.display()))?;
    let mut expected = BTreeMap::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(2, "  ");
        if let (Some(h), Some(path)) = (parts.next(), parts.next()) {
            expected.insert(path.trim().to_string(), h.trim().to_ascii_lowercase());
        }
    }
    let mut report = FimReport {
        checked: expected.len(),
        ok: 0,
        modified: Vec::new(),
        missing: Vec::new(),
    };
    for (path, exp_hash) in expected {
        let p = Path::new(&path);
        if !p.is_file() {
            report.missing.push(path);
            continue;
        }
        match sha256_file(p) {
            Ok(actual) if actual == exp_hash => report.ok += 1,
            _ => report.modified.push(path),
        }
    }
    Ok(report)
}
