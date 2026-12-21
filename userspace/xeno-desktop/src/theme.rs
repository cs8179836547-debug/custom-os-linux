pub const XENO_VERSION: &str = "1.0.0-rc1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeKind {
    HyperCharcoal,
    HyperLight,
    HighContrast,
    XenoSapphire,
    XenoCyan,
    MidnightSlate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperKind {
    HyperMinimal,
    XenoSilkWave,
    DeepNebula,
    CyberGrid,
    MinimalMidnight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessibilityConfig {
    pub reduced_motion: bool,
    pub text_scale_pct: u16, // 100, 115, 130
    pub focus_rings: bool,
}

impl AccessibilityConfig {
    pub fn default_cfg() -> Self {
        Self {
            reduced_motion: false,
            text_scale_pct: 100,
            focus_rings: true,
        }
    }

    pub fn cycle_text_scale(&mut self) {
        self.text_scale_pct = match self.text_scale_pct {
            100 => 115,
            115 => 130,
            _ => 100,
        };
    }

    pub fn load(path: &str) -> Self {
        let mut cfg = Self::default_cfg();
        if let Ok(raw) = std::fs::read_to_string(path) {
            for line in raw.lines() {
                if let Some(v) = line.strip_prefix("reduced_motion=") {
                    cfg.reduced_motion = v.trim() == "true";
                } else if let Some(v) = line.strip_prefix("text_scale_pct=") {
                    if let Ok(n) = v.trim().parse::<u16>()
                        && matches!(n, 100 | 115 | 130)
                    {
                        cfg.text_scale_pct = n;
                    }
                } else if let Some(v) = line.strip_prefix("focus_rings=") {
                    cfg.focus_rings = v.trim() != "false";
                }
            }
        }
        cfg
    }

    pub fn save(&self, path: &str) -> std::io::Result<()> {
        let body = format!(
            "reduced_motion={}\ntext_scale_pct={}\nfocus_rings={}\n",
            self.reduced_motion, self.text_scale_pct, self.focus_rings
        );
        std::fs::write(path, body)
    }
}

/// Unified XENO OS Design System tokens across desktop shell, settings, and apps.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub kind: ThemeKind,
    pub name: &'static str,
    pub is_light: bool,
    pub bg_top: u32,
    pub bg_bottom: u32,
    pub panel: u32,
    pub glass_tint: u32,
    pub glass_alpha: u8,
    pub glass_border_top: u32,
    pub glass_border_bot: u32,
    pub window_tint: u32,
    pub titlebar_tint: u32,
    pub card_bg: u32,
    pub card_border: u32,
    pub focus_ring: u32,
    pub divider: u32,
    pub accent: u32,
    pub accent_alt: u32,
    pub text: u32,
    pub text_muted: u32,
    pub danger: u32,
    pub success: u32,
    pub warning: u32,
}

impl Theme {
    pub fn from_kind(kind: ThemeKind) -> Self {
        match kind {
            // Xiaomi HyperOS-inspired clean charcoal / soft white / subtle blue
            ThemeKind::HyperCharcoal => Self {
                kind,
                name: "Hyper Charcoal",
                is_light: false,
                bg_top: 0x111318,
                bg_bottom: 0x1b2029,
                panel: 0x161a21,
                glass_tint: 0x181c24,
                glass_alpha: 174,
                glass_border_top: 0x566175,
                glass_border_bot: 0x262c38,
                window_tint: 0x131720,
                titlebar_tint: 0x1e2431,
                card_bg: 0x1f2532,
                card_border: 0x3b4456,
                focus_ring: 0x60a5fa,
                divider: 0x4b5563,
                accent: 0x3b82f6,
                accent_alt: 0x60a5fa,
                text: 0xf4f4f6,
                text_muted: 0x9ca3af,
                danger: 0xe05252,
                success: 0x2fa873,
                warning: 0xd99b26,
            },
            // Clean HyperOS-inspired warm pearl light theme (zero harsh glare, crisp legibility)
            ThemeKind::HyperLight => Self {
                kind,
                name: "Hyper Light",
                is_light: true,
                bg_top: 0xeef1f6,
                bg_bottom: 0xdde4ee,
                panel: 0xf7f9fc,
                glass_tint: 0xf4f6fa,
                glass_alpha: 208,
                glass_border_top: 0xffffff,
                glass_border_bot: 0xc2cbd9,
                window_tint: 0xf6f8fc,
                titlebar_tint: 0xe8edf5,
                card_bg: 0xe7ecf4,
                card_border: 0xc5cedc,
                focus_ring: 0x2563eb,
                divider: 0xc8d1de,
                accent: 0x2563eb,
                accent_alt: 0x1d4ed8,
                text: 0x111827,
                text_muted: 0x4b5563,
                danger: 0xc92a2a,
                success: 0x1e7e4f,
                warning: 0xb45309,
            },
            // Accessible high-contrast theme (maximum legibility, sharp amber focus rings)
            ThemeKind::HighContrast => Self {
                kind,
                name: "High Contrast",
                is_light: false,
                bg_top: 0x000000,
                bg_bottom: 0x08080a,
                panel: 0x000000,
                glass_tint: 0x050507,
                glass_alpha: 245,
                glass_border_top: 0xffffff,
                glass_border_bot: 0xd4d4d8,
                window_tint: 0x040406,
                titlebar_tint: 0x111114,
                card_bg: 0x0f0f13,
                card_border: 0xe4e4e7,
                focus_ring: 0xfacc15,
                divider: 0xffffff,
                accent: 0x2563eb,
                accent_alt: 0xfacc15,
                text: 0xffffff,
                text_muted: 0xe4e4e7,
                danger: 0xff6b6b,
                success: 0x4ade80,
                warning: 0xfacc15,
            },
            ThemeKind::XenoSapphire => Self {
                kind,
                name: "Xeno Sapphire Glass",
                is_light: false,
                bg_top: 0x010511,
                bg_bottom: 0x03112d,
                panel: 0x041026,
                glass_tint: 0x051536,
                glass_alpha: 168,
                glass_border_top: 0x60a5fa,
                glass_border_bot: 0x1e3a8a,
                window_tint: 0x071a3e,
                titlebar_tint: 0x0d2b5c,
                card_bg: 0x0b2147,
                card_border: 0x3b82f6,
                focus_ring: 0x7dd3fc,
                divider: 0x38bdf8,
                accent: 0x0ea5e9,
                accent_alt: 0x3b82f6,
                text: 0xf1f5f9,
                text_muted: 0x94a3b8,
                danger: 0xef4444,
                success: 0x10b981,
                warning: 0xf59e0b,
            },
            ThemeKind::XenoCyan => Self {
                kind,
                name: "Xeno Cyan Dark",
                is_light: false,
                bg_top: 0x04101f,
                bg_bottom: 0x0a1c30,
                panel: 0x071426,
                glass_tint: 0x081a30,
                glass_alpha: 175,
                glass_border_top: 0x38bdf8,
                glass_border_bot: 0x1e3a5f,
                window_tint: 0x0a1e33,
                titlebar_tint: 0x102d48,
                card_bg: 0x0d253d,
                card_border: 0x256380,
                focus_ring: 0x38bdf8,
                divider: 0x06b6d4,
                accent: 0x06b6d4,
                accent_alt: 0x38bdf8,
                text: 0xe2e8f0,
                text_muted: 0x94a3b8,
                danger: 0xef4444,
                success: 0x10b981,
                warning: 0xf59e0b,
            },
            ThemeKind::MidnightSlate => Self {
                kind,
                name: "Midnight Slate",
                is_light: false,
                bg_top: 0x070a10,
                bg_bottom: 0x111722,
                panel: 0x0a0f18,
                glass_tint: 0x0f1520,
                glass_alpha: 185,
                glass_border_top: 0x64748b,
                glass_border_bot: 0x283244,
                window_tint: 0x101622,
                titlebar_tint: 0x1a2436,
                card_bg: 0x172030,
                card_border: 0x3b485e,
                focus_ring: 0x60a5fa,
                divider: 0x475569,
                accent: 0x3b82f6,
                accent_alt: 0x818cf8,
                text: 0xe5e7eb,
                text_muted: 0x9ca3af,
                danger: 0xf43f5e,
                success: 0x34d399,
                warning: 0xfbbf24,
            },
        }
    }

    pub fn all_kinds() -> [ThemeKind; 6] {
        [
            ThemeKind::HyperCharcoal,
            ThemeKind::HyperLight,
            ThemeKind::HighContrast,
            ThemeKind::XenoSapphire,
            ThemeKind::XenoCyan,
            ThemeKind::MidnightSlate,
        ]
    }
}

impl WallpaperKind {
    pub fn name(self) -> &'static str {
        match self {
            WallpaperKind::HyperMinimal => "Hyper Minimal",
            WallpaperKind::XenoSilkWave => "Xeno Silk Wave",
            WallpaperKind::DeepNebula => "Deep Nebula",
            WallpaperKind::CyberGrid => "Cyber Grid",
            WallpaperKind::MinimalMidnight => "Minimal Midnight",
        }
    }

    pub fn all() -> [WallpaperKind; 5] {
        [
            WallpaperKind::HyperMinimal,
            WallpaperKind::XenoSilkWave,
            WallpaperKind::DeepNebula,
            WallpaperKind::CyberGrid,
            WallpaperKind::MinimalMidnight,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessibility_config_roundtrip_and_scale_cycle() {
        let mut cfg = AccessibilityConfig::default_cfg();
        assert_eq!(cfg.text_scale_pct, 100);
        cfg.cycle_text_scale();
        assert_eq!(cfg.text_scale_pct, 115);
        cfg.cycle_text_scale();
        assert_eq!(cfg.text_scale_pct, 130);
        cfg.cycle_text_scale();
        assert_eq!(cfg.text_scale_pct, 100);
        cfg.reduced_motion = true;
        cfg.text_scale_pct = 115;
        let path = format!("/tmp/xeno_ui_cfg_test_{}.conf", std::process::id());
        cfg.save(&path).unwrap();
        let loaded = AccessibilityConfig::load(&path);
        assert!(loaded.reduced_motion);
        assert_eq!(loaded.text_scale_pct, 115);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn themes_have_distinct_light_and_high_contrast_palettes() {
        let dark = Theme::from_kind(ThemeKind::HyperCharcoal);
        let light = Theme::from_kind(ThemeKind::HyperLight);
        let hc = Theme::from_kind(ThemeKind::HighContrast);
        assert!(!dark.is_light);
        assert!(light.is_light);
        assert!(!hc.is_light);
        assert_ne!(light.text, dark.text);
        assert_eq!(hc.focus_ring, 0xfacc15);
    }
}
