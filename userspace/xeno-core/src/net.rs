use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct NetIface {
    pub name: String,
    pub operstate: String,
    pub address: String,
    pub mtu: String,
}

pub fn list_interfaces() -> Vec<NetIface> {
    let net_dir = Path::new("/sys/class/net");
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(net_dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let p = entry.path();
        let operstate = fs::read_to_string(p.join("operstate"))
            .unwrap_or_else(|_| "unknown".to_string())
            .trim()
            .to_string();
        let address = fs::read_to_string(p.join("address"))
            .unwrap_or_else(|_| "00:00:00:00:00:00".to_string())
            .trim()
            .to_string();
        let mtu = fs::read_to_string(p.join("mtu"))
            .unwrap_or_else(|_| "0".to_string())
            .trim()
            .to_string();
        out.push(NetIface {
            name,
            operstate,
            address,
            mtu,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn read_resolv_conf() -> Vec<String> {
    fs::read_to_string("/etc/resolv.conf")
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(ToString::to_string)
        .collect()
}

pub fn bring_up_interface(iface: &str) -> Result<(), String> {
    if !crate::security::is_valid_iface_name(iface) {
        return Err(format!("invalid interface name '{iface}'"));
    }
    let st = Command::new("ip")
        .args(["link", "set", iface, "up"])
        .status()
        .map_err(|e| format!("failed to run ip: {e}"))?;
    if st.success() {
        Ok(())
    } else {
        Err(format!("ip link set {iface} up exited with {st}"))
    }
}

pub fn run_dhcp(iface: &str) -> Result<String, String> {
    if !crate::security::is_valid_iface_name(iface) {
        return Err(format!("invalid interface name '{iface}'"));
    }
    bring_up_interface(iface)?;
    let out = Command::new("udhcpc")
        .args([
            "-i",
            iface,
            "-n",
            "-q",
            "-t",
            "3",
            "-T",
            "2",
            "-s",
            "/etc/udhcpc/default.script",
        ])
        .output()
        .map_err(|e| format!("failed to run udhcpc: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).to_string())
    }
}
