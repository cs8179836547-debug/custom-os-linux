use std::path::Path;

use crate::gfx::Canvas;
use crate::ttf::{self, FontId};

/// Clean dark charcoal minimal palette (no neon, no glow, no excessive gradients).
const BG_CHARCOAL: u32 = 0x121214;
const SOFT_WHITE: u32 = 0xf4f4f5;
const LIGHT_GREY: u32 = 0xd4d4d8;
const WARM_GREY: u32 = 0xa1a1aa;
const MUTED_SILVER: u32 = 0x71717a;
const TRACK_GREY: u32 = 0x27272a;

/// Startup phase computed strictly from real system state (zero fake progress percentages).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplashStage {
    LogoIn,
    WaitingServices,
    Transitioning,
    Done,
}

/// Duration of the slow two-halves gliding together animation (seconds).
const CONNECT_DURATION: f32 = 1.95;
/// Brief calm settle after both halves connect so the complete `乂` mark reads clearly.
const SETTLE_DURATION: f32 = 0.50;
/// Total minimum emblem choreography duration before crossfading to desktop.
const MIN_ANIM_DURATION: f32 = CONNECT_DURATION + SETTLE_DURATION;

/// A single anti-aliased tapered quadratic Bezier stroke representing one half of `乂`.
#[derive(Clone, Copy)]
struct BezierStroke {
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
}

impl BezierStroke {
    fn eval(&self, t: f32) -> (f32, f32) {
        let u = 1.0 - t;
        let x = u * u * self.p0.0 + 2.0 * u * t * self.p1.0 + t * t * self.p2.0;
        let y = u * u * self.p0.1 + 2.0 * u * t * self.p1.1 + t * t * self.p2.1;
        (x, y)
    }

    /// Transform curve points by horizontal slide and subtle rotation around origin.
    fn transformed(&self, offset_x: f32, angle: f32, scale: f32) -> Self {
        let (sa, ca) = angle.sin_cos();
        let xform = |(x, y): (f32, f32)| {
            let sx = x * scale;
            let sy = y * scale;
            (sx * ca - sy * sa + offset_x, sx * sa + sy * ca)
        };
        Self {
            p0: xform(self.p0),
            p1: xform(self.p1),
            p2: xform(self.p2),
        }
    }
}

/// Cubic ease-in-out for a calm, unhurried glide into alignment.
fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        let f = -2.0 * t + 2.0;
        1.0 - (f * f * f) * 0.5
    }
}

/// Distance from point `(px, py)` to segment `a -> b`, plus projection parameter `t` in `[0, 1]`.
fn dist_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
    let abx = bx - ax;
    let aby = by - ay;
    let len_sq = abx * abx + aby * aby;
    let t = if len_sq > 1e-6 {
        (((px - ax) * abx + (py - ay) * aby) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = px - (ax + t * abx);
    let dy = py - (ay + t * aby);
    ((dx * dx + dy * dy).sqrt(), t)
}

/// Linear RGB blend between two 0xRRGGBB colors.
fn lerp_color(c0: u32, c1: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |shift: u32| -> u32 {
        let a = ((c0 >> shift) & 0xff) as f32;
        let b = ((c1 >> shift) & 0xff) as f32;
        (a + (b - a) * t).round().clamp(0.0, 255.0) as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

pub struct BootSplash {
    pub stage: SplashStage,
    pub elapsed: f32,
    pub fade_out: f32, // 0.0 = splash fully visible, 1.0 = desktop fully visible
    pub status_text: &'static str,
    pub ready_services: usize,
    logo_alpha: f32,
    pub connect_progress: f32, // 0.0 = halves separated, 1.0 = cleanly connected as `乂`
}

impl BootSplash {
    pub fn new(enabled: bool) -> Self {
        if !enabled {
            return Self {
                stage: SplashStage::Done,
                elapsed: 0.0,
                fade_out: 1.0,
                status_text: "",
                ready_services: 3,
                logo_alpha: 0.0,
                connect_progress: 1.0,
            };
        }
        Self {
            stage: SplashStage::LogoIn,
            elapsed: 0.0,
            fade_out: 0.0,
            status_text: "Starting system services",
            ready_services: 0,
            logo_alpha: 0.0,
            connect_progress: 0.0,
        }
    }

    pub fn is_active(&self) -> bool {
        self.stage != SplashStage::Done
    }

    /// Count genuinely running Xeno OS services via PID files in `/run/xeno/services/`.
    pub fn probe_services() -> usize {
        let pids = [
            "/run/xeno/services/xeno-logd.pid",
            "/run/xeno/services/xeno-monitord.pid",
            "/run/xeno/services/xeno-secmon.pid",
        ];
        pids.iter().filter(|p| Path::new(p).exists()).count()
    }

    /// Advance splash state using real elapsed time and real service readiness.
    /// Allows the slow two-half `乂` connection animation to finish gracefully.
    pub fn tick(&mut self, dt_secs: f32) -> bool {
        if self.stage == SplashStage::Done {
            return false;
        }
        let dt = dt_secs.clamp(0.004, 0.05);
        self.elapsed += dt;

        // Smooth fade-in of both separated halves over ~0.48s
        self.logo_alpha = (self.elapsed / 0.48).clamp(0.0, 1.0);
        // Slow glide bringing the two halves of `乂` together over CONNECT_DURATION
        self.connect_progress = (self.elapsed / CONNECT_DURATION).clamp(0.0, 1.0);

        match self.stage {
            SplashStage::LogoIn => {
                self.ready_services = Self::probe_services();
                self.status_text = match self.ready_services {
                    0 => "Starting system services",
                    1 | 2 => "Initializing logging and monitoring",
                    _ => "Connecting desktop services",
                };
                if self.elapsed >= 0.48 {
                    self.stage = SplashStage::WaitingServices;
                }
            }
            SplashStage::WaitingServices => {
                self.ready_services = Self::probe_services();
                let anim_done = self.elapsed >= MIN_ANIM_DURATION;
                self.status_text = if self.connect_progress < 1.0 {
                    match self.ready_services {
                        0 => "Starting system services",
                        1 | 2 => "Initializing logging and monitoring",
                        _ => "Connecting desktop services",
                    }
                } else if self.ready_services >= 3 {
                    "Preparing desktop"
                } else {
                    "Waiting for system services"
                };
                // Transition once the slow `乂` connection completes and services are up,
                // or safety cap at 5.5s so boot never stalls if a service is absent.
                if (anim_done && self.ready_services >= 3) || self.elapsed >= 5.5 {
                    self.stage = SplashStage::Transitioning;
                }
            }
            SplashStage::Transitioning => {
                self.status_text = "Starting desktop";
                self.fade_out = (self.fade_out + dt / 0.55).min(1.0);
                if self.fade_out >= 1.0 {
                    self.stage = SplashStage::Done;
                    return false;
                }
            }
            SplashStage::Done => return false,
        }
        true
    }

    /// Evaluate minimum SDF coverage (`0.0..=1.0`) for a tapered calligraphic stroke.
    fn stroke_coverage(px: f32, py: f32, pts: &[(f32, f32)], base_thick: f32) -> f32 {
        let mut best_cov = 0.0f32;
        let segs = pts.len() - 1;
        for i in 0..segs {
            let (ax, ay) = pts[i];
            let (bx, by) = pts[i + 1];
            let (d, local_t) = dist_to_segment(px, py, ax, ay, bx, by);
            let global_t = (i as f32 + local_t) / segs as f32;
            // Subtle tapered brush profile: slim tip at top/bottom, confident body at crossing.
            let taper = 0.56 + 0.52 * (global_t * std::f32::consts::PI).sin();
            let half_w = base_thick * taper;
            let cov = ((half_w - d + 0.85) / 1.7).clamp(0.0, 1.0);
            if cov > best_cov {
                best_cov = cov;
            }
        }
        best_cov
    }

    /// Draw the animated `乂` emblem: two sweeping curved halves that glide inward slowly
    /// and connect cleanly at the center crossing.
    fn draw_yi_emblem(
        cv: &mut Canvas,
        cx: i32,
        cy: i32,
        half: f32,
        connect_progress: f32,
        elapsed: f32,
        opacity: u8,
    ) {
        let eased = ease_in_out_cubic(connect_progress);
        let sep = 1.0 - eased; // 1.0 = separated apart, 0.0 = cleanly connected

        // Graceful sweeping curves forming the `乂` character:
        // Left-to-right sweeping stroke (slightly bows inward then flares wide bottom-right).
        let left_half = BezierStroke {
            p0: (-0.58, -0.66),
            p1: (-0.16, 0.14),
            p2: (0.86, 0.78),
        };
        // Right-to-left sweeping stroke (starts slightly higher, bows outward then sweeps bottom-left).
        let right_half = BezierStroke {
            p0: (0.58, -0.78),
            p1: (0.24, 0.14),
            p2: (-0.84, 0.78),
        };

        // Slow horizontal glide + very gentle tilt so the two halves start clearly separated
        // with a clean gap and lock seamlessly into `乂` at connect_progress == 1.0.
        let slide = sep * half * 1.34;
        let tilt = sep * 0.06;
        let l_curve = left_half.transformed(-slide, -tilt, half);
        let r_curve = right_half.transformed(slide, tilt, half);

        const SAMPLES: usize = 24;
        let mut l_pts = [(0.0f32, 0.0f32); SAMPLES + 1];
        let mut r_pts = [(0.0f32, 0.0f32); SAMPLES + 1];
        for i in 0..=SAMPLES {
            let t = i as f32 / SAMPLES as f32;
            l_pts[i] = l_curve.eval(t);
            r_pts[i] = r_curve.eval(t);
        }

        // Subtle soft-white unification glint right after the two halves meet (zero neon/glow).
        let settle_t = if connect_progress >= 1.0 {
            ((elapsed - CONNECT_DURATION) / SETTLE_DURATION).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let connect_pulse = if connect_progress >= 1.0 {
            (settle_t * std::f32::consts::PI).sin().clamp(0.0, 1.0)
        } else {
            0.0
        };

        let left_col = SOFT_WHITE;
        // Right stroke starts warm grey and gently brightens slightly as it locks with the left half.
        let right_col = lerp_color(WARM_GREY, LIGHT_GREY, eased * 0.65 + connect_pulse * 0.35);

        let base_thick = (half * 0.115).max(2.6);
        let pad_x = (half * 2.55).ceil() as i32;
        let pad_y = (half * 1.25).ceil() as i32;

        // Subtle center junction dot/ripple appearing only right at the moment of connection.
        let join_ring_r = 2.0 + settle_t * half * 0.55;
        let join_ring_a = connect_pulse * 0.24 * opacity as f32;

        for dy in -pad_y..=pad_y {
            let py = dy as f32;
            for dx in -pad_x..=pad_x {
                let px = dx as f32;
                let al = Self::stroke_coverage(px, py, &l_pts, base_thick);
                let ar = Self::stroke_coverage(px, py, &r_pts, base_thick);

                if al > 0.01 || ar > 0.01 {
                    let (col, cov) = if al > 0.01 && ar > 0.01 {
                        // Crisp crossing where both halves connect smoothly together.
                        let blend = lerp_color(right_col, left_col, (al / (al + ar)).clamp(0.25, 0.85));
                        let merged = lerp_color(blend, SOFT_WHITE, connect_pulse * 0.35);
                        (merged, al.max(ar))
                    } else if al >= ar {
                        (left_col, al)
                    } else {
                        (right_col, ar)
                    };
                    let ea = ((cov * opacity as f32) as u8).min(opacity);
                    cv.blend_px(cx + dx, cy + dy, col, ea);
                } else if join_ring_a > 0.5 {
                    let dist = (px * px + (py + half * 0.02) * (py + half * 0.02)).sqrt();
                    let ring = (1.0 - ((dist - join_ring_r).abs() / 1.8)).clamp(0.0, 1.0);
                    if ring > 0.01 {
                        cv.blend_px(cx + dx, cy + dy, SOFT_WHITE, (ring * join_ring_a) as u8);
                    }
                }
            }
        }
    }

    /// Render the splash frame directly over `cv`.
    /// When `fade_out == 0.0` it occupies the full charcoal canvas; during crossfade
    /// it blends smoothly away to reveal the already-rendered desktop underneath.
    pub fn render(&self, cv: &mut Canvas) {
        if self.stage == SplashStage::Done {
            return;
        }
        let inv = (1.0 - self.fade_out).clamp(0.0, 1.0);
        // Smoothstep easing for gentle transition
        let ease_inv = inv * inv * (3.0 - 2.0 * inv);
        let bg_a = (ease_inv * 255.0) as u8;
        let content_a = (self.logo_alpha * ease_inv * 255.0) as u8;

        if bg_a == 255 {
            cv.pixels.fill(BG_CHARCOAL);
        } else {
            cv.fill_rect_alpha_fast(0, 0, cv.width as i32, cv.height as i32, BG_CHARCOAL, bg_a);
        }

        let cx = (cv.width / 2) as i32;
        let cy = (cv.height / 2) as i32;

        // Centered animated `乂` emblem + wordmark
        let scale = ((cv.height as f32) / 800.0).clamp(0.8, 1.5);
        let emb_half = 34.0 * scale;
        let emb_y = cy - (56.0 * scale) as i32;
        Self::draw_yi_emblem(cv, cx, emb_y, emb_half, self.connect_progress, self.elapsed, content_a);

        // Wordmark eases in gracefully as the two halves glide closer together.
        let word_prog = ((self.connect_progress - 0.15) / 0.70).clamp(0.0, 1.0);
        let word_a = (word_prog * ease_inv * 255.0) as u8;
        let font = ttf::atlas();
        let word = "XENO OS";
        let word_w = font.measure(FontId::Heading, word);
        let word_y = cy + (6.0 * scale) as i32;
        if word_a > 0 {
            font.draw(cv, FontId::Heading, cx - word_w / 2, word_y, word, SOFT_WHITE, word_a);
        }

        // Subtle minimal hairline indicator reflecting the actual connection sweep (no fake %)
        let bar_w = (180.0 * scale) as i32;
        let bar_h = 2;
        let bar_x = cx - bar_w / 2;
        let bar_y = word_y + (48.0 * scale) as i32;
        cv.fill_rounded_rect_aa(bar_x, bar_y, bar_w, bar_h, 1.0, TRACK_GREY, content_a);

        if self.connect_progress < 1.0 {
            // Dual soft segments gliding from left & right edges to meet in the middle, mirroring `乂`.
            let eased = ease_in_out_cubic(self.connect_progress);
            let half_bar = bar_w as f32 * 0.5;
            let seg_w = 24.0;
            let half_travel = (half_bar - seg_w).max(1.0);
            let inner_l = bar_x + (half_bar - seg_w - (1.0 - eased) * half_travel).round() as i32;
            let inner_r = bar_x + (half_bar + (1.0 - eased) * half_travel).round() as i32;
            cv.fill_rounded_rect_aa(inner_l, bar_y, seg_w as i32, bar_h, 1.0, LIGHT_GREY, content_a);
            cv.fill_rounded_rect_aa(inner_r, bar_y, seg_w as i32, bar_h, 1.0, WARM_GREY, content_a);
        } else {
            // Once connected, show a calm full hairline while waiting/transitioning.
            cv.fill_rounded_rect_aa(bar_x, bar_y, bar_w, bar_h, 1.0, LIGHT_GREY, content_a);
        }

        // Real startup milestone caption (no fake %)
        if !self.status_text.is_empty() {
            let tw = font.measure(FontId::Small, self.status_text);
            let status_a = ((content_a as u32 * 220) / 255) as u8;
            font.draw(cv, FontId::Small, cx - tw / 2, bar_y + (18.0 * scale) as i32, self.status_text, MUTED_SILVER, status_a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splash_connects_two_halves_then_transitions_smoothly() {
        let mut s = BootSplash::new(true);
        assert!(s.is_active());
        assert_eq!(s.stage, SplashStage::LogoIn);
        assert_eq!(s.connect_progress, 0.0);

        // Midway through the slow glide: still active and partially connected
        for _ in 0..45 {
            s.tick(0.02);
        }
        assert!(s.logo_alpha >= 0.99);
        assert!(s.connect_progress > 0.3 && s.connect_progress < 0.7);
        assert_eq!(s.stage, SplashStage::WaitingServices);

        // After the full connect duration: halves are fully joined (`1.0`)
        for _ in 0..60 {
            s.tick(0.02);
        }
        assert!(s.connect_progress >= 1.0);

        // Force transition and verify smooth crossfade completion
        s.stage = SplashStage::Transitioning;
        for _ in 0..40 {
            s.tick(0.02);
        }
        assert_eq!(s.stage, SplashStage::Done);
        assert!(!s.is_active());
    }

    #[test]
    fn splash_disabled_is_immediately_done() {
        let s = BootSplash::new(false);
        assert!(!s.is_active());
        assert_eq!(s.fade_out, 1.0);
        assert_eq!(s.connect_progress, 1.0);
    }

    #[test]
    fn splash_renders_connected_and_separated_frames_differently() {
        let mut early = BootSplash::new(true);
        early.tick(0.05);
        for _ in 0..10 {
            early.tick(0.04);
        }
        let mut cv_early = Canvas::new(320, 240);
        early.render(&mut cv_early);

        let mut joined = BootSplash::new(true);
        for _ in 0..55 {
            joined.tick(0.04);
        }
        assert!(joined.connect_progress >= 1.0);
        let mut cv_joined = Canvas::new(320, 240);
        joined.render(&mut cv_joined);

        assert_ne!(cv_early.pixels, cv_joined.pixels);
    }
}
