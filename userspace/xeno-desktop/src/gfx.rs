use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use crate::theme::{Theme, WallpaperKind};
use crate::ttf::{self, FontId};

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u32>,
}

fn load_ppm_scaled(path: &str, tw: usize, th: usize) -> Option<Vec<u32>> {
    let raw = fs::read(path).ok()?;
    if !raw.starts_with(b"P6") {
        return None;
    }
    // Parse header tokens skipping comments
    let mut i = 2usize;
    let mut tokens = Vec::with_capacity(3);
    while tokens.len() < 3 && i < raw.len() {
        while i < raw.len() && raw[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < raw.len() && raw[i] == b'#' {
            while i < raw.len() && raw[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let start = i;
        while i < raw.len() && !raw[i].is_ascii_whitespace() {
            i += 1;
        }
        if start < i {
            tokens.push(std::str::from_utf8(&raw[start..i]).ok()?.parse::<usize>().ok()?);
        }
    }
    if tokens.len() < 3 || tokens[2] != 255 {
        return None;
    }
    let sw = tokens[0];
    let sh = tokens[1];
    // Single whitespace separator after maxval
    i += 1;
    let data = &raw[i..];
    if data.len() < sw * sh * 3 {
        return None;
    }
    let mut out = vec![0u32; tw * th];
    if sw == tw && sh == th {
        for p in 0..(tw * th) {
            let r = data[p * 3] as u32;
            let g = data[p * 3 + 1] as u32;
            let b = data[p * 3 + 2] as u32;
            out[p] = (r << 16) | (g << 8) | b;
        }
    } else {
        for y in 0..th {
            let sy = y * sh / th;
            for x in 0..tw {
                let sx = x * sw / tw;
                let off = (sy * sw + sx) * 3;
                out[y * tw + x] =
                    ((data[off] as u32) << 16) | ((data[off + 1] as u32) << 8) | (data[off + 2] as u32);
            }
        }
    }
    Some(out)
}

fn rounded_sdf(lx: f32, ly: f32, w: f32, h: f32, r: f32) -> f32 {
    let hw = w * 0.5;
    let hh = h * 0.5;
    let qx = (lx - hw).abs() - (hw - r);
    let qy = (ly - hh).abs() - (hh - r);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; width * height],
        }
    }

    pub fn build_wallpaper_buffer(width: usize, height: usize, theme: &Theme, wp: WallpaperKind) -> Vec<u32> {
        if wp == WallpaperKind::XenoSilkWave {
            for candidate in [
                "/usr/share/xeno/wallpaper.ppm",
                "configs/xeno/assets/xeno_wave_1280x800.ppm",
                "../../configs/xeno/assets/xeno_wave_1280x800.ppm",
            ] {
                if Path::new(candidate).exists()
                    && let Some(buf) = load_ppm_scaled(candidate, width, height)
                {
                    return buf;
                }
            }
        }
        let mut tmp = Canvas::new(width, height);
        tmp.draw_procedural_wallpaper(theme, wp);
        tmp.pixels
    }

    #[inline]
    pub fn blend_px(&mut self, x: i32, y: i32, color: u32, alpha: u8) {
        if alpha == 0 || x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let idx = y as usize * self.width + x as usize;
        if alpha == 255 {
            self.pixels[idx] = color;
            return;
        }
        let bg = self.pixels[idx];
        let a = alpha as u32;
        let inv = 255 - a;
        let r = (((color >> 16) & 0xff) * a + ((bg >> 16) & 0xff) * inv) / 255;
        let g = (((color >> 8) & 0xff) * a + ((bg >> 8) & 0xff) * inv) / 255;
        let b = ((color & 0xff) * a + (bg & 0xff) * inv) / 255;
        self.pixels[idx] = (r << 16) | (g << 8) | b;
    }

    #[inline]
    pub fn lerp_color(c1: u32, c2: u32, t: f32) -> u32 {
        let t = t.clamp(0.0, 1.0);
        let r1 = ((c1 >> 16) & 0xff) as f32;
        let g1 = ((c1 >> 8) & 0xff) as f32;
        let b1 = (c1 & 0xff) as f32;
        let r2 = ((c2 >> 16) & 0xff) as f32;
        let g2 = ((c2 >> 8) & 0xff) as f32;
        let b2 = (c2 & 0xff) as f32;
        let r = (r1 + (r2 - r1) * t) as u32;
        let g = (g1 + (g2 - g1) * t) as u32;
        let b = (b1 + (b2 - b1) * t) as u32;
        (r << 16) | (g << 8) | b
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32, alpha: u8) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32);
        let y1 = (y + h).min(self.height as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend_px(px, py, color, alpha);
            }
        }
    }

    pub fn fill_rounded_rect_aa(&mut self, x: i32, y: i32, w: i32, h: i32, r: f32, color: u32, alpha: u8) {
        let wf = w as f32;
        let hf = h as f32;
        let rf = r.min(wf * 0.5).min(hf * 0.5).max(0.0);
        let x0 = (x - 1).max(0);
        let y0 = (y - 1).max(0);
        let x1 = (x + w + 1).min(self.width as i32);
        let y1 = (y + h + 1).min(self.height as i32);
        for py in y0..y1 {
            let ly = (py - y) as f32 + 0.5;
            for px in x0..x1 {
                let lx = (px - x) as f32 + 0.5;
                let d = rounded_sdf(lx, ly, wf, hf, rf);
                if d < 0.7 {
                    let cov = ((0.7 - d) / 1.4).clamp(0.0, 1.0);
                    let ea = (cov * alpha as f32) as u8;
                    self.blend_px(px, py, color, ea);
                }
            }
        }
    }

    pub fn stroke_rounded_rect_aa(&mut self, x: i32, y: i32, w: i32, h: i32, r: f32, thick: f32, color: u32, alpha: u8) {
        let wf = w as f32;
        let hf = h as f32;
        let rf = r.min(wf * 0.5).min(hf * 0.5).max(0.0);
        let x0 = (x - 2).max(0);
        let y0 = (y - 2).max(0);
        let x1 = (x + w + 2).min(self.width as i32);
        let y1 = (y + h + 2).min(self.height as i32);
        let ht = thick * 0.5;
        for py in y0..y1 {
            let ly = (py - y) as f32 + 0.5;
            for px in x0..x1 {
                let lx = (px - x) as f32 + 0.5;
                let d = rounded_sdf(lx, ly, wf, hf, rf).abs();
                if d < ht + 0.7 {
                    let cov = ((ht + 0.7 - d) / 1.1).clamp(0.0, 1.0);
                    let ea = (cov * alpha as f32) as u8;
                    self.blend_px(px, py, color, ea);
                }
            }
        }
    }

    /// Ultra-fast frosted liquid-glass window panel with real backdrop sampling (4px block blur),
    /// translucent sapphire veil, top specular glass sheen, inner bevel highlight, and gradient rim.
    pub fn draw_frosted_glass_window(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        r: f32,
        tint: u32,
        tint_alpha: u8,
        border_top: u32,
        border_bot: u32,
        opacity: f32,
    ) {
        if w <= 4 || h <= 4 || opacity <= 0.02 {
            return;
        }
        let op = opacity.clamp(0.0, 1.0);
        let cw = self.width as i32;
        let ch = self.height as i32;
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(cw);
        let y1 = (y + h).min(ch);
        if x1 <= x0 || y1 <= y0 {
            return;
        }

        // Soft ambient drop shadow
        let sh_a = (72.0 * op) as u8;
        self.fill_rect_alpha_fast(x + 8, y + h, (w - 16).max(0), 6, 0x000008, sh_a);
        self.fill_rect_alpha_fast(x + 14, y + h + 6, (w - 28).max(0), 4, 0x000008, sh_a / 2);

        // Downsampled 1/4-res box-blur of the underlying wallpaper region (fast & silky!)
        let bw = (((x1 - x0) + 3) / 4).max(1) as usize;
        let bh = (((y1 - y0) + 3) / 4).max(1) as usize;
        let mut small = vec![(0u32, 0u32, 0u32); bw * bh];
        for by in 0..bh {
            let py = (y0 + by as i32 * 4).min(ch - 1) as usize;
            let row = py * self.width;
            for bx in 0..bw {
                let px = (x0 + bx as i32 * 4).min(cw - 1) as usize;
                let c = self.pixels[row + px];
                small[by * bw + bx] = ((c >> 16) & 0xff, (c >> 8) & 0xff, c & 0xff);
            }
        }
        // Horizontal + vertical 3-tap blur pass on tiny buffer (~1% pixels -> <0.15ms!)
        let mut tmp = vec![(0u32, 0u32, 0u32); bw * bh];
        for by in 0..bh {
            let r_off = by * bw;
            for bx in 0..bw {
                let l = small[r_off + bx.saturating_sub(1)];
                let m = small[r_off + bx];
                let rt = small[r_off + (bx + 1).min(bw - 1)];
                tmp[r_off + bx] = ((l.0 + m.0 * 2 + rt.0) >> 2, (l.1 + m.1 * 2 + rt.1) >> 2, (l.2 + m.2 * 2 + rt.2) >> 2);
            }
        }
        for by in 0..bh {
            let u = by.saturating_sub(1) * bw;
            let m = by * bw;
            let d = (by + 1).min(bh - 1) * bw;
            for bx in 0..bw {
                let a = tmp[u + bx];
                let b = tmp[m + bx];
                let c = tmp[d + bx];
                small[m + bx] = ((a.0 + b.0 * 2 + c.0) >> 2, (a.1 + b.1 * 2 + c.1) >> 2, (a.2 + b.2 * 2 + c.2) >> 2);
            }
        }

        let eff_alpha = ((tint_alpha as f32 * op) * 256.0 / 255.0).round() as u32;
        let inv_t = 256 - eff_alpha;
        let tr = ((tint >> 16) & 0xff) * eff_alpha;
        let tg = ((tint >> 8) & 0xff) * eff_alpha;
        let tb = (tint & 0xff) * eff_alpha;

        let wf = w as f32;
        let hf = h as f32;
        let rf = r.min(wf * 0.5).min(hf * 0.5).max(0.0);
        let ri = rf.ceil() as i32;
        // Pre-allocate once per window instead of per-pixel float math and /255 divides
        let mut row_tint = vec![(0u32, 0u32, 0u32); bw];
        let win_op_a = (op * 256.0).round() as u32;

        for py in y0..y1 {
            let ly = (py - y) as f32 + 0.5;
            let vfrac = (ly / hf).clamp(0.0, 1.0);
            // Smooth liquid-glass top specular sheen (computed once per row)
            let sheen = (((1.0 - vfrac).powi(3) * 34.0) * op * 256.0 / 255.0).round() as u32;
            let sinv = 256 - sheen;
            let row_off = py as usize * self.width;
            let dy_sub = (py - y0) as usize;
            let y_i = (dy_sub >> 2).min(bh - 1);
            let y_n = (y_i + 1).min(bh - 1);
            let ty = ((dy_sub & 3) as u32) << 6; // 0, 64, 128, 192
            let ity = 256 - ty;
            let s_row0 = y_i * bw;
            let s_row1 = y_n * bw;

            // Compute vertically-interpolated + tinted + sheened values once per 4px block column
            for bx in 0..bw {
                let c0 = small[s_row0 + bx];
                let c1 = small[s_row1 + bx];
                let br = (c0.0 * ity + c1.0 * ty) >> 8;
                let bg = (c0.1 * ity + c1.1 * ty) >> 8;
                let bb = (c0.2 * ity + c1.2 * ty) >> 8;
                let mut gr = (tr + br * inv_t) >> 8;
                let mut gg = (tg + bg * inv_t) >> 8;
                let mut gb = (tb + bb * inv_t) >> 8;
                if sheen > 0 {
                    gr = (0xbf * sheen + gr * sinv) >> 8;
                    gg = (0xdb * sheen + gg * sinv) >> 8;
                    gb = (0xfe * sheen + gb * sinv) >> 8;
                }
                row_tint[bx] = (gr, gg, gb);
            }

            let is_corner_row = (py - y) < ri || (y + h - 1 - py) < ri;
            let mid_l = (x + ri).max(x0);
            let mid_r = (x + w - ri).min(x1);

            let apply_px = |px: i32, buf: &mut [u32], cov_f: f32| {
                let dx_sub = (px - x0) as usize;
                let x_i = (dx_sub >> 2).min(bw - 1);
                let x_n = (x_i + 1).min(bw - 1);
                let tx = ((dx_sub & 3) as u32) << 6;
                let itx = 256 - tx;
                let c0 = row_tint[x_i];
                let c1 = row_tint[x_n];
                let gr = (c0.0 * itx + c1.0 * tx) >> 8;
                let gg = (c0.1 * itx + c1.1 * tx) >> 8;
                let gb = (c0.2 * itx + c1.2 * tx) >> 8;
                let idx = row_off + px as usize;
                if cov_f >= 0.995 && win_op_a >= 254 {
                    buf[idx] = (gr << 16) | (gg << 8) | gb;
                } else {
                    let a = ((cov_f * win_op_a as f32) as u32).min(256);
                    let inv = 256 - a;
                    let orig = buf[idx];
                    let rr = (gr * a + ((orig >> 16) & 0xff) * inv) >> 8;
                    let gg2 = (gg * a + ((orig >> 8) & 0xff) * inv) >> 8;
                    let bb2 = (gb * a + (orig & 0xff) * inv) >> 8;
                    buf[idx] = (rr << 16) | (gg2 << 8) | bb2;
                }
            };

            if !is_corner_row {
                for px in x0..x1 {
                    apply_px(px, &mut self.pixels, 1.0);
                }
                // Gradient side rims + delicate inner white bevel
                let bcol_l = Self::lerp_color(border_top, border_bot, (vfrac * 0.55).clamp(0.0, 1.0));
                let bcol_r = Self::lerp_color(border_top, border_bot, (0.45 + vfrac * 0.55).clamp(0.0, 1.0));
                let rim_a = (205.0 * op) as u8;
                let bev_a = (62.0 * op) as u8;
                if x >= 0 && x < cw { self.blend_px(x, py, bcol_l, rim_a); }
                if x + 1 >= 0 && x + 1 < cw { self.blend_px(x + 1, py, 0xe0f2fe, bev_a); }
                if x + w - 1 >= 0 && x + w - 1 < cw { self.blend_px(x + w - 1, py, bcol_r, rim_a); }
            } else {
                let edge_tb = (py - y) == 0 || (py - y) == h - 1;
                let edge_in = (py - y) == 1;
                if mid_r > mid_l {
                    for px in mid_l..mid_r {
                        apply_px(px, &mut self.pixels, 1.0);
                        if edge_tb {
                            let diag = (((px - x) as f32 / wf) * 0.45 + vfrac * 0.55).clamp(0.0, 1.0);
                            let bcol = Self::lerp_color(border_top, border_bot, diag);
                            self.blend_px(px, py, bcol, (205.0 * op) as u8);
                        } else if edge_in {
                            self.blend_px(px, py, 0xf8fafc, (75.0 * op) as u8);
                        }
                    }
                }
                for (cx0, cx1) in [(x0, mid_l.min(x1)), (mid_r.max(x0), x1)] {
                    for px in cx0..cx1 {
                        let lx = (px - x) as f32 + 0.5;
                        let d = rounded_sdf(lx, ly, wf, hf, rf);
                        if d < 0.7 {
                            let cov = ((0.7 - d) / 1.4).clamp(0.0, 1.0);
                            apply_px(px, &mut self.pixels, cov);
                            let bd = d.abs();
                            if bd < 1.45 {
                                let bcov = ((1.45 - bd) / 1.1).clamp(0.0, 1.0);
                                let diag = ((lx / wf) * 0.45 + vfrac * 0.55).clamp(0.0, 1.0);
                                let bcol = Self::lerp_color(border_top, border_bot, diag);
                                self.blend_px(px, py, bcol, (bcov * 205.0 * op) as u8);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Fast frosted-glass panel: skips SDF math on the straight interior rectangle,
    /// running anti-aliased `rounded_sdf` ONLY on the 4 corner regions (~15-20x faster!).
    pub fn draw_glass_panel(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        r: f32,
        tint: u32,
        tint_alpha: u8,
        border_top: u32,
        border_bot: u32,
    ) {
        if w <= 2 || h <= 2 {
            return;
        }
        // Subtle fast drop shadow (no SDF on interior)
        self.fill_rect_alpha_fast(x + 6, y + h, (w - 12).max(0), 4, 0x000008, 65);
        self.fill_rect_alpha_fast(x + 2, y + h + 2, (w - 4).max(0), 2, 0x000008, 35);

        let wf = w as f32;
        let hf = h as f32;
        let rf = r.min(wf * 0.5).min(hf * 0.5).max(0.0);
        let ri = rf.ceil() as i32;
        let cw = self.width as i32;
        let ch = self.height as i32;

        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(cw);
        let y1 = (y + h).min(ch);

        let tr = ((tint >> 16) & 0xff) * tint_alpha as u32;
        let tg = ((tint >> 8) & 0xff) * tint_alpha as u32;
        let tb = (tint & 0xff) * tint_alpha as u32;
        let inv = 255 - tint_alpha as u32;

        for py in y0..y1 {
            let ly = (py - y) as f32 + 0.5;
            let vfrac = (ly / hf).clamp(0.0, 1.0);
            let sheen = ((1.0 - vfrac).powi(3) * 26.0) as u32;
            let is_corner_row = (py - y) < ri || (y + h - 1 - py) < ri;
            let row_off = py as usize * self.width;

            if !is_corner_row {
                // Ultra-fast straight scanline: tint + sheen + 1px left/right glowing border
                let bcol_l = Self::lerp_color(border_top, border_bot, (vfrac * 0.55).clamp(0.0, 1.0));
                let bcol_r = Self::lerp_color(border_top, border_bot, (0.45 + vfrac * 0.55).clamp(0.0, 1.0));
                for px in x0..x1 {
                    let bg = self.pixels[row_off + px as usize];
                    let mut rr = (tr + ((bg >> 16) & 0xff) * inv) / 255;
                    let mut gg = (tg + ((bg >> 8) & 0xff) * inv) / 255;
                    let mut bb = (tb + (bg & 0xff) * inv) / 255;
                    if sheen > 0 {
                        let sinv = 255 - sheen;
                        rr = (0x93 * sheen + rr * sinv) / 255;
                        gg = (0xc5 * sheen + gg * sinv) / 255;
                        bb = (0xfd * sheen + bb * sinv) / 255;
                    }
                    self.pixels[row_off + px as usize] = (rr << 16) | (gg << 8) | bb;
                }
                if x >= 0 && x < cw {
                    self.blend_px(x, py, bcol_l, 185);
                }
                if x + w - 1 >= 0 && x + w - 1 < cw {
                    self.blend_px(x + w - 1, py, bcol_r, 185);
                }
            } else {
                // Top/bottom rows: SDF only near left/right corners, fast fill across middle span
                let mid_l = (x + ri).max(x0);
                let mid_r = (x + w - ri).min(x1);
                let edge_tb = (py - y) == 0 || (py - y) == h - 1;
                let edge_tb2 = (py - y) == 1 || (py - y) == h - 2;
                if mid_r > mid_l {
                    for px in mid_l..mid_r {
                        let bg = self.pixels[row_off + px as usize];
                        let mut rr = (tr + ((bg >> 16) & 0xff) * inv) / 255;
                        let mut gg = (tg + ((bg >> 8) & 0xff) * inv) / 255;
                        let mut bb = (tb + (bg & 0xff) * inv) / 255;
                        if sheen > 0 {
                            let sinv = 255 - sheen;
                            rr = (0x93 * sheen + rr * sinv) / 255;
                            gg = (0xc5 * sheen + gg * sinv) / 255;
                            bb = (0xfd * sheen + bb * sinv) / 255;
                        }
                        self.pixels[row_off + px as usize] = (rr << 16) | (gg << 8) | bb;
                        if edge_tb || (edge_tb2 && vfrac < 0.05) {
                            let diag = (((px - x) as f32 / wf) * 0.45 + vfrac * 0.55).clamp(0.0, 1.0);
                            let bcol = Self::lerp_color(border_top, border_bot, diag);
                            self.blend_px(px, py, bcol, if edge_tb { 185 } else { 75 });
                        }
                    }
                }
                for (cx0, cx1) in [(x0, mid_l.min(x1)), (mid_r.max(x0), x1)] {
                    for px in cx0..cx1 {
                        let lx = (px - x) as f32 + 0.5;
                        let d = rounded_sdf(lx, ly, wf, hf, rf);
                        if d < 0.7 {
                            let cov = ((0.7 - d) / 1.4).clamp(0.0, 1.0);
                            let ea = (cov * tint_alpha as f32) as u8;
                            self.blend_px(px, py, tint, ea);
                            if sheen > 0 && d < -1.0 {
                                self.blend_px(px, py, 0x93c5fd, (cov * sheen as f32) as u8);
                            }
                            let bd = d.abs();
                            if bd < 1.35 {
                                let bcov = ((1.35 - bd) / 1.1).clamp(0.0, 1.0);
                                let diag = ((lx / wf) * 0.45 + vfrac * 0.55).clamp(0.0, 1.0);
                                let bcol = Self::lerp_color(border_top, border_bot, diag);
                                self.blend_px(px, py, bcol, (bcov * 185.0) as u8);
                            }
                        }
                    }
                }
            }
        }
    }

    #[inline]
    pub fn fill_rect_alpha_fast(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32, alpha: u8) {
        if alpha == 0 || w <= 0 || h <= 0 {
            return;
        }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32);
        let y1 = (y + h).min(self.height as i32);
        let a = alpha as u32;
        let inv = 255 - a;
        let cr = ((color >> 16) & 0xff) * a;
        let cg = ((color >> 8) & 0xff) * a;
        let cb = (color & 0xff) * a;
        for py in y0..y1 {
            let off = py as usize * self.width;
            for px in x0..x1 {
                let idx = off + px as usize;
                let bg = self.pixels[idx];
                let r = (cr + ((bg >> 16) & 0xff) * inv) / 255;
                let g = (cg + ((bg >> 8) & 0xff) * inv) / 255;
                let b = (cb + (bg & 0xff) * inv) / 255;
                self.pixels[idx] = (r << 16) | (g << 8) | b;
            }
        }
    }

    /// Fast curved-top glass dock: precomputes per-column top/bot bounds and avoids redundant float math.
    pub fn draw_curved_dock(&mut self, x: i32, base_y: i32, w: i32, base_h: i32, peak_x: f32, peak_lift: f32, tint: u32, border_col: u32) {
        let inv_2s2 = 1.0f32 / (2.0 * 110.0 * 110.0);
        let x0 = x.max(0);
        let x1 = (x + w).min(self.width as i32);
        let r = 34.0f32;
        let tr = ((tint >> 16) & 0xff) * 155u32;
        let tg = ((tint >> 8) & 0xff) * 155u32;
        let tb = (tint & 0xff) * 155u32;
        let inv = 100u32;

        for px in x0..x1 {
            let fx = px as f32;
            let dx_peak = fx - peak_x;
            let bump = peak_lift * (-(dx_peak * dx_peak) * inv_2s2).exp();
            let edge = (fx - x as f32).min((x + w) as f32 - fx);
            let corner_inset = if edge < r {
                r - (r * r - (r - edge).powi(2)).max(0.0).sqrt()
            } else {
                0.0
            };
            let top_y = (base_y as f32 - bump * (edge / 90.0).clamp(0.0, 1.0) + corner_inset).max(0.0);
            let bot_y = ((base_y + base_h) as f32 - corner_inset).min(self.height as f32 - 1.0);
            if bot_y <= top_y {
                continue;
            }
            let ti = top_y as i32;
            let bi = bot_y as i32;
            let span = (bi - ti).max(1);
            let rim_boost = (1.0 - (dx_peak.abs() / 160.0).clamp(0.0, 1.0)) * 75.0;
            let rim_col = if rim_boost > 18.0 {
                Self::lerp_color(border_col, 0xe0f2fe, rim_boost / 115.0)
            } else {
                border_col
            };
            let rim_a = (175.0 + rim_boost).min(245.0) as u8;
            let is_side = edge < 1.5;

            for py in ti..=bi {
                let idx = py as usize * self.width + px as usize;
                let bg = self.pixels[idx];
                let rr = (tr + ((bg >> 16) & 0xff) * inv) / 255;
                let gg = (tg + ((bg >> 8) & 0xff) * inv) / 255;
                let bb = (tb + (bg & 0xff) * inv) / 255;
                self.pixels[idx] = (rr << 16) | (gg << 8) | bb;
                if py - ti < span / 4 {
                    let s = ((1.0 - (py - ti) as f32 / (span as f32 * 0.25)) * 26.0) as u8;
                    self.blend_px(px, py, 0x93c5fd, s);
                }
                if is_side || py == ti || py == bi {
                    self.blend_px(px, py, rim_col, rim_a);
                } else if py == ti + 1 {
                    self.blend_px(px, py, rim_col, rim_a / 2);
                }
            }
        }
    }

    pub fn fill_circle_aa(&mut self, cx: i32, cy: i32, r: f32, color: u32, alpha: u8) {
        let ir = (r + 1.5) as i32;
        for dy in -ir..=ir {
            for dx in -ir..=ir {
                let d = ((dx * dx + dy * dy) as f32).sqrt() - r;
                if d < 0.7 {
                    let cov = ((0.7 - d) / 1.4).clamp(0.0, 1.0);
                    self.blend_px(cx + dx, cy + dy, color, (cov * alpha as f32) as u8);
                }
            }
        }
    }

    pub fn stroke_circle_aa(&mut self, cx: i32, cy: i32, r: f32, thick: f32, color: u32, alpha: u8) {
        let ir = (r + thick + 1.5) as i32;
        let ht = thick * 0.5;
        for dy in -ir..=ir {
            for dx in -ir..=ir {
                let d = (((dx * dx + dy * dy) as f32).sqrt() - r).abs();
                if d < ht + 0.7 {
                    let cov = ((ht + 0.7 - d) / 1.1).clamp(0.0, 1.0);
                    self.blend_px(cx + dx, cy + dy, color, (cov * alpha as f32) as u8);
                }
            }
        }
    }

    pub fn draw_line_aa(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, thick: f32, color: u32, alpha: u8) {
        let dx = (x1 - x0) as f32;
        let dy = (y1 - y0) as f32;
        let len2 = dx * dx + dy * dy;
        let pad = (thick + 2.0) as i32;
        let min_x = x0.min(x1) - pad;
        let max_x = x0.max(x1) + pad;
        let min_y = y0.min(y1) - pad;
        let max_y = y0.max(y1) + pad;
        let ht = thick * 0.5;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let t = if len2 > 0.001 {
                    (((px - x0) as f32 * dx + (py - y0) as f32 * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let sx = x0 as f32 + t * dx;
                let sy = y0 as f32 + t * dy;
                let d = ((px as f32 - sx).powi(2) + (py as f32 - sy).powi(2)).sqrt();
                if d < ht + 0.75 {
                    let cov = ((ht + 0.75 - d) / 1.15).clamp(0.0, 1.0);
                    self.blend_px(px, py, color, (cov * alpha as f32) as u8);
                }
            }
        }
    }

    pub fn draw_text(&mut self, font: FontId, x: i32, y: i32, text: &str, color: u32) {
        ttf::atlas().draw(self, font, x, y, text, color, 255);
    }

    pub fn draw_text_centered(&mut self, font: FontId, cx: i32, y: i32, text: &str, color: u32) {
        ttf::atlas().draw_centered(self, font, cx, y, text, color, 255);
    }

    pub fn draw_procedural_wallpaper(&mut self, theme: &Theme, wp: WallpaperKind) {
        let w = self.width;
        let h = self.height;
        for y in 0..h {
            let t = y as f32 / h as f32;
            let row_c = Self::lerp_color(theme.bg_top, theme.bg_bottom, t);
            let off = y * w;
            for x in 0..w {
                self.pixels[off + x] = row_c;
            }
        }
        // Clean HyperOS-inspired minimal architectural backdrop (Dark, Light, & High-Contrast aware)
        if wp == WallpaperKind::HyperMinimal {
            if theme.kind == crate::theme::ThemeKind::HighContrast {
                return;
            }
            let cx = w as f32 * 0.62;
            let cy = h as f32 * 0.38;
            let max_r = h as f32 * 0.78;
            let bloom_col = if theme.is_light { 0xffffff } else { 0x3b5b8a };
            let bloom_max = if theme.is_light { 96.0 } else { 48.0 };
            for y in 0..h {
                for x in 0..w {
                    let dx = x as f32 - cx;
                    let dy = y as f32 - cy;
                    let d = (dx * dx + dy * dy).sqrt();
                    if d < max_r {
                        let fall = (1.0 - d / max_r).powi(2);
                        let a = (fall * bloom_max) as u8;
                        self.blend_px(x as i32, y as i32, bloom_col, a);
                    }
                }
            }
            // Subtle architectural diagonal horizon sweep (no neon, no glow)
            let arc_cx = w as f32 * 0.50;
            let arc_cy = h as f32 * 1.48;
            let arc_r = h as f32 * 1.18;
            let arc_fill = if theme.is_light { 0xd0d9e8 } else { 0x242c3b };
            let arc_rim = if theme.is_light { 0xffffff } else { 0x5d7294 };
            for y in 0..h {
                for x in 0..w {
                    let dx = x as f32 - arc_cx;
                    let dy = y as f32 - arc_cy;
                    let d = (dx * dx + dy * dy).sqrt();
                    if d < arc_r {
                        self.blend_px(x as i32, y as i32, arc_fill, if theme.is_light { 78 } else { 92 });
                        if arc_r - d < 1.6 {
                            self.blend_px(x as i32, y as i32, arc_rim, if theme.is_light { 145 } else { 65 });
                        }
                    }
                }
            }
            return;
        }

        // Procedural luminous silk wave ribbons
        let waves = match wp {
            WallpaperKind::XenoSilkWave => vec![(0.62, 0.14, 1.3, 0x0088ff), (0.68, 0.18, 1.7, 0x38bdf8), (0.55, 0.11, 2.1, 0x1d4ed8)],
            WallpaperKind::DeepNebula => vec![(0.58, 0.15, 1.4, 0x3b82f6), (0.72, 0.12, 1.9, 0x60a5fa)],
            WallpaperKind::CyberGrid => vec![(0.60, 0.10, 1.5, 0x06b6d4)],
            WallpaperKind::MinimalMidnight | WallpaperKind::HyperMinimal => vec![],
        };
        for (base_f, amp_f, freq, col) in waves {
            for x in 0..w {
                let xf = x as f32 / w as f32;
                let cy = (base_f - xf * 0.22 + (xf * std::f32::consts::PI * freq).sin() * amp_f) * h as f32;
                for dy in -28i32..=28 {
                    let a = ((1.0f32 - (dy.abs() as f32 / 28.0)).powi(2) * 85.0) as u8;
                    self.blend_px(x as i32, cy as i32 + dy, col, a);
                }
                self.blend_px(x as i32, cy as i32, 0xe0f2fe, 190);
            }
        }
        if wp == WallpaperKind::CyberGrid {
            for gx in (0..w as i32).step_by(56) {
                self.fill_rect(gx, 0, 1, h as i32, theme.accent, 22);
            }
            for gy in (0..h as i32).step_by(56) {
                self.fill_rect(0, gy, w as i32, 1, theme.accent, 22);
            }
        }
    }

    pub fn draw_cursor(&mut self, x: i32, y: i32, accent: u32) {
        let shape = [
            "X...........",
            "XX..........",
            "X.X.........",
            "X..X........",
            "X...X.......",
            "X....X......",
            "X.....X.....",
            "X......X....",
            "X...XXXX....",
            "X.X.X.......",
            "XX...X......",
            "X....X......",
        ];
        for (ry, row) in shape.iter().enumerate() {
            for (rx, ch) in row.chars().enumerate() {
                if ch == 'X' {
                    self.blend_px(x + rx as i32, y + ry as i32, 0xffffff, 255);
                } else if rx > 0 && ry > 0 && ch == '.' && rx < ry && ry < 9 {
                    self.blend_px(x + rx as i32, y + ry as i32, accent, 235);
                }
            }
        }
    }

    pub fn save_ppm(&self, path: &str) -> io::Result<()> {
        let mut f = File::create(path)?;
        write!(f, "P6\n{} {}\n255\n", self.width, self.height)?;
        let mut rgb = Vec::with_capacity(self.width * self.height * 3);
        for &p in &self.pixels {
            rgb.push(((p >> 16) & 0xff) as u8);
            rgb.push(((p >> 8) & 0xff) as u8);
            rgb.push((p & 0xff) as u8);
        }
        f.write_all(&rgb)
    }
}
