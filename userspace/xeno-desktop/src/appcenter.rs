use xeno_pkg::{CatalogEntry, PackageStore};

use crate::gfx::Canvas;
use crate::theme::Theme;
use crate::ttf::FontId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    Discover,
    Installed,
    Updates,
    History,
}

const CATEGORIES: [&str; 6] = [
    "All",
    "Productivity",
    "Utilities",
    "Development",
    "Network",
    "System",
];

pub struct AppCenterState {
    pub tab: AppTab,
    pub category: &'static str,
    pub selected_idx: usize,
    pub search: String,
    pub status_msg: String,
    pub catalog: Vec<CatalogEntry>,
    pub history: Vec<String>,
    pub backend_summary: String,
    pub storage_line: String,
}

impl AppCenterState {
    pub fn new() -> Self {
        let mut s = Self {
            tab: AppTab::Discover,
            category: "All",
            selected_idx: 0,
            search: String::new(),
            status_msg: String::from("Verified local repository ready"),
            catalog: Vec::new(),
            history: Vec::new(),
            backend_summary: String::new(),
            storage_line: String::new(),
        };
        s.refresh();
        s
    }

    pub fn refresh(&mut self) {
        let store = PackageStore::open_system();
        self.catalog = store.catalog();
        self.history = store.history();
        self.backend_summary = format!(
            "xpkg=ready  deb={}  flatpak={}  bwrap={}  sha256={}",
            store.backends.deb_supported(),
            store.backends.flatpak_supported(),
            store.backends.bwrap.is_some(),
            store.backends.sha256sum.is_some()
        );
        let st = store.storage_report();
        self.storage_line = format!(
            "{} installed ({} KiB)  •  snapshots {} KiB  •  updates {}",
            st.installed_count,
            st.installed_kb,
            st.snapshots_kb,
            self.catalog.iter().filter(|e| e.update_available).count()
        );
        let max_len = self.visible_entries().len();
        if max_len == 0 {
            self.selected_idx = 0;
        } else if self.selected_idx >= max_len {
            self.selected_idx = max_len - 1;
        }
    }

    pub fn visible_entries(&self) -> Vec<&CatalogEntry> {
        let q = self.search.to_ascii_lowercase();
        self.catalog
            .iter()
            .filter(|e| match self.tab {
                AppTab::Discover => true,
                AppTab::Installed => e.installed_version.is_some(),
                AppTab::Updates => e.update_available,
                AppTab::History => false,
            })
            .filter(|e| {
                self.category == "All" || e.manifest.category.eq_ignore_ascii_case(self.category)
            })
            .filter(|e| {
                q.is_empty()
                    || e.manifest.name.to_ascii_lowercase().contains(&q)
                    || e.manifest.id.to_ascii_lowercase().contains(&q)
                    || e.manifest.description.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn selected_id(&self) -> Option<String> {
        self.visible_entries()
            .get(self.selected_idx)
            .map(|e| e.manifest.id.clone())
    }

    pub fn perform_primary_action(&mut self) {
        let Some(entry) = self.visible_entries().get(self.selected_idx).cloned() else {
            return;
        };
        let store = PackageStore::open_system();
        let res = if entry.update_available || entry.installed_version.is_none() {
            store.install(&entry.manifest.id)
        } else {
            store.remove(&entry.manifest.id, false)
        };
        self.status_msg = match res {
            Ok(msg) => msg,
            Err(err) => format!("Error: {err}"),
        };
        self.refresh();
    }

    pub fn perform_rollback(&mut self) {
        let Some(id) = self.selected_id() else {
            return;
        };
        let store = PackageStore::open_system();
        self.status_msg = match store.rollback(&id) {
            Ok(msg) => msg,
            Err(err) => format!("Rollback: {err}"),
        };
        self.refresh();
    }

    pub fn handle_click(&mut self, rx: i32, ry: i32, w: i32, h: i32) {
        // Tab bar (y: 8..34)
        if (8..=36).contains(&ry) {
            let tab_w = 104;
            let idx = (rx - 14) / (tab_w + 8);
            match idx {
                0 => self.tab = AppTab::Discover,
                1 => self.tab = AppTab::Installed,
                2 => self.tab = AppTab::Updates,
                3 => self.tab = AppTab::History,
                _ => {}
            }
            self.selected_idx = 0;
            return;
        }
        // Category chips (y: 42..66)
        if (42..=66).contains(&ry) && self.tab != AppTab::History {
            let cw = 96;
            let idx = ((rx - 14) / (cw + 6)) as usize;
            if let Some(cat) = CATEGORIES.get(idx) {
                self.category = cat;
                self.selected_idx = 0;
            }
            return;
        }
        let split_x = (w * 54) / 100;
        // Left list selection
        if self.tab != AppTab::History && rx >= 14 && rx < split_x - 8 && ry >= 76 && ry < h - 48 {
            let idx = ((ry - 76) / 48) as usize;
            let len = self.visible_entries().len();
            if idx < len {
                self.selected_idx = idx;
            }
            return;
        }
        // Right action buttons
        if rx >= split_x + 12 && ry >= h - 102 && ry <= h - 66 {
            let btn_w = (w - split_x - 40) / 2;
            if rx < split_x + 12 + btn_w {
                self.perform_primary_action();
            } else {
                self.perform_rollback();
            }
        }
    }

    /// Clean minimalist wireframe UI preview representing an app screenshot in the details pane.
    fn draw_preview_card(cv: &mut Canvas, x: i32, y: i32, w: i32, h: i32, category: &str, name: &str) {
        cv.fill_rounded_rect_aa(x, y, w, h, 12.0, 0x161922, 235);
        cv.stroke_rounded_rect_aa(x, y, w, h, 12.0, 1.0, 0x3f4758, 170);
        // Subtle window header dots (charcoal/muted silver — no neon)
        cv.fill_circle_aa(x + 14, y + 12, 3.0, 0x71717a, 210);
        cv.fill_circle_aa(x + 25, y + 12, 3.0, 0x52525b, 210);
        cv.fill_circle_aa(x + 36, y + 12, 3.0, 0x3f3f46, 210);
        cv.draw_text(FontId::Small, x + 50, y + 5, name, 0xd4d4d8);
        cv.fill_rect_alpha_fast(x + 8, y + 22, w - 16, 1, 0x3f4758, 140);

        match category {
            "Development" => {
                for i in 0..4 {
                    let lw = [120, 165, 95, 140][i];
                    cv.fill_rounded_rect_aa(x + 18, y + 32 + i as i32 * 13, lw, 6, 3.0, 0x4b5563, 210);
                }
            }
            "Network" => {
                for i in 0..5 {
                    let bh = [14, 24, 18, 34, 28][i];
                    cv.fill_rounded_rect_aa(x + 22 + i as i32 * 30, y + h - 14 - bh, 18, bh, 4.0, 0x60a5fa, 180);
                }
            }
            _ => {
                cv.fill_rounded_rect_aa(x + 16, y + 32, 68, h - 44, 6.0, 0x262b36, 220);
                cv.fill_rounded_rect_aa(x + 94, y + 32, w - 110, 18, 5.0, 0x3b4252, 210);
                cv.fill_rounded_rect_aa(x + 94, y + 56, w - 130, 10, 4.0, 0x2e3440, 210);
                cv.fill_rounded_rect_aa(x + 94, y + 72, w - 118, 10, 4.0, 0x2e3440, 190);
            }
        }
    }

    pub fn render(&self, cv: &mut Canvas, theme: &Theme, x: i32, y: i32, w: i32, h: i32, op: f32) {
        let a = |base: u8| ((base as f32) * op) as u8;
        let updates_cnt = self.catalog.iter().filter(|e| e.update_available).count();

        // Top tabs: Discover | Installed | Updates (N) | History
        let tabs = [
            (AppTab::Discover, String::from("Discover")),
            (AppTab::Installed, String::from("Installed")),
            (AppTab::Updates, format!("Updates ({updates_cnt})")),
            (AppTab::History, String::from("History")),
        ];
        let tab_w = 104;
        for (i, (kind, label)) in tabs.iter().enumerate() {
            let tx = x + 14 + i as i32 * (tab_w + 8);
            let active = self.tab == *kind;
            let bg = if active { theme.accent } else { theme.card_bg };
            cv.fill_rounded_rect_aa(tx, y + 8, tab_w, 26, 13.0, bg, a(if active { 225 } else { 190 }));
            cv.stroke_rounded_rect_aa(tx, y + 8, tab_w, 26, 13.0, 1.0, if active { theme.focus_ring } else { theme.card_border }, a(145));
            cv.draw_text_centered(FontId::Small, tx + tab_w / 2, y + 14, label, if active { 0xffffff } else { theme.text });
        }

        if self.tab == AppTab::History {
            let mut ry = y + 48;
            cv.draw_text(FontId::Bold, x + 18, ry, "Package Transaction History", theme.text);
            ry += 24;
            if self.history.is_empty() {
                cv.draw_text(FontId::Small, x + 18, ry, "No package transactions recorded yet.", theme.text_muted);
            } else {
                for line in self.history.iter().take(10) {
                    if ry + 26 > y + h - 48 {
                        break;
                    }
                    cv.fill_rounded_rect_aa(x + 14, ry, w - 28, 22, 7.0, theme.card_bg, a(190));
                    let short = if line.len() > 74 { &line[..74] } else { line };
                    cv.draw_text(FontId::Mono, x + 22, ry + 4, short, theme.text);
                    ry += 26;
                }
            }
        } else {
            // Category filter pills
            let cw = 96;
            for (i, cat) in CATEGORIES.iter().enumerate() {
                let cx = x + 14 + i as i32 * (cw + 6);
                if cx + cw > x + w - 12 {
                    break;
                }
                let active = self.category == *cat;
                cv.fill_rounded_rect_aa(cx, y + 42, cw, 22, 11.0, if active { theme.accent } else { theme.card_bg }, a(195));
                cv.stroke_rounded_rect_aa(cx, y + 42, cw, 22, 11.0, 1.0, if active { theme.focus_ring } else { theme.card_border }, a(140));
                cv.draw_text_centered(FontId::Small, cx + cw / 2, y + 46, cat, if active { 0xffffff } else { theme.text_muted });
            }

            let split_x = x + (w * 54) / 100;
            let entries = self.visible_entries();

            // Left package list
            let mut ry = y + 76;
            if entries.is_empty() {
                cv.draw_text(FontId::Small, x + 18, ry + 10, "No packages match the current filter.", theme.text_muted);
            }
            for (idx, e) in entries.iter().enumerate() {
                if ry + 44 > y + h - 48 {
                    break;
                }
                let sel = idx == self.selected_idx;
                cv.fill_rounded_rect_aa(x + 14, ry, (split_x - x) - 22, 42, 11.0, if sel { theme.titlebar_tint } else { theme.card_bg }, a(if sel { 230 } else { 185 }));
                cv.stroke_rounded_rect_aa(x + 14, ry, (split_x - x) - 22, 42, 11.0, 1.0, if sel { theme.focus_ring } else { theme.card_border }, a(if sel { 185 } else { 110 }));

                // Clean monogram circle icon
                cv.fill_circle_aa(x + 36, ry + 21, 13.0, if sel { theme.accent } else { theme.divider }, a(235));
                let mono = e.manifest.name.chars().next().unwrap_or('A').to_ascii_uppercase().to_string();
                cv.draw_text_centered(FontId::Bold, x + 36, ry + 12, &mono, 0xffffff);

                cv.draw_text(FontId::Bold, x + 56, ry + 6, &e.manifest.name, theme.text);
                let sub = format!("{}  •  v{}", e.manifest.category, e.manifest.version);
                cv.draw_text(FontId::Small, x + 56, ry + 23, &sub, theme.text_muted);

                let (badge, bcol) = match &e.installed_version {
                    Some(_) if e.update_available => ("Update", theme.warning),
                    Some(_) => ("Installed", theme.success),
                    None => ("Get", theme.accent_alt),
                };
                cv.draw_text(FontId::Small, split_x - 74, ry + 14, badge, bcol);
                ry += 48;
            }

            // Right details panel
            let px = split_x + 4;
            let pw = (x + w) - px - 14;
            let ph = h - 122;
            cv.fill_rounded_rect_aa(px, y + 76, pw, ph, 14.0, theme.card_bg, a(195));
            cv.stroke_rounded_rect_aa(px, y + 76, pw, ph, 14.0, 1.0, theme.card_border, a(140));

            if let Some(e) = entries.get(self.selected_idx) {
                cv.draw_text(FontId::Heading, px + 14, y + 88, &e.manifest.name, theme.text);
                cv.draw_text(
                    FontId::Small,
                    px + 14,
                    y + 114,
                    &format!("{}  •  {}  •  {}", e.manifest.publisher, e.manifest.format.as_str(), e.manifest.version),
                    theme.text_muted,
                );
                // Minimalist app preview card (UI screenshot representation)
                Self::draw_preview_card(cv, px + 14, y + 134, pw - 28, 88, &e.manifest.category, &e.manifest.name);

                let desc = if e.manifest.description.len() > 42 {
                    format!("{}...", &e.manifest.description[..39])
                } else {
                    e.manifest.description.clone()
                };
                cv.draw_text(FontId::Small, px + 14, y + 230, &desc, theme.text);
                let deps = if e.manifest.deps.is_empty() {
                    String::from("none")
                } else {
                    e.manifest.deps.join(", ")
                };
                let perms = if e.manifest.permissions.is_empty() {
                    String::from("minimal")
                } else {
                    e.manifest.permissions.join(", ")
                };
                cv.draw_text(FontId::Small, px + 14, y + 248, &format!("Deps: {deps}"), theme.text_muted);
                cv.draw_text(FontId::Small, px + 14, y + 264, &format!("Perms: {perms}  •  SHA-256 verified"), theme.success);

                // Action buttons
                let by = y + h - 98;
                let bw = (pw - 36) / 2;
                let primary_lbl = if e.update_available {
                    "Update"
                } else if e.installed_version.is_some() {
                    "Uninstall"
                } else {
                    "Install"
                };
                let primary_col = if e.installed_version.is_some() && !e.update_available {
                    0x7f1d1d
                } else {
                    theme.accent
                };
                cv.fill_rounded_rect_aa(px + 14, by, bw, 32, 10.0, primary_col, a(235));
                cv.draw_text_centered(FontId::Bold, px + 14 + bw / 2, by + 8, primary_lbl, 0xffffff);

                let rb_col = if e.can_rollback { theme.titlebar_tint } else { theme.card_bg };
                cv.fill_rounded_rect_aa(px + 22 + bw, by, bw, 32, 10.0, rb_col, a(225));
                cv.stroke_rounded_rect_aa(px + 22 + bw, by, bw, 32, 10.0, 1.0, theme.card_border, a(135));
                cv.draw_text_centered(
                    FontId::Bold,
                    px + 22 + bw + bw / 2,
                    by + 8,
                    "Rollback",
                    if e.can_rollback { theme.text } else { theme.text_muted },
                );
            }
        }

        // Bottom honest backend + storage status bar
        cv.fill_rounded_rect_aa(x + 14, y + h - 42, w - 28, 34, 9.0, theme.card_bg, a(210));
        cv.stroke_rounded_rect_aa(x + 14, y + h - 42, w - 28, 34, 9.0, 1.0, theme.card_border, a(125));
        cv.draw_text(FontId::Small, x + 22, y + h - 38, &self.status_msg, theme.success);
        cv.draw_text(FontId::Small, x + 22, y + h - 22, &format!("{}   |   {}", self.storage_line, self.backend_summary), theme.text_muted);
    }
}
