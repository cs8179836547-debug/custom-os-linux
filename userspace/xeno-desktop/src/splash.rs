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

pub struct BootSplash {
    pub stage: SplashStage,
    pub elapsed: f32,
    pub fade_out: f32, // 0.0 = splash fully visible, 1.0 = desktop fully visible
    pub status_text: &'static str,
    pub ready_services: usize,
    logo_alpha: f32,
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
            };
        }
        Self {
            stage: SplashStage::LogoIn,
            elapsed: 0.0,
            fade_out: 0.0,
            status_text: "Starting system services",
            ready_services: 0,
            logo_alpha: 0.0,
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
    /// Does not add artificial delays once services are ready.
    pub fn tick(&mut self, dt_secs: f32) -> bool {
        if self.stage == SplashStage::Done {
            return false;
        }
        let dt = dt_secs.clamp(0.004, 0.05);
        self.elapsed += dt;

        // Smooth logo fade-in over ~0.35s
        self.logo_alpha = (self.elapsed / 0.35).clamp(0.0, 1.0);

        match self.stage {
            SplashStage::LogoIn => {
                self.ready_services = Self::probe_services();
                self.status_text = match self.ready_services {
                    0 => "Starting system services",
                    1 | 2 => "Initializing logging and monitoring",
                    _ => "Preparing desktop",
                };
                if self.elapsed >= 0.35 {
                    self.stage = SplashStage::WaitingServices;
                }
            }
            SplashStage::WaitingServices => {
                self.ready_services = Self::probe_services();
                self.status_text = match self.ready_services {
                    0 => "Starting system services",
                    1 | 2 => "Initializing logging and monitoring",
                    _ => "Preparing desktop",
                };
                // Transition immediately once all 3 services are up, or safety cap after 4s
                // so startup never stalls if a service is absent in a standalone test.
                if self.ready_services >= 3 || self.elapsed >= 4.0 {
                    self.stage = SplashStage::Transitioning;
                }
            }
            SplashStage::Transitioning => {
                self.status_text = "Starting desktop";
                self.fade_out = (self.fade_out + dt / 0.38).min(1.0);
                if self.fade_out >= 1.0 {
                    self.stage = SplashStage::Done;
                    return false;
                }
            }
            SplashStage::Done => return false,
        }
        true
    }

    /// Draw a minimal geometric monogram (charcoal/white/warm-grey, zero glow or neon).
    fn draw_minimal_emblem(cv: &mut Canvas, cx: i32, cy: i32, half: i32, opacity: u8) {
        let hf = half as f32;
        let thick = (hf * 0.22).max(2.5);
        for dy in -(half + 2)..=(half + 2) {
            for dx in -(half + 2)..=(half + 2) {
                let fx = dx as f32;
                let fy = dy as f32;
                if fx.abs() > hf || fy.abs() > hf {
                    continue;
                }
                let d1 = (fx - fy).abs() * 0.7071;
                let d2 = (fx + fy).abs() * 0.7071;
                let a1 = ((thick - d1 + 0.8) / 1.6).clamp(0.0, 1.0);
                let a2 = ((thick - d2 + 0.8) / 1.6).clamp(0.0, 1.0);
                if a1 > 0.01 || a2 > 0.01 {
                    let (col, cov) = if a1 >= a2 {
                        (SOFT_WHITE, a1)
                    } else {
                        (WARM_GREY, a2)
                    };
                    let ea = ((cov * opacity as f32) as u8).min(opacity);
                    cv.blend_px(cx + dx, cy + dy, col, ea);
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

        // Centered minimal emblem + wordmark
        let scale = ((cv.height as f32) / 800.0).clamp(0.8, 1.5);
        let emb_half = (24.0 * scale) as i32;
        let emb_y = cy - (56.0 * scale) as i32;
        Self::draw_minimal_emblem(cv, cx, emb_y, emb_half, content_a);

        let font = ttf::atlas();
        let word = "XENO OS";
        let word_w = font.measure(FontId::Heading, word);
        let word_y = cy + (2.0 * scale) as i32;
        font.draw(cv, FontId::Heading, cx - word_w / 2, word_y, word, SOFT_WHITE, content_a);

        // Subtle minimal indeterminate hairline indicator (no fake percentage!)
        let bar_w = (180.0 * scale) as i32;
        let bar_h = 2;
        let bar_x = cx - bar_w / 2;
        let bar_y = word_y + (50.0 * scale) as i32;
        cv.fill_rounded_rect_aa(bar_x, bar_y, bar_w, bar_h, 1.0, TRACK_GREY, content_a);

        // Smooth sine back-and-forth muted-grey indicator segment
        let seg_w = (46.0 * scale) as i32;
        let travel = (bar_w - seg_w).max(1) as f32;
        let phase = ((self.elapsed * 1.35).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
        let seg_x = bar_x + (phase * travel).round() as i32;
        cv.fill_rounded_rect_aa(seg_x, bar_y, seg_w, bar_h, 1.0, LIGHT_GREY, content_a);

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
    fn splash_fades_in_and_transitions_smoothly() {
        let mut s = BootSplash::new(true);
        assert!(s.is_active());
        assert_eq!(s.stage, SplashStage::LogoIn);
        for _ in 0..20 {
            s.tick(0.02);
        }
        assert!(s.logo_alpha >= 0.99);
        assert!(s.stage == SplashStage::WaitingServices || s.stage == SplashStage::Transitioning);

        // Force transition and verify it completes cleanly
        s.stage = SplashStage::Transitioning;
        for _ in 0..30 {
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
    }
}
