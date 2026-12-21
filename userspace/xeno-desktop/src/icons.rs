use crate::gfx::Canvas;

/// Unified `乂` emblem shared across Boot Splash, Top Bar, Lock Screen, and About XENO OS.
pub fn draw_yi_brand_mark(cv: &mut Canvas, cx: i32, cy: i32, size: i32, col_left: u32, col_right: u32) {
    let half = size as f32 * 0.5;
    let thick = (size as f32 * 0.115).max(1.2);
    let steps = 16usize;
    let eval = |p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), t: f32| -> (f32, f32) {
        let u = 1.0 - t;
        (
            u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0,
            u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1,
        )
    };
    let draw_curve = |cv: &mut Canvas, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), col: u32| {
        for i in 0..steps {
            let t0 = i as f32 / steps as f32;
            let t1 = (i + 1) as f32 / steps as f32;
            let a = eval(p0, p1, p2, t0);
            let b = eval(p0, p1, p2, t1);
            let taper = 0.65 + 0.45 * (((t0 + t1) * 0.5) * std::f32::consts::PI).sin();
            cv.draw_line_aa(
                cx + (a.0 * half).round() as i32,
                cy + (a.1 * half).round() as i32,
                cx + (b.0 * half).round() as i32,
                cy + (b.1 * half).round() as i32,
                thick * taper,
                col,
                250,
            );
        }
    };
    draw_curve(cv, (-0.58, -0.66), (-0.16, 0.14), (0.86, 0.78), col_left);
    draw_curve(cv, (0.58, -0.78), (0.24, 0.14), (-0.82, 0.74), col_right);
}

/// Graceful fallback badge for missing or unknown `.desktop` application icons.
pub fn draw_fallback_app_icon(cv: &mut Canvas, cx: i32, cy: i32, r: f32, letter: char, bg: u32, fg: u32) {
    cv.fill_circle_aa(cx, cy, r, bg, 235);
    cv.stroke_circle_aa(cx, cy, r, 1.1, fg, 130);
    let label = letter.to_ascii_uppercase().to_string();
    cv.draw_text_centered(crate::ttf::FontId::Bold, cx, cy - 8, &label, fg);
}

pub fn draw_home_icon(cv: &mut Canvas, cx: i32, cy: i32, s: i32, col: u32) {
    let hs = s as f32 * 0.5;
    // Roof triangle
    for y in (-s / 2)..=0 {
        let frac = (y + s / 2) as f32 / hs;
        let hw = (frac * (hs + 2.0)) as i32;
        cv.fill_rect(cx - hw, cy + y - 1, hw * 2 + 1, 1, col, 255);
    }
    // House body with arched door cutout
    let bw = (s as f32 * 0.68) as i32;
    let bh = (s as f32 * 0.44) as i32;
    let bx = cx - bw / 2;
    let by = cy;
    for py in by..(by + bh) {
        for px in bx..(bx + bw) {
            let in_door = (px - cx).abs() < 3 && py >= by + bh - 6;
            if !in_door {
                cv.blend_px(px, py, col, 255);
            }
        }
    }
}

pub fn draw_apps_icon(cv: &mut Canvas, cx: i32, cy: i32, s: i32, col: u32) {
    let off = (s as f32 * 0.24) as i32;
    let r = (s as f32 * 0.16).max(2.5);
    for (dx, dy) in [(-off, -off), (off, -off), (-off, off), (off, off)] {
        cv.fill_circle_aa(cx + dx, cy + dy, r, col, 255);
    }
}

pub fn draw_folder_icon(cv: &mut Canvas, cx: i32, cy: i32, s: i32, body: u32, tab: u32) {
    let w = (s as f32 * 0.92) as i32;
    let h = (s as f32 * 0.66) as i32;
    let x = cx - w / 2;
    let y = cy - h / 2 + 1;
    // Tab
    cv.fill_rounded_rect_aa(x, y - 3, w * 42 / 100, 7, 2.5, tab, 255);
    // Main body
    cv.fill_rounded_rect_aa(x, y, w, h, 4.0, body, 255);
    // Top subtle highlight
    cv.fill_rounded_rect_aa(x + 2, y + 2, w - 4, 3, 1.5, 0xffffff, 70);
}

pub fn draw_globe_icon(cv: &mut Canvas, cx: i32, cy: i32, r: f32, col: u32) {
    cv.stroke_circle_aa(cx, cy, r, 1.6, col, 255);
    // Equator
    cv.fill_rect(cx - r as i32 + 1, cy, (r * 2.0) as i32 - 2, 1, col, 220);
    // Inner latitude lines
    let ly = (r * 0.45) as i32;
    let lw = (r * 0.85) as i32;
    cv.fill_rect(cx - lw, cy - ly, lw * 2, 1, col, 180);
    cv.fill_rect(cx - lw, cy + ly, lw * 2, 1, col, 180);
    // Vertical meridian ellipse
    for a in 0..72 {
        let ang = (a as f32 / 72.0) * std::f32::consts::TAU;
        let px = cx + (ang.cos() * r * 0.48).round() as i32;
        let py = cy + (ang.sin() * r).round() as i32;
        cv.blend_px(px, py, col, 220);
    }
    cv.fill_rect(cx, cy - r as i32 + 1, 1, (r * 2.0) as i32 - 2, col, 180);
}

pub fn draw_gear_icon(cv: &mut Canvas, cx: i32, cy: i32, r: f32, col: u32) {
    let ir = r * 0.72;
    let hole = r * 0.34;
    let max_i = (r + 2.0) as i32;
    for dy in -max_i..=max_i {
        for dx in -max_i..=max_i {
            let fx = dx as f32;
            let fy = dy as f32;
            let dist = (fx * fx + fy * fy).sqrt();
            let ang = fy.atan2(fx);
            let tooth = ((ang * 8.0).cos() * 0.5 + 0.5).powf(0.5);
            let outer = ir + (r - ir) * if tooth > 0.55 { 1.0 } else { 0.0 };
            let a_out = (outer - dist + 0.7).clamp(0.0, 1.0);
            let a_in = (dist - hole + 0.7).clamp(0.0, 1.0);
            let a = a_out.min(a_in);
            if a > 0.02 {
                cv.blend_px(cx + dx, cy + dy, col, (a * 255.0) as u8);
            }
        }
    }
}

pub fn draw_power_icon(cv: &mut Canvas, cx: i32, cy: i32, r: f32, col: u32) {
    let max_i = (r + 2.0) as i32;
    for dy in -max_i..=max_i {
        for dx in -max_i..=max_i {
            let fx = dx as f32;
            let fy = dy as f32;
            let dist = (fx * fx + fy * fy).sqrt();
            // Gap at the top for the vertical stem
            if fy < -r * 0.15 && fx.abs() < r * 0.38 {
                continue;
            }
            let d_ring = (dist - r).abs();
            if d_ring < 1.8 {
                let a = ((1.8 - d_ring) / 1.0).clamp(0.0, 1.0);
                cv.blend_px(cx + dx, cy + dy, col, (a * 255.0) as u8);
            }
        }
    }
    cv.fill_rounded_rect_aa(cx - 1, cy - r as i32 - 2, 3, (r * 0.95) as i32, 1.0, col, 255);
}

pub fn draw_wifi_icon(cv: &mut Canvas, cx: i32, cy: i32, col: u32) {
    cv.fill_circle_aa(cx, cy + 5, 1.6, col, 255);
    for rad in [4.5f32, 8.0f32, 11.5f32] {
        for step in -35..=35 {
            let ang = -std::f32::consts::FRAC_PI_2 + (step as f32 / 35.0) * 0.78;
            let px = cx + (ang.cos() * rad).round() as i32;
            let py = cy + 5 + (ang.sin() * rad).round() as i32;
            cv.blend_px(px, py, col, 235);
            cv.blend_px(px, py - 1, col, 120);
        }
    }
}

pub fn draw_bluetooth_icon(cv: &mut Canvas, cx: i32, cy: i32, col: u32) {
    cv.draw_line_aa(cx, cy - 6, cx, cy + 6, 1.3, col, 240);
    cv.draw_line_aa(cx, cy - 6, cx + 4, cy - 3, 1.2, col, 240);
    cv.draw_line_aa(cx + 4, cy - 3, cx - 4, cy + 3, 1.2, col, 240);
    cv.draw_line_aa(cx, cy + 6, cx + 4, cy + 3, 1.2, col, 240);
    cv.draw_line_aa(cx + 4, cy + 3, cx - 4, cy - 3, 1.2, col, 240);
}

pub fn draw_battery_icon(cv: &mut Canvas, x: i32, y: i32, pct: f32, col: u32) {
    cv.stroke_rounded_rect_aa(x, y, 20, 11, 2.0, 1.2, col, 230);
    cv.fill_rect(x + 20, y + 3, 2, 5, col, 210);
    let fill_w = ((15.0 * pct.clamp(0.1, 1.0)).round() as i32).max(2);
    cv.fill_rect(x + 2, y + 2, fill_w, 7, col, 235);
}

pub fn draw_chevron_down(cv: &mut Canvas, cx: i32, cy: i32, col: u32) {
    cv.draw_line_aa(cx - 4, cy - 2, cx, cy + 2, 1.4, col, 230);
    cv.draw_line_aa(cx, cy + 2, cx + 4, cy - 2, 1.4, col, 230);
}

pub fn draw_pulse_icon(cv: &mut Canvas, x: i32, cy: i32, col: u32) {
    let pts = [
        (0, 0),
        (10, 0),
        (14, -8),
        (19, 10),
        (24, -13),
        (29, 7),
        (33, -2),
        (37, 0),
        (48, 0),
    ];
    for w in pts.windows(2) {
        cv.draw_line_aa(x + w[0].0, cy + w[0].1, x + w[1].0, cy + w[1].1, 1.8, col, 255);
    }
    // Soft cyan glow behind peak
    cv.fill_circle_aa(x + 24, cy - 2, 10.0, col, 35);
}

pub fn draw_weather_sun_cloud(cv: &mut Canvas, cx: i32, cy: i32) {
    // Sun glow
    cv.fill_circle_aa(cx - 6, cy - 5, 19.0, 0xfbbf24, 42);
    cv.fill_circle_aa(cx - 6, cy - 5, 12.0, 0xfacc15, 255);
    cv.fill_circle_aa(cx - 8, cy - 7, 8.0, 0xfef08a, 180);
    // Soft layered white cloud
    cv.fill_circle_aa(cx + 2, cy + 4, 9.5, 0xe2e8f0, 245);
    cv.fill_circle_aa(cx + 12, cy + 6, 7.5, 0xf1f5f9, 245);
    cv.fill_circle_aa(cx - 6, cy + 7, 7.0, 0xcbd5e1, 245);
    cv.fill_rounded_rect_aa(cx - 12, cy + 5, 30, 10, 5.0, 0xf1f5f9, 245);
}

pub fn draw_pin_icon(cv: &mut Canvas, cx: i32, cy: i32, col: u32) {
    cv.fill_circle_aa(cx, cy - 2, 3.8, col, 240);
    cv.draw_line_aa(cx - 2, cy, cx, cy + 5, 1.4, col, 240);
    cv.draw_line_aa(cx + 2, cy, cx, cy + 5, 1.4, col, 240);
    cv.fill_circle_aa(cx, cy - 2, 1.4, 0x0b162d, 255);
}

pub fn draw_terminal_glyph(cv: &mut Canvas, cx: i32, cy: i32, scale: f32, col: u32) {
    let d = (7.0 * scale) as i32;
    let t = (2.1 * scale).max(1.4);
    cv.draw_line_aa(cx - d, cy - d + 1, cx, cy, t, col, 255);
    cv.draw_line_aa(cx, cy, cx - d, cy + d - 1, t, col, 255);
    cv.draw_line_aa(cx + 1, cy + d, cx + d + 3, cy + d, t, col, 255);
}

pub fn draw_toggle_glyph(cv: &mut Canvas, cx: i32, cy: i32, scale: f32) {
    let w = (24.0 * scale) as i32;
    let h = (13.0 * scale) as i32;
    cv.fill_rounded_rect_aa(cx - w / 2, cy - h / 2, w, h, h as f32 / 2.0, 0x93c5fd, 210);
    cv.fill_circle_aa(cx + w / 4, cy, h as f32 * 0.42, 0xffffff, 255);
}

pub fn draw_shield_glyph(cv: &mut Canvas, cx: i32, cy: i32, scale: f32, col: u32) {
    let r = 9.0 * scale;
    for dy in -(r as i32)..=(r as i32 + 2) {
        let fy = dy as f32 / r;
        let hw = if fy < 0.0 { r * 0.85 } else { r * 0.85 * (1.0 - fy * 0.92).max(0.0) };
        let hi = hw as i32;
        if hi > 0 {
            cv.fill_rect(cx - hi, cy + dy, hi * 2 + 1, 1, col, 255);
        }
    }
    // Checkmark inside shield
    let c = (3.5 * scale) as i32;
    cv.draw_line_aa(cx - c, cy, cx - 1, cy + c - 1, 1.8 * scale, 0xffffff, 255);
    cv.draw_line_aa(cx - 1, cy + c - 1, cx + c + 1, cy - c + 1, 1.8 * scale, 0xffffff, 255);
}

pub fn draw_windows_glyph(cv: &mut Canvas, cx: i32, cy: i32, scale: f32, col: u32) {
    let w = (16.0 * scale) as i32;
    let h = (13.0 * scale) as i32;
    cv.stroke_rounded_rect_aa(cx - w / 2, cy - h / 2, w, h, 2.5, 1.5, col, 240);
    cv.draw_line_aa(cx - w / 2 - 4, cy - h / 2 + 2, cx - w / 2 - 4, cy + h / 2 - 2, 1.3, col, 200);
    cv.draw_line_aa(cx + w / 2 + 4, cy - h / 2 + 2, cx + w / 2 + 4, cy + h / 2 - 2, 1.3, col, 200);
}

pub fn draw_speaker_glyph(cv: &mut Canvas, cx: i32, cy: i32, scale: f32, col: u32) {
    let s = scale;
    cv.fill_rect(cx - (6.0 * s) as i32, cy - (3.0 * s) as i32, (4.0 * s) as i32, (6.0 * s) as i32, col, 255);
    for dy in -(6.0 * s) as i32..=(6.0 * s) as i32 {
        let frac = 1.0 - (dy.abs() as f32 / (6.5 * s));
        let len = (frac * 5.0 * s).max(1.0) as i32;
        cv.fill_rect(cx - (2.0 * s) as i32, cy + dy, len, 1, col, 255);
    }
    // Small slash indicating muted / no audio hardware attached
    cv.draw_line_aa(cx + (4.0 * s) as i32, cy - (4.0 * s) as i32, cx + (8.0 * s) as i32, cy + (4.0 * s) as i32, 1.4, col, 210);
}

pub fn draw_radar_glyph(cv: &mut Canvas, cx: i32, cy: i32, scale: f32, col: u32) {
    cv.stroke_circle_aa(cx, cy, 8.5 * scale, 1.4, col, 220);
    cv.fill_circle_aa(cx, cy, 2.5 * scale, col, 255);
    cv.draw_line_aa(cx, cy, cx + (6.0 * scale) as i32, cy - (5.0 * scale) as i32, 1.6, 0x86efac, 255);
}

pub fn draw_a_logo_glyph(cv: &mut Canvas, cx: i32, cy: i32, scale: f32, col: u32) {
    let h = (9.0 * scale) as i32;
    let w = (8.0 * scale) as i32;
    cv.draw_line_aa(cx, cy - h, cx - w, cy + h, 2.4 * scale, col, 255);
    cv.draw_line_aa(cx, cy - h, cx + w, cy + h, 2.4 * scale, col, 255);
    cv.draw_line_aa(cx - w / 2, cy + h / 4, cx + w / 2, cy + h / 4, 2.0 * scale, col, 255);
}
