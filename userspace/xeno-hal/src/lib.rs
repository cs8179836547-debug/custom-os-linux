pub mod audio;
pub mod compat;
pub mod compute;
pub mod display;
pub mod input;
pub mod perf;
pub mod power;
pub mod sensors;
pub mod services;
pub mod usb;
pub mod wireless;

use std::fmt;

/// Explicit capability wrapper so UI code can never confuse missing hardware with fake defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Capability<T> {
    Available(T),
    Unavailable(String),
    PermissionDenied(String),
}

impl<T> Capability<T> {
    pub fn is_available(&self) -> bool {
        matches!(self, Capability::Available(_))
    }

    pub fn as_option(&self) -> Option<&T> {
        match self {
            Capability::Available(v) => Some(v),
            _ => None,
        }
    }

    pub fn status_label(&self) -> String {
        match self {
            Capability::Available(_) => "Available".to_string(),
            Capability::Unavailable(reason) => format!("Unavailable: {reason}"),
            Capability::PermissionDenied(reason) => format!("Permission denied: {reason}"),
        }
    }
}

#[derive(Debug, Clone)]
pub enum HalError {
    Unavailable(String),
    PermissionDenied(String),
    InvalidInput(String),
    Io(String),
}

impl fmt::Display for HalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HalError::Unavailable(s) => write!(f, "unavailable: {s}"),
            HalError::PermissionDenied(s) => write!(f, "permission denied: {s}"),
            HalError::InvalidInput(s) => write!(f, "invalid input: {s}"),
            HalError::Io(s) => write!(f, "i/o error: {s}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct HardwareSnapshot {
    pub compute: compute::ComputeInfo,
    pub battery: Capability<power::BatteryInfo>,
    pub sleep_states: Vec<String>,
    pub backlight: Capability<display::BacklightInfo>,
    pub display_modes: Vec<display::DrmConnectorInfo>,
    pub audio: Capability<audio::AudioInfo>,
    pub wifi: Capability<wireless::WifiInfo>,
    pub bluetooth: Capability<wireless::BluetoothInfo>,
    pub input_devices: Vec<input::InputDeviceInfo>,
    pub usb_devices: Vec<usb::UsbDeviceInfo>,
    pub sensors: sensors::SensorsInfo,
    pub daemons: services::SystemDaemons,
}

impl HardwareSnapshot {
    pub fn probe_all() -> Self {
        Self {
            compute: compute::probe_compute(),
            battery: power::probe_battery(),
            sleep_states: power::read_sleep_states(),
            backlight: display::probe_backlight(),
            display_modes: display::probe_drm_connectors(),
            audio: audio::probe_audio(),
            wifi: wireless::probe_wifi(),
            bluetooth: wireless::probe_bluetooth(),
            input_devices: input::probe_inputs(),
            usb_devices: usb::probe_usb(),
            sensors: sensors::probe_sensors(),
            daemons: services::probe_daemons(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn probes_battery_present_and_missing() {
        let dir = format!("/tmp/xeno_hal_bat_{}", std::process::id());
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(format!("{dir}/BAT0")).unwrap();
        fs::create_dir_all(format!("{dir}/AC")).unwrap();
        fs::write(format!("{dir}/BAT0/type"), "Battery\n").unwrap();
        fs::write(format!("{dir}/BAT0/capacity"), "84\n").unwrap();
        fs::write(format!("{dir}/BAT0/status"), "Discharging\n").unwrap();
        fs::write(format!("{dir}/AC/type"), "Mains\n").unwrap();
        fs::write(format!("{dir}/AC/online"), "1\n").unwrap();

        match power::probe_battery_in(std::path::Path::new(&dir)) {
            Capability::Available(b) => {
                assert_eq!(b.name, "BAT0");
                assert_eq!(b.capacity_pct, 84);
                assert_eq!(b.status, "Discharging");
                assert!(b.ac_online);
            }
            other => panic!("expected battery, got {other:?}"),
        }
        let _ = fs::remove_dir_all(&dir);
        assert!(!power::probe_battery_in(std::path::Path::new("/tmp/xeno_hal_no_such_bat")).is_available());
    }

    #[test]
    fn probes_backlight_and_rejects_unwritable_set() {
        let dir = format!("/tmp/xeno_hal_bl_{}", std::process::id());
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(format!("{dir}/intel_backlight")).unwrap();
        fs::write(format!("{dir}/intel_backlight/max_brightness"), "1000\n").unwrap();
        fs::write(format!("{dir}/intel_backlight/brightness"), "500\n").unwrap();

        match display::probe_backlight_in(std::path::Path::new(&dir)) {
            Capability::Available(mut bl) => {
                assert_eq!(bl.percent, 50);
                bl.writable = false;
                assert!(matches!(
                    display::set_backlight_percent(&bl, 80),
                    Err(HalError::PermissionDenied(_))
                ));
            }
            other => panic!("expected backlight, got {other:?}"),
        }
        let _ = fs::remove_dir_all(&dir);
        assert!(!display::probe_backlight_in(std::path::Path::new("/tmp/xeno_hal_no_such_bl")).is_available());
    }

    #[test]
    fn parses_alsa_cards_and_empty_state() {
        let p = format!("/tmp/xeno_hal_asound_{}", std::process::id());
        fs::write(&p, "--- no soundcards ---\n").unwrap();
        assert!(audio::read_alsa_cards(std::path::Path::new(&p)).is_empty());
        fs::write(&p, " 0 [PCH            ]: HDA-Intel - HDA Intel PCH\n").unwrap();
        assert_eq!(audio::read_alsa_cards(std::path::Path::new(&p)).len(), 1);
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn classifies_input_devices() {
        assert_eq!(input::classify_input_name("AT Translated Set 2 keyboard"), input::InputKind::Keyboard);
        assert_eq!(input::classify_input_name("ELAN Touchpad"), input::InputKind::Touchpad);
        assert_eq!(input::classify_input_name("Goodix Capacitive TouchScreen"), input::InputKind::Touchscreen);
        assert_eq!(input::classify_input_name("QEMU QEMU USB Tablet"), input::InputKind::Tablet);
        assert_eq!(input::classify_input_name("Power Button"), input::InputKind::PowerButton);
    }

    #[test]
    fn parses_thermal_zones_and_filters_outliers() {
        let dir = format!("/tmp/xeno_hal_th_{}", std::process::id());
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(format!("{dir}/thermal_zone0")).unwrap();
        fs::create_dir_all(format!("{dir}/thermal_zone1")).unwrap();
        fs::write(format!("{dir}/thermal_zone0/type"), "x86_pkg_temp\n").unwrap();
        fs::write(format!("{dir}/thermal_zone0/temp"), "47500\n").unwrap();
        fs::write(format!("{dir}/thermal_zone1/type"), "bogus\n").unwrap();
        fs::write(format!("{dir}/thermal_zone1/temp"), "999999\n").unwrap();

        let mut out = Vec::new();
        sensors::read_thermal_zones(std::path::Path::new(&dir), &mut out);
        assert_eq!(out.len(), 1);
        assert!((out[0].temp_c - 47.5).abs() < 0.01);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn compute_delta_handles_zero_elapsed() {
        assert_eq!(compute::cpu_delta_percent((100, 200), (100, 200)), 0.0);
        assert!((compute::cpu_delta_percent((100, 200), (150, 300)) - 50.0).abs() < 0.01);
    }

    #[test]
    fn perf_probe_and_invalid_profile_rejection() {
        let p = perf::probe_perf();
        let _ = p.zram_present;
        assert!(perf::set_power_profile("overclock_extreme").is_err());
    }

    #[test]
    fn compat_classifies_pci_vendors_and_missing_drivers() {
        assert_eq!(compat::manufacturer_name("0x1002"), "AMD");
        assert_eq!(compat::manufacturer_name("0x8086"), "Intel");
        assert_eq!(compat::manufacturer_name("0x10de"), "NVIDIA");
        assert_eq!(compat::classify_pci_class("0x030000"), Some("GPU"));
        assert_eq!(compat::classify_pci_class("0x028000"), Some("Wi-Fi"));
        assert_eq!(compat::classify_pci_class("0x010802"), Some("NVMe"));
        let (st_ok, _) = compat::evaluate_driver("GPU", "0x1002", Some("amdgpu"));
        assert_eq!(st_ok, compat::CompatStatus::Supported);
        let (st_fb, _) = compat::evaluate_driver("GPU", "0x10de", Some("nouveau"));
        assert_eq!(st_fb, compat::CompatStatus::Fallback);
        let (st_miss, _) = compat::evaluate_driver("Wi-Fi", "0x8086", None);
        assert_eq!(st_miss, compat::CompatStatus::MissingDriver);
    }
}
