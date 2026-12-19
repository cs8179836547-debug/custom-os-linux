use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use xeno_core::log::{self, Level};
use xeno_core::security;

static STOP_SECMON: AtomicBool = AtomicBool::new(false);

extern "C" fn on_stop(_sig: i32) {
    STOP_SECMON.store(true, Ordering::SeqCst);
}

unsafe extern "C" {
    fn signal(signum: i32, handler: extern "C" fn(i32)) -> usize;
    fn siginterrupt(signum: i32, flag: i32) -> i32;
}

fn snapshot_configs(files: &[&str]) -> BTreeMap<String, (u64, String)> {
    let mut map = BTreeMap::new();
    for path in files {
        if let Ok(meta) = fs::metadata(path) {
            let content = fs::read_to_string(path).unwrap_or_default();
            map.insert((*path).to_string(), (meta.len(), fnv1a_hex(content.as_bytes())));
        }
    }
    map
}

fn fnv1a_hex(data: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

pub fn scan_once(log_dir: &Path, status_path: &Path, baseline: &BTreeMap<String, (u64, String)>) -> io::Result<()> {
    let auth_failures = fs::read_to_string(log_dir.join("security.log"))
        .unwrap_or_default()
        .lines()
        .filter(|l| l.contains("auth_failure"))
        .count();

    let failed_services = fs::read_dir("/run/xeno/services")
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".state"))
        .filter(|e| fs::read_to_string(e.path()).unwrap_or_default().trim() == "failed")
        .count();

    let mut suspicious_tmp = 0usize;
    if let Ok(entries) = fs::read_dir("/proc") {
        for e in entries.flatten() {
            if e.file_name().to_string_lossy().parse::<u32>().is_ok()
                && let Ok(exe) = fs::read_link(e.path().join("exe"))
                && exe.to_string_lossy().starts_with("/tmp/")
            {
                suspicious_tmp += 1;
            }
        }
    }

    let watched: Vec<&str> = baseline.keys().map(String::as_str).collect();
    let current = snapshot_configs(&watched);
    let mut config_drift = 0usize;
    for (k, v) in baseline {
        if current.get(k) != Some(v) {
            config_drift += 1;
            let _ = log::append_log(
                log_dir,
                "security.log",
                Level::Warn,
                "xeno-secmon",
                &format!("config_drift detected path={k}"),
            );
        }
    }

    if let Some(parent) = status_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let report = format!(
        "secmon_uid={}\nauth_failures={auth_failures}\nfailed_services={failed_services}\nsuspicious_tmp_exec={suspicious_tmp}\nconfig_drift={config_drift}\n",
        security::current_uid()
    );
    fs::write(status_path, report)?;
    let _ = security::set_mode(status_path, 0o640);
    Ok(())
}

pub fn run_daemon(log_dir: &Path, status_path: &Path) -> io::Result<()> {
    // SAFETY: `on_stop` only stores to an `AtomicBool`.
    unsafe {
        let _ = signal(15, on_stop);
        let _ = signal(2, on_stop);
        let _ = siginterrupt(15, 1);
        let _ = siginterrupt(2, 1);
    }
    let watched = [
        "/etc/passwd",
        "/etc/group",
        "/etc/xeno/xeno.conf",
        "/etc/xeno/firewall/xeno.nft",
    ];
    let baseline = snapshot_configs(&watched);
    let _ = log::append_log(
        log_dir,
        "security.log",
        Level::Info,
        "xeno-secmon",
        &format!("security monitor online uid={} euid={}", security::current_uid(), security::current_euid()),
    );
    while !STOP_SECMON.load(Ordering::SeqCst) {
        let _ = scan_once(log_dir, status_path, &baseline);
        thread::sleep(Duration::from_secs(2));
    }
    let _ = log::append_log(log_dir, "security.log", Level::Info, "xeno-secmon", "security monitor stopped");
    Ok(())
}
