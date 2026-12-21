use std::path::Path;

use xeno_core::net;
use xeno_installer::{
    BootCheck, DiskInfo, RequirementsCheck, list_disks, repair_plan_lines,
};

use crate::gfx::Canvas;
use crate::theme::Theme;
use crate::ttf::FontId;

pub const INSTALLER_STEPS: [&str; 11] = [
    "Welcome to XENO OS",
    "Language Selection",
    "Keyboard Layout",
    "Network Configuration",
    "Installation Requirements",
    "Disk Selection",
    "Partition Configuration",
    "User Account Creation",
    "Installation Progress",
    "Installation Completed",
    "Restart into XENO OS",
];

pub struct InstallerState {
    pub recovery_mode: bool,
    pub step: usize, // 0..11
    pub language_idx: usize,
    pub keymap_idx: usize,
    pub selected_disk: usize,
    pub create_home: bool,
    pub reqs: RequirementsCheck,
    pub disks: Vec<DiskInfo>,
    pub boot_check: BootCheck,
}

impl InstallerState {
    pub fn new() -> Self {
        Self {
            recovery_mode: false,
            step: 0,
            language_idx: 0,
            keymap_idx: 0,
            selected_disk: 0,
            create_home: false,
            reqs: RequirementsCheck::probe(),
            disks: list_disks(),
            boot_check: BootCheck::probe(Path::new("/")),
        }
    }

    pub fn refresh(&mut self) {
        self.reqs = RequirementsCheck::probe();
        self.disks = list_disks();
        self.boot_check = BootCheck::probe(Path::new("/"));
        if self.selected_disk >= self.disks.len() {
            self.selected_disk = 0;
        }
    }

    pub fn next_step(&mut self) {
        if self.step + 1 < INSTALLER_STEPS.len() {
            self.step += 1;
        }
    }

    pub fn prev_step(&mut self) {
        if self.step > 0 {
            self.step -= 1;
        }
    }

    pub fn handle_click(&mut self, rx: i32, ry: i32, w: i32, h: i32) {
        // Top mode switch: Installer | Recovery
        if (6..=32).contains(&ry) {
            if (14..=164).contains(&rx) {
                self.recovery_mode = false;
                return;
            }
            if (172..=342).contains(&rx) {
                self.refresh();
                self.recovery_mode = true;
                return;
            }
        }
        if self.recovery_mode {
            return;
        }
        // Bottom Back / Next buttons
        if ry >= h - 46 && ry <= h - 14 {
            if rx >= 16 && rx <= 136 {
                self.prev_step();
            } else if rx >= w - 136 && rx <= w - 16 {
                self.next_step();
            }
        }
    }

    pub fn render(&self, cv: &mut Canvas, theme: &Theme, x: i32, y: i32, w: i32, h: i32, op: f32) {
        let a = |base: u8| ((base as f32) * op) as u8;

        // Top tabs: Installer Wizard | XENO Recovery
        for (i, (rec, label, tw)) in [
            (false, "XENO Installer", 150),
            (true, "XENO Recovery", 160),
        ]
        .iter()
        .enumerate()
        {
            let tx = x + 14 + if i == 0 { 0 } else { 158 };
            let active = self.recovery_mode == *rec;
            cv.fill_rounded_rect_aa(tx, y + 6, *tw, 26, 13.0, if active { theme.accent } else { theme.card_bg }, a(if active { 225 } else { 190 }));
            cv.stroke_rounded_rect_aa(tx, y + 6, *tw, 26, 13.0, 1.0, if active { theme.focus_ring } else { theme.card_border }, a(140));
            cv.draw_text_centered(FontId::Small, tx + *tw / 2, y + 12, label, if active { 0xffffff } else { theme.text });
        }

        if self.recovery_mode {
            let mut ry = y + 48;
            cv.draw_text(FontId::Heading, x + 20, ry, "XENO Recovery Environment", theme.text);
            ry += 28;
            let status_rows = [
                ("Kernel Image", if self.boot_check.kernel_present { "Present" } else { "Not in live root (on ISO /boot)" }),
                ("Initramfs", if self.boot_check.initrd_present { "Present" } else { "Not in live root (on ISO /boot)" }),
                ("GRUB Config", if self.boot_check.grub_cfg_present { "Present" } else { "On boot media" }),
                ("UEFI Runtime", if self.boot_check.efi_runtime { "Active (/sys/firmware/efi)" } else { "Legacy BIOS" }),
                ("Media SHA-256", match self.reqs.media_checksum_ok {
                    Some(true) => "Verified",
                    Some(false) => "Checksum mismatch!",
                    None => "No manifest",
                }),
            ];
            for (k, v) in status_rows {
                cv.fill_rounded_rect_aa(x + 16, ry, w - 32, 24, 7.0, theme.card_bg, a(195));
                cv.draw_text(FontId::Bold, x + 26, ry + 5, k, theme.accent_alt);
                cv.draw_text(FontId::Small, x + 178, ry + 5, v, theme.text);
                ry += 28;
            }
            ry += 6;
            cv.draw_text(FontId::Bold, x + 20, ry, "Safe Bootloader & Config Repair Steps", theme.text);
            ry += 20;
            for line in repair_plan_lines() {
                if ry + 18 > y + h - 20 {
                    break;
                }
                let s = if line.len() > 74 { &line[..74] } else { line };
                cv.draw_text(FontId::Small, x + 22, ry, s, theme.text_muted);
                ry += 18;
            }
            return;
        }

        // Installer Step Header & Progress Bar
        let title = INSTALLER_STEPS[self.step];
        cv.draw_text(FontId::Heading, x + 20, y + 46, title, theme.text);
        cv.draw_text(
            FontId::Small,
            x + w - 96,
            y + 52,
            &format!("Step {}/{}", self.step + 1, INSTALLER_STEPS.len()),
            theme.text_muted,
        );
        cv.fill_rounded_rect_aa(x + 20, y + 76, w - 40, 4, 2.0, theme.divider, a(200));
        let prog_w = ((w - 40) as f32 * ((self.step + 1) as f32 / INSTALLER_STEPS.len() as f32)) as i32;
        cv.fill_rounded_rect_aa(x + 20, y + 76, prog_w, 4, 2.0, theme.accent, a(245));

        let by = y + 92;
        let bh = h - 148;
        cv.fill_rounded_rect_aa(x + 20, by, w - 40, bh, 14.0, theme.card_bg, a(205));
        cv.stroke_rounded_rect_aa(x + 20, by, w - 40, bh, 14.0, 1.0, theme.card_border, a(140));

        match self.step {
            0 => {
                cv.draw_text(FontId::Heading, x + 38, by + 26, "Install XENO OS Safely", theme.text);
                cv.draw_text(FontId::Small, x + 38, by + 58, "Clean, minimal Linux + Rust desktop with verified recovery.", theme.text_muted);
                cv.draw_text(FontId::Small, x + 38, by + 82, "Safety: No disk is formatted without explicit confirmation.", theme.success);
                cv.draw_text(FontId::Small, x + 38, by + 104, "Use Back / Next (or I / R) to explore setup & recovery.", theme.accent_alt);
                cv.draw_text(
                    FontId::Small,
                    x + 38,
                    by + 128,
                    &format!("Detected {} block device(s)  •  UEFI: {}", self.disks.len(), self.reqs.uefi_boot),
                    theme.text,
                );
            }
            1 => {
                for (i, lang) in ["English (US)", "English (UK)", "Hindi (IN)", "Tamil (IN)", "Telugu (IN)"].iter().enumerate() {
                    let act = i == self.language_idx;
                    let ry = by + 18 + i as i32 * 30;
                    cv.fill_rounded_rect_aa(x + 34, ry, w - 68, 25, 8.0, if act { theme.titlebar_tint } else { theme.panel }, a(210));
                    cv.draw_text(FontId::Small, x + 46, ry + 5, lang, if act { theme.text } else { theme.text_muted });
                }
            }
            2 => {
                for (i, km) in ["us — US English (QWERTY)", "gb — UK English", "in — India (English/Indic)"].iter().enumerate() {
                    let act = i == self.keymap_idx;
                    let ry = by + 24 + i as i32 * 34;
                    cv.fill_rounded_rect_aa(x + 34, ry, w - 68, 28, 8.0, if act { theme.titlebar_tint } else { theme.panel }, a(210));
                    cv.draw_text(FontId::Small, x + 46, ry + 7, km, if act { theme.text } else { theme.text_muted });
                }
            }
            3 => {
                let ifaces = net::list_interfaces();
                cv.draw_text(FontId::Bold, x + 38, by + 22, "Detected Network Interfaces", theme.text);
                for (i, inf) in ifaces.iter().take(5).enumerate() {
                    cv.draw_text(FontId::Mono, x + 38, by + 50 + i as i32 * 22, &format!("{:<10} state={}", inf.name, inf.operstate), theme.text_muted);
                }
                cv.draw_text(FontId::Small, x + 38, by + bh - 34, "Offline installation supported via local verified media.", theme.success);
            }
            4 => {
                let rows = [
                    ("Architecture", if self.reqs.is_x86_64 { "x86_64 (OK)" } else { "Unsupported" }),
                    ("Firmware", if self.reqs.uefi_boot { "UEFI active" } else { "Legacy BIOS" }),
                    ("RAM (>= 1024 MiB)", if self.reqs.mem_ok { "OK" } else { "Low RAM" }),
                    ("ext4 / vfat tools", if self.reqs.has_mkfs_ext4 && self.reqs.has_mkfs_vfat { "Available" } else { "Host/full media only" }),
                    ("btrfs / LUKS2", if self.reqs.has_mkfs_btrfs && self.reqs.has_cryptsetup { "Available" } else { "Not bundled in live initramfs" }),
                ];
                for (i, (k, v)) in rows.iter().enumerate() {
                    let ry = by + 20 + i as i32 * 28;
                    cv.draw_text(FontId::Bold, x + 38, ry, k, theme.accent_alt);
                    cv.draw_text(FontId::Small, x + 220, ry + 1, v, theme.text);
                }
            }
            5 => {
                cv.draw_text(FontId::Bold, x + 38, by + 18, "Detected Storage Devices (Read-Only Scan)", theme.text);
                for (i, d) in self.disks.iter().take(4).enumerate() {
                    let ry = by + 46 + i as i32 * 30;
                    let col = if d.hosts_root { theme.danger } else if d.kind == "Optical" { theme.text_muted } else { theme.success };
                    let tag = if d.hosts_root { "PROTECTED (/)" } else if d.kind == "Optical" { "READ-ONLY MEDIA" } else { "DISPOSABLE/TARGET" };
                    cv.fill_rounded_rect_aa(x + 34, ry, w - 68, 25, 7.0, theme.panel, a(205));
                    cv.draw_text(FontId::Mono, x + 44, ry + 5, &format!("{:<6} {:<8} {:>6} MiB  {}", d.name, d.kind, d.size_mib, tag), col);
                }
                cv.draw_text(FontId::Small, x + 38, by + bh - 28, "Warning: Formatting requires exact token ERASE-<disk>.", theme.warning);
            }
            6 => {
                cv.draw_text(FontId::Bold, x + 38, by + 22, "Automatic GPT Partition Plan", theme.text);
                cv.draw_text(FontId::Mono, x + 38, by + 54, "1. /boot/efi   vfat   512 MiB   (GPT EF00 ESP)", theme.text);
                cv.draw_text(FontId::Mono, x + 38, by + 78, &format!("2. /           ext4   remaining (home_part={})", self.create_home), theme.text);
                cv.draw_text(FontId::Small, x + 38, by + 114, "Optional LUKS2 encryption requires cryptsetup + CONFIG_DM_CRYPT.", theme.text_muted);
                cv.draw_text(FontId::Small, x + 38, by + 134, "Existing OS EFI folders are detected & preserved (dual-boot safe).", theme.success);
            }
            7 => {
                cv.draw_text(FontId::Bold, x + 38, by + 24, "Administrator Account Setup", theme.text);
                cv.draw_text(FontId::Small, x + 38, by + 56, "Username: xeno   •   Hostname: xeno-pc   •   Admin: Yes (wheel)", theme.text);
                cv.draw_text(FontId::Small, x + 38, by + 82, "Passwords are hashed via libxcrypt yescrypt ($y$), mode 0600.", theme.success);
                cv.draw_text(FontId::Small, x + 38, by + 104, "Plain-text passwords are NEVER written to disk or logs.", theme.text_muted);
            }
            8 => {
                cv.draw_text(FontId::Bold, x + 38, by + 24, "Staged Installation Engine", theme.text);
                for (i, s) in [
                    "[1] Validate requirements & disk safety guard",
                    "[2] Write os-release, hostname, locale.conf, fstab",
                    "[3] Create user account + hashed shadow.db (0600)",
                    "[4] Write GRUB config preserving Recovery entry",
                    "[5] Save config backup & log to installer.log",
                ]
                .iter()
                .enumerate()
                {
                    cv.draw_text(FontId::Small, x + 38, by + 54 + i as i32 * 22, s, theme.text);
                }
            }
            9 => {
                cv.draw_text(FontId::Heading, x + 38, by + 32, "Installation Ready / Complete", theme.success);
                cv.draw_text(FontId::Small, x + 38, by + 68, "Logs saved to /var/log/xeno/installer.log", theme.text_muted);
                cv.draw_text(FontId::Small, x + 38, by + 92, "Recovery backup stored at /var/lib/xeno-installer/xeno.conf.bak", theme.text_muted);
            }
            _ => {
                cv.draw_text(FontId::Heading, x + 38, by + 32, "Restart into XENO OS", theme.text);
                cv.draw_text(FontId::Small, x + 38, by + 68, "Remove installation media before booting your installed drive.", theme.text_muted);
                cv.draw_text(FontId::Small, x + 38, by + 92, "Live demo mode: host OS and physical disks remain untouched.", theme.success);
            }
        }

        // Bottom Back / Next buttons
        let fy = y + h - 44;
        cv.fill_rounded_rect_aa(x + 20, fy, 116, 30, 10.0, theme.card_bg, a(210));
        cv.stroke_rounded_rect_aa(x + 20, fy, 116, 30, 10.0, 1.0, theme.card_border, a(135));
        cv.draw_text_centered(FontId::Bold, x + 78, fy + 7, "Back", if self.step > 0 { theme.text } else { theme.text_muted });

        let nxt = if self.step + 1 == INSTALLER_STEPS.len() { "Finish" } else { "Next" };
        cv.fill_rounded_rect_aa(x + w - 136, fy, 116, 30, 10.0, theme.accent, a(235));
        cv.draw_text_centered(FontId::Bold, x + w - 78, fy + 7, nxt, 0xffffff);
    }
}
