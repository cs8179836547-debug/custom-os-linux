use std::fs;
use std::path::Path;
use std::process::Command;

pub const DEFAULT_NFT_POLICY: &str = "/etc/xeno/firewall/xeno.nft";

pub fn list_listening_sockets(proc_file: &str) -> Vec<String> {
    let Ok(raw) = fs::read_to_string(proc_file) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in raw.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        // State 0A = TCP_LISTEN (or 07 for UDP unconnected)
        if parts[3] == "0A" || proc_file.ends_with("/udp") {
            if let Some((ip_hex, port_hex)) = parts[1].split_once(':')
                && let Ok(port) = u16::from_str_radix(port_hex, 16)
            {
                out.push(format!("{ip_hex}:{port} (state={})", parts[3]));
            }
        }
    }
    out
}

pub fn check_firewall_capabilities() -> (bool, bool, bool) {
    let has_nft_bin = Command::new("which")
        .arg("nft")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    let has_iptables_tables = Path::new("/proc/net/ip_tables_names").exists();
    let policy_exists = Path::new(DEFAULT_NFT_POLICY).exists();
    (has_nft_bin, has_iptables_tables, policy_exists)
}

pub fn read_policy() -> Option<String> {
    fs::read_to_string(DEFAULT_NFT_POLICY).ok()
}

pub fn check_kernel_security_status() -> Vec<(String, String)> {
    let checks = [
        ("kaslr_randomize_va_space", "/proc/sys/kernel/randomize_va_space"),
        ("kptr_restrict", "/proc/sys/kernel/kptr_restrict"),
        ("dmesg_restrict", "/proc/sys/kernel/dmesg_restrict"),
        ("protected_hardlinks", "/proc/sys/fs/protected_hardlinks"),
        ("protected_symlinks", "/proc/sys/fs/protected_symlinks"),
        ("lsm_active", "/sys/kernel/security/lsm"),
        ("selinux_enforce", "/sys/fs/selinux/enforce"),
        ("yama_ptrace_scope", "/proc/sys/kernel/yama/ptrace_scope"),
    ];
    let mut out = Vec::new();
    for (label, path) in checks {
        let val = fs::read_to_string(path)
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "unavailable".to_string());
        out.push((label.to_string(), val));
    }
    if let Ok(st) = fs::read_to_string("/proc/self/status")
        && let Some(line) = st.lines().find(|l| l.starts_with("Seccomp:"))
    {
        out.push(("seccomp_support".to_string(), line.replace("Seccomp:", "").trim().to_string()));
    }
    out
}
