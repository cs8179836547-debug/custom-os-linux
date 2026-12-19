use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct MountUsage {
    pub source: String,
    pub target: String,
    pub fstype: String,
    pub total_kb: u64,
    pub free_kb: u64,
    pub avail_kb: u64,
}

#[repr(C)]
struct StatVfsRaw {
    f_bsize: u64,
    f_frsize: u64,
    f_blocks: u64,
    f_bfree: u64,
    f_bavail: u64,
    f_files: u64,
    f_ffree: u64,
    f_favail: u64,
    f_fsid: u64,
    f_flag: u64,
    f_namemax: u64,
    __f_spare: [i32; 6],
}

mod sys {
    use super::StatVfsRaw;
    use std::ffi::CString;
    use std::io;
    use std::mem::MaybeUninit;
    use std::path::Path;

    unsafe extern "C" {
        fn statvfs(path: *const i8, buf: *mut StatVfsRaw) -> i32;
    }

    pub fn query_statvfs(path: &Path) -> io::Result<(u64, u64, u64)> {
        let s = path.to_str().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "non-UTF8 mount path")
        })?;
        let c_path = CString::new(s).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let mut buf = MaybeUninit::<StatVfsRaw>::uninit();
        // SAFETY: `c_path` is NUL-terminated and `buf` points to properly aligned stack memory.
        let rc = unsafe { statvfs(c_path.as_ptr(), buf.as_mut_ptr()) };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `statvfs` succeeded and initialized `buf`.
        let st = unsafe { buf.assume_init() };
        let unit = if st.f_frsize > 0 { st.f_frsize } else { st.f_bsize };
        Ok((
            (st.f_blocks.saturating_mul(unit)) / 1024,
            (st.f_bfree.saturating_mul(unit)) / 1024,
            (st.f_bavail.saturating_mul(unit)) / 1024,
        ))
    }
}

pub fn list_mounts() -> io::Result<Vec<MountUsage>> {
    let raw = fs::read_to_string("/proc/mounts")?;
    let mut out = Vec::new();
    for line in raw.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        let target = parts[1].to_string();
        let (total_kb, free_kb, avail_kb) = sys::query_statvfs(Path::new(&target)).unwrap_or((0, 0, 0));
        out.push(MountUsage {
            source: parts[0].to_string(),
            target,
            fstype: parts[2].to_string(),
            total_kb,
            free_kb,
            avail_kb,
        });
    }
    Ok(out)
}

pub fn statvfs_path(path: &Path) -> io::Result<(u64, u64, u64)> {
    sys::query_statvfs(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_mounts_and_statvfs() {
        let mounts = list_mounts().unwrap();
        assert!(!mounts.is_empty());
        let (total_kb, _, _) = statvfs_path(Path::new("/")).unwrap();
        assert!(total_kb > 0);
    }
}
