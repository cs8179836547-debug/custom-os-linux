use std::fs;
use std::path::Path;

use crate::Capability;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiInfo {
    pub interface: String,
    pub operstate: String,
    pub nm_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothInfo {
    pub controllers: Vec<String>,
    pub bluez_available: bool,
}

pub fn probe_wifi() -> Capability<WifiInfo> {
    let nm_available = Path::new("/run/NetworkManager").exists()
        || Path::new("/var/run/dbus/system_bus_socket").exists();
    let Ok(rd) = fs::read_dir("/sys/class/net") else {
        return Capability::Unavailable("net sysfs absent".into());
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let p = entry.path();
        if p.join("wireless").exists() || p.join("phy80211").exists() {
            let interface = entry.file_name().to_string_lossy().into_owned();
            let operstate = fs::read_to_string(p.join("operstate"))
                .unwrap_or_else(|_| "unknown".into())
                .trim()
                .to_string();
            return Capability::Available(WifiInfo {
                interface,
                operstate,
                nm_available,
            });
        }
    }
    Capability::Unavailable("No Wi-Fi adapter".into())
}

pub fn probe_bluetooth() -> Capability<BluetoothInfo> {
    let bluez_available = Path::new("/run/dbus/system_bus_socket").exists()
        && Path::new("/var/lib/bluetooth").exists();
    let mut controllers = Vec::new();
    if let Ok(rd) = fs::read_dir("/sys/class/bluetooth") {
        for entry in rd.flatten() {
            controllers.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    controllers.sort();
    if controllers.is_empty() {
        return Capability::Unavailable("No Bluetooth adapter".into());
    }
    Capability::Available(BluetoothInfo {
        controllers,
        bluez_available,
    })
}
