use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use crate::security;

pub const DEFAULT_CONFIG_PATH: &str = "/etc/xeno/xeno.conf";

pub fn load_kv_config(path: &Path) -> io::Result<BTreeMap<String, String>> {
    let raw = fs::read_to_string(path)?;
    parse_kv_str(&raw)
}

pub fn parse_kv_str(raw: &str) -> io::Result<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("line {}: expected key=value", idx + 1),
            ));
        };
        let key = k.trim();
        let val = v.trim();
        if !security::is_valid_config_key(key) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("line {}: invalid config key '{key}'", idx + 1),
            ));
        }
        if !security::is_valid_config_value(val) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("line {}: invalid config value for '{key}'", idx + 1),
            ));
        }
        map.insert(key.to_string(), val.to_string());
    }
    Ok(map)
}

pub fn save_kv_config(path: &Path, map: &BTreeMap<String, String>) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = String::from("# Xeno OS system configuration\n");
    for (k, v) in map {
        if !security::is_valid_config_key(k) || !security::is_valid_config_value(v) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid config entry {k}={v}"),
            ));
        }
        out.push_str(&format!("{k}={v}\n"));
    }
    fs::write(path, out)?;
    security::set_mode(path, 0o640)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_kv_config() {
        let raw = "# comment\nhostname = xeno-os\nlog_level = info\n";
        let map = parse_kv_str(raw).unwrap();
        assert_eq!(map.get("hostname").map(String::as_str), Some("xeno-os"));
        assert_eq!(map.get("log_level").map(String::as_str), Some("info"));
    }

    #[test]
    fn rejects_malformed_or_unsafe_entries() {
        assert!(parse_kv_str("no_equals_here\n").is_err());
        assert!(parse_kv_str("bad key=1\n").is_err());
        assert!(parse_kv_str("cmd=$(whoami)\n").is_err());
    }
}
