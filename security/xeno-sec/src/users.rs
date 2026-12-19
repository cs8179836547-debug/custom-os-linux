use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use xeno_core::security;

pub fn add_group(group_path: &Path, name: &str, gid: u32) -> io::Result<()> {
    if !security::is_valid_identifier(name) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid group name"));
    }
    let existing = fs::read_to_string(group_path).unwrap_or_default();
    if existing.lines().any(|l| l.split(':').next() == Some(name)) {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, "group exists"));
    }
    let mut f = OpenOptions::new().create(true).append(true).open(group_path)?;
    writeln!(f, "{name}:x:{gid}:")?;
    security::set_mode(group_path, 0o644)?;
    Ok(())
}

pub fn add_user(
    passwd_path: &Path,
    group_path: &Path,
    name: &str,
    uid: u32,
    gid: u32,
    home: &str,
    shell: &str,
) -> io::Result<()> {
    if !security::is_valid_identifier(name) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid username"));
    }
    if !home.starts_with('/') || !shell.starts_with('/') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "home and shell must be absolute paths",
        ));
    }
    let existing = fs::read_to_string(passwd_path).unwrap_or_default();
    if existing.lines().any(|l| l.split(':').next() == Some(name)) {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, "user exists"));
    }
    if !fs::read_to_string(group_path)
        .unwrap_or_default()
        .lines()
        .any(|l| l.split(':').nth(2).and_then(|s| s.parse::<u32>().ok()) == Some(gid))
    {
        add_group(group_path, name, gid)?;
    }
    let mut f = OpenOptions::new().create(true).append(true).open(passwd_path)?;
    writeln!(f, "{name}:x:{uid}:{gid}:Xeno User:{home}:{shell}")?;
    security::set_mode(passwd_path, 0o644)?;
    Ok(())
}

pub fn list_entries(path: &Path) -> io::Result<Vec<String>> {
    Ok(fs::read_to_string(path)?
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(ToString::to_string)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_group_and_user_entries() {
        let dir = std::env::temp_dir().join(format!("xeno_users_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let passwd = dir.join("passwd");
        let group = dir.join("group");
        fs::write(&passwd, "root:x:0:0:root:/root:/bin/sh\n").unwrap();
        fs::write(&group, "root:x:0:\n").unwrap();

        add_user(&passwd, &group, "bob", 1002, 1002, "/home/bob", "/bin/sh").unwrap();
        assert!(add_user(&passwd, &group, "bob", 1002, 1002, "/home/bob", "/bin/sh").is_err());
        assert!(fs::read_to_string(&passwd).unwrap().contains("bob:x:1002:1002:"));
        assert!(fs::read_to_string(&group).unwrap().contains("bob:x:1002:"));

        let _ = fs::remove_dir_all(&dir);
    }
}
