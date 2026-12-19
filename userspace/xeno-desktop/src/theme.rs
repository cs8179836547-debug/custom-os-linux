#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeKind {
    XenoSapphire,
    XenoCyan,
    MidnightSlate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperKind {
    XenoSilkWave,
    DeepNebula,
    CyberGrid,
    MinimalMidnight,
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    #[allow(dead_code)]
    pub kind: ThemeKind,
    pub name: &'static str,
    pub bg_top: u32,
    pub bg_bottom: u32,
    pub surface: u32,
    pub panel: u32,
    pub titlebar_active: u32,
    pub titlebar_inactive: u32,
    pub border_active: u32,
    pub border_inactive: u32,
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
            ThemeKind::XenoSapphire => Self {
                kind,
                name: "Xeno Sapphire Glass",
                bg_top: 0x010511,
                bg_bottom: 0x03112d,
                surface: 0x06142e,
                panel: 0x041026,
                titlebar_active: 0x0a214a,
                titlebar_inactive: 0x07152f,
                border_active: 0x38bdf8,
                border_inactive: 0x1e40af,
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
                bg_top: 0x04101f,
                bg_bottom: 0x0a1c30,
                surface: 0x0a1a2e,
                panel: 0x071426,
                titlebar_active: 0x0f2a44,
                titlebar_inactive: 0x0a1a2c,
                border_active: 0x06b6d4,
                border_inactive: 0x1e3a5f,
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
                bg_top: 0x070a10,
                bg_bottom: 0x111722,
                surface: 0x101622,
                panel: 0x0a0f18,
                titlebar_active: 0x1a2436,
                titlebar_inactive: 0x121926,
                border_active: 0x60a5fa,
                border_inactive: 0x334155,
                accent: 0x38bdf8,
                accent_alt: 0x818cf8,
                text: 0xe5e7eb,
                text_muted: 0x9ca3af,
                danger: 0xf43f5e,
                success: 0x34d399,
                warning: 0xfbbf24,
            },
        }
    }

    pub fn all_kinds() -> [ThemeKind; 3] {
        [ThemeKind::XenoSapphire, ThemeKind::XenoCyan, ThemeKind::MidnightSlate]
    }
}

impl WallpaperKind {
    pub fn name(self) -> &'static str {
        match self {
            WallpaperKind::XenoSilkWave => "Xeno Silk Wave",
            WallpaperKind::DeepNebula => "Deep Nebula",
            WallpaperKind::CyberGrid => "Cyber Grid",
            WallpaperKind::MinimalMidnight => "Minimal Midnight",
        }
    }

    pub fn all() -> [WallpaperKind; 4] {
        [
            WallpaperKind::XenoSilkWave,
            WallpaperKind::DeepNebula,
            WallpaperKind::CyberGrid,
            WallpaperKind::MinimalMidnight,
        ]
    }
}
