use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::sysinfo;

pub const DEFAULT_LOG_DIR: &str = "/var/log/xeno";

#[derive(Debug, Clone, Copy)]
pub enum Level {
    Info,
    Warn,
    Error,
    Audit,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
            Level::Audit => "AUDIT",
        }
    }
}

pub fn format_log_line(uptime_secs: f64, level: Level, component: &str, msg: &str) -> String {
    format!("[{uptime_secs:10.3}] [{}] [{component}] {msg}\n", level.as_str())
}

pub fn append_log(log_dir: &Path, file_name: &str, level: Level, component: &str, msg: &str) -> io::Result<()> {
    fs::create_dir_all(log_dir)?;
    let path: PathBuf = log_dir.join(file_name);
    let uptime = sysinfo::read_uptime_secs().unwrap_or(0.0);
    let line = format_log_line(uptime, level, component, msg);
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    file.write_all(line.as_bytes())
}

pub fn read_tail(path: &Path, max_lines: usize) -> io::Result<Vec<String>> {
    let content = fs::read_to_string(path)?;
    let lines: Vec<String> = content.lines().map(ToString::to_string).collect();
    let start = lines.len().saturating_sub(max_lines);
    Ok(lines[start..].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_and_reads_log_tail() {
        let dir = std::env::temp_dir().join(format!("xeno_log_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        append_log(&dir, "sys.log", Level::Info, "test", "hello 1").unwrap();
        append_log(&dir, "sys.log", Level::Error, "test", "hello 2").unwrap();
        let tail = read_tail(&dir.join("sys.log"), 1).unwrap();
        assert_eq!(tail.len(), 1);
        assert!(tail[0].contains("[ERROR] [test] hello 2"));
        let _ = fs::remove_dir_all(&dir);
    }
}
