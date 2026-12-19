use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use xeno_core::security;

pub struct ProtectedPath {
    pub path: &'static str,
    pub mode: u32,
}

pub const PROTECTED_PATHS: &[ProtectedPath] = &[
    ProtectedPath { path: "/etc/xeno", mode: 0o750 },
    ProtectedPath { path: "/etc/xeno/xeno.conf", mode: 0o640 },
    ProtectedPath { path: "/etc/xeno/shadow.db", mode: 0o600 },
    ProtectedPath { path: "/etc/xeno/firewall/xeno.nft", mode: 0o640 },
    ProtectedPath { path: "/run/xeno/sessions", mode: 0o700 },
    ProtectedPath { path: "/tmp", mode: 0o1777 },
];

pub fn audit_paths(paths: &[ProtectedPath], fix: bool) -> io::Result<Vec<(String, u32, bool)>> {
    let mut results = Vec::new();
    for item in paths {
        let p = Path::new(item.path);
        if !p.exists() {
            continue;
        }
        let meta = fs::symlink_metadata(p)?;
        if meta.file_type().is_symlink() {
            results.push((item.path.to_string(), 0, false));
            continue;
        }
        let mut mode = meta.permissions().mode() & 0o7777;
        let ok = mode == item.mode;
        if !ok && fix {
            security::set_mode(p, item.mode)?;
            mode = fs::metadata(p)?.permissions().mode() & 0o7777;
        }
        results.push((item.path.to_string(), mode, mode == item.mode));
    }
    Ok(results)
}
