use std::fs;
use std::path::Path;

use xeno_pkg::PackageStore;
use xeno_sec::{firewall, integrity, privacy};

use crate::gfx::Canvas;
use crate::theme::Theme;
use crate::ttf::FontId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityTab {
    Overview,
    Privacy,
    Protection,
}

pub struct SecurityCenterState {
    pub tab: SecurityTab,
    pub privacy: privacy::PrivacySnapshot,
    pub secmon_lines: Vec<String>,
    pub shadow_ok: bool,
    pub fim_status: String,
    pub fim_clean: bool,
    pub kernel_flags: Vec<(String, String)>,
    pub fw_status: (bool, bool, bool),
    pub updates_count: usize,
    pub status_msg: String,
}

impl SecurityCenterState {
    pub fn new() -> Self {
        let mut s = Self {
            tab: SecurityTab::Overview,
            privacy: privacy::PrivacySnapshot::probe(
                Path::new(privacy::DEFAULT_PRIVACY_CONFIG),
                Path::new("/etc/xeno/apps/permissions.conf"),
                Path::new("/etc/xeno/apps/autostart.conf"),
            ),
            secmon_lines: Vec::new(),
            shadow_ok: false,
            fim_status: String::from("Not checked"),
            fim_clean: false,
            kernel_flags: Vec::new(),
            fw_status: (false, false, false),
            updates_count: 0,
            status_msg: String::from("Real-time probes loaded"),
        };
        s.refresh();
        s
    }

    pub fn refresh(&mut self) {
        self.privacy = privacy::PrivacySnapshot::probe(
            Path::new(privacy::DEFAULT_PRIVACY_CONFIG),
            Path::new("/etc/xeno/apps/permissions.conf"),
            Path::new("/etc/xeno/apps/autostart.conf"),
        );
        self.secmon_lines = fs::read_to_string("/run/xeno/secmon.status")
            .unwrap_or_else(|_| "secmon=pending".into())
            .lines()
            .take(5)
            .map(String::from)
            .collect();
        self.shadow_ok = Path::new("/etc/xeno/shadow.db").exists();
        self.kernel_flags = firewall::check_kernel_security_status();
        self.fw_status = firewall::check_firewall_capabilities();
        self.updates_count = PackageStore::open_system().available_updates().len();

        let base = Path::new(integrity::DEFAULT_BASELINE_PATH);
        match integrity::verify_baseline(base) {
            Ok(r) => {
                self.fim_clean = r.clean();
                self.fim_status = format!(
                    "{} ({}/{} verified, {} mod, {} missing)",
                    if r.clean() { "Clean" } else { "Alert" },
                    r.ok,
                    r.checked,
                    r.modified.len(),
                    r.missing.len()
                );
            }
            Err(_) => {
                self.fim_clean = false;
                self.fim_status = String::from("Baseline not initialized");
            }
        }
    }

    pub fn handle_click(&mut self, rx: i32, ry: i32, w: i32, h: i32) {
        // Tabs row (y: 8..34)
        if (8..=36).contains(&ry) {
            let tw = 118;
            let idx = (rx - 14) / (tw + 8);
            match idx {
                0 => self.tab = SecurityTab::Overview,
                1 => self.tab = SecurityTab::Privacy,
                2 => self.tab = SecurityTab::Protection,
                _ => {}
            }
            return;
        }
        // Privacy toggle buttons (rows 0..2 at y = 52 + i*38)
        if self.tab == SecurityTab::Privacy && rx >= w - 134 && rx <= w - 20 {
            for (i, sensor) in ["mic", "camera", "location"].iter().enumerate() {
                let row_y = 52 + i as i32 * 38;
                if ry >= row_y && ry <= row_y + 30 {
                    let cur = match *sensor {
                        "mic" => self.privacy.mic_policy_blocked,
                        "camera" => self.privacy.camera_policy_blocked,
                        _ => self.privacy.location_policy_blocked,
                    };
                    let _ = privacy::set_privacy_policy(
                        Path::new(privacy::DEFAULT_PRIVACY_CONFIG),
                        sensor,
                        !cur,
                    );
                    self.status_msg = format!(
                        "Policy set: {sensor} = {}",
                        if !cur { "blocked" } else { "allowed" }
                    );
                    self.refresh();
                    return;
                }
            }
        }
        // Protection tab: "Run FIM Check" button
        if self.tab == SecurityTab::Protection && ry >= h - 78 && ry <= h - 46 && rx >= 14 && rx <= 190 {
            self.refresh();
            self.status_msg = format!("FIM: {}", self.fim_status);
        }
    }

    pub fn render(&self, cv: &mut Canvas, theme: &Theme, x: i32, y: i32, w: i32, h: i32, op: f32) {
        let a = |base: u8| ((base as f32) * op) as u8;

        // Top tabs: Overview | Privacy | Protection
        let tabs = [
            (SecurityTab::Overview, "Overview"),
            (SecurityTab::Privacy, "Privacy"),
            (SecurityTab::Protection, "Protection"),
        ];
        let tw = 118;
        for (i, (kind, label)) in tabs.iter().enumerate() {
            let tx = x + 14 + i as i32 * (tw + 8);
            let active = self.tab == *kind;
            cv.fill_rounded_rect_aa(
                tx,
                y + 8,
                tw,
                26,
                13.0,
                if active { theme.accent } else { theme.card_bg },
                a(if active { 225 } else { 190 }),
            );
            cv.stroke_rounded_rect_aa(
                tx,
                y + 8,
                tw,
                26,
                13.0,
                1.0,
                if active { theme.focus_ring } else { theme.card_border },
                a(140),
            );
            cv.draw_text_centered(
                FontId::Small,
                tx + tw / 2,
                y + 14,
                label,
                if active { 0xffffff } else { theme.text },
            );
        }

        match self.tab {
            SecurityTab::Overview => {
                let mut ry = y + 48;
                let cards = [
                    ("Authentication", "yescrypt ($y$) + lockout (3 tries)", self.shadow_ok),
                    ("Service Accounts", &format!("{} active daemon(s) (non-root xenosvc)", self.privacy.active_daemons), self.privacy.active_daemons >= 3),
                    ("File Integrity", &self.fim_status, self.fim_clean),
                    ("Security Updates", &format!("{} package update(s) pending", self.updates_count), self.updates_count == 0),
                ];
                for (k, v, good) in cards {
                    cv.fill_rounded_rect_aa(x + 14, ry, w - 28, 34, 10.0, theme.card_bg, a(195));
                    cv.stroke_rounded_rect_aa(x + 14, ry, w - 28, 34, 10.0, 1.0, theme.card_border, a(140));
                    cv.draw_text(FontId::Bold, x + 26, ry + 9, k, theme.text);
                    cv.draw_text(FontId::Small, x + 174, ry + 10, v, if good { theme.success } else { theme.warning });
                    ry += 40;
                }
                ry += 4;
                cv.draw_text(FontId::Bold, x + 18, ry, "Security Monitor (xeno-secmon)", theme.text_muted);
                ry += 20;
                for line in self.secmon_lines.iter().take(4) {
                    if ry + 20 > y + h - 42 {
                        break;
                    }
                    cv.fill_rounded_rect_aa(x + 14, ry, w - 28, 20, 6.0, theme.card_bg, a(185));
                    cv.draw_text(FontId::Mono, x + 22, ry + 3, line, theme.success);
                    ry += 24;
                }
            }
            SecurityTab::Privacy => {
                let sensors = [
                    ("Microphone", self.privacy.mic_label(), self.privacy.mic_policy_blocked),
                    ("Camera", self.privacy.camera_label(), self.privacy.camera_policy_blocked),
                    ("Location", self.privacy.location_label().to_string(), self.privacy.location_policy_blocked),
                ];
                for (i, (label, state, blocked)) in sensors.iter().enumerate() {
                    let ry = y + 52 + i as i32 * 38;
                    cv.fill_rounded_rect_aa(x + 14, ry, w - 28, 32, 10.0, theme.card_bg, a(195));
                    cv.stroke_rounded_rect_aa(x + 14, ry, w - 28, 32, 10.0, 1.0, theme.card_border, a(140));
                    cv.draw_text(FontId::Bold, x + 26, ry + 8, label, theme.text);
                    cv.draw_text(FontId::Small, x + 132, ry + 9, state, theme.text_muted);
                    let btn_col = if *blocked { 0x7f1d1d } else { 0x334155 };
                    cv.fill_rounded_rect_aa(x + w - 134, ry + 4, 114, 24, 8.0, btn_col, a(230));
                    cv.draw_text_centered(
                        FontId::Small,
                        x + w - 77,
                        ry + 9,
                        if *blocked { "Policy: Blocked" } else { "Policy: Allow" },
                        0xf8fafc,
                    );
                }
                let mut ry = y + 174;
                cv.draw_text(
                    FontId::Small,
                    x + 18,
                    ry,
                    &format!(
                        "Network sockets: TCP listen={}  UDP={}  •  Autostart apps: {}",
                        self.privacy.listening_tcp,
                        self.privacy.listening_udp,
                        self.privacy.autostart_apps.len()
                    ),
                    theme.text_muted,
                );
                ry += 22;
                cv.draw_text(FontId::Bold, x + 18, ry, "Application Permissions (/etc/xeno/apps/permissions.conf)", theme.text);
                ry += 20;
                for (app, p) in self.privacy.app_permissions.iter().take(4) {
                    if ry + 22 > y + h - 42 {
                        break;
                    }
                    cv.fill_rounded_rect_aa(x + 14, ry, w - 28, 22, 6.0, theme.card_bg, a(185));
                    cv.draw_text(FontId::Mono, x + 24, ry + 4, &format!("{:<18} {p}", app), theme.text);
                    ry += 26;
                }
            }
            SecurityTab::Protection => {
                let mut ry = y + 48;
                cv.draw_text(
                    FontId::Small,
                    x + 18,
                    ry,
                    &format!(
                        "Firewall nft_bin={}  ipt_tables={}  policy_staged={}",
                        self.fw_status.0, self.fw_status.1, self.fw_status.2
                    ),
                    theme.text_muted,
                );
                ry += 22;
                for (k, v) in self.kernel_flags.iter().take(6) {
                    if ry + 24 > y + h - 84 {
                        break;
                    }
                    cv.fill_rounded_rect_aa(x + 14, ry, w - 28, 24, 7.0, theme.card_bg, a(190));
                    cv.draw_text(FontId::Small, x + 24, ry + 5, k, theme.text);
                    cv.draw_text(
                        FontId::Mono,
                        x + w - 160,
                        ry + 5,
                        v,
                        if v.contains("enabled") || v == "present" || v == "1" || v == "2" {
                            theme.success
                        } else {
                            theme.warning
                        },
                    );
                    ry += 28;
                }
                cv.fill_rounded_rect_aa(x + 14, y + h - 78, 176, 30, 10.0, theme.accent, a(230));
                cv.draw_text_centered(FontId::Bold, x + 102, y + h - 71, "Run FIM Check", 0xffffff);
                cv.draw_text(FontId::Small, x + 206, y + h - 70, &self.fim_status, if self.fim_clean { theme.success } else { theme.warning });
            }
        }

        // Footer bar
        cv.fill_rounded_rect_aa(x + 14, y + h - 36, w - 28, 28, 8.0, theme.card_bg, a(210));
        cv.stroke_rounded_rect_aa(x + 14, y + h - 36, w - 28, 28, 8.0, 1.0, theme.card_border, a(125));
        cv.draw_text(FontId::Small, x + 24, y + h - 29, &format!("{}   •   LUKS2 & SELinux docs staged", self.status_msg), theme.text_muted);
    }
}
