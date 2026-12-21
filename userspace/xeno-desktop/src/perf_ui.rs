use xeno_core::{mem, net, proc as xproc, storage, sysinfo};
use xeno_hal::{Capability, HardwareSnapshot, perf};

use crate::gfx::Canvas;
use crate::theme::Theme;
use crate::ttf::FontId;

pub struct PerfDashboardState {
    pub profile_selected: &'static str,
    pub status_msg: String,
    pub snap: perf::PerfSnapshot,
}

impl PerfDashboardState {
    pub fn new() -> Self {
        Self {
            profile_selected: "balanced",
            status_msg: String::from("Real hardware & kernel counters"),
            snap: perf::probe_perf(),
        }
    }

    pub fn refresh(&mut self) {
        self.snap = perf::probe_perf();
    }

    pub fn handle_click(&mut self, rx: i32, ry: i32, w: i32, h: i32) {
        // Power profile buttons along bottom bar
        let py = h - 42;
        if ry >= py && ry <= py + 28 {
            let bw = (w - 48) / 3;
            let idx = ((rx - 16) / (bw + 8)) as usize;
            let profile = match idx {
                0 => "power_saver",
                1 => "balanced",
                2 => "performance",
                _ => return,
            };
            match perf::set_power_profile(profile) {
                Ok(applied) => {
                    self.profile_selected = profile;
                    self.status_msg = format!("Applied cpufreq EPP: {applied}");
                }
                Err(e) => {
                    self.status_msg = format!("Profile unavailable: {e}");
                }
            }
            self.refresh();
        }
    }

    pub fn render(
        &self,
        cv: &mut Canvas,
        theme: &Theme,
        hal: &HardwareSnapshot,
        cpu_hist: &[f32],
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        op: f32,
    ) {
        let a = |base: u8| ((base as f32) * op) as u8;
        let si = sysinfo::read_sysinfo();
        let mi = mem::read_meminfo().unwrap_or_default();
        let procs = xproc::list_processes().unwrap_or_default();
        let mounts = storage::list_mounts().unwrap_or_default();
        let ifaces = net::list_interfaces();

        // CPU Utilization & sparkline
        let cpu_cur = cpu_hist.last().copied().unwrap_or(0.0);
        let freq_txt = match (self.snap.cpu_cur_mhz, self.snap.cpu_governor.as_deref()) {
            (Some(mhz), Some(gov)) => format!("CPU {cpu_cur:.1}%  •  {mhz} MHz ({gov})"),
            (Some(mhz), None) => format!("CPU {cpu_cur:.1}%  •  {mhz} MHz"),
            _ => format!("CPU {cpu_cur:.1}%  •  {} core(s)", hal.compute.cpu_cores),
        };
        cv.draw_text(FontId::Bold, x + 16, y + 8, &freq_txt, theme.text);
        cv.draw_text(FontId::Small, x + w - 122, y + 10, &format!("Up: {:.1}s", si.uptime_secs), theme.text_muted);

        let gx = x + 16;
        let gy = y + 30;
        let gw = (w - 32).max(40);
        let gh = 48;
        cv.fill_rounded_rect_aa(gx, gy, gw, gh, 10.0, theme.card_bg, a(200));
        cv.stroke_rounded_rect_aa(gx, gy, gw, gh, 10.0, 1.0, theme.card_border, a(150));
        if cpu_hist.len() > 1 {
            let step = gw as f32 / (cpu_hist.len() - 1) as f32;
            for i in 1..cpu_hist.len() {
                let x0 = gx + ((i - 1) as f32 * step) as i32;
                let y0 = gy + gh - 4 - ((cpu_hist[i - 1].clamp(0.0, 100.0) / 100.0) * (gh - 8) as f32) as i32;
                let x1 = gx + (i as f32 * step) as i32;
                let y1 = gy + gh - 4 - ((cpu_hist[i].clamp(0.0, 100.0) / 100.0) * (gh - 8) as f32) as i32;
                cv.draw_line_aa(x0, y0, x1, y1, 2.0, theme.accent_alt, a(245));
            }
        }

        // Memory + Swap/zram bar
        let my = gy + gh + 10;
        let pct = mi.used_percent() as f32;
        cv.draw_text(
            FontId::Small,
            x + 16,
            my,
            &format!(
                "RAM: {} / {} MiB ({:.1}%)  •  Swap: {}/{} MiB  •  zram={}",
                mi.used_kb() / 1024,
                mi.total_kb / 1024,
                pct,
                self.snap.swap_used_mib,
                self.snap.swap_total_mib,
                if self.snap.zram_present { "yes" } else { "no" }
            ),
            theme.text,
        );
        cv.fill_rounded_rect_aa(x + 16, my + 18, w - 32, 9, 4.5, theme.divider, a(180));
        let fw = (((w - 32) as f32) * (pct / 100.0).clamp(0.03, 1.0)) as i32;
        cv.fill_rounded_rect_aa(x + 16, my + 18, fw, 9, 4.5, theme.accent, a(245));

        // 2x2 real hardware telemetry cards
        let cy = my + 36;
        let cw = (w - 44) / 2;
        let ch = 40;
        let gpu_txt = match self.snap.gpu_busy_pct {
            Some(v) => format!("{v}% busy (sysfs)"),
            None => "Not exposed by driver".into(),
        };
        let bat_txt = match &hal.battery {
            Capability::Available(b) => format!("{}% {}", b.capacity_pct, b.status),
            _ => "AC / No battery".into(),
        };
        let therm_txt = if let Some(t) = hal.sensors.thermals.first() {
            format!("{} {:.1}°C", t.label, t.temp_c)
        } else {
            "No sensor exposed".into()
        };
        let st_txt = mounts
            .iter()
            .find(|m| m.target == "/tmp" || m.target == "/")
            .map(|m| format!("{} MiB free (IO {}r/{}w)", m.avail_kb / 1024, self.snap.disk_read_sectors, self.snap.disk_write_sectors))
            .unwrap_or_else(|| "N/A".into());

        let cards = [
            ("GPU Utilization", gpu_txt),
            ("Battery / Power", bat_txt),
            ("Thermals", therm_txt),
            ("Storage & I/O", st_txt),
        ];
        for (i, (k, v)) in cards.iter().enumerate() {
            let col = (i % 2) as i32;
            let row = (i / 2) as i32;
            let tx = x + 16 + col * (cw + 12);
            let ty = cy + row * (ch + 8);
            cv.fill_rounded_rect_aa(tx, ty, cw, ch, 9.0, theme.card_bg, a(195));
            cv.stroke_rounded_rect_aa(tx, ty, cw, ch, 9.0, 1.0, theme.card_border, a(135));
            cv.draw_text(FontId::Small, tx + 10, ty + 4, k, theme.accent_alt);
            cv.draw_text(FontId::Small, tx + 10, ty + 20, v, theme.text);
        }

        // Network + Processes
        let ny = cy + 96;
        let net_s = ifaces.iter().map(|i| format!("{}({})", i.name, i.operstate)).collect::<Vec<_>>().join(" ");
        let psi_s = self.snap.mem_pressure.as_deref().unwrap_or("unavailable");
        cv.draw_text(FontId::Small, x + 16, ny, &format!("Net: {net_s}   •   PSI: {psi_s}"), theme.text_muted);

        let mut ry = ny + 18;
        cv.draw_text(FontId::Bold, x + 16, ry, &format!("Top Processes ({})", procs.len()), theme.text);
        ry += 18;
        for p in procs.iter().take(4) {
            if ry + 16 > y + h - 54 {
                break;
            }
            cv.draw_text(FontId::Mono, x + 16, ry, &format!("{:<5} uid={:<4} {} {}", p.pid, p.uid, p.state, p.comm), theme.text);
            ry += 16;
        }

        // Bottom Power Profile pills: Power Saver | Balanced | Performance
        let py = y + h - 42;
        let bw = (w - 48) / 3;
        for (i, (id, label)) in [
            ("power_saver", "Power Saver"),
            ("balanced", "Balanced"),
            ("performance", "Performance"),
        ]
        .iter()
        .enumerate()
        {
            let bx = x + 16 + i as i32 * (bw + 8);
            let active = self.profile_selected == *id;
            cv.fill_rounded_rect_aa(bx, py, bw, 28, 10.0, if active { theme.accent } else { theme.card_bg }, a(if active { 225 } else { 195 }));
            cv.stroke_rounded_rect_aa(bx, py, bw, 28, 10.0, 1.0, if active { theme.focus_ring } else { theme.card_border }, a(140));
            cv.draw_text_centered(FontId::Small, bx + bw / 2, py + 7, label, if active { 0xffffff } else { theme.text });
        }
    }
}
