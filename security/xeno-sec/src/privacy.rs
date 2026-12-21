use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const DEFAULT_PRIVACY_CONFIG: &str = "/etc/xeno/privacy.conf";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivacySnapshot {
    pub mic_devices: usize,
    pub camera_devices: usize,
    pub location_available: bool,
    pub mic_policy_blocked: bool,
    pub camera_policy_blocked: bool,
    pub location_policy_blocked: bool,
    pub listening_tcp: usize,
    pub listening_udp: usize,
    pub active_daemons: usize,
    pub app_permissions: BTreeMap<String, String>,
    pub autostart_apps: Vec<String>,
}

fn count_dir_matching(dir: &str, pred: impl Fn(&str) -> bool) -> usize {
    let Ok(rd) = fs::read_dir(dir) else {
        return 0;
    };
    rd.flatten()
        .filter(|e| pred(&e.file_name().to_string_lossy()))
        .count()
}

fn count_listen_sockets(path: &str, is_tcp: bool) -> usize {
    let Ok(raw) = fs::read_to_string(path) else {
        return 0;
    };
    raw.lines()
        .skip(1)
        .filter(|line| {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if is_tcp {
                cols.get(3).is_some_and(|st| *st == "0A")
            } else {
                cols.get(1).is_some()
            }
        })
        .count()
}

pub fn read_kv(path: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Ok(raw) = fs::read_to_string(path) {
        for line in raw.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    map
}

pub fn set_privacy_policy(path: &Path, sensor: &str, blocked: bool) -> Result<(), String> {
    let key = match sensor {
        "mic" | "microphone" => "mic_blocked",
        "camera" | "cam" => "camera_blocked",
        "location" | "loc" => "location_blocked",
        other => return Err(format!("unknown privacy sensor '{other}'")),
    };
    let mut map = read_kv(path);
    map.insert(key.to_string(), if blocked { "true" } else { "false" }.to_string());
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let body = map.iter().map(|(k, v)| format!("{k}={v}\n")).collect::<String>();
    fs::write(path, body).map_err(|e| format!("write {}: {e}", path.display()))
}

impl PrivacySnapshot {
    /// Probe strictly real Linux device nodes, socket tables, and Xeno app configs.
    pub fn probe(privacy_cfg: &Path, perms_cfg: &Path, autostart_cfg: &Path) -> Self {
        let mic_devices = count_dir_matching("/dev/snd", |n| n.starts_with("pcm") && n.ends_with('c'));
        let camera_devices = count_dir_matching("/dev", |n| n.starts_with("video"));
        let location_available = Path::new("/run/geoclue").exists()
            || count_dir_matching("/dev", |n| n.starts_with("ttyACM") || n.starts_with("gps")) > 0;

        let priv_map = read_kv(privacy_cfg);
        let mic_policy_blocked = priv_map.get("mic_blocked").is_some_and(|v| v == "true");
        let camera_policy_blocked = priv_map.get("camera_blocked").is_some_and(|v| v == "true");
        let location_policy_blocked = priv_map.get("location_blocked").is_some_and(|v| v == "true");

        let active_daemons = count_dir_matching("/run/xeno/services", |n| n.ends_with(".pid"));
        let app_permissions = read_kv(perms_cfg);
        let autostart_apps = read_kv(autostart_cfg).into_keys().collect();

        Self {
            mic_devices,
            camera_devices,
            location_available,
            mic_policy_blocked,
            camera_policy_blocked,
            location_policy_blocked,
            listening_tcp: count_listen_sockets("/proc/net/tcp", true),
            listening_udp: count_listen_sockets("/proc/net/udp", false),
            active_daemons,
            app_permissions,
            autostart_apps,
        }
    }

    pub fn mic_label(&self) -> String {
        if self.mic_devices == 0 {
            "No capture device".into()
        } else if self.mic_policy_blocked {
            format!("{} dev (Policy: Blocked)", self.mic_devices)
        } else {
            format!("{} dev (Allowed)", self.mic_devices)
        }
    }

    pub fn camera_label(&self) -> String {
        if self.camera_devices == 0 {
            "No camera device".into()
        } else if self.camera_policy_blocked {
            format!("{} dev (Policy: Blocked)", self.camera_devices)
        } else {
            format!("{} dev (Allowed)", self.camera_devices)
        }
    }

    pub fn location_label(&self) -> &'static str {
        if !self.location_available {
            "Unavailable"
        } else if self.location_policy_blocked {
            "Policy: Blocked"
        } else {
            "Available"
        }
    }
}
