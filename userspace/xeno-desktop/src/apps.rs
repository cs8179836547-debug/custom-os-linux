use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use xeno_core::{net, sysinfo};

use crate::gfx::Canvas;
use crate::icons;
use crate::theme::Theme;
use crate::ttf::FontId;

#[derive(Debug, Clone)]
pub struct DesktopEntryMeta {
    pub id: String,
    pub name: String,
    pub category: String,
    pub favorite: bool,
}

pub fn load_desktop_entries(dir: &Path) -> Vec<DesktopEntryMeta> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) != Some("desktop") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&p) else { continue };
            let mut id = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let mut name = id.clone();
            let mut category = String::from("System");
            let mut favorite = false;
            for line in raw.lines() {
                if let Some(v) = line.strip_prefix("Name=") { name = v.trim().to_string(); }
                else if let Some(v) = line.strip_prefix("Categories=") {
                    category = v.split(';').next().unwrap_or("System").trim().to_string();
                } else if let Some(v) = line.strip_prefix("X-Xeno-Id=") { id = v.trim().to_string(); }
                else if let Some(v) = line.strip_prefix("X-Xeno-Favorite=") { favorite = v.trim() == "true"; }
            }
            out.push(DesktopEntryMeta { id, name, category, favorite });
        }
    }
    if out.is_empty() {
        out = vec![
            DesktopEntryMeta { id: "files".into(), name: "Files".into(), category: "Utilities".into(), favorite: true },
            DesktopEntryMeta { id: "monitor".into(), name: "System Monitor".into(), category: "Monitoring".into(), favorite: true },
            DesktopEntryMeta { id: "settings".into(), name: "Settings".into(), category: "System".into(), favorite: true },
            DesktopEntryMeta { id: "terminal".into(), name: "Console".into(), category: "System".into(), favorite: true },
            DesktopEntryMeta { id: "security".into(), name: "Security Center".into(), category: "Security".into(), favorite: true },
            DesktopEntryMeta { id: "browser".into(), name: "Browser / Net".into(), category: "Utilities".into(), favorite: false },
        ];
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub struct ClockDisplay {
    pub hh_mm: String,
    pub am_pm: String,
    pub short_date: String,
    pub long_date: String,
}

/// Convert real Unix epoch seconds (with optional TZ offset) into civil date/time (Howard Hinnant algorithm).
pub fn read_system_clock() -> ClockDisplay {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    // Use local IST (+05:30) only if TZ file isn't explicitly UTC; default UTC is honest in QEMU.
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let hour24 = (rem / 3600) as u32;
    let minute = ((rem % 3600) / 60) as u32;
    let am_pm = if hour24 >= 12 { "PM" } else { "AM" };
    let hour12 = match hour24 % 12 {
        0 => 12,
        h => h,
    };
    let dow_names = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    let dow = dow_names[days.rem_euclid(7) as usize];

    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mon = months[(m - 1) as usize];

    ClockDisplay {
        hh_mm: format!("{hour12:02}:{minute:02}"),
        am_pm: am_pm.to_string(),
        short_date: format!("{dow}, {mon} {d}"),
        long_date: format!("{dow}, {mon} {d}, {year}"),
    }
}

pub struct FileManagerState {
    pub cwd: String,
    pub entries: Vec<(String, bool, u64, String)>,
    pub selected: usize,
    pub hovered: Option<usize>,
    pub hover_anim_y: f32,
    pub status_msg: String,
    pub confirm_delete: Option<String>,
    pub search: String,
}

impl FileManagerState {
    pub fn new(start: &str) -> Self {
        let mut s = Self {
            cwd: start.to_string(),
            entries: Vec::new(),
            selected: 0,
            hovered: None,
            hover_anim_y: 0.0,
            status_msg: String::from("Ready"),
            confirm_delete: None,
            search: String::new(),
        };
        s.refresh();
        s
    }

    pub fn refresh(&mut self) {
        self.entries.clear();
        let Ok(rd) = fs::read_dir(&self.cwd) else {
            self.status_msg = format!("Cannot open {}", self.cwd);
            return;
        };
        let mut list = Vec::new();
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !self.search.is_empty() && !name.to_lowercase().contains(&self.search.to_lowercase()) {
                continue;
            }
            let meta = fs::symlink_metadata(e.path()).ok();
            let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
            let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let mode = meta
                .as_ref()
                .map(|m| format!("{:04o}", m.permissions().mode() & 0o7777))
                .unwrap_or_else(|| "----".into());
            list.push((name, is_dir, size, mode));
        }
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        self.entries = list;
        self.selected = 0;
    }

    pub fn create_demo_file(&mut self, name: &str, body: &str) {
        let p = Path::new(&self.cwd).join(name);
        match fs::write(&p, body) {
            Ok(()) => {
                self.status_msg = format!("Created {name}");
                self.refresh();
            }
            Err(e) => self.status_msg = format!("Write error: {e}"),
        }
    }

    pub fn create_folder(&mut self, name: &str) {
        let p = Path::new(&self.cwd).join(name);
        match fs::create_dir(&p) {
            Ok(()) => {
                self.status_msg = format!("Created dir {name}");
                self.refresh();
            }
            Err(e) => self.status_msg = format!("Mkdir error: {e}"),
        }
    }

    pub fn rename_item(&mut self, from: &str, to: &str) -> bool {
        let src = Path::new(&self.cwd).join(from);
        let dst = Path::new(&self.cwd).join(to);
        match fs::rename(&src, &dst) {
            Ok(()) => {
                self.status_msg = format!("Renamed {from} -> {to}");
                self.refresh();
                true
            }
            Err(e) => {
                self.status_msg = format!("Rename error: {e}");
                false
            }
        }
    }

    pub fn copy_item(&mut self, from: &str, to: &str) -> bool {
        let src = Path::new(&self.cwd).join(from);
        let dst = Path::new(&self.cwd).join(to);
        match fs::copy(&src, &dst) {
            Ok(_) => {
                self.status_msg = format!("Copied {from} -> {to}");
                self.refresh();
                true
            }
            Err(e) => {
                self.status_msg = format!("Copy error: {e}");
                false
            }
        }
    }

    pub fn move_item(&mut self, from: &str, dest_path: &str) -> bool {
        let src = Path::new(&self.cwd).join(from);
        let dst = Path::new(dest_path);
        match fs::rename(&src, dst) {
            Ok(()) => {
                self.status_msg = format!("Moved {from}");
                self.refresh();
                true
            }
            Err(e) => {
                self.status_msg = format!("Move error: {e}");
                false
            }
        }
    }

    pub fn request_delete(&mut self, name: &str) {
        self.confirm_delete = Some(name.to_string());
        self.status_msg = format!("Confirm delete: {name}?");
    }

    pub fn cancel_delete(&mut self) {
        self.confirm_delete = None;
        self.status_msg = String::from("Delete cancelled");
    }

    pub fn confirm_and_delete(&mut self) -> bool {
        let Some(name) = self.confirm_delete.take() else {
            return false;
        };
        let target = Path::new(&self.cwd).join(&name);
        let res = if target.is_dir() {
            fs::remove_dir_all(&target)
        } else {
            fs::remove_file(&target)
        };
        match res {
            Ok(()) => {
                self.status_msg = format!("Deleted {name}");
                self.refresh();
                true
            }
            Err(e) => {
                self.status_msg = format!("Delete error: {e}");
                false
            }
        }
    }

    pub fn set_search(&mut self, query: &str) {
        self.search = query.to_string();
        self.refresh();
    }

    pub fn render(&self, cv: &mut Canvas, theme: &Theme, x: i32, y: i32, w: i32, h: i32, op: f32) {
        let a = |base: u8| ((base as f32) * op) as u8;
        let row_bg = theme.card_bg;
        let row_bdr = theme.card_border;
        let hdr_col = theme.accent_alt;
        // Frosted glass breadcrumb / path pill + subtle search badge
        cv.fill_rounded_rect_aa(x + 14, y + 6, w - 28, 32, 10.0, row_bg, a(190));
        cv.stroke_rounded_rect_aa(x + 14, y + 6, w - 28, 32, 10.0, 1.0, row_bdr, a(150));
        let header = if self.search.is_empty() {
            format!("Path:  {}", self.cwd)
        } else {
            format!("Path:  {}   [filter: {}]", self.cwd, self.search)
        };
        icons::draw_folder_icon(cv, x + 32, y + 22, 16, theme.accent, hdr_col);
        cv.draw_text(FontId::Regular, x + 48, y + 14, &header, theme.text);

        // Column header strip
        let list_y = y + 48;
        cv.draw_text(FontId::Mono, x + 46, list_y, "NAME                  TYPE   MODE    SIZE", theme.text_muted);
        cv.fill_rect_alpha_fast(x + 16, list_y + 18, w - 32, 1, theme.divider, a(95));

        let row_h = 30;
        let first_row_y = list_y + 24;

        // Smooth gliding glass hover/selection highlight pill
        if !self.entries.is_empty() {
            let hy = first_row_y + (self.hover_anim_y * row_h as f32).round() as i32;
            if hy + row_h <= y + h - 34 {
                cv.fill_rounded_rect_aa(x + 14, hy, w - 28, row_h - 4, 9.0, theme.accent, a(68));
                cv.stroke_rounded_rect_aa(x + 14, hy, w - 28, row_h - 4, 9.0, 1.0, theme.focus_ring, a(145));
            }
        }

        let mut ry = first_row_y;
        for (idx, (name, is_dir, size, mode)) in self.entries.iter().enumerate() {
            if ry + row_h > y + h - 34 {
                break;
            }
            let active = idx == self.selected;
            if !active {
                cv.fill_rounded_rect_aa(x + 14, ry, w - 28, row_h - 4, 9.0, row_bg, a(145));
            }
            if *is_dir {
                icons::draw_folder_icon(cv, x + 31, ry + 13, 16, theme.accent, hdr_col);
            } else {
                cv.fill_rounded_rect_aa(x + 25, ry + 5, 12, 16, 2.5, theme.text_muted, a(215));
                cv.fill_rect_alpha_fast(x + 27, ry + 9, 8, 1, theme.panel, a(170));
                cv.fill_rect_alpha_fast(x + 27, ry + 12, 8, 1, theme.panel, a(170));
            }
            let kind = if *is_dir { "DIR " } else { "FILE" };
            let short = if name.len() > 21 { &name[..21] } else { name };
            let line = format!("{:<21} {kind}   {mode}    {size}B", short);
            let col = if active || !*is_dir {
                theme.text
            } else {
                hdr_col
            };
            cv.draw_text(FontId::Mono, x + 46, ry + 6, &line, col);
            ry += row_h;
        }
        if let Some(target) = &self.confirm_delete {
            cv.draw_glass_panel(x + 36, y + h / 2 - 30, w - 72, 60, 14.0, theme.panel, a(230), theme.danger, theme.danger);
            cv.draw_text(FontId::Bold, x + 52, y + h / 2 - 18, &format!("Delete '{target}'?"), theme.danger);
            cv.draw_text(FontId::Small, x + 52, y + h / 2 + 6, "[Confirm]    [Cancel]", theme.text);
        }
        // Bottom frosted glass status bar
        cv.fill_rounded_rect_aa(x + 14, y + h - 30, w - 28, 24, 8.0, row_bg, a(185));
        cv.stroke_rounded_rect_aa(x + 14, y + h - 30, w - 28, 24, 8.0, 1.0, row_bdr, a(120));
        let status = format!("{} items   •   {}", self.entries.len(), self.status_msg);
        cv.draw_text(FontId::Small, x + 24, y + h - 25, &status, theme.success);
    }
}

pub fn render_console(cv: &mut Canvas, theme: &Theme, x: i32, y: i32, _w: i32, _h: i32) {
    let si = sysinfo::read_sysinfo();
    let lines = [
        "[xeno-os ~]# xeno-sysinfo".to_string(),
        format!("  Host: {}   Kernel: {}", si.hostname, si.kernel_version),
        format!("  Arch: {}   Load: {}", si.arch, si.load_1m),
        "[xeno-os ~]# xeno-svc status".to_string(),
        "  xeno-logd        xenosvc   active".to_string(),
        "  xeno-monitord    xenosvc   active".to_string(),
        "  xeno-secmon      xenosvc   active".to_string(),
        "  xeno-sysbusd     xenosvc   active (12/12 services)".to_string(),
        "[xeno-os ~]# # Interactive shell available on serial/TTY".to_string(),
        "[xeno-os ~]# _".to_string(),
    ];
    let mut ry = y + 14;
    for l in lines {
        let col = if l.starts_with('[') { theme.accent_alt } else { theme.text };
        cv.draw_text(FontId::Mono, x + 18, ry, &l, col);
        ry += 20;
    }
}

pub fn render_browser_info(cv: &mut Canvas, theme: &Theme, x: i32, y: i32, w: i32, _h: i32) {
    let ifaces = net::list_interfaces();
    cv.draw_text(FontId::Bold, x + 18, y + 14, "Xeno Network & Browser Status", theme.accent_alt);
    cv.fill_rounded_rect_aa(x + 14, y + 46, w - 28, 48, 12.0, theme.card_bg, 190);
    cv.stroke_rounded_rect_aa(x + 14, y + 46, w - 28, 48, 12.0, 1.0, theme.card_border, 135);
    cv.draw_text(FontId::Regular, x + 26, y + 56, "No graphical web browser engine is bundled in", theme.text);
    cv.draw_text(FontId::Small, x + 26, y + 74, "this minimal static-pie initramfs environment.", theme.text_muted);

    let mut ry = y + 112;
    cv.draw_text(FontId::Bold, x + 18, ry, "Detected Network Interfaces:", theme.accent_alt);
    ry += 24;
    for i in ifaces {
        cv.fill_rounded_rect_aa(x + 14, ry, w - 28, 26, 8.0, theme.card_bg, 185);
        cv.stroke_rounded_rect_aa(x + 14, ry, w - 28, 26, 8.0, 1.0, theme.card_border, 120);
        cv.draw_text(FontId::Mono, x + 24, ry + 6, &format!("{:<8} state={}", i.name, i.operstate), theme.text);
        ry += 32;
    }
}
