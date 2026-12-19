use std::fs;
use std::io;
use std::path::Path;

use crate::security;

pub fn ensure_dir(path: &Path, mode: u32) -> io::Result<()> {
    fs::create_dir_all(path)?;
    security::set_mode(path, mode)
}

pub fn write_file_secure(path: &Path, contents: &str, mode: u32) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, contents)?;
    security::set_mode(path, mode)
}

pub fn read_file_text(path: &Path) -> io::Result<String> {
    fs::read_to_string(path)
}

pub fn remove_path(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)
    } else if path.exists() {
        fs::remove_file(path)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn creates_writes_reads_and_cleans_up_with_permissions() {
        let base = std::env::temp_dir().join(format!("xeno_fs_test_{}", std::process::id()));
        let file = base.join("cfg.txt");
        ensure_dir(&base, 0o750).unwrap();
        write_file_secure(&file, "xeno=ok\n", 0o640).unwrap();
        let txt = read_file_text(&file).unwrap();
        assert_eq!(txt, "xeno=ok\n");
        let mode = fs::metadata(&file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o640);
        remove_path(&base).unwrap();
        assert!(!base.exists());
    }
}
