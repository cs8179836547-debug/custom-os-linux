use std::path::Path;

use xeno_core::sysinfo;

use crate::appcenter::AppCenterState;
use crate::apps::{
    DesktopEntryMeta, FileManagerState, load_desktop_entries, read_system_clock,
    render_browser_info, render_console,
};
use crate::gfx::Canvas;
use crate::hw_compat_ui::{HardwareCompatState, SettingsTab};
use crate::icons;
use crate::installer_ui::InstallerState;
use crate::notifications::{NotifKind, NotificationCenter};
use crate::perf_ui::PerfDashboardState;
use crate::phase7_ui;
use crate::security_ui::SecurityCenterState;
use crate::theme::{AccessibilityConfig, Theme, ThemeKind, WallpaperKind};
use crate::ttf::{self, FontId};
use xeno_hal::{Capability, HardwareSnapshot, display as hal_display, power as hal_power};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppKind {
    Files,
    Monitor,
    Settings,
    Console,
    Security,
    Browser,
    AppCenter,
    Installer,
}

impl AppKind {
    pub fn title(self) -> &'static str {
        match self {
            AppKind::Files => "Files",
            AppKind::Monitor => "System Monitor",
            AppKind::Settings => "Settings",
            AppKind::Console => "Console",
            AppKind::Security => "Security Center",
            AppKind::Browser => "Browser / Net",
            AppKind::AppCenter => "XENO App Center",
            AppKind::Installer => "XENO Installer & Recovery",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "files" => Some(AppKind::Files),
            "monitor" => Some(AppKind::Monitor),
            "settings" => Some(AppKind::Settings),
            "terminal" | "console" => Some(AppKind::Console),
            "security" => Some(AppKind::Security),
            "browser" | "net" => Some(AppKind::Browser),
            "appcenter" | "store" | "apps" => Some(AppKind::AppCenter),
            "installer" | "install" | "recovery" => Some(AppKind::Installer),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Window {
    pub id: u32,
    pub app: AppKind,
    pub workspace: usize,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub minimized: bool,
    pub maximized: bool,
    pub open_anim: f32,
}

const DOCK_COUNT: usize = 10;
const DOCK_LABELS: [&str; DOCK_COUNT] = [
    "Workspaces",
    "xenoctl",
    "Files",
    "Browser",
    "Console",
    "Settings",
    "Monitor",
    "Security",
    "Sound",
    "App Center",
];

pub struct DesktopState {
    pub width: i32,
    pub height: i32,
    pub theme_idx: usize,
    pub wallpaper_idx: usize,
    pub a11y: AccessibilityConfig,
    pub workspace: usize,
    pub windows: Vec<Window>,
    pub next_id: u32,
    pub launcher_open: bool,
    pub launcher_category: String,
    pub launcher_anim: f32,
    pub quick_settings_open: bool,
    pub quick_anim: f32,
    pub locked: bool,
    pub lock_anim: f32,
    pub session_user: String,
    pub hal: HardwareSnapshot,
    pub bus_connected: bool,
    pub bus_services_ok: usize,
    pub power_modal_open: bool,
    pub exit_requested: bool,
    pub apps_meta: Vec<DesktopEntryMeta>,
    pub recent_apps: Vec<String>,
    pub file_mgr: FileManagerState,
    pub app_center: AppCenterState,
    pub security_ui: SecurityCenterState,
    pub perf_ui: PerfDashboardState,
    pub hw_compat: HardwareCompatState,
    pub installer_ui: InstallerState,
    pub notifs: NotificationCenter,
    pub cpu_hist: Vec<f32>,
    pub disp_info: String,
    pub mx: i32,
    pub my: i32,
    pub dock_target_idx: usize,
    pub dock_anim_idx: f32,
    pub active_sidebar: usize, // 0=Home, 1=Apps, 2=Files, 3=Browser, 4=Settings, 5=Power
    pub sidebar_anim_idx: f32,
    pub notif_anim: f32,
    pub dirty: bool,
    pub bg_cache: Vec<u32>,
    bg_cache_key: (usize, usize, usize, usize),
    dragging: Option<(u32, i32, i32)>,
    resizing: Option<(u32, i32, i32)>,
}

fn build_desktop_base_cache(width: usize, height: usize, theme: &Theme, wp: WallpaperKind) -> Vec<u32> {
    let mut cv = Canvas::new(width, height);
    cv.pixels = Canvas::build_wallpaper_buffer(width, height, theme, wp);
    let w = width as i32;
    let h = height as i32;

    // Centered XENO Hero Wordmark & Subtitle (unified monochrome for Hyper themes, gradient for Sapphire)
    let font = ttf::atlas();
    let hero_text = "XENO";
    let hero_w = font.measure(FontId::Hero, hero_text);
    let hero_x = (w - hero_w) / 2;
    let hero_y = (h as f32 * 0.415) as i32;
    if matches!(theme.kind, ThemeKind::HyperCharcoal | ThemeKind::HyperLight | ThemeKind::HighContrast) {
        font.draw(&mut cv, FontId::Hero, hero_x, hero_y, hero_text, theme.text, 255);
        font.draw_centered(&mut cv, FontId::Subtitle, w / 2, hero_y + 80, "OS", theme.text_muted, 225);
    } else {
        font.draw(&mut cv, FontId::Hero, hero_x, hero_y + 1, hero_text, 0x0284c7, 65);
        font.draw(&mut cv, FontId::Hero, hero_x, hero_y - 1, hero_text, 0x38bdf8, 45);
        font.draw_gradient(&mut cv, FontId::Hero, hero_x, hero_y, hero_text, 0xf8fafc, 0x38bdf8, 255);
        font.draw_centered(&mut cv, FontId::Subtitle, w / 2, hero_y + 80, "Dream  •  Create  •  Achieve", 0x93c5fd, 235);
    }

    // Top Translucent Glass Panel shell & unified `乂` logo mark
    cv.fill_rect_alpha_fast(0, 0, w, 40, theme.panel, if theme.is_light { 222 } else if theme.kind == ThemeKind::HighContrast { 255 } else { 196 });
    for x in 0..w {
        let frac = (x as f32 / w as f32 - 0.5).abs() * 2.0;
        let a = ((1.0 - frac.powi(2)) * 90.0 + 24.0) as u8;
        cv.blend_px(x, 40, theme.divider, a);
    }
    icons::draw_yi_brand_mark(&mut cv, 28, 20, 20, theme.text, theme.accent_alt);
    cv.draw_text(FontId::Bold, 46, 11, "XENO OS", theme.text);
    icons::draw_chevron_down(&mut cv, w - 24, 21, theme.text_muted);

    // Left Floating Glass Sidebar shell
    let sb_x = 14;
    let sb_y = 72;
    let sb_w = 78;
    let sb_h = (h - 170).min(560).max(320);
    cv.draw_glass_panel(sb_x, sb_y, sb_w, sb_h, 34.0, theme.glass_tint, theme.glass_alpha, theme.glass_border_top, theme.glass_border_bot);

    // Right Floating Glass Clock Card (weather placeholder only shown on legacy XenoSapphire theme)
    let cw_w = 236;
    let cw_h = if theme.kind == ThemeKind::XenoSapphire { 196 } else { 118 };
    let cw_x = w - cw_w - 18;
    let cw_y = 78;
    cv.draw_glass_panel(cw_x, cw_y, cw_w, cw_h, 22.0, theme.glass_tint, theme.glass_alpha, theme.glass_border_top, theme.glass_border_bot);
    if theme.kind == ThemeKind::XenoSapphire {
        cv.fill_rect_alpha_fast(cw_x + 24, cw_y + 102, cw_w - 48, 1, 0x60a5fa, 55);
        icons::draw_weather_sun_cloud(&mut cv, cw_x + 56, cw_y + 138);
        cv.draw_text(FontId::Heading, cw_x + 98, cw_y + 120, "28°C", 0xf8fafc);
        cv.draw_text(FontId::Small, cw_x + 98, cw_y + 148, "Sunny", 0xcbd5e1);
        icons::draw_pin_icon(&mut cv, cw_x + cw_w - 76, cw_y + 174, 0x7dd3fc);
        cv.draw_text(FontId::Small, cw_x + cw_w - 66, cw_y + 166, "Tirupati", 0x93c5fd);
    }

    // Bottom-Left Floating Glass Status Pill (unified `乂` mark + XENO OS 1.5 beta)
    cv.draw_glass_panel(14, h - 60, 206, 42, 21.0, theme.glass_tint, theme.glass_alpha, theme.glass_border_top, theme.glass_border_bot);
    icons::draw_pulse_icon(&mut cv, 26, h - 39, theme.accent_alt);
    cv.draw_text(FontId::Small, 86, h - 47, "XENO OS 1.0", theme.text);

    // Bottom-Right Floating Glass Pill (Quick Settings / Status)
    let br_w = 220;
    let br_x = w - br_w - 14;
    cv.draw_glass_panel(br_x, h - 60, br_w, 42, 21.0, theme.glass_tint, theme.glass_alpha, theme.glass_border_top, theme.glass_border_bot);
    cv.fill_circle_aa(br_x + 28, h - 39, 4.8, theme.success, 255);
    cv.draw_text(FontId::Small, br_x + 44, h - 47, "Quick Settings", theme.text);

    cv.pixels
}

impl DesktopState {
    pub fn new(width: i32, height: i32, disp_info: String) -> Self {
        let mut notifs = NotificationCenter::new();
        notifs.push(NotifKind::System, "XENO OS Ready", "DRM/KMS glass desktop active");
        notifs.push(NotifKind::Service, "xeno-svcd", "3 services running as xenosvc");
        notifs.push(NotifKind::Warning, "Audio", "No sound hardware attached");
        let apps_meta = load_desktop_entries(Path::new("/usr/share/applications"));
        let theme = Theme::from_kind(Theme::all_kinds()[0]);
        let wp = WallpaperKind::all()[0];
        let bg_cache = build_desktop_base_cache(width as usize, height as usize, &theme, wp);

        Self {
            width,
            height,
            theme_idx: 0,
            wallpaper_idx: 0,
            a11y: AccessibilityConfig::load("/etc/xeno/ui.conf"),
            workspace: 0,
            windows: Vec::new(),
            next_id: 1,
            launcher_open: false,
            launcher_category: String::from("All"),
            launcher_anim: 0.0,
            quick_settings_open: false,
            quick_anim: 0.0,
            locked: false,
            lock_anim: 0.0,
            session_user: String::from("xeno"),
            hal: HardwareSnapshot::probe_all(),
            bus_connected: false,
            bus_services_ok: 0,
            power_modal_open: false,
            exit_requested: false,
            apps_meta,
            recent_apps: vec!["Console".into(), "Files".into(), "Settings".into()],
            file_mgr: FileManagerState::new("/etc/xeno"),
            app_center: AppCenterState::new(),
            security_ui: SecurityCenterState::new(),
            perf_ui: PerfDashboardState::new(),
            hw_compat: HardwareCompatState::new(),
            installer_ui: InstallerState::new(),
            notifs,
            cpu_hist: vec![4.0, 6.2, 5.1, 8.4, 7.0, 6.3, 9.1, 7.5, 5.8, 6.6, 8.2, 7.1],
            disp_info,
            mx: width / 2,
            my: height / 2,
            dock_target_idx: 4, // Default raised center Console icon matching reference!
            dock_anim_idx: 4.0,
            active_sidebar: 0,
            sidebar_anim_idx: 0.0,
            notif_anim: 0.0,
            dirty: true,
            bg_cache,
            bg_cache_key: (width as usize, height as usize, 0, 0),
            dragging: None,
            resizing: None,
        }
    }

    pub fn ensure_bg_cache(&mut self) {
        let key = (self.width as usize, self.height as usize, self.theme_idx, self.wallpaper_idx);
        if self.bg_cache_key != key {
            let theme = self.theme();
            let wp = self.wallpaper();
            self.bg_cache = build_desktop_base_cache(self.width as usize, self.height as usize, &theme, wp);
            self.bg_cache_key = key;
            self.dirty = true;
        }
    }

    pub fn theme(&self) -> Theme {
        Theme::from_kind(Theme::all_kinds()[self.theme_idx])
    }

    pub fn wallpaper(&self) -> WallpaperKind {
        WallpaperKind::all()[self.wallpaper_idx]
    }

    pub fn refresh_hal(&mut self) {
        self.hal = HardwareSnapshot::probe_all();
        self.dirty = true;
    }

    pub fn cycle_theme(&mut self) {
        self.theme_idx = (self.theme_idx + 1) % Theme::all_kinds().len();
        let name = self.theme().name;
        self.notifs.push(NotifKind::App, "Theme Changed", name);
        self.ensure_bg_cache();
    }

    pub fn cycle_wallpaper(&mut self) {
        self.wallpaper_idx = (self.wallpaper_idx + 1) % WallpaperKind::all().len();
        let name = self.wallpaper().name();
        self.notifs.push(NotifKind::App, "Wallpaper Updated", name);
        self.ensure_bg_cache();
    }

    /// Frame-rate-independent smooth spring interpolation (snaps cleanly under reduced motion).
    pub fn tick_animations(&mut self, dt_secs: f32) -> bool {
        if self.a11y.reduced_motion {
            self.dock_anim_idx = self.dock_target_idx as f32;
            self.sidebar_anim_idx = self.active_sidebar as f32;
            self.launcher_anim = if self.launcher_open { 1.0 } else { 0.0 };
            self.notif_anim = if self.notifs.drawer_open { 1.0 } else { 0.0 };
            self.quick_anim = if self.quick_settings_open { 1.0 } else { 0.0 };
            self.lock_anim = if self.locked { 1.0 } else { 0.0 };
            for win in &mut self.windows {
                if !win.minimized {
                    win.open_anim = 1.0;
                }
            }
            self.file_mgr.hover_anim_y = self.file_mgr.hovered.unwrap_or(self.file_mgr.selected) as f32;
            self.notifs.tick();
            return false;
        }
        let dt = dt_secs.clamp(0.004, 0.05);
        let ease = 1.0 - (-18.0 * dt).exp();
        let mut animating = false;

        let dock_target = self.dock_target_idx as f32;
        if (dock_target - self.dock_anim_idx).abs() > 0.004 {
            self.dock_anim_idx += (dock_target - self.dock_anim_idx) * ease;
            animating = true;
        } else {
            self.dock_anim_idx = dock_target;
        }

        let sb_target = self.active_sidebar as f32;
        if (sb_target - self.sidebar_anim_idx).abs() > 0.004 {
            self.sidebar_anim_idx += (sb_target - self.sidebar_anim_idx) * ease;
            animating = true;
        } else {
            self.sidebar_anim_idx = sb_target;
        }

        let l_target = if self.launcher_open { 1.0 } else { 0.0 };
        if (l_target - self.launcher_anim).abs() > 0.01 {
            self.launcher_anim += (l_target - self.launcher_anim) * (1.0 - (-20.0 * dt).exp());
            animating = true;
        } else {
            self.launcher_anim = l_target;
        }

        let n_target = if self.notifs.drawer_open { 1.0 } else { 0.0 };
        if (n_target - self.notif_anim).abs() > 0.01 {
            self.notif_anim += (n_target - self.notif_anim) * (1.0 - (-18.0 * dt).exp());
            animating = true;
        } else {
            self.notif_anim = n_target;
        }

        let q_target = if self.quick_settings_open { 1.0 } else { 0.0 };
        if (q_target - self.quick_anim).abs() > 0.01 {
            self.quick_anim += (q_target - self.quick_anim) * (1.0 - (-19.0 * dt).exp());
            animating = true;
        } else {
            self.quick_anim = q_target;
        }

        let lk_target = if self.locked { 1.0 } else { 0.0 };
        if (lk_target - self.lock_anim).abs() > 0.01 {
            self.lock_anim += (lk_target - self.lock_anim) * (1.0 - (-18.0 * dt).exp());
            animating = true;
        } else {
            self.lock_anim = lk_target;
        }

        // Smooth butter-soft spring pop-in for every open window
        let win_ease = 1.0 - (-20.0 * dt).exp();
        for win in &mut self.windows {
            if !win.minimized && (1.0 - win.open_anim).abs() > 0.008 {
                win.open_anim += (1.0 - win.open_anim) * win_ease;
                animating = true;
            } else if !win.minimized {
                win.open_anim = 1.0;
            }
        }

        // Smooth gliding hover/selection pill inside Files
        let fm_target = self.file_mgr.hovered.unwrap_or(self.file_mgr.selected) as f32;
        if (fm_target - self.file_mgr.hover_anim_y).abs() > 0.01 {
            self.file_mgr.hover_anim_y += (fm_target - self.file_mgr.hover_anim_y) * (1.0 - (-22.0 * dt).exp());
            animating = true;
        } else {
            self.file_mgr.hover_anim_y = fm_target;
        }

        self.notifs.tick();
        if animating {
            self.dirty = true;
        }
        animating
    }

    pub fn open_app(&mut self, app: AppKind, x: i32, y: i32, w: i32, h: i32) {
        self.launcher_open = false;
        self.power_modal_open = false;
        self.active_sidebar = match app {
            AppKind::Files => 2,
            AppKind::Browser => 3,
            AppKind::Settings => 4,
            _ => 0,
        };
        if let Some(pos) = self.windows.iter().position(|win| win.app == app && win.workspace == self.workspace) {
            let mut win = self.windows.remove(pos);
            if win.minimized {
                win.open_anim = 0.0;
            }
            win.minimized = false;
            self.windows.push(win);
            self.dirty = true;
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        // Responsive bounds clamping so windows never overlap top bar, sidebar, or bottom dock
        let max_w = (self.width - 124).max(320);
        let max_h = (self.height - 158).max(220);
        let cw = w.min(max_w).max(320);
        let ch = h.min(max_h).max(220);
        let cx = x.clamp(102, (self.width - cw - 16).max(102));
        let cy = y.clamp(48, (self.height - ch - 102).max(48));
        self.windows.push(Window {
            id,
            app,
            workspace: self.workspace,
            x: cx,
            y: cy,
            w: cw,
            h: ch,
            minimized: false,
            maximized: false,
            open_anim: if self.a11y.reduced_motion { 1.0 } else { 0.0 },
        });
        self.dirty = true;
        let title = app.title().to_string();
        self.recent_apps.retain(|r| r != &title);
        self.recent_apps.insert(0, title);
        self.recent_apps.truncate(4);
    }

    pub fn go_home(&mut self) {
        self.launcher_open = false;
        self.power_modal_open = false;
        self.notifs.drawer_open = false;
        for w in &mut self.windows {
            if w.workspace == self.workspace {
                w.minimized = true;
            }
        }
        self.active_sidebar = 0;
    }

    pub fn push_cpu_sample(&mut self, val: f32) {
        self.cpu_hist.push(val);
        if self.cpu_hist.len() > 28 {
            self.cpu_hist.remove(0);
        }
    }

    pub fn switch_workspace(&mut self, idx: usize) {
        self.workspace = idx.min(3);
        self.notifs.push(NotifKind::System, "Workspace", format!("Switched to Workspace {}", self.workspace + 1));
    }

    pub fn filtered_apps(&self) -> Vec<&DesktopEntryMeta> {
        self.apps_meta
            .iter()
            .filter(|a| {
                self.launcher_category == "All"
                    || a.category.eq_ignore_ascii_case(&self.launcher_category)
            })
            .collect()
    }

    fn dock_geometry(&self) -> (i32, i32, i32, i32, f32) {
        let dock_w = 640.min(self.width - 460).max(520);
        let dock_x = (self.width - dock_w) / 2;
        let base_h = 68;
        let base_y = self.height - 84;
        let step = (dock_w - 56) as f32 / (DOCK_COUNT - 1) as f32;
        (dock_x, base_y, dock_w, base_h, step)
    }

    fn dock_slot_x(&self, idx: f32) -> f32 {
        let (dock_x, _, _, _, step) = self.dock_geometry();
        dock_x as f32 + 28.0 + idx * step
    }

    fn trigger_dock_slot(&mut self, idx: usize) {
        self.dock_target_idx = idx.min(DOCK_COUNT - 1);
        match idx {
            0 => self.switch_workspace((self.workspace + 1) % 4),
            1 => self.open_app(AppKind::Console, 210, 120, 560, 320),
            2 => self.open_app(AppKind::Files, 150, 100, 580, 360),
            3 => self.open_app(AppKind::Browser, 220, 130, 540, 320),
            4 => self.open_app(AppKind::Console, 240, 140, 560, 320),
            5 => self.open_app(AppKind::Settings, 200, 88, 590, 428),
            6 => {
                self.perf_ui.refresh();
                self.open_app(AppKind::Monitor, 200, 96, 620, 404);
            }
            7 => {
                self.security_ui.refresh();
                self.open_app(AppKind::Security, 190, 92, 650, 410);
            }
            8 => {
                self.open_app(AppKind::Settings, 200, 88, 590, 428);
                self.notifs.push(NotifKind::Warning, "Audio", "No audio device attached");
            }
            9 => {
                self.app_center.refresh();
                self.open_app(AppKind::AppCenter, 160, 74, 780, 466);
            }
            _ => {}
        }
    }

    pub fn handle_mouse_move(&mut self, x: i32, y: i32) {
        let nx = x.clamp(0, self.width - 1);
        let ny = y.clamp(0, self.height - 1);
        if nx != self.mx || ny != self.my {
            self.dirty = true;
        }
        self.mx = nx;
        self.my = ny;

        // Hover magnification on bottom dock
        let (dock_x, base_y, dock_w, base_h, step) = self.dock_geometry();
        if self.mx >= dock_x && self.mx < dock_x + dock_w && self.my >= base_y - 36 && self.my < base_y + base_h + 10 {
            let rel = (self.mx - dock_x - 28) as f32 / step;
            self.dock_target_idx = rel.round().clamp(0.0, (DOCK_COUNT - 1) as f32) as usize;
        }

        if let Some((id, ox, oy)) = self.dragging
            && let Some(win) = self.windows.iter_mut().find(|w| w.id == id)
        {
            win.x = (self.mx - ox).clamp(96, self.width - 140);
            win.y = (self.my - oy).clamp(44, self.height - 140);
        }
        if let Some((id, ox, oy)) = self.resizing
            && let Some(win) = self.windows.iter_mut().find(|w| w.id == id)
        {
            win.w = (self.mx - win.x + ox).max(320).min(self.width - win.x);
            win.h = (self.my - win.y + oy).max(200).min(self.height - win.y - 96);
        }

        // Track mouse hover over rows inside Files for smooth gliding highlight
        let mut new_hover = None;
        for win in self.windows.iter().rev() {
            if win.workspace != self.workspace || win.minimized {
                continue;
            }
            let (wx, wy, ww, wh) = self.win_rect(win);
            if self.mx >= wx && self.mx < wx + ww && self.my >= wy && self.my < wy + wh {
                if win.app == AppKind::Files {
                    let row_top = wy + 38 + 48 + 24;
                    if self.my >= row_top && self.my < wy + wh - 38 {
                        let idx = ((self.my - row_top) / 30) as usize;
                        if idx < self.file_mgr.entries.len() {
                            new_hover = Some(idx);
                        }
                    }
                }
                break;
            }
        }
        if self.file_mgr.hovered != new_hover {
            self.file_mgr.hovered = new_hover;
            self.dirty = true;
        }
    }

    pub fn handle_mouse_button(&mut self, down: bool) {
        if !down {
            self.dragging = None;
            self.resizing = None;
            return;
        }
        self.dirty = true;
        let mx = self.mx;
        let my = self.my;

        // Lock screen absorbs clicks except Unlock pill
        if self.locked {
            let cx = self.width / 2;
            let cy = self.height / 2;
            if mx >= cx - 96 && mx < cx + 96 && my >= cy + 92 && my < cy + 132 {
                self.locked = false;
            }
            return;
        }

        // Quick Settings panel interactions
        if self.quick_settings_open {
            let qw = 340;
            let qh = 360;
            let qx = self.width - qw - 16;
            let qy = 50;
            if mx >= qx && mx < qx + qw && my >= qy && my < qy + qh {
                // Action pills: Lock | Sleep | Settings
                let ay = qy + qh - 52;
                let aw = (qw - 56) / 3;
                if my >= ay && my < ay + 34 {
                    if mx < qx + 20 + aw {
                        self.locked = true;
                        self.quick_settings_open = false;
                    } else if mx < qx + 20 + aw * 2 + 8 {
                        if let Err(e) = hal_power::request_sleep("mem") {
                            self.notifs.push(NotifKind::Warning, "Sleep", format!("{e}"));
                        }
                        self.quick_settings_open = false;
                    } else {
                        self.quick_settings_open = false;
                        self.open_app(AppKind::Settings, 180, 88, 590, 428);
                    }
                    return;
                }
                // Brightness bar (only if real backlight is writable!)
                let by = qy + 188;
                if my >= by + 26 && my < by + 46 && mx >= qx + 34 && mx < qx + qw - 34 {
                    if let Capability::Available(ref bl) = self.hal.backlight {
                        let frac = ((mx - (qx + 34)) as f32 / (qw - 68) as f32).clamp(0.05, 1.0);
                        match hal_display::set_backlight_percent(bl, (frac * 100.0) as u8) {
                            Ok(_) => self.refresh_hal(),
                            Err(e) => self.notifs.push(NotifKind::Warning, "Brightness", format!("{e}")),
                        }
                    }
                }
                return;
            }
            self.quick_settings_open = false;
        }

        // Power modal buttons
        if self.power_modal_open {
            let pw = 340;
            let ph = 180;
            let px = (self.width - pw) / 2;
            let py = (self.height - ph) / 2;
            if mx >= px && mx < px + pw && my >= py && my < py + ph {
                if my >= py + 76 && my < py + 114 {
                    if mx < px + pw / 2 {
                        self.exit_requested = true;
                    } else {
                        self.power_modal_open = false;
                        self.active_sidebar = 0;
                    }
                }
                return;
            }
            self.power_modal_open = false;
            return;
        }

        // Top bar right status / chevron toggles notification center
        if my < 42 && mx >= self.width - 280 {
            self.notifs.drawer_open = !self.notifs.drawer_open;
            return;
        }

        // Bottom-left pill -> System Monitor
        if mx >= 14 && mx < 220 && my >= self.height - 62 && my < self.height - 18 {
            self.open_app(AppKind::Monitor, 220, 110, 560, 380);
            return;
        }

        // Bottom-right pill -> Quick Settings Control Centre
        if mx >= self.width - 234 && mx < self.width - 14 && my >= self.height - 62 && my < self.height - 18 {
            self.quick_settings_open = !self.quick_settings_open;
            self.notifs.drawer_open = false;
            return;
        }

        // Bottom curved dock clicks
        let (dock_x, base_y, dock_w, base_h, step) = self.dock_geometry();
        if mx >= dock_x && mx < dock_x + dock_w && my >= base_y - 36 && my < base_y + base_h + 6 {
            let rel = (mx - dock_x - 28) as f32 / step;
            let idx = rel.round().clamp(0.0, (DOCK_COUNT - 1) as f32) as usize;
            self.trigger_dock_slot(idx);
            return;
        }

        // Left floating glass sidebar clicks
        let sb_x = 14;
        let sb_y = 72;
        let sb_w = 78;
        let sb_h = (self.height - 170).min(560);
        if mx >= sb_x && mx < sb_x + sb_w && my >= sb_y && my < sb_y + sb_h {
            let item_h = (sb_h - 32) / 6;
            let idx = ((my - sb_y - 16) / item_h).clamp(0, 5) as usize;
            match idx {
                0 => self.go_home(),
                1 => {
                    self.launcher_open = !self.launcher_open;
                    self.power_modal_open = false;
                    self.active_sidebar = if self.launcher_open { 1 } else { 0 };
                }
                2 => self.open_app(AppKind::Files, 140, 96, 580, 360),
                3 => self.open_app(AppKind::Browser, 210, 120, 540, 320),
                4 => self.open_app(AppKind::Settings, 180, 88, 590, 428),
                5 => {
                    self.power_modal_open = true;
                    self.launcher_open = false;
                    self.active_sidebar = 5;
                }
                _ => {}
            }
            return;
        }

        // Application Launcher clicks
        if self.launcher_open {
            let lw = 640;
            let lh = 390;
            let lx = (self.width - lw) / 2;
            let ly = (self.height - lh) / 2 - 12;
            if mx >= lx && mx < lx + lw && my >= ly && my < ly + lh {
                let cats = ["All", "System", "Security", "Monitor", "Utils"];
                if my >= ly + 62 && my < ly + 92 {
                    for (i, cat) in cats.iter().enumerate() {
                        let cx = lx + 28 + i as i32 * 116;
                        if mx >= cx && mx < cx + 104 {
                            self.launcher_category = match *cat {
                                "Monitor" => "Monitoring".into(),
                                "Utils" => "Utilities".into(),
                                other => other.into(),
                            };
                            return;
                        }
                    }
                }
                let apps = self.filtered_apps();
                for (i, app) in apps.iter().enumerate() {
                    let col = (i % 3) as i32;
                    let row = (i / 3) as i32;
                    let ax = lx + 28 + col * 198;
                    let ay = ly + 114 + row * 108;
                    if mx >= ax && mx < ax + 186 && my >= ay && my < ay + 96 {
                        let id = app.id.clone();
                        if let Some(kind) = AppKind::from_id(&id) {
                            self.open_app(kind, 180, 100, 560, 350);
                        }
                        return;
                    }
                }
                return;
            }
            self.launcher_open = false;
            return;
        }

        // Window clicks (top-most first)
        let mut hit = None;
        for (idx, win) in self.windows.iter().enumerate().rev() {
            if win.workspace != self.workspace || win.minimized {
                continue;
            }
            let (wx, wy, ww, wh) = self.win_rect(win);
            if mx >= wx && mx < wx + ww && my >= wy && my < wy + wh {
                hit = Some((idx, wx, wy, ww, wh));
                break;
            }
        }
        if let Some((idx, wx, wy, ww, wh)) = hit {
            let mut win = self.windows.remove(idx);
            let close_hit = my >= wy && my < wy + 34 && mx >= wx + ww - 32;
            let max_hit = my >= wy && my < wy + 34 && mx >= wx + ww - 56 && mx < wx + ww - 34;
            let min_hit = my >= wy && my < wy + 34 && mx >= wx + ww - 80 && mx < wx + ww - 58;
            let title_hit = my >= wy && my < wy + 34 && !close_hit && !max_hit && !min_hit;
            let resize_hit = mx >= wx + ww - 18 && my >= wy + wh - 18;

            if close_hit {
                self.active_sidebar = 0;
                return;
            } else if max_hit {
                win.maximized = !win.maximized;
            } else if min_hit {
                win.minimized = true;
            } else if title_hit && !win.maximized {
                self.dragging = Some((win.id, mx - wx, my - wy));
            } else if resize_hit && !win.maximized {
                self.resizing = Some((win.id, wx + ww - mx, wy + wh - my));
            } else if win.app == AppKind::Settings {
                match self.hw_compat.handle_click(mx - (wx + 2), my - (wy + 38)) {
                    Some("theme") => self.cycle_theme(),
                    Some("wallpaper") => self.cycle_wallpaper(),
                    Some("reduced_motion") => {
                        self.a11y.reduced_motion = !self.a11y.reduced_motion;
                        let _ = self.a11y.save("/etc/xeno/ui.conf");
                    }
                    Some("text_scale") => {
                        self.a11y.cycle_text_scale();
                        let _ = self.a11y.save("/etc/xeno/ui.conf");
                    }
                    Some("focus_rings") => {
                        self.a11y.focus_rings = !self.a11y.focus_rings;
                        let _ = self.a11y.save("/etc/xeno/ui.conf");
                    }
                    _ => {}
                }
            } else if win.app == AppKind::Monitor {
                self.perf_ui.handle_click(mx - (wx + 2), my - (wy + 38), ww - 4, wh - 42);
            } else if win.app == AppKind::Security {
                self.security_ui.handle_click(mx - (wx + 2), my - (wy + 38), ww - 4, wh - 42);
            } else if win.app == AppKind::Installer {
                self.installer_ui.handle_click(mx - (wx + 2), my - (wy + 38), ww - 4, wh - 42);
            } else if win.app == AppKind::AppCenter {
                self.app_center.handle_click(mx - (wx + 2), my - (wy + 38), ww - 4, wh - 42);
                self.apps_meta = load_desktop_entries(Path::new("/usr/share/applications"));
            } else if win.app == AppKind::Files {
                let row_top = wy + 38 + 48 + 24;
                if my >= row_top && my < wy + wh - 38 {
                    let idx = ((my - row_top) / 30) as usize;
                    if idx < self.file_mgr.entries.len() {
                        self.file_mgr.selected = idx;
                        let name = &self.file_mgr.entries[idx].0;
                        let mode = &self.file_mgr.entries[idx].3;
                        self.file_mgr.status_msg = format!("Selected {name} (mode {mode})");
                    }
                }
            }
            self.windows.push(win);
        }
    }

    pub fn handle_key(&mut self, code: u16) {
        self.dirty = true;
        if self.locked {
            if code == 28 || code == 57 {
                self.locked = false;
            }
            return;
        }
        match code {
            // ESC=1, Home(H)=35
            1 => {
                self.launcher_open = false;
                self.quick_settings_open = false;
                self.power_modal_open = false;
                self.notifs.drawer_open = false;
            }
            // Q=16 Quick Settings, L=38 Lock Screen
            16 => {
                self.quick_settings_open = !self.quick_settings_open;
                self.notifs.drawer_open = false;
            }
            38 => {
                self.locked = true;
                self.quick_settings_open = false;
                self.launcher_open = false;
            }
            35 => self.go_home(),
            // 1..4 workspaces
            2 => self.switch_workspace(0),
            3 => self.switch_workspace(1),
            4 => self.switch_workspace(2),
            5 => self.switch_workspace(3),
            // Super_L=125, Super_R=126, Space=57 -> Launcher
            57 | 125 | 126 => {
                self.launcher_open = !self.launcher_open;
                self.power_modal_open = false;
                self.active_sidebar = if self.launcher_open { 1 } else { 0 };
            }
            // T=20 theme, W=17 wallpaper
            20 => self.cycle_theme(),
            17 => self.cycle_wallpaper(),
            // App hotkeys: A=30, X=45, I=23, R=19, F=33, M=50, S=31, D=32, B=48, C=46, P=25
            23 => {
                self.installer_ui.refresh();
                self.installer_ui.recovery_mode = false;
                self.open_app(AppKind::Installer, 180, 86, 660, 430);
            }
            19 => {
                self.installer_ui.refresh();
                self.installer_ui.recovery_mode = true;
                self.open_app(AppKind::Installer, 180, 86, 660, 430);
            }
            30 => {
                self.app_center.refresh();
                self.open_app(AppKind::AppCenter, 160, 74, 780, 466);
            }
            45 => {
                self.security_ui.refresh();
                self.open_app(AppKind::Security, 190, 92, 650, 410);
            }
            33 => self.open_app(AppKind::Files, 150, 100, 580, 360),
            50 => {
                self.perf_ui.refresh();
                self.open_app(AppKind::Monitor, 200, 96, 620, 404);
            }
            31 => {
                self.hw_compat.tab = SettingsTab::Personalization;
                self.open_app(AppKind::Settings, 168, 72, 720, 444);
            }
            32 => {
                self.hw_compat.refresh();
                self.hw_compat.tab = SettingsTab::Compatibility;
                self.open_app(AppKind::Settings, 168, 72, 720, 444);
            }
            // Tab=15 keyboard navigation, Up=103 / Down=108 inside Settings rail
            15 => {
                if self.windows.iter().rev().find(|w| w.workspace == self.workspace && !w.minimized).is_some_and(|w| w.app == AppKind::Settings) {
                    self.hw_compat.step_tab(1);
                } else {
                    self.dock_target_idx = (self.dock_target_idx + 1) % DOCK_COUNT;
                }
            }
            103 => {
                if self.windows.iter().rev().find(|w| w.workspace == self.workspace && !w.minimized).is_some_and(|w| w.app == AppKind::Settings) {
                    self.hw_compat.step_tab(-1);
                }
            }
            108 => {
                if self.windows.iter().rev().find(|w| w.workspace == self.workspace && !w.minimized).is_some_and(|w| w.app == AppKind::Settings) {
                    self.hw_compat.step_tab(1);
                }
            }
            48 => self.open_app(AppKind::Browser, 210, 120, 540, 320),
            46 => self.open_app(AppKind::Console, 240, 140, 560, 320),
            25 => {
                self.power_modal_open = !self.power_modal_open;
                self.launcher_open = false;
                self.active_sidebar = if self.power_modal_open { 5 } else { 0 };
            }
            // Arrow Left=105, Right=106, Enter=28 -> Dock magnification & launch
            105 => {
                self.dock_target_idx = self.dock_target_idx.saturating_sub(1);
            }
            106 => {
                self.dock_target_idx = (self.dock_target_idx + 1).min(DOCK_COUNT - 1);
            }
            28 => {
                if !self.power_modal_open {
                    let idx = self.dock_target_idx;
                    self.trigger_dock_slot(idx);
                }
            }
            _ => {}
        }
    }

    fn win_rect(&self, win: &Window) -> (i32, i32, i32, i32) {
        if win.maximized {
            (102, 48, self.width - 118, self.height - 154)
        } else {
            (win.x, win.y, win.w, win.h)
        }
    }

    fn draw_dock_icon_badge(&self, cv: &mut Canvas, idx: usize, cx: i32, cy: i32, r: f32) {
        let s = r / 24.0;
        match idx {
            0 => {
                cv.fill_circle_aa(cx, cy, r, 0x0b1a36, 220);
                cv.stroke_circle_aa(cx, cy, r, 1.0, 0x60a5fa, 110);
                icons::draw_windows_glyph(cv, cx, cy, s * 0.9, 0xe2e8f0);
            }
            1 => {
                cv.fill_circle_aa(cx, cy, r, 0x0f172a, 230);
                cv.stroke_circle_aa(cx, cy, r, 1.0, 0x475569, 130);
                cv.draw_text_centered(FontId::Small, cx, cy - 8, "2_", 0xe2e8f0);
            }
            2 => {
                cv.fill_circle_aa(cx, cy, r, 0x7c3aed, 255);
                cv.fill_circle_aa(cx - (r * 0.2) as i32, cy - (r * 0.25) as i32, r * 0.5, 0xa78bfa, 70);
                icons::draw_folder_icon(cv, cx, cy + 1, (22.0 * s) as i32, 0xc4b5fd, 0xffffff);
            }
            3 => {
                // Vibrant orange-violet globe icon inspired by reference slot 4
                cv.fill_circle_aa(cx, cy, r, 0x9333ea, 255);
                cv.fill_circle_aa(cx + (r * 0.15) as i32, cy + (r * 0.1) as i32, r * 0.85, 0xf97316, 220);
                icons::draw_globe_icon(cv, cx, cy, 10.5 * s, 0xfef3c7);
            }
            4 => {
                // Elevated soft lavender-purple Console icon matching reference center!
                cv.fill_circle_aa(cx, cy + 3, r + 5.0, 0x8b5cf6, 48);
                cv.fill_circle_aa(cx, cy, r, 0x8b6bb1, 255);
                cv.stroke_circle_aa(cx, cy, r, 1.3, 0xd8b4fe, 175);
                icons::draw_terminal_glyph(cv, cx, cy, s, 0xffffff);
            }
            5 => {
                cv.fill_circle_aa(cx, cy, r, 0x2563eb, 255);
                cv.fill_circle_aa(cx, cy - (r * 0.22) as i32, r * 0.6, 0x60a5fa, 55);
                icons::draw_toggle_glyph(cv, cx, cy, s);
            }
            6 => {
                cv.fill_circle_aa(cx, cy, r, 0x3b584f, 255);
                cv.stroke_circle_aa(cx, cy, r, 1.0, 0x86efac, 100);
                icons::draw_radar_glyph(cv, cx, cy, s, 0xd1fae5);
            }
            7 => {
                cv.fill_circle_aa(cx, cy, r, 0xf8fafc, 255);
                icons::draw_shield_glyph(cv, cx, cy, s * 0.95, 0x0f172a);
            }
            8 => {
                cv.fill_circle_aa(cx, cy, r, 0xe11d48, 255);
                icons::draw_speaker_glyph(cv, cx, cy, s, 0xffffff);
            }
            _ => {
                cv.fill_circle_aa(cx, cy, r, 0x0b152a, 225);
                cv.stroke_circle_aa(cx, cy, r, 1.0, 0x94a3b8, 120);
                icons::draw_a_logo_glyph(cv, cx, cy, s, 0xf8fafc);
            }
        }
    }

    pub fn render(&self, cv: &mut Canvas) {
        let theme = self.theme();
        let w = self.width;
        let h = self.height;

        // 1. Copy precomputed crisp desktop glass base (wallpaper + hero + static glass shells + icons)
        if self.bg_cache.len() == cv.pixels.len() {
            cv.pixels.copy_from_slice(&self.bg_cache);
        } else {
            cv.draw_procedural_wallpaper(&theme, self.wallpaper());
        }

        let font = ttf::atlas();

        // 2. Live Top-Right Status Icons & Clock (theme-aware across Dark/Light/High-Contrast)
        let clk = read_system_clock();
        let date_str = format!("{}   {} {}", clk.short_date, clk.hh_mm, clk.am_pm);
        let date_w = font.measure(FontId::Regular, &date_str);
        let date_x = w - 42 - date_w;
        cv.draw_text(FontId::Regular, date_x, 11, &date_str, theme.text);
        cv.fill_rect(date_x - 18, 12, 1, 18, theme.divider, 180);
        let bat_col = if self.hal.battery.is_available() { theme.text } else { theme.text_muted };
        let bat_pct = match &self.hal.battery {
            Capability::Available(b) => b.capacity_pct as f32 / 100.0,
            _ => 0.0,
        };
        let bt_col = if self.hal.bluetooth.is_available() { theme.text } else { theme.text_muted };
        let wifi_col = if self.hal.wifi.is_available() { theme.text } else { theme.text_muted };
        if self.hal.battery.is_available() {
            icons::draw_battery_icon(cv, date_x - 54, 15, bat_pct, bat_col);
        } else {
            cv.draw_text(FontId::Small, date_x - 50, 12, "AC", theme.text_muted);
        }
        icons::draw_bluetooth_icon(cv, date_x - 76, 20, bt_col);
        icons::draw_wifi_icon(cv, date_x - 104, 20, wifi_col);

        // 3. Left Floating Glass Sidebar Icons + Smooth Gliding Active Pill
        let sb_x = 14;
        let sb_y = 72;
        let sb_w = 78;
        let sb_h = (h - 170).min(560).max(320);
        let sb_items = ["Home", "Apps", "Files", "Browser", "Settings", "Power"];
        let item_h = (sb_h - 32) / 6;
        let pill_y = sb_y + 16 + (self.sidebar_anim_idx * item_h as f32).round() as i32;
        cv.fill_rounded_rect_aa(sb_x + 9, pill_y + 6, sb_w - 18, item_h - 12, 18.0, theme.accent, 65);
        cv.fill_rounded_rect_aa(sb_x + 11, pill_y + 8, sb_w - 22, item_h - 16, 16.0, theme.accent, 195);
        cv.stroke_rounded_rect_aa(sb_x + 11, pill_y + 8, sb_w - 22, item_h - 16, 16.0, 1.2, theme.focus_ring, 220);

        for (i, label) in sb_items.iter().enumerate() {
            let iy = sb_y + 16 + i as i32 * item_h;
            let cx = sb_x + sb_w / 2;
            let active = i == self.active_sidebar;
            let ic_y = iy + item_h / 2 - 10;
            let col = if active { 0xffffff } else { theme.text_muted };
            match i {
                0 => icons::draw_home_icon(cv, cx, ic_y, 26, if active { 0xffffff } else { theme.text }),
                1 => icons::draw_apps_icon(cv, cx, ic_y, 24, col),
                2 => icons::draw_folder_icon(cv, cx, ic_y, 26, theme.accent, theme.accent_alt),
                3 => icons::draw_globe_icon(cv, cx, ic_y, 12.0, col),
                4 => icons::draw_gear_icon(cv, cx, ic_y, 12.5, col),
                _ => icons::draw_power_icon(cv, cx, ic_y, 11.5, if active { 0xffffff } else { theme.text }),
            }
            cv.draw_text_centered(FontId::Small, cx, iy + item_h / 2 + 10, label, if active { 0xffffff } else { theme.text_muted });
        }

        // 4. Right Floating Glass Clock Live Text (card shell & weather icons already cached!)
        let cw_w = 236;
        let cw_x = w - cw_w - 18;
        let cw_y = 78;
        cv.draw_text(FontId::Clock, cw_x + 24, cw_y + 18, &clk.hh_mm, theme.text);
        let tw = font.measure(FontId::Clock, &clk.hh_mm);
        cv.draw_text(FontId::Subtitle, cw_x + 30 + tw, cw_y + 42, &clk.am_pm, theme.accent_alt);
        cv.draw_text(FontId::Regular, cw_x + 24, cw_y + 74, &clk.long_date, theme.text_muted);

        // 6. Floating Frosted-Glass Application Windows (theme-token driven!)
        let top_active_id = self
            .windows
            .iter()
            .rev()
            .find(|win| win.workspace == self.workspace && !win.minimized)
            .map(|win| win.id);
        for win in &self.windows {
            if win.workspace != self.workspace || win.minimized {
                continue;
            }
            let active = top_active_id == Some(win.id);
            let (wx, wy_raw, ww, wh) = self.win_rect(win);
            let op = win.open_anim.clamp(0.0, 1.0);
            let lift = if self.a11y.reduced_motion { 0 } else { ((1.0 - op) * 18.0) as i32 };
            let wy = wy_raw + lift;

            let border_t = if active { theme.glass_border_top } else { theme.card_border };
            let border_b = if active { theme.accent } else { theme.divider };
            let win_alpha = if theme.is_light { 226 } else if theme.kind == ThemeKind::HighContrast { 246 } else { 186 };
            cv.draw_frosted_glass_window(wx, wy, ww, wh, 18.0, theme.window_tint, win_alpha, border_t, border_b, op);

            // Translucent frosted glass titlebar
            cv.fill_rounded_rect_aa(
                wx + 2,
                wy + 2,
                ww - 4,
                34,
                16.0,
                theme.titlebar_tint,
                ((if theme.is_light { 215.0 } else { 165.0 }) * op) as u8,
            );
            cv.fill_rect_alpha_fast(wx + 12, wy + 36, ww - 24, 1, theme.divider, (95.0 * op) as u8);
            cv.draw_text(FontId::Bold, wx + 20, wy + 10, win.app.title(), if active { theme.text } else { theme.text_muted });
            // Crisp window controls (min / max / close)
            cv.fill_circle_aa(wx + ww - 68, wy + 19, 6.2, theme.warning, (240.0 * op) as u8);
            cv.fill_circle_aa(wx + ww - 45, wy + 19, 6.2, theme.success, (240.0 * op) as u8);
            cv.fill_circle_aa(wx + ww - 22, wy + 19, 6.2, theme.danger, (240.0 * op) as u8);

            let cx = wx + 2;
            let cy = wy + 38;
            let cw = ww - 4;
            let ch = wh - 42;
            match win.app {
                AppKind::Files => self.file_mgr.render(cv, &theme, cx, cy, cw, ch, op),
                AppKind::Monitor => self.perf_ui.render(cv, &theme, &self.hal, &self.cpu_hist, cx, cy, cw, ch, op),
                AppKind::Settings => self.hw_compat.render(
                    cv,
                    &theme,
                    &self.hal,
                    self.wallpaper(),
                    &self.disp_info,
                    &self.a11y,
                    self.bus_connected,
                    self.bus_services_ok,
                    &self.session_user,
                    cx,
                    cy,
                    cw,
                    ch,
                    op,
                ),
                AppKind::Console => render_console(cv, &theme, cx, cy, cw, ch),
                AppKind::Security => self.security_ui.render(cv, &theme, cx, cy, cw, ch, op),
                AppKind::Browser => render_browser_info(cv, &theme, cx, cy, cw, ch),
                AppKind::AppCenter => self.app_center.render(cv, &theme, cx, cy, cw, ch, op),
                AppKind::Installer => self.installer_ui.render(cv, &theme, cx, cy, cw, ch, op),
            }
        }

        // 7. Bottom-Center Floating Glass Curved Dock (theme-token driven!)
        let (dock_x, base_y, dock_w, base_h, step) = self.dock_geometry();
        let peak_x = self.dock_slot_x(self.dock_anim_idx);
        cv.draw_curved_dock(dock_x, base_y, dock_w, base_h, peak_x, 22.0, theme.glass_tint, theme.glass_border_top);

        for i in 0..DOCK_COUNT {
            let ix = self.dock_slot_x(i as f32) as i32;
            let dist = (i as f32 - self.dock_anim_idx).abs();
            let boost = (1.0 - (dist / 1.4)).clamp(0.0, 1.0);
            let mag = 1.0 + boost * 0.34;
            let r = 21.5 * mag;
            let lift = (boost * 16.0) as i32;
            let iy = base_y + base_h / 2 - lift;
            self.draw_dock_icon_badge(cv, i, ix, iy, r);
            if i == self.dock_target_idx && self.a11y.focus_rings {
                cv.stroke_circle_aa(ix, iy, r + 2.5, 1.5, theme.focus_ring, 200);
            }

            // Subtle running indicator dot underneath open app icons
            let app_opt = match i {
                2 => Some(AppKind::Files),
                3 => Some(AppKind::Browser),
                4 => Some(AppKind::Console),
                5 => Some(AppKind::Settings),
                6 => Some(AppKind::Monitor),
                7 => Some(AppKind::Security),
                9 => Some(AppKind::AppCenter),
                _ => None,
            };
            if let Some(app) = app_opt
                && self.windows.iter().any(|win| win.app == app && win.workspace == self.workspace && !win.minimized)
            {
                cv.fill_circle_aa(ix, base_y + base_h - 6, 2.5, theme.accent_alt, 255);
            }
        }

        // Floating tooltip bubble above focused/hovered dock icon
        let tip = DOCK_LABELS[self.dock_target_idx];
        let tip_w = font.measure(FontId::Bold, tip) + 26;
        let tip_x = (peak_x as i32 - tip_w / 2).clamp(dock_x, dock_x + dock_w - tip_w);
        let tip_y = base_y - 54;
        cv.draw_glass_panel(tip_x, tip_y, tip_w, 28, 10.0, theme.panel, 232, theme.glass_border_top, theme.card_border);
        cv.draw_text_centered(FontId::Bold, tip_x + tip_w / 2, tip_y + 5, tip, theme.text);
        let _ = step;

        // 9. Notification Center Drawer (smooth slide-in from right edge)
        if self.notif_anim > 0.02 {
            let slide = ((1.0 - self.notif_anim) * 320.0) as i32;
            let dx = w - 310 + slide;
            cv.draw_glass_panel(dx, 50, 294, 240, 18.0, theme.panel, 236, theme.glass_border_top, theme.card_border);
            cv.draw_text(FontId::Bold, dx + 20, 64, "Notifications", theme.text);
            let mut ny = 94;
            for n in self.notifs.history.iter().take(4) {
                let col = match n.kind {
                    NotifKind::System => theme.accent_alt,
                    NotifKind::Service => theme.success,
                    NotifKind::Warning => theme.warning,
                    NotifKind::App => theme.accent,
                };
                cv.fill_rounded_rect_aa(dx + 14, ny, 266, 40, 10.0, theme.card_bg, 210);
                cv.draw_text(FontId::Small, dx + 24, ny + 5, &format!("[{}] {}", n.kind.label(), n.title), col);
                cv.draw_text(FontId::Small, dx + 24, ny + 21, &n.body, theme.text_muted);
                ny += 46;
            }
        }

        // 10. Super / Windows Key Application Launcher Modal (theme-aware + fallback icons!)
        if self.launcher_anim > 0.02 {
            let lw = 640.min(w - 140);
            let lh = 390.min(h - 180);
            let lx = (w - lw) / 2;
            let lift = if self.a11y.reduced_motion { 0 } else { ((1.0 - self.launcher_anim) * 28.0) as i32 };
            let ly = (h - lh) / 2 - 12 + lift;
            cv.draw_frosted_glass_window(lx, ly, lw, lh, 24.0, theme.window_tint, if theme.is_light { 232 } else { 196 }, theme.glass_border_top, theme.accent, self.launcher_anim);
            cv.draw_text(FontId::Heading, lx + 28, ly + 20, "XENO Applications", theme.text);
            let cats = ["All", "System", "Security", "Monitor", "Utils"];
            for (i, cat) in cats.iter().enumerate() {
                let cx = lx + 28 + i as i32 * 116;
                let active = self.launcher_category.eq_ignore_ascii_case(cat)
                    || (*cat == "Monitor" && self.launcher_category == "Monitoring")
                    || (*cat == "Utils" && self.launcher_category == "Utilities");
                cv.fill_rounded_rect_aa(
                    cx,
                    ly + 62,
                    104,
                    30,
                    15.0,
                    if active { theme.accent } else { theme.card_bg },
                    if active { (225.0 * self.launcher_anim) as u8 } else { (190.0 * self.launcher_anim) as u8 },
                );
                cv.stroke_rounded_rect_aa(
                    cx,
                    ly + 62,
                    104,
                    30,
                    15.0,
                    1.1,
                    if active { theme.focus_ring } else { theme.card_border },
                    (195.0 * self.launcher_anim) as u8,
                );
                cv.draw_text_centered(FontId::Small, cx + 52, ly + 69, cat, if active { 0xffffff } else { theme.text });
            }
            let apps = self.filtered_apps();
            for (i, app) in apps.iter().take(6).enumerate() {
                let col = (i % 3) as i32;
                let row = (i / 3) as i32;
                let ax = lx + 28 + col * 198;
                let ay = ly + 114 + row * 108;
                cv.fill_rounded_rect_aa(ax, ay, 186, 96, 16.0, theme.card_bg, (195.0 * self.launcher_anim) as u8);
                cv.stroke_rounded_rect_aa(ax, ay, 186, 96, 16.0, 1.0, theme.card_border, (150.0 * self.launcher_anim) as u8);
                match app.id.as_str() {
                    "files" => self.draw_dock_icon_badge(cv, 2, ax + 93, ay + 34, 21.0),
                    "browser" => self.draw_dock_icon_badge(cv, 3, ax + 93, ay + 34, 21.0),
                    "terminal" | "console" => self.draw_dock_icon_badge(cv, 4, ax + 93, ay + 34, 21.0),
                    "settings" => self.draw_dock_icon_badge(cv, 5, ax + 93, ay + 34, 21.0),
                    "monitor" => self.draw_dock_icon_badge(cv, 6, ax + 93, ay + 34, 21.0),
                    "security" => self.draw_dock_icon_badge(cv, 7, ax + 93, ay + 34, 21.0),
                    "appcenter" | "store" => self.draw_dock_icon_badge(cv, 9, ax + 93, ay + 34, 21.0),
                    _ => {
                        let ch = app.name.chars().next().unwrap_or('X');
                        icons::draw_fallback_app_icon(cv, ax + 93, ay + 34, 21.0, ch, theme.accent, 0xffffff);
                    }
                }
                cv.draw_text_centered(FontId::Bold, ax + 93, ay + 62, &app.name, theme.text);
                let tag = if app.favorite { format!("• {}", app.category) } else { app.category.clone() };
                cv.draw_text_centered(FontId::Small, ax + 93, ay + 78, &tag, theme.accent_alt);
            }
            let recent = format!("Recent: {}   •   Press Super / Space / Esc to close", self.recent_apps.join(", "));
            cv.draw_text(FontId::Small, lx + 28, ly + lh - 32, &recent, theme.text_muted);
        }

        // 12. Power / Session Modal
        if self.power_modal_open {
            let pw = 340;
            let ph = 180;
            let px = (w - pw) / 2;
            let py = (h - ph) / 2;
            cv.draw_glass_panel(px, py, pw, ph, 22.0, theme.panel, 240, theme.glass_border_top, theme.card_border);
            cv.draw_text_centered(FontId::Heading, px + pw / 2, py + 24, "XENO Session", theme.text);
            cv.fill_rounded_rect_aa(px + 24, py + 76, 138, 38, 12.0, theme.danger, 225);
            cv.draw_text_centered(FontId::Bold, px + 93, py + 87, "Exit Desktop", 0xffffff);
            cv.fill_rounded_rect_aa(px + 178, py + 76, 138, 38, 12.0, theme.card_bg, 225);
            cv.draw_text_centered(FontId::Bold, px + 247, py + 87, "Cancel", theme.text);
            cv.draw_text_centered(FontId::Small, px + pw / 2, py + 136, "Host OS & kernel remain untouched", theme.text_muted);
        }

        // 13. Phase 7 Quick Settings Control Centre (real xeno-hal state)
        let qw = 340;
        let qh = 360;
        let qslide = ((1.0 - self.quick_anim) * 360.0) as i32;
        phase7_ui::render_quick_settings(
            cv,
            &theme,
            &self.hal,
            self.bus_connected,
            self.bus_services_ok,
            w - qw - 16 + qslide,
            50,
            qw,
            qh,
            self.quick_anim,
        );

        // 14. Phase 7 Lock Screen Overlay
        phase7_ui::render_lock_screen(cv, &theme, &clk, &self.session_user, self.lock_anim);

        let _ = sysinfo::read_sysinfo;
        cv.draw_cursor(self.mx, self.my, theme.accent_alt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeKind;

    #[test]
    fn boots_clean_home_and_manages_windows_themes_and_dock() {
        let mut st = DesktopState::new(1280, 800, "1280x800".into());
        assert_eq!(st.windows.len(), 0); // Clean Home hero matching reference!
        assert_eq!(st.active_sidebar, 0);
        assert_eq!(st.dock_target_idx, 4); // Center Console icon highlighted

        st.cycle_theme();
        assert_eq!(st.theme().kind, ThemeKind::HyperLight);
        st.cycle_theme();
        assert_eq!(st.theme().kind, ThemeKind::HighContrast);
        st.cycle_theme();
        assert_eq!(st.theme().kind, ThemeKind::XenoSapphire);
        st.cycle_wallpaper();
        assert_eq!(st.wallpaper(), WallpaperKind::XenoSilkWave);
        st.handle_key(16); // Q toggles Quick Settings
        assert!(st.quick_settings_open);
        st.handle_key(38); // L locks session
        assert!(st.locked);
        assert!(!st.quick_settings_open);
        st.handle_key(28); // Enter unlocks
        assert!(!st.locked);
        st.switch_workspace(2);
        assert_eq!(st.workspace, 2);
        st.open_app(AppKind::Security, 180, 120, 520, 320);
        assert_eq!(st.windows.len(), 1);
        st.go_home();
        assert!(st.windows[0].minimized);
        assert_eq!(st.active_sidebar, 0);
    }

    #[test]
    fn responsive_layout_and_reduced_motion_across_resolutions() {
        for (w, h) in [(1024, 768), (1366, 768), (1920, 1080), (2560, 1440), (3840, 2160)] {
            let mut st = DesktopState::new(w, h, format!("{w}x{h}"));
            st.a11y.reduced_motion = true;
            st.open_app(AppKind::Settings, 168, 72, 720, 444);
            assert!(!st.tick_animations(0.016));
            let win = &st.windows[0];
            assert!(win.x >= 102 && win.y >= 48);
            assert!(win.x + win.w <= w - 16);
            assert!(win.y + win.h <= h - 102);
            let (dx, dy, dw, dh, _) = st.dock_geometry();
            assert!(dx >= 0 && dx + dw <= w);
            assert!(dy + dh <= h);
        }
    }

    #[test]
    fn file_manager_crud_search_and_confirm_delete() {
        let base = format!("/tmp/xeno_fm_unit_{}", std::process::id());
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let mut fm = FileManagerState::new(&base);
        fm.create_folder("docs");
        fm.create_demo_file("notes.txt", "hello xeno");
        assert!(fm.rename_item("notes.txt", "notes2.txt"));
        assert!(fm.copy_item("notes2.txt", "notes_copy.txt"));
        let moved_target = format!("{base}/docs/notes_moved.txt");
        assert!(fm.move_item("notes_copy.txt", &moved_target));
        assert!(std::path::Path::new(&moved_target).exists());

        fm.set_search("notes2");
        assert_eq!(fm.entries.len(), 1);
        fm.set_search("");

        fm.request_delete("notes2.txt");
        assert!(fm.confirm_delete.is_some());
        fm.cancel_delete();
        assert!(fm.confirm_delete.is_none());
        assert!(std::path::Path::new(&format!("{base}/notes2.txt")).exists());

        fm.request_delete("notes2.txt");
        assert!(fm.confirm_and_delete());
        assert!(!std::path::Path::new(&format!("{base}/notes2.txt")).exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn launcher_filtering_and_sidebar_clicks() {
        let mut st = DesktopState::new(1280, 800, "1280x800".into());
        let xeno_apps_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../configs/xeno/applications");
        st.apps_meta = load_desktop_entries(&xeno_apps_dir);
        st.launcher_category = "Security".into();
        let filtered = st.filtered_apps();
        assert!(!filtered.is_empty());
        assert!(filtered.iter().all(|a| a.category == "Security"));

        // Click Files icon in left sidebar (slot 2)
        st.handle_mouse_move(50, 320);
        st.handle_mouse_button(true);
        st.handle_mouse_button(false);
        assert!(st.windows.iter().any(|w| w.app == AppKind::Files));

        // Super key toggles launcher
        st.handle_key(125);
        assert!(st.launcher_open);
        st.handle_key(1);
        assert!(!st.launcher_open);
    }
}
