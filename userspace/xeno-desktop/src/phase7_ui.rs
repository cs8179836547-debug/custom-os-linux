use xeno_hal::{Capability, HardwareSnapshot};

use crate::apps::ClockDisplay;
use crate::gfx::Canvas;
use crate::icons;
use crate::theme::{Theme, XENO_VERSION};
use crate::ttf::{self, FontId};

fn short(s: &str, max_c: usize) -> String {
    if s.chars().count() > max_c {
        format!("{}...", s.chars().take(max_c.saturating_sub(3)).collect::<String>())
    } else {
        s.to_string()
    }
}

/// HyperOS-inspired Quick Settings Control Centre driven strictly by real `xeno-hal` state.
#[allow(clippy::too_many_arguments)]
pub fn render_quick_settings(
    cv: &mut Canvas,
    theme: &Theme,
    hal: &HardwareSnapshot,
    bus_connected: bool,
    bus_services_ok: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    anim: f32,
) {
    if anim <= 0.02 {
        return;
    }
    let a = |base: u8| ((base as f32) * anim) as u8;
    cv.draw_frosted_glass_window(x, y, w, h, 22.0, theme.panel, if theme.is_light { 228 } else { 196 }, theme.glass_border_top, theme.glass_border_bot, anim);
    cv.draw_text(FontId::Bold, x + 22, y + 18, "Quick Settings", theme.text);
    let bus_lbl = if bus_connected {
        format!("Bus {bus_services_ok}/12")
    } else {
        "HAL fallback".into()
    };
    cv.draw_text(
        FontId::Small,
        x + w - 104,
        y + 20,
        &bus_lbl,
        if bus_connected { theme.success } else { theme.text_muted },
    );

    // 2x2 real hardware status tiles
    let tw = (w - 52) / 2;
    let th = 58;
    let tiles: [(&str, String, bool); 4] = [
        match &hal.wifi {
            Capability::Available(wi) => ("Wi-Fi", format!("{} ({})", wi.interface, wi.operstate), true),
            Capability::Unavailable(_) => ("Wi-Fi", "No adapter".into(), false),
            Capability::PermissionDenied(_) => ("Wi-Fi", "Restricted".into(), false),
        },
        match &hal.bluetooth {
            Capability::Available(bt) => ("Bluetooth", format!("{} ready", bt.controllers.len()), true),
            Capability::Unavailable(_) => ("Bluetooth", "No adapter".into(), false),
            Capability::PermissionDenied(_) => ("Bluetooth", "Restricted".into(), false),
        },
        match &hal.battery {
            Capability::Available(b) => ("Battery", format!("{}% {}", b.capacity_pct, b.status), true),
            Capability::Unavailable(_) => ("Power", "AC / No battery".into(), false),
            Capability::PermissionDenied(_) => ("Battery", "Restricted".into(), false),
        },
        match &hal.audio {
            Capability::Available(au) => ("Audio", format!("{} card(s)", au.cards.len()), true),
            Capability::Unavailable(_) => ("Audio", "No device".into(), false),
            Capability::PermissionDenied(_) => ("Audio", "Restricted".into(), false),
        },
    ];

    for (i, (title, sub, active)) in tiles.iter().enumerate() {
        let col = (i % 2) as i32;
        let row = (i / 2) as i32;
        let tx = x + 20 + col * (tw + 12);
        let ty = y + 48 + row * (th + 10);
        let bg = if *active { theme.accent } else { theme.card_bg };
        let bg_a = if *active { a(210) } else { a(195) };
        cv.fill_rounded_rect_aa(tx, ty, tw, th, 14.0, bg, bg_a);
        cv.stroke_rounded_rect_aa(tx, ty, tw, th, 14.0, 1.0, if *active { theme.focus_ring } else { theme.card_border }, a(140));
        cv.draw_text(FontId::Bold, tx + 14, ty + 11, title, if *active { 0xffffff } else { theme.text });
        cv.draw_text(FontId::Small, tx + 14, ty + 32, &short(sub, 18), if *active { 0xeff6ff } else { theme.text_muted });
    }

    // Display brightness control (strictly real sysfs backlight!)
    let by = y + 188;
    let bar_w = w - 40;
    cv.fill_rounded_rect_aa(x + 20, by, bar_w, 52, 14.0, theme.card_bg, a(190));
    cv.stroke_rounded_rect_aa(x + 20, by, bar_w, 52, 14.0, 1.0, theme.card_border, a(130));
    match &hal.backlight {
        Capability::Available(bl) => {
            let tag = if bl.writable {
                format!("Brightness  {}%  ({}  - / +)", bl.percent, bl.device)
            } else {
                format!("Brightness  {}%  (read-only)", bl.percent)
            };
            cv.draw_text(FontId::Small, x + 34, by + 10, &short(&tag, 38), theme.text);
            let tr_w = bar_w - 28;
            cv.fill_rounded_rect_aa(x + 34, by + 32, tr_w, 8, 4.0, theme.divider, a(200));
            let fw = ((tr_w as f32) * (bl.percent as f32 / 100.0).clamp(0.05, 1.0)) as i32;
            cv.fill_rounded_rect_aa(x + 34, by + 32, fw, 8, 4.0, theme.accent, a(240));
        }
        _ => {
            cv.draw_text(FontId::Small, x + 34, by + 10, "Brightness", theme.text);
            cv.draw_text(FontId::Small, x + 34, by + 29, "No backlight hardware detected", theme.text_muted);
        }
    }

    // Thermal / Sensor summary
    let sy = by + 62;
    let therm_line = if let Some(t) = hal.sensors.thermals.first() {
        format!("Thermal: {}  {:.1}°C", t.label, t.temp_c)
    } else {
        "Thermal: No sensor exposed".into()
    };
    let sleep_line = if hal.sleep_states.is_empty() {
        "Sleep: unavailable".into()
    } else {
        format!("Sleep: {}", hal.sleep_states.join(", "))
    };
    cv.draw_text(FontId::Small, x + 24, sy, &therm_line, theme.text_muted);
    cv.draw_text(FontId::Small, x + 24, sy + 18, &sleep_line, theme.text_muted);

    // Action pills: Lock | Sleep | Settings
    let ay = y + h - 52;
    let aw = (w - 56) / 3;
    for (i, label) in ["Lock", "Sleep", "Settings"].iter().enumerate() {
        let ax = x + 20 + i as i32 * (aw + 8);
        cv.fill_rounded_rect_aa(ax, ay, aw, 34, 12.0, theme.card_bg, a(215));
        cv.stroke_rounded_rect_aa(ax, ay, aw, 34, 12.0, 1.0, theme.card_border, a(150));
        cv.draw_text_centered(FontId::Bold, ax + aw / 2, ay + 8, label, theme.text);
    }
}

/// Clean HyperOS-inspired lock screen with unified `乂` mark, live clock, date, and session unlock control.
pub fn render_lock_screen(
    cv: &mut Canvas,
    theme: &Theme,
    clk: &ClockDisplay,
    user: &str,
    anim: f32,
) {
    if anim <= 0.02 {
        return;
    }
    let w = cv.width as i32;
    let h = cv.height as i32;
    let a = |base: u8| ((base as f32) * anim) as u8;
    cv.fill_rect_alpha_fast(0, 0, w, h, if theme.is_light { 0xeef1f6 } else { 0x0e1015 }, a(246));

    let cx = w / 2;
    let cy = h / 2;
    icons::draw_yi_brand_mark(cv, cx, cy - 216, 30, theme.text, theme.accent_alt);
    let font = ttf::atlas();
    let tw = font.measure(FontId::Hero, &clk.hh_mm);
    font.draw(cv, FontId::Hero, cx - tw / 2, cy - 166, &clk.hh_mm, theme.text, a(255));
    font.draw_centered(cv, FontId::Subtitle, cx, cy - 88, &clk.long_date, theme.text_muted, a(235));

    // User avatar circle + name
    cv.fill_circle_aa(cx, cy + 12, 34.0, theme.card_bg, a(240));
    cv.stroke_circle_aa(cx, cy + 12, 34.0, 1.5, theme.card_border, a(190));
    cv.draw_text_centered(FontId::Heading, cx, cy - 2, &user.chars().next().unwrap_or('X').to_ascii_uppercase().to_string(), theme.text);
    cv.draw_text_centered(FontId::Bold, cx, cy + 56, user, theme.text);

    // Unlock button pill
    cv.fill_rounded_rect_aa(cx - 96, cy + 92, 192, 40, 20.0, theme.accent, a(230));
    cv.stroke_rounded_rect_aa(cx - 96, cy + 92, 192, 40, 20.0, 1.2, theme.focus_ring, a(190));
    cv.draw_text_centered(FontId::Bold, cx, cy + 103, "Unlock Session", 0xffffff);
    cv.draw_text_centered(FontId::Small, cx, cy + 146, "Press Enter or click to unlock", theme.text_muted);
    cv.draw_text_centered(FontId::Small, cx, h - 38, &format!("XENO OS  {XENO_VERSION}"), theme.text_muted);
}
