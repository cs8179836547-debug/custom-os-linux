use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemDaemons {
    pub dbus_system: bool,
    pub network_manager: bool,
    pub bluez: bool,
    pub pipewire: bool,
    pub upower: bool,
    pub udevd: bool,
}

impl SystemDaemons {
    pub fn active_count(&self) -> usize {
        [
            self.dbus_system,
            self.network_manager,
            self.bluez,
            self.pipewire,
            self.upower,
            self.udevd,
        ]
        .iter()
        .filter(|&&b| b)
        .count()
    }
}

pub fn probe_daemons() -> SystemDaemons {
    let dbus_system = Path::new("/run/dbus/system_bus_socket").exists()
        || Path::new("/var/run/dbus/system_bus_socket").exists();
    let network_manager = Path::new("/run/NetworkManager/NetworkManager.pid").exists()
        || Path::new("/run/NetworkManager").exists();
    let bluez = Path::new("/run/bluetooth").exists()
        || (dbus_system && Path::new("/var/lib/bluetooth").exists());
    let pipewire = Path::new("/run/user/1000/pipewire-0").exists()
        || Path::new("/run/pipewire/pipewire-0").exists();
    let upower = Path::new("/var/lib/upower").exists() && dbus_system;
    let udevd = Path::new("/run/udev/control").exists();
    SystemDaemons {
        dbus_system,
        network_manager,
        bluez,
        pipewire,
        upower,
        udevd,
    }
}
