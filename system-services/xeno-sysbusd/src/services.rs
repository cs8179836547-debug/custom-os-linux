use std::collections::{BTreeMap, VecDeque};

use xeno_hal::{Capability, HardwareSnapshot, display as hal_display, power as hal_power};
use xeno_ipc::{IpcRequest, IpcResponse, PeerCred};
use xeno_pkg::PackageStore;
use xeno_sec::{integrity, privacy};

pub struct ServiceRegistry {
    pub hal: HardwareSnapshot,
    pub notifications: VecDeque<String>,
    pub session_user: String,
    pub session_locked: bool,
    pub last_hw_signature: String,
    pub change_count: u64,
}

impl ServiceRegistry {
    pub fn new() -> Self {
        let hal = HardwareSnapshot::probe_all();
        let sig = hw_signature(&hal);
        Self {
            hal,
            notifications: VecDeque::new(),
            session_user: String::from("xeno"),
            session_locked: false,
            last_hw_signature: sig,
            change_count: 0,
        }
    }

    pub fn refresh_hardware(&mut self) -> bool {
        let fresh = HardwareSnapshot::probe_all();
        let sig = hw_signature(&fresh);
        let changed = sig != self.last_hw_signature;
        if changed {
            self.change_count += 1;
            self.last_hw_signature = sig;
            self.push_notification("hardware: state change detected");
        }
        self.hal = fresh;
        changed
    }

    pub fn push_notification(&mut self, msg: &str) {
        self.notifications.push_front(msg.to_string());
        self.notifications.truncate(20);
    }

    pub fn dispatch(&mut self, req: &IpcRequest, cred: PeerCred) -> IpcResponse {
        if let Err(e) = xeno_ipc::authorize(req, cred) {
            return IpcResponse::err("PERMISSION_DENIED", e.to_string());
        }
        match req.service.as_str() {
            "display" => self.handle_display(req),
            "audio" => self.handle_audio(req),
            "network" => self.handle_network(req),
            "bluetooth" => self.handle_bluetooth(req),
            "power" => self.handle_power(req),
            "usb" => self.handle_usb(req),
            "input" => self.handle_input(req),
            "monitor" => self.handle_monitor(req),
            "notify" => self.handle_notify(req),
            "session" => self.handle_session(req),
            "packages" => self.handle_packages(req),
            "privacy" => self.handle_privacy(req),
            other => IpcResponse::err("UNKNOWN_SERVICE", format!("unknown service '{other}'")),
        }
    }

    fn handle_display(&mut self, req: &IpcRequest) -> IpcResponse {
        let mut f = BTreeMap::new();
        match req.method.as_str() {
            "status" => {
                f.insert("connectors".into(), self.hal.display_modes.len().to_string());
                match &self.hal.backlight {
                    Capability::Available(bl) => {
                        f.insert("backlight".into(), "available".into());
                        f.insert("device".into(), bl.device.clone());
                        f.insert("percent".into(), bl.percent.to_string());
                        f.insert("writable".into(), bl.writable.to_string());
                    }
                    other => {
                        f.insert("backlight".into(), other.status_label());
                    }
                }
                IpcResponse::ok("DISPLAY_OK", f)
            }
            "set_brightness" => {
                let Ok(pct) = req.arg.parse::<u8>() else {
                    return IpcResponse::err("INVALID_ARG", "percent must be 5..100");
                };
                match &self.hal.backlight {
                    Capability::Available(bl) => match hal_display::set_backlight_percent(bl, pct) {
                        Ok(applied) => {
                            self.refresh_hardware();
                            f.insert("percent".into(), applied.to_string());
                            IpcResponse::ok("BRIGHTNESS_SET", f)
                        }
                        Err(e) => IpcResponse::err("BRIGHTNESS_ERR", e.to_string()),
                    },
                    other => IpcResponse::err("UNAVAILABLE", other.status_label()),
                }
            }
            _ => IpcResponse::err("UNKNOWN_METHOD", "supported: status, set_brightness"),
        }
    }

    fn handle_audio(&self, req: &IpcRequest) -> IpcResponse {
        if req.method != "status" {
            return IpcResponse::err("UNKNOWN_METHOD", "supported: status");
        }
        let mut f = BTreeMap::new();
        match &self.hal.audio {
            Capability::Available(a) => {
                f.insert("state".into(), "available".into());
                f.insert("cards".into(), a.cards.len().to_string());
                f.insert("pipewire".into(), a.pipewire_available.to_string());
            }
            other => {
                f.insert("state".into(), other.status_label());
            }
        }
        IpcResponse::ok("AUDIO_OK", f)
    }

    fn handle_network(&self, req: &IpcRequest) -> IpcResponse {
        if req.method != "status" {
            return IpcResponse::err("UNKNOWN_METHOD", "supported: status");
        }
        let mut f = BTreeMap::new();
        match &self.hal.wifi {
            Capability::Available(w) => {
                f.insert("wifi".into(), "available".into());
                f.insert("interface".into(), w.interface.clone());
                f.insert("operstate".into(), w.operstate.clone());
                f.insert("nm_daemon".into(), w.nm_available.to_string());
            }
            other => {
                f.insert("wifi".into(), other.status_label());
            }
        }
        IpcResponse::ok("NETWORK_OK", f)
    }

    fn handle_bluetooth(&self, req: &IpcRequest) -> IpcResponse {
        if req.method != "status" {
            return IpcResponse::err("UNKNOWN_METHOD", "supported: status");
        }
        let mut f = BTreeMap::new();
        match &self.hal.bluetooth {
            Capability::Available(b) => {
                f.insert("state".into(), "available".into());
                f.insert("controllers".into(), b.controllers.len().to_string());
                f.insert("bluez_daemon".into(), b.bluez_available.to_string());
            }
            other => {
                f.insert("state".into(), other.status_label());
            }
        }
        IpcResponse::ok("BT_OK", f)
    }

    fn handle_power(&self, req: &IpcRequest) -> IpcResponse {
        let mut f = BTreeMap::new();
        match req.method.as_str() {
            "status" => {
                match &self.hal.battery {
                    Capability::Available(b) => {
                        f.insert("battery".into(), "available".into());
                        f.insert("capacity".into(), b.capacity_pct.to_string());
                        f.insert("charging_status".into(), b.status.clone());
                        f.insert("ac_online".into(), b.ac_online.to_string());
                    }
                    other => {
                        f.insert("battery".into(), other.status_label());
                    }
                }
                f.insert("sleep_states".into(), self.hal.sleep_states.join(","));
                IpcResponse::ok("POWER_OK", f)
            }
            "sleep" => {
                let state = if req.arg.is_empty() { "mem" } else { req.arg.as_str() };
                match hal_power::request_sleep(state) {
                    Ok(()) => IpcResponse::ok("SLEEP_REQUESTED", f),
                    Err(e) => IpcResponse::err("SLEEP_ERR", e.to_string()),
                }
            }
            _ => IpcResponse::err("UNKNOWN_METHOD", "supported: status, sleep"),
        }
    }

    fn handle_usb(&self, req: &IpcRequest) -> IpcResponse {
        if req.method != "status" {
            return IpcResponse::err("UNKNOWN_METHOD", "supported: status");
        }
        let mut f = BTreeMap::new();
        f.insert("count".into(), self.hal.usb_devices.len().to_string());
        let summary = self
            .hal
            .usb_devices
            .iter()
            .take(5)
            .map(|u| format!("{}:{}", u.vendor_id, u.product_id))
            .collect::<Vec<_>>()
            .join(",");
        f.insert("devices".into(), summary);
        IpcResponse::ok("USB_OK", f)
    }

    fn handle_input(&self, req: &IpcRequest) -> IpcResponse {
        if req.method != "status" {
            return IpcResponse::err("UNKNOWN_METHOD", "supported: status");
        }
        let mut f = BTreeMap::new();
        f.insert("count".into(), self.hal.input_devices.len().to_string());
        let has_touchpad = self
            .hal
            .input_devices
            .iter()
            .any(|i| i.kind == xeno_hal::input::InputKind::Touchpad);
        let has_touchscreen = self
            .hal
            .input_devices
            .iter()
            .any(|i| i.kind == xeno_hal::input::InputKind::Touchscreen);
        f.insert("touchpad".into(), has_touchpad.to_string());
        f.insert("touchscreen".into(), has_touchscreen.to_string());
        IpcResponse::ok("INPUT_OK", f)
    }

    fn handle_monitor(&self, req: &IpcRequest) -> IpcResponse {
        let mut f = BTreeMap::new();
        if req.method == "compat" {
            let c = xeno_hal::compat::probe_compat();
            f.insert("pci_count".into(), c.pci_devices.len().to_string());
            f.insert("missing_drivers".into(), c.missing_driver_count().to_string());
            f.insert("storage_count".into(), c.block_devices.len().to_string());
            f.insert("lid".into(), c.laptop.lid_state.unwrap_or_else(|| "unavailable".into()));
            f.insert("kbd_bl".into(), c.laptop.kbd_backlight_name.unwrap_or_else(|| "unavailable".into()));
            return IpcResponse::ok("COMPAT_OK", f);
        }
        if req.method != "status" {
            return IpcResponse::err("UNKNOWN_METHOD", "supported: status, compat");
        }
        f.insert("cpu_cores".into(), self.hal.compute.cpu_cores.to_string());
        f.insert("cpu_model".into(), self.hal.compute.cpu_model.clone());
        f.insert("mem_used_mib".into(), self.hal.compute.mem_used_mib.to_string());
        f.insert("mem_total_mib".into(), self.hal.compute.mem_total_mib.to_string());
        f.insert("thermals".into(), self.hal.sensors.thermals.len().to_string());
        f.insert("daemons_active".into(), self.hal.daemons.active_count().to_string());
        f.insert("hw_changes".into(), self.change_count.to_string());
        IpcResponse::ok("MONITOR_OK", f)
    }

    fn handle_notify(&mut self, req: &IpcRequest) -> IpcResponse {
        let mut f = BTreeMap::new();
        match req.method.as_str() {
            "push" => {
                if req.arg.is_empty() {
                    return IpcResponse::err("INVALID_ARG", "empty notification");
                }
                self.push_notification(&req.arg);
                f.insert("count".into(), self.notifications.len().to_string());
                IpcResponse::ok("NOTIFY_PUSHED", f)
            }
            "status" | "list" => {
                f.insert("count".into(), self.notifications.len().to_string());
                if let Some(latest) = self.notifications.front() {
                    f.insert("latest".into(), latest.clone());
                }
                IpcResponse::ok("NOTIFY_OK", f)
            }
            "clear" => {
                self.notifications.clear();
                f.insert("count".into(), "0".into());
                IpcResponse::ok("NOTIFY_CLEARED", f)
            }
            _ => IpcResponse::err("UNKNOWN_METHOD", "supported: push, list, status, clear"),
        }
    }

    fn handle_session(&mut self, req: &IpcRequest) -> IpcResponse {
        let mut f = BTreeMap::new();
        match req.method.as_str() {
            "status" => {
                f.insert("user".into(), self.session_user.clone());
                f.insert("locked".into(), self.session_locked.to_string());
                IpcResponse::ok("SESSION_OK", f)
            }
            "lock" => {
                self.session_locked = true;
                f.insert("locked".into(), "true".into());
                IpcResponse::ok("SESSION_LOCKED", f)
            }
            "unlock" => {
                self.session_locked = false;
                f.insert("locked".into(), "false".into());
                IpcResponse::ok("SESSION_UNLOCKED", f)
            }
            _ => IpcResponse::err("UNKNOWN_METHOD", "supported: status, lock, unlock"),
        }
    }

    fn handle_packages(&mut self, req: &IpcRequest) -> IpcResponse {
        let store = PackageStore::open_system();
        let mut f = BTreeMap::new();
        match req.method.as_str() {
            "status" => {
                let s = store.storage_report();
                let upds = store.available_updates().len();
                f.insert("catalog".into(), store.catalog().len().to_string());
                f.insert("installed".into(), s.installed_count.to_string());
                f.insert("updates".into(), upds.to_string());
                f.insert("storage_kb".into(), s.installed_kb.to_string());
                f.insert("deb".into(), store.backends.deb_supported().to_string());
                f.insert("flatpak".into(), store.backends.flatpak_supported().to_string());
                f.insert("bwrap".into(), store.backends.bwrap.is_some().to_string());
                IpcResponse::ok("PKG_OK", f)
            }
            "updates" => {
                let upds = store.available_updates();
                f.insert("count".into(), upds.len().to_string());
                let names = upds
                    .iter()
                    .map(|u| format!("{}:{}", u.manifest.id, u.manifest.version))
                    .collect::<Vec<_>>()
                    .join(",");
                f.insert("items".into(), names);
                IpcResponse::ok("PKG_UPDATES", f)
            }
            "install" | "update" => match store.install(&req.arg) {
                Ok(msg) => {
                    self.push_notification(&format!("pkg: {msg}"));
                    f.insert("result".into(), msg);
                    IpcResponse::ok("PKG_INSTALLED", f)
                }
                Err(e) => IpcResponse::err("PKG_ERR", e),
            },
            "remove" => match store.remove(&req.arg, false) {
                Ok(msg) => {
                    self.push_notification(&format!("pkg: {msg}"));
                    f.insert("result".into(), msg);
                    IpcResponse::ok("PKG_REMOVED", f)
                }
                Err(e) => IpcResponse::err("PKG_ERR", e),
            },
            "rollback" => match store.rollback(&req.arg) {
                Ok(msg) => {
                    self.push_notification(&format!("pkg: {msg}"));
                    f.insert("result".into(), msg);
                    IpcResponse::ok("PKG_ROLLED_BACK", f)
                }
                Err(e) => IpcResponse::err("PKG_ERR", e),
            },
            _ => IpcResponse::err("UNKNOWN_METHOD", "supported: status, updates, install, update, remove, rollback"),
        }
    }

    fn handle_privacy(&mut self, req: &IpcRequest) -> IpcResponse {
        let cfg = std::path::Path::new(privacy::DEFAULT_PRIVACY_CONFIG);
        let perms = std::path::Path::new("/etc/xeno/apps/permissions.conf");
        let autostart = std::path::Path::new("/etc/xeno/apps/autostart.conf");
        let mut f = BTreeMap::new();
        match req.method.as_str() {
            "status" => {
                let s = privacy::PrivacySnapshot::probe(cfg, perms, autostart);
                f.insert("mic".into(), s.mic_label());
                f.insert("camera".into(), s.camera_label());
                f.insert("location".into(), s.location_label().into());
                f.insert("mic_blocked".into(), s.mic_policy_blocked.to_string());
                f.insert("camera_blocked".into(), s.camera_policy_blocked.to_string());
                f.insert("location_blocked".into(), s.location_policy_blocked.to_string());
                f.insert("tcp_listen".into(), s.listening_tcp.to_string());
                f.insert("udp_sockets".into(), s.listening_udp.to_string());
                if let Ok(fim) = integrity::verify_baseline(std::path::Path::new(integrity::DEFAULT_BASELINE_PATH)) {
                    f.insert("fim_clean".into(), fim.clean().to_string());
                } else {
                    f.insert("fim_clean".into(), "uninitialized".into());
                }
                IpcResponse::ok("PRIVACY_OK", f)
            }
            "set" => {
                let Some((sensor, mode)) = req.arg.split_once(':') else {
                    return IpcResponse::err("INVALID_ARG", "format sensor:allow|block");
                };
                let blocked = match mode {
                    "block" => true,
                    "allow" => false,
                    _ => return IpcResponse::err("INVALID_ARG", "mode must be allow or block"),
                };
                match privacy::set_privacy_policy(cfg, sensor, blocked) {
                    Ok(()) => {
                        self.push_notification(&format!("privacy: {sensor}={mode}"));
                        f.insert(sensor.to_string(), mode.to_string());
                        IpcResponse::ok("PRIVACY_UPDATED", f)
                    }
                    Err(e) => IpcResponse::err("PRIVACY_ERR", e),
                }
            }
            _ => IpcResponse::err("UNKNOWN_METHOD", "supported: status, set"),
        }
    }
}

fn hw_signature(h: &HardwareSnapshot) -> String {
    format!(
        "u={}:i={}:d={}:b={}:w={}:bt={}:a={}",
        h.usb_devices.len(),
        h.input_devices.len(),
        h.display_modes.len(),
        h.battery.is_available(),
        h.wifi.is_available(),
        h.bluetooth.is_available(),
        h.audio.is_available()
    )
}
