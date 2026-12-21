use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendInventory {
    pub dpkg: Option<PathBuf>,
    pub apt_get: Option<PathBuf>,
    pub apt_cache: Option<PathBuf>,
    pub flatpak: Option<PathBuf>,
    pub gpg: Option<PathBuf>,
    pub sha256sum: Option<PathBuf>,
    pub bwrap: Option<PathBuf>,
    pub unshare: Option<PathBuf>,
    pub fuse_device: bool,
}

fn find_bin(name: &str) -> Option<PathBuf> {
    let dirs = ["/usr/bin", "/bin", "/usr/sbin", "/sbin", "/usr/local/bin"];
    for d in dirs {
        let p = Path::new(d).join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

impl BackendInventory {
    pub fn probe() -> Self {
        Self {
            dpkg: find_bin("dpkg"),
            apt_get: find_bin("apt-get"),
            apt_cache: find_bin("apt-cache"),
            flatpak: find_bin("flatpak"),
            gpg: find_bin("gpg"),
            sha256sum: find_bin("sha256sum"),
            bwrap: find_bin("bwrap"),
            unshare: find_bin("unshare"),
            fuse_device: Path::new("/dev/fuse").exists(),
        }
    }

    pub fn deb_supported(&self) -> bool {
        self.dpkg.is_some() && find_bin("dpkg-query").is_some()
    }

    pub fn flatpak_supported(&self) -> bool {
        self.flatpak.is_some()
    }

    pub fn appimage_supported(&self) -> bool {
        self.fuse_device
    }

    pub fn sandbox_label(&self) -> &'static str {
        if self.bwrap.is_some() {
            "bubblewrap (bwrap)"
        } else if self.unshare.is_some() {
            "linux unshare"
        } else {
            "none (initramfs minimal)"
        }
    }

    pub fn summary_line(&self) -> String {
        format!(
            "xpkg=ready deb={} flatpak={} appimage_fuse={} gpg={} sha256={} bwrap={}",
            self.deb_supported(),
            self.flatpak_supported(),
            self.appimage_supported(),
            self.gpg.is_some(),
            self.sha256sum.is_some(),
            self.bwrap.is_some()
        )
    }

    /// Safe read-only query of Debian package count when `dpkg-query` is available.
    pub fn host_dpkg_count(&self) -> Option<usize> {
        if !self.deb_supported() {
            return None;
        }
        let out = Command::new("dpkg-query")
            .args(["-f", "${binary:Package}\n", "-W"])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        Some(String::from_utf8_lossy(&out.stdout).lines().count())
    }
}

/// Inspect the first 12 bytes of a file to detect a valid AppImage Type-2 binary
/// (`\x7fELF` header + magic `AI\x02` at offset 8). Never executes the binary.
pub fn is_valid_appimage_header(path: &Path) -> bool {
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    if bytes.len() < 12 {
        return false;
    }
    let elf = &bytes[0..4] == b"\x7fELF";
    let ai2 = bytes[8] == 0x41 && bytes[9] == 0x49 && bytes[10] == 0x02;
    elf && ai2
}
