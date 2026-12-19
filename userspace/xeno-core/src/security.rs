use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

mod sys {
    use std::ffi::CString;
    use std::io;
    use std::path::Path;

    unsafe extern "C" {
        fn getuid() -> u32;
        fn geteuid() -> u32;
        fn setgid(gid: u32) -> i32;
        fn setuid(uid: u32) -> i32;
        fn chown(path: *const i8, owner: u32, group: u32) -> i32;
    }

    pub fn current_uid() -> u32 {
        // SAFETY: `getuid` has no arguments and is always safe.
        unsafe { getuid() }
    }

    pub fn current_euid() -> u32 {
        // SAFETY: `geteuid` has no arguments and is always safe.
        unsafe { geteuid() }
    }

    pub fn drop_to(uid: u32, gid: u32) -> io::Result<()> {
        // SAFETY: `setgid` must precede `setuid` while still holding privilege.
        if unsafe { setgid(gid) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `setuid` drops effective/real UID to the configured non-root service account.
        if unsafe { setuid(uid) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn chown_path(path: &Path, uid: u32, gid: u32) -> io::Result<()> {
        let s = path.to_str().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "non-UTF8 path")
        })?;
        let c_path = CString::new(s).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        // SAFETY: `c_path` is a valid NUL-terminated buffer.
        if unsafe { chown(c_path.as_ptr(), uid, gid) } == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}

pub fn current_uid() -> u32 {
    sys::current_uid()
}

pub fn current_euid() -> u32 {
    sys::current_euid()
}

pub fn drop_privileges(uid: u32, gid: u32) -> io::Result<()> {
    sys::drop_to(uid, gid)
}

pub fn chown_path(path: &Path, uid: u32, gid: u32) -> io::Result<()> {
    sys::chown_path(path, uid, gid)
}

pub fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    let mut perms = fs::metadata(path)?.permissions();
    perms.set_mode(mode);
    fs::set_permissions(path, perms)
}

pub fn lookup_user_ids(username: &str) -> Option<(u32, u32)> {
    let passwd = fs::read_to_string("/etc/passwd").ok()?;
    parse_passwd_user(&passwd, username)
}

pub fn parse_passwd_user(passwd: &str, username: &str) -> Option<(u32, u32)> {
    for line in passwd.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() >= 4 && fields[0] == username {
            let uid = fields[2].parse().ok()?;
            let gid = fields[3].parse().ok()?;
            return Some((uid, gid));
        }
    }
    None
}

pub fn is_valid_identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 48
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn is_valid_config_key(s: &str) -> bool {
    is_valid_identifier(s)
}

pub fn is_valid_config_value(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 256
        && !s.contains('\n')
        && !s.contains('\r')
        && !s.contains("$(")
        && !s.contains('`')
        && !s.contains(';')
}

pub fn is_valid_iface_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 15
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

pub fn is_safe_relative_subpath(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('/') && !s.contains("..") && !s.contains('\0')
}

pub fn verify_secure_file_mode(path: &Path, max_world_mode: u32) -> io::Result<bool> {
    let mode = fs::metadata(path)?.permissions().mode() & 0o777;
    Ok((mode & 0o007) <= max_world_mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_identifiers_and_paths() {
        assert!(is_valid_identifier("xeno-logd"));
        assert!(!is_valid_identifier("../etc/passwd"));
        assert!(!is_valid_identifier("svc;rm"));
        assert!(is_valid_iface_name("eth0"));
        assert!(!is_valid_iface_name("eth0;id"));
        assert!(is_safe_relative_subpath("services/logd.conf"));
        assert!(!is_safe_relative_subpath("../secret"));
        assert!(!is_safe_relative_subpath("/etc/passwd"));
    }

    #[test]
    fn resolves_passwd_uid_gid() {
        let passwd = "root:x:0:0:root:/root:/bin/sh\nxenosvc:x:1000:1000:Xeno Service:/var/log/xeno:/bin/false\n";
        assert_eq!(parse_passwd_user(passwd, "xenosvc"), Some((1000, 1000)));
        assert_eq!(parse_passwd_user(passwd, "missing"), None);
    }
}
