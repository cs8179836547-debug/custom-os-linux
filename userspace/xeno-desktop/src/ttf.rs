use std::collections::HashMap;
use std::sync::OnceLock;

use crate::gfx::Canvas;

static FONT_BYTES: &[u8] = include_bytes!("../assets/xeno_fonts.bin");

#[derive(Clone, Copy)]
pub enum FontId {
    Small = 0,    // Noto Sans Regular 12
    Regular = 1,  // Noto Sans Regular 14
    Bold = 2,     // Noto Sans Bold 14
    Heading = 3,  // Noto Sans Bold 22
    Clock = 4,    // Noto Sans Regular 44
    Hero = 5,     // Noto Sans Bold 68
    Mono = 6,     // DejaVu Sans Mono 12
    Subtitle = 7, // Noto Sans Regular 17
}

struct Glyph {
    advance: i16,
    off_x: i16,
    off_y: i16,
    w: u16,
    h: u16,
    offset: usize,
}

struct FontFace {
    line_height: u16,
    ascent: u16,
    glyphs: HashMap<u32, Glyph>,
}

pub struct FontAtlas {
    faces: Vec<FontFace>,
    data: &'static [u8],
}

fn read_u16(b: &[u8], i: &mut usize) -> u16 {
    let v = u16::from_le_bytes([b[*i], b[*i + 1]]);
    *i += 2;
    v
}

fn read_i16(b: &[u8], i: &mut usize) -> i16 {
    let v = i16::from_le_bytes([b[*i], b[*i + 1]]);
    *i += 2;
    v
}

fn read_u32(b: &[u8], i: &mut usize) -> u32 {
    let v = u32::from_le_bytes([b[*i], b[*i + 1], b[*i + 2], b[*i + 3]]);
    *i += 4;
    v
}

pub fn atlas() -> &'static FontAtlas {
    static ATLAS: OnceLock<FontAtlas> = OnceLock::new();
    ATLAS.get_or_init(|| {
        let b = FONT_BYTES;
        assert!(&b[0..4] == b"XFNT", "invalid xeno_fonts.bin header");
        let mut i = 4;
        let num_fonts = read_u16(b, &mut i) as usize;
        let mut faces = Vec::with_capacity(num_fonts);
        for _ in 0..num_fonts {
            let _size = read_u16(b, &mut i);
            let line_height = read_u16(b, &mut i);
            let ascent = read_u16(b, &mut i);
            let count = read_u16(b, &mut i) as usize;
            let mut glyphs = HashMap::with_capacity(count);
            for _ in 0..count {
                let cp = read_u32(b, &mut i);
                let advance = read_i16(b, &mut i);
                let off_x = read_i16(b, &mut i);
                let off_y = read_i16(b, &mut i);
                let w = read_u16(b, &mut i);
                let h = read_u16(b, &mut i);
                let offset = i;
                let len = (w as usize) * (h as usize);
                i += len;
                glyphs.insert(
                    cp,
                    Glyph {
                        advance,
                        off_x,
                        off_y,
                        w,
                        h,
                        offset,
                    },
                );
            }
            faces.push(FontFace {
                line_height,
                ascent,
                glyphs,
            });
        }
        FontAtlas { faces, data: b }
    })
}

impl FontAtlas {
    pub fn line_height(&self, id: FontId) -> i32 {
        self.faces[id as usize].line_height as i32
    }

    pub fn measure(&self, id: FontId, text: &str) -> i32 {
        let face = &self.faces[id as usize];
        let mut w = 0i32;
        for ch in text.chars() {
            let cp = ch as u32;
            if let Some(g) = face.glyphs.get(&cp).or_else(|| face.glyphs.get(&(b'?' as u32))) {
                w += g.advance as i32;
            }
        }
        w
    }

    pub fn draw(&self, cv: &mut Canvas, id: FontId, x: i32, y: i32, text: &str, color: u32, opacity: u8) {
        let face = &self.faces[id as usize];
        let mut cx = x;
        let baseline_y = y + face.ascent as i32;
        for ch in text.chars() {
            let cp = ch as u32;
            let Some(g) = face.glyphs.get(&cp).or_else(|| face.glyphs.get(&(b'?' as u32))) else {
                continue;
            };
            let gx = cx + g.off_x as i32;
            let gy = baseline_y - face.ascent as i32 + g.off_y as i32;
            let gw = g.w as usize;
            let gh = g.h as usize;
            let src = &self.data[g.offset..g.offset + gw * gh];
            for row in 0..gh {
                for col in 0..gw {
                    let a = src[row * gw + col];
                    if a > 2 {
                        let ea = ((a as u32 * opacity as u32) / 255) as u8;
                        cv.blend_px(gx + col as i32, gy + row as i32, color, ea);
                    }
                }
            }
            cx += g.advance as i32;
        }
    }

    pub fn draw_centered(&self, cv: &mut Canvas, id: FontId, cx: i32, y: i32, text: &str, color: u32, opacity: u8) {
        let w = self.measure(id, text);
        self.draw(cv, id, cx - w / 2, y, text, color, opacity);
    }

    pub fn draw_gradient(&self, cv: &mut Canvas, id: FontId, x: i32, y: i32, text: &str, c_left: u32, c_right: u32, opacity: u8) {
        let total_w = self.measure(id, text).max(1) as f32;
        let face = &self.faces[id as usize];
        let mut cx = x;
        let baseline_y = y + face.ascent as i32;
        for ch in text.chars() {
            let cp = ch as u32;
            let Some(g) = face.glyphs.get(&cp).or_else(|| face.glyphs.get(&(b'?' as u32))) else {
                continue;
            };
            let gx = cx + g.off_x as i32;
            let gy = baseline_y - face.ascent as i32 + g.off_y as i32;
            let gw = g.w as usize;
            let gh = g.h as usize;
            let src = &self.data[g.offset..g.offset + gw * gh];
            for row in 0..gh {
                for col in 0..gw {
                    let a = src[row * gw + col];
                    if a > 2 {
                        let px = gx + col as i32;
                        let t = ((px - x) as f32 / total_w).clamp(0.0, 1.0);
                        let color = Canvas::lerp_color(c_left, c_right, t);
                        let ea = ((a as u32 * opacity as u32) / 255) as u8;
                        cv.blend_px(px, gy + row as i32, color, ea);
                    }
                }
            }
            cx += g.advance as i32;
        }
    }
}
