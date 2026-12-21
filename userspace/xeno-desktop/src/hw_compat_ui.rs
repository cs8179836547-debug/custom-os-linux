use std::fs;
use std::path::Path;

use xeno_core::{net, storage, sysinfo};
use xeno_hal::{Capability, HardwareSnapshot, compat};

use crate::gfx::Canvas;
use crate::icons;
use crate::theme::{AccessibilityConfig, Theme, WallpaperKind, XENO_VERSION};
use crate::ttf::FontId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Network,
    Bluetooth,
    Display,
    Sound,
    Personalization,
    Applications,
    Privacy,
    Security,
    Power,
    Storage,
    Users,
    Compatibility,
    About,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 13] = [
        SettingsTab::Network,
        SettingsTab::Bluetooth,
        SettingsTab::Display,
        SettingsTab::Sound,
        SettingsTab::Personalization,
        SettingsTab::Applications,
        SettingsTab::Privacy,
        SettingsTab::Security,
        SettingsTab::Power,
        SettingsTab::Storage,
        SettingsTab::Users,
        SettingsTab::Compatibility,
        SettingsTab::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SettingsTab::Network => "Network",
            SettingsTab::Bluetooth => "Bluetooth",
            SettingsTab::Display => "Display",
            SettingsTab::Sound => "Sound",
            SettingsTab::Personalization => "Personalization",
            SettingsTab::Applications => "Applications",
            SettingsTab::Privacy => "Privacy",
            SettingsTab::Security => "Security",
            SettingsTab::Power => "Battery & Power",
            SettingsTab::Storage => "Storage",
            SettingsTab::Users => "Users & Accounts",
            SettingsTab::Compatibility => "Compatibility",
            SettingsTab::About => "About & Updates",
        }
    }

    pub fn index(self) -> usize {
        SettingsTab::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }
}

pub struct HardwareCompatState {
    pub tab: SettingsTab,
    pub report: compat::CompatReport,
}

fn short(s: &str, max_c: usize) -> String {
    if s.chars().count() > max_c {
        format!("{}...", s.chars().take(max_c.saturating_sub(3)).collect::<String>())
    } else {
        s.to_string()
    }
}

fn count_dir_ext(dir: &str, ext: &str) -> usize {
    fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some(ext))
                .count()
        })
        .unwrap_or(0)
}

fn read_os_pretty() -> String {
    let raw = fs::read_to_string("/etc/os-release").unwrap_or_default();
    for line in raw.lines() {
        if let Some(v) = line.strip_prefix("PRETTY_NAME=") {
            return v.trim_matches('"').to_string();
        }
    }
    format!("Xeno OS {XENO_VERSION}")
}

fn read_pending_updates() -> usize {
    let mut best: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    if let Ok(rd) = fs::read_dir("/etc/xeno/repo") {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) != Some("manifest") {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&p) {
                let mut id = String::new();
                let mut ver = String::new();
                for l in raw.lines() {
                    if let Some(v) = l.strip_prefix("id=") { id = v.trim().to_string(); }
                    else if let Some(v) = l.strip_prefix("version=") { ver = v.trim().to_string(); }
                }
                if !id.is_empty() && !ver.is_empty() {
                    let cur = best.entry(id).or_default();
                    if ver > *cur {
                        *cur = ver;
                    }
                }
            }
        }
    }
    let mut updates = 0;
    if let Ok(rd) = fs::read_dir("/var/lib/xeno-pkg/installed") {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) != Some("manifest") {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&p) {
                let mut id = String::new();
                let mut ver = String::new();
                for l in raw.lines() {
                    if let Some(v) = l.strip_prefix("id=") { id = v.trim().to_string(); }
                    else if let Some(v) = l.strip_prefix("version=") { ver = v.trim().to_string(); }
                }
                if let Some(avail) = best.get(&id)
                    && avail > &ver
                {
                    updates += 1;
                }
            }
        }
    }
    updates
}

impl HardwareCompatState {
    pub fn new() -> Self {
        Self {
            tab: SettingsTab::Personalization,
            report: compat::probe_compat(),
        }
    }

    pub fn refresh(&mut self) {
        self.report = compat::probe_compat();
    }

    pub fn step_tab(&mut self, delta: isize) {
        let len = SettingsTab::ALL.len() as isize;
        let next = (self.tab.index() as isize + delta).rem_euclid(len) as usize;
        self.tab = SettingsTab::ALL[next];
        if self.tab == SettingsTab::Compatibility {
            self.refresh();
        }
    }

    pub fn handle_click(&mut self, rx: i32, ry: i32) -> Option<&'static str> {
        // Left category rail (x: 10..158, row height 26px starting at y=10)
        if (10..=158).contains(&rx) && ry >= 10 {
            let idx = ((ry - 10) / 26) as usize;
            if idx < SettingsTab::ALL.len() {
                self.tab = SettingsTab::ALL[idx];
                if self.tab == SettingsTab::Compatibility {
                    self.refresh();
                }
                return Some("tab");
            }
        }
        // Right pane interactive actions
        if rx >= 170 {
            match self.tab {
                SettingsTab::Personalization => {
                    if (44..=78).contains(&ry) {
                        return Some("theme");
                    }
                    if (84..=118).contains(&ry) {
                        return Some("wallpaper");
                    }
                    if (124..=158).contains(&ry) {
                        return Some("reduced_motion");
                    }
                    if (164..=198).contains(&ry) {
                        return Some("text_scale");
                    }
                    if (204..=238).contains(&ry) {
                        return Some("focus_rings");
                    }
                }
                SettingsTab::Display => {
                    if (112..=142).contains(&ry) {
                        return Some("text_scale");
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn draw_kv_row(cv: &mut Canvas, theme: &Theme, x: i32, y: i32, w: i32, key: &str, val: &str, val_col: u32, op: f32) {
        let a = |base: u8| ((base as f32) * op) as u8;
        cv.fill_rounded_rect_aa(x, y, w, 30, 9.0, theme.card_bg, a(192));
        cv.stroke_rounded_rect_aa(x, y, w, 30, 9.0, 1.0, theme.card_border, a(135));
        cv.draw_text(FontId::Bold, x + 12, y + 7, key, theme.accent_alt);
        cv.draw_text(FontId::Small, x + 144, y + 8, val, val_col);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &self,
        cv: &mut Canvas,
        theme: &Theme,
        hal: &HardwareSnapshot,
        wp: WallpaperKind,
        disp_info: &str,
        a11y: &AccessibilityConfig,
        bus_connected: bool,
        bus_services_ok: usize,
        session_user: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        op: f32,
    ) {
        let a = |base: u8| ((base as f32) * op) as u8;
        let rail_w = 152;
        cv.fill_rounded_rect_aa(x + 8, y + 6, rail_w, h - 14, 12.0, theme.card_bg, a(165));
        cv.stroke_rounded_rect_aa(x + 8, y + 6, rail_w, h - 14, 12.0, 1.0, theme.card_border, a(120));

        // 13-category navigation rail
        for (i, tab) in SettingsTab::ALL.iter().enumerate() {
            let ry = y + 10 + i as i32 * 26;
            if ry + 24 > y + h - 10 {
                break;
            }
            let active = self.tab == *tab;
            if active {
                cv.fill_rounded_rect_aa(x + 14, ry, rail_w - 12, 23, 8.0, theme.accent, a(220));
                if a11y.focus_rings {
                    cv.stroke_rounded_rect_aa(x + 14, ry, rail_w - 12, 23, 8.0, 1.0, theme.focus_ring, a(220));
                }
            }
            cv.draw_text(
                FontId::Small,
                x + 22,
                ry + 4,
                tab.label(),
                if active { 0xffffff } else { theme.text },
            );
        }

        // Right content pane
        let px = x + rail_w + 20;
        let pw = (w - rail_w - 34).max(200);
        cv.draw_text(FontId::Heading, px, y + 10, self.tab.label(), theme.text);

        let mut ry = y + 44;
        match self.tab {
            SettingsTab::Network => {
                let wifi = match &hal.wifi {
                    Capability::Available(wi) => format!("{} ({}, nm={})", wi.interface, wi.operstate, wi.nm_available),
                    Capability::Unavailable(_) => "No Wi-Fi adapter detected".into(),
                    Capability::PermissionDenied(_) => "Permission denied".into(),
                };
                Self::draw_kv_row(cv, theme, px, ry, pw, "Wi-Fi", &short(&wifi, 42), theme.text, op);
                ry += 36;
                Self::draw_kv_row(cv, theme, px, ry, pw, "NetworkManager", if hal.daemons.network_manager { "Active" } else { "Not running (initramfs)" }, theme.text_muted, op);
                ry += 36;
                for iface in net::list_interfaces().iter().take(4) {
                    Self::draw_kv_row(cv, theme, px, ry, pw, &iface.name, &format!("operstate={}", iface.operstate), theme.text, op);
                    ry += 36;
                }
            }
            SettingsTab::Bluetooth => {
                let bt = match &hal.bluetooth {
                    Capability::Available(b) => format!("{:?} (bluez={})", b.controllers, b.bluez_available),
                    Capability::Unavailable(_) => "No Bluetooth adapter / CONFIG_BT unset".into(),
                    Capability::PermissionDenied(_) => "Permission denied".into(),
                };
                Self::draw_kv_row(cv, theme, px, ry, pw, "Controllers", &short(&bt, 40), theme.text, op);
                ry += 36;
                Self::draw_kv_row(cv, theme, px, ry, pw, "BlueZ Service", if hal.daemons.bluez { "Active" } else { "Not installed in initramfs" }, theme.text_muted, op);
                ry += 36;
                cv.draw_text(FontId::Small, px + 6, ry + 4, "Hardware state reported directly from /sys/class/bluetooth.", theme.text_muted);
            }
            SettingsTab::Display => {
                Self::draw_kv_row(cv, theme, px, ry, pw, "Active Mode", &short(disp_info, 42), theme.text, op);
                ry += 36;
                let bl = match &hal.backlight {
                    Capability::Available(b) => format!("{}  {}% (writable={})", b.device, b.percent, b.writable),
                    Capability::Unavailable(_) => "No sysfs backlight exposed".into(),
                    Capability::PermissionDenied(_) => "Permission denied".into(),
                };
                Self::draw_kv_row(cv, theme, px, ry, pw, "Brightness", &short(&bl, 42), theme.text, op);
                ry += 36;
                Self::draw_kv_row(cv, theme, px, ry, pw, "Text Scaling", &format!("{}%   [click to cycle]", a11y.text_scale_pct), theme.accent_alt, op);
                ry += 36;
                Self::draw_kv_row(cv, theme, px, ry, pw, "Target Frame Pace", "60 FPS (16 ms frame budget)", theme.success, op);
            }
            SettingsTab::Sound => {
                let au = match &hal.audio {
                    Capability::Available(a) => format!("{} card(s), pipewire={}", a.cards.len(), a.pipewire_available),
                    Capability::Unavailable(_) => "No audio device attached".into(),
                    Capability::PermissionDenied(_) => "Permission denied".into(),
                };
                Self::draw_kv_row(cv, theme, px, ry, pw, "ALSA Devices", &short(&au, 42), theme.text, op);
                ry += 36;
                Self::draw_kv_row(cv, theme, px, ry, pw, "PipeWire", if hal.daemons.pipewire { "Active" } else { "Not running (initramfs)" }, theme.text_muted, op);
                ry += 36;
                cv.draw_text(FontId::Small, px + 6, ry + 4, "No simulated volume sliders shown without real audio hardware.", theme.text_muted);
            }
            SettingsTab::Personalization => {
                Self::draw_kv_row(cv, theme, px, ry, pw, "Theme", &format!("{}   [click / T]", theme.name), theme.text, op);
                ry += 40;
                Self::draw_kv_row(cv, theme, px, ry, pw, "Wallpaper", &format!("{}   [click / W]", wp.name()), theme.text, op);
                ry += 40;
                Self::draw_kv_row(cv, theme, px, ry, pw, "Reduced Motion", if a11y.reduced_motion { "ON  (instant transitions)  [click]" } else { "OFF (smooth springs)       [click]" }, if a11y.reduced_motion { theme.warning } else { theme.success }, op);
                ry += 40;
                Self::draw_kv_row(cv, theme, px, ry, pw, "Text Scale", &format!("{}%   [click to cycle]", a11y.text_scale_pct), theme.text, op);
                ry += 40;
                Self::draw_kv_row(cv, theme, px, ry, pw, "Focus Rings", if a11y.focus_rings { "Visible (keyboard a11y)  [click]" } else { "Minimal                  [click]" }, theme.text, op);
                ry += 42;
                cv.draw_text(FontId::Small, px + 6, ry, "Screen reader (AT-SPI2 / Orca): not bundled in static initramfs.", theme.text_muted);
            }
            SettingsTab::Applications => {
                let installed = count_dir_ext("/var/lib/xeno-pkg/installed", "manifest");
                let desktops = count_dir_ext("/usr/share/applications", "desktop");
                let updates = read_pending_updates();
                Self::draw_kv_row(cv, theme, px, ry, pw, "Installed (xpkg)", &format!("{installed} package(s)"), theme.text, op);
                ry += 36;
                Self::draw_kv_row(cv, theme, px, ry, pw, "Desktop Entries", &format!("{desktops} .desktop launchers"), theme.text, op);
                ry += 36;
                Self::draw_kv_row(cv, theme, px, ry, pw, "Pending Updates", &format!("{updates} update(s) in repo"), if updates > 0 { theme.warning } else { theme.success }, op);
                ry += 36;
                let defs = fs::read_to_string("/etc/xeno/apps/defaults.conf").unwrap_or_else(|_| "none".into());
                let def_line = defs.lines().collect::<Vec<_>>().join(", ");
                Self::draw_kv_row(cv, theme, px, ry, pw, "Defaults", &short(&def_line, 42), theme.text_muted, op);
            }
            SettingsTab::Privacy => {
                let pconf = fs::read_to_string("/etc/xeno/privacy.conf").unwrap_or_default();
                let mic_blk = pconf.contains("mic_blocked=true");
                let cam_blk = pconf.contains("camera_blocked=true");
                let loc_blk = pconf.contains("location_blocked=true");
                Self::draw_kv_row(cv, theme, px, ry, pw, "Microphone Policy", if mic_blk { "Blocked (privacy.conf)" } else { "Allowed" }, if mic_blk { theme.success } else { theme.text }, op);
                ry += 36;
                Self::draw_kv_row(cv, theme, px, ry, pw, "Camera Policy", if cam_blk { "Blocked (privacy.conf)" } else { "Allowed" }, if cam_blk { theme.success } else { theme.text }, op);
                ry += 36;
                Self::draw_kv_row(cv, theme, px, ry, pw, "Location Policy", if loc_blk { "Blocked (privacy.conf)" } else { "Allowed" }, if loc_blk { theme.success } else { theme.text }, op);
                ry += 36;
                let cam_dev = Path::new("/dev/video0").exists();
                Self::draw_kv_row(cv, theme, px, ry, pw, "Camera Hardware", if cam_dev { "/dev/video0 present" } else { "No camera attached" }, theme.text_muted, op);
            }
            SettingsTab::Security => {
                let secmon = fs::read_to_string("/run/xeno/secmon.status").unwrap_or_else(|_| "pending".into());
                let shadow = Path::new("/etc/xeno/shadow.db").exists();
                let fim = Path::new("/var/lib/xeno-sec/fim-baseline.sha256").exists();
                Self::draw_kv_row(cv, theme, px, ry, pw, "Password Hashing", "libxcrypt yescrypt ($y$) + lockout", theme.success, op);
                ry += 36;
                Self::draw_kv_row(cv, theme, px, ry, pw, "shadow.db (0600)", if shadow { "Present" } else { "Missing" }, if shadow { theme.success } else { theme.warning }, op);
                ry += 36;
                Self::draw_kv_row(cv, theme, px, ry, pw, "FIM Baseline", if fim { "7-file SHA-256 baseline active" } else { "Not initialized" }, theme.text, op);
                ry += 36;
                let summary = secmon.lines().take(2).collect::<Vec<_>>().join("  ");
                Self::draw_kv_row(cv, theme, px, ry, pw, "xeno-secmon", &short(&summary, 42), theme.text_muted, op);
            }
            SettingsTab::Power => {
                let bat = match &hal.battery {
                    Capability::Available(b) => format!("{} {}% ({})", b.name, b.capacity_pct, b.status),
                    _ => "AC / No battery exposed".into(),
                };
                Self::draw_kv_row(cv, theme, px, ry, pw, "Battery / AC", &short(&bat, 42), theme.text, op);
                ry += 36;
                let slp = if hal.sleep_states.is_empty() { "unavailable".into() } else { hal.sleep_states.join(", ") };
                Self::draw_kv_row(cv, theme, px, ry, pw, "Sleep States", &slp, theme.text, op);
                ry += 36;
                let therm = if let Some(t) = hal.sensors.thermals.first() {
                    format!("{} {:.1}°C", t.label, t.temp_c)
                } else {
                    "No thermal sensor exposed".into()
                };
                Self::draw_kv_row(cv, theme, px, ry, pw, "Thermals", &therm, theme.text_muted, op);
            }
            SettingsTab::Storage => {
                for blk in self.report.block_devices.iter().take(4) {
                    Self::draw_kv_row(cv, theme, px, ry, pw, &blk.name, &format!("{} • {} MiB • rm={}", blk.kind, blk.size_mib, blk.removable), theme.text, op);
                    ry += 36;
                }
                let mounts = storage::list_mounts().unwrap_or_default();
                for m in mounts.iter().filter(|m| m.target == "/" || m.target == "/tmp").take(2) {
                    Self::draw_kv_row(cv, theme, px, ry, pw, &m.target, &format!("{} / {} MiB free ({})", m.avail_kb / 1024, m.total_kb / 1024, m.fstype), theme.success, op);
                    ry += 36;
                }
            }
            SettingsTab::Users => {
                let passwd = fs::read_to_string("/etc/passwd").unwrap_or_default();
                Self::draw_kv_row(cv, theme, px, ry, pw, "Active Session", &format!("{session_user} (non-root UI target)"), theme.accent_alt, op);
                ry += 36;
                for line in passwd.lines().take(5) {
                    let cols: Vec<&str> = line.split(':').collect();
                    if cols.len() >= 4 {
                        Self::draw_kv_row(cv, theme, px, ry, pw, cols[0], &format!("UID {} / GID {}  {}", cols[2], cols[3], cols.get(6).copied().unwrap_or("")), theme.text, op);
                        ry += 36;
                    }
                }
            }
            SettingsTab::Compatibility => {
                let missing = self.report.missing_driver_count();
                let fb = self.report.fallback_count();
                let summary = format!(
                    "CPU: {} • PCI: {} ({} missing, {} fallback) • Disks: {}",
                    self.report.cpu_caps.vendor,
                    self.report.pci_devices.len(),
                    missing,
                    fb,
                    self.report.block_devices.len()
                );
                cv.fill_rounded_rect_aa(px, ry, pw, 26, 8.0, theme.card_bg, a(205));
                cv.stroke_rounded_rect_aa(px, ry, pw, 26, 8.0, 1.0, theme.card_border, a(135));
                cv.draw_text(FontId::Small, px + 10, ry + 6, &summary, if missing == 0 { theme.success } else { theme.warning });
                ry += 32;

                // Widened vendor column (17 chars) fixes "VirtIO (Red" truncation!
                cv.draw_text(FontId::Mono, px + 8, ry, "DEVICE     VENDOR            DRIVER          ST", theme.text_muted);
                ry += 18;
                for d in self.report.pci_devices.iter().take(7) {
                    if ry + 26 > y + h - 56 {
                        break;
                    }
                    cv.fill_rounded_rect_aa(px, ry, pw, 24, 7.0, theme.card_bg, a(188));
                    cv.stroke_rounded_rect_aa(px, ry, pw, 24, 7.0, 1.0, theme.card_border, a(110));
                    let drv = d.driver.as_deref().unwrap_or("none");
                    let v_short = short(&d.manufacturer, 17);
                    let d_short = short(drv, 15);
                    let line = format!("{:<10} {:<17} {:<15} {}", d.category, v_short, d_short, d.status.label());
                    let col = match d.status {
                        compat::CompatStatus::Supported => theme.success,
                        compat::CompatStatus::Fallback => theme.warning,
                        compat::CompatStatus::MissingDriver => theme.danger,
                    };
                    cv.draw_text(FontId::Mono, px + 8, ry + 5, &line, col);
                    ry += 28;
                }
                let by = y + h - 52;
                let lid_txt = self.report.laptop.lid_state.as_deref().unwrap_or("unavailable");
                let kbd_txt = self.report.laptop.kbd_backlight_name.as_deref().unwrap_or("unavailable");
                cv.fill_rounded_rect_aa(px, by, pw, 40, 9.0, theme.card_bg, a(205));
                cv.stroke_rounded_rect_aa(px, by, pw, 40, 9.0, 1.0, theme.card_border, a(125));
                cv.draw_text(FontId::Small, px + 10, by + 5, &format!("Lid: {lid_txt}  •  Kbd backlight: {kbd_txt}"), theme.text_muted);
                cv.draw_text(FontId::Small, px + 10, by + 21, &format!("CPU Flags: {}", self.report.cpu_caps.flags.join(", ")), theme.accent_alt);
            }
            SettingsTab::About => {
                // Unified `乂` emblem hero card
                cv.fill_rounded_rect_aa(px, ry, pw, 74, 14.0, theme.card_bg, a(205));
                cv.stroke_rounded_rect_aa(px, ry, pw, 74, 14.0, 1.0, theme.card_border, a(145));
                icons::draw_yi_brand_mark(cv, px + 38, ry + 37, 36, theme.text, theme.accent_alt);
                cv.draw_text(FontId::Heading, px + 72, ry + 14, &format!("XENO OS  {XENO_VERSION}"), theme.text);
                cv.draw_text(FontId::Small, px + 72, ry + 42, &short(&read_os_pretty(), 46), theme.text_muted);
                ry += 84;
                let si = sysinfo::read_sysinfo();
                let updates = read_pending_updates();
                Self::draw_kv_row(cv, theme, px, ry, pw, "Kernel", &format!("Linux {} ({})", si.kernel_version, si.arch), theme.text, op);
                ry += 36;
                let bus_msg = if bus_connected {
                    format!("Connected ({bus_services_ok}/12 services)")
                } else {
                    "HAL fallback mode".into()
                };
                Self::draw_kv_row(cv, theme, px, ry, pw, "IPC Bus", &bus_msg, if bus_connected { theme.success } else { theme.warning }, op);
                ry += 36;
                Self::draw_kv_row(cv, theme, px, ry, pw, "Software Updates", &format!("{updates} verified update(s) pending"), if updates > 0 { theme.warning } else { theme.success }, op);
                ry += 36;
                Self::draw_kv_row(cv, theme, px, ry, pw, "Userspace Stack", "11-crate static-pie Rust workspace", theme.text_muted, op);
                ry += 36;
                Self::draw_kv_row(cv, theme, px, ry, pw, "CPU", &short(&format!("{} ({} cores)", hal.compute.cpu_model, hal.compute.cpu_cores), 52), theme.text_muted, op);
            }
        }
    }
}
