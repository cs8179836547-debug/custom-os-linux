mod appcenter;
mod apps;
mod bus_client;
mod drm;
mod gfx;
mod hw_compat_ui;
mod icons;
mod input;
mod installer_ui;
mod notifications;
mod perf_ui;
mod phase7_ui;
mod security_ui;
mod splash;
mod theme;
mod ttf;
mod wm;

use std::env;
use std::thread;
use std::time::{Duration, Instant};

use drm::DrmDisplay;
use gfx::Canvas;
use hw_compat_ui::SettingsTab;
use input::{DesktopEvent, EvdevReader};
use splash::BootSplash;
use wm::{AppKind, DesktopState};

fn run_autotest(dump_ppm: Option<&str>) -> i32 {
    let mut state = DesktopState::new(1280, 800, "1280x800 (DRM/KMS virtio-gpu)".into());
    let mut cv = Canvas::new(1280, 800);
    state.render(&mut cv);
    if let Some(path) = dump_ppm
        && let Err(e) = cv.save_ppm(path)
    {
        eprintln!("[xeno-desktop] failed to save ppm: {e}");
        return 1;
    }

    // Exercise file manager CRUD, delete confirmation, search, theme/wallpaper, launcher, workspaces, notifications
    let base = "/tmp/xeno_gui_test_dir";
    let _ = std::fs::remove_dir_all(base);
    let _ = std::fs::create_dir_all(base);
    state.file_mgr.cwd = base.into();
    state.file_mgr.create_folder("sub");
    state.file_mgr.create_demo_file("hello.txt", "gui-ok");
    let fm_ok = state.file_mgr.rename_item("hello.txt", "hello2.txt")
        && state.file_mgr.copy_item("hello2.txt", "hello_copy.txt")
        && state.file_mgr.move_item("hello_copy.txt", "/tmp/xeno_gui_test_dir/sub/moved.txt");
    state.file_mgr.set_search("hello2");
    let search_ok = state.file_mgr.entries.len() == 1;
    state.file_mgr.set_search("");
    state.file_mgr.request_delete("hello2.txt");
    state.file_mgr.cancel_delete();
    state.file_mgr.request_delete("hello2.txt");
    let del_ok = state.file_mgr.confirm_and_delete();
    let _ = std::fs::remove_dir_all(base);
    state.cycle_theme();
    state.cycle_wallpaper();
    state.launcher_open = true;
    state.render(&mut cv);
    state.launcher_open = false;
    state.switch_workspace(1);
    state.open_app(AppKind::Security, 120, 90, 380, 220);
    state.open_app(AppKind::Console, 520, 120, 380, 220);
    state.render(&mut cv);
    println!("GUI_AUTOTEST_FM_CRUD={}", if fm_ok && search_ok && del_ok { "PASS" } else { "FAIL" });
    println!("GUI_AUTOTEST_WINDOWS={}", state.windows.len());
    println!("GUI_AUTOTEST_THEME={}", state.theme().name);
    println!("GUI_AUTOTEST_WALLPAPER={}", state.wallpaper().name());
    println!("GUI_AUTOTEST_APPS={}", state.apps_meta.len());
    println!("GUI_AUTOTEST_NOTIFS={}", state.notifs.history.len());
    if fm_ok && search_ok && del_ok {
        println!("GUI_AUTOTEST_PASS");
        0
    } else {
        println!("GUI_AUTOTEST_FAIL");
        1
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--autotest") {
        let dump = args.windows(2).find(|w| w[0] == "--dump-ppm").map(|w| w[1].as_str());
        std::process::exit(run_autotest(dump));
    }
    if let Some(path) = args.windows(2).find(|w| w[0] == "--splash-preview").map(|w| w[1].as_str()) {
        let mut s = BootSplash::new(true);
        for _ in 0..55 {
            s.tick(0.04);
        }
        let mut cv = Canvas::new(1280, 800);
        s.render(&mut cv);
        if let Err(e) = cv.save_ppm(path) {
            eprintln!("[xeno-desktop] splash preview error: {e}");
            std::process::exit(1);
        }
        println!("saved splash preview {path}");
        return;
    }
    if let Some(dir) = args.windows(2).find(|w| w[0] == "--splash-seq").map(|w| w[1].as_str()) {
        let _ = std::fs::create_dir_all(dir);
        let mut cv = Canvas::new(1280, 800);
        for (idx, steps) in [7usize, 20, 35, 53].iter().enumerate() {
            let mut s = BootSplash::new(true);
            for _ in 0..*steps {
                s.tick(0.04);
            }
            s.render(&mut cv);
            let out = format!("{dir}/splash_step_{idx}.ppm");
            if let Err(e) = cv.save_ppm(&out) {
                eprintln!("[xeno-desktop] splash seq error: {e}");
                std::process::exit(1);
            }
            println!(
                "saved {out} elapsed={:.2}s connect={:.2}",
                s.elapsed, s.connect_progress
            );
        }
        return;
    }

    if let Some(dir) = args.windows(2).find(|w| w[0] == "--multi-res-test").map(|w| w[1].as_str()) {
        let _ = std::fs::create_dir_all(dir);
        for (rw, rh) in [(1366usize, 768usize), (1920, 1080), (2560, 1440), (3840, 2160)] {
            let mut st = DesktopState::new(rw as i32, rh as i32, format!("{rw}x{rh} (Scale 100%)"));
            st.a11y.reduced_motion = true;
            st.open_app(AppKind::Settings, 168, 72, 720, 444);
            st.hw_compat.tab = SettingsTab::About;
            let mut cv = Canvas::new(rw, rh);
            let t0 = Instant::now();
            st.render(&mut cv);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            let out = format!("{dir}/res_{rw}x{rh}.ppm");
            if let Err(e) = cv.save_ppm(&out) {
                eprintln!("[xeno-desktop] multi-res save error: {e}");
                std::process::exit(1);
            }
            println!("MULTI_RES={rw}x{rh} RENDER_MS={ms:.2} SAVED={out}");
        }
        return;
    }

    if let Some(dir) = args.windows(2).find(|w| w[0] == "--theme-showcase").map(|w| w[1].as_str()) {
        let _ = std::fs::create_dir_all(dir);
        let cases = [
            ("dark_about", 0usize, SettingsTab::About),
            ("light_personalization", 1usize, SettingsTab::Personalization),
            ("highcontrast_compat", 2usize, SettingsTab::Compatibility),
        ];
        for (name, tidx, tab) in cases {
            let mut st = DesktopState::new(1280, 800, "1280x800 (DRM/KMS)".into());
            st.theme_idx = tidx;
            st.ensure_bg_cache();
            st.a11y.reduced_motion = true;
            st.hw_compat.tab = tab;
            st.open_app(AppKind::Settings, 168, 72, 720, 444);
            let mut cv = Canvas::new(1280, 800);
            st.render(&mut cv);
            let out = format!("{dir}/theme_{name}.ppm");
            if let Err(e) = cv.save_ppm(&out) {
                eprintln!("[xeno-desktop] theme showcase error: {e}");
                std::process::exit(1);
            }
            println!("THEME_SHOT={name} SAVED={out}");
        }
        return;
    }

    if args.iter().any(|a| a == "--bench") {
        let mut state = DesktopState::new(1280, 800, "1280x800 (Benchmark)".into());
        let mut cv = Canvas::new(1280, 800);
        // Warm up
        state.render(&mut cv);
        let frames = 60;
        let t0 = Instant::now();
        for i in 0..frames {
            state.dock_target_idx = (i / 10) % 10;
            state.tick_animations(0.016);
            state.render(&mut cv);
        }
        let elapsed = t0.elapsed();
        let ms = elapsed.as_secs_f64() * 1000.0 / frames as f64;
        println!("BENCH_HOME_MS_PER_FRAME={ms:.2} ({:.1} FPS)", 1000.0 / ms);

        state.open_app(AppKind::Files, 140, 96, 580, 360);
        let t1 = Instant::now();
        for _ in 0..frames {
            state.tick_animations(0.016);
            state.render(&mut cv);
        }
        let ms2 = t1.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        println!("BENCH_WINDOW_MS_PER_FRAME={ms2:.2} ({:.1} FPS)", 1000.0 / ms2);
        return;
    }

    if let Some(path) = args.windows(2).find(|w| w[0] == "--dump-ppm").map(|w| w[1].as_str()) {
        let state = DesktopState::new(1280, 800, "1280x800 (Software Render)".into());
        let mut cv = Canvas::new(1280, 800);
        state.render(&mut cv);
        if let Err(e) = cv.save_ppm(path) {
            eprintln!("[xeno-desktop] dump error: {e}");
            std::process::exit(1);
        }
        println!("saved {path}");
        return;
    }

    let mut disp = None;
    for attempt in 0..10 {
        match DrmDisplay::open_first() {
            Ok(d) => {
                disp = Some(d);
                break;
            }
            Err(e) => {
                if attempt == 9 {
                    eprintln!("[xeno-desktop] DRM/KMS init failed: {e}");
                    std::process::exit(1);
                }
                thread::sleep(Duration::from_millis(250));
            }
        }
    }
    let mut disp = disp.expect("DRM display checked above");
    let w = disp.width as usize;
    let h = disp.height as usize;
    println!("[xeno-desktop] initialized display {}", disp.info());

    let mut ev = EvdevReader::open_all(disp.width as i32, disp.height as i32);
    println!("[xeno-desktop] opened {} evdev input devices", ev.device_count());

    let mut state = DesktopState::new(disp.width as i32, disp.height as i32, disp.info());
    let mut cv = Canvas::new(w, h);
    if args.iter().any(|a| a == "--show-launcher") {
        state.launcher_open = true;
    }
    let splash_enabled = !args.iter().any(|a| a == "--no-splash");
    let mut splash = BootSplash::new(splash_enabled);
    let mut splash_logged_done = !splash_enabled;
    let bus = bus_client::AsyncBusClient::spawn();
    if splash_enabled {
        println!("[xeno-desktop] splash started (charcoal minimal, drm={})", disp.info());
    }

    let max_secs: Option<u64> = args
        .windows(2)
        .find(|w| w[0] == "--duration-secs")
        .and_then(|w| w[1].parse().ok());
    let start = Instant::now();
    let mut last_frame = Instant::now();
    let mut last_sample = Instant::now();
    let mut last_hal = Instant::now();
    let mut last_minute = apps::read_system_clock().hh_mm;
    let mut prev_cpu = xeno_hal::compute::read_cpu_times();
    let frame_budget = Duration::from_millis(16); // ~60 FPS target

    loop {
        let frame_start = Instant::now();
        let dt = frame_start.duration_since(last_frame).as_secs_f32();
        last_frame = frame_start;

        for e in ev.poll() {
            match e {
                DesktopEvent::MouseMove(x, y) => state.handle_mouse_move(x, y),
                DesktopEvent::MouseButton { down } => state.handle_mouse_button(down),
                DesktopEvent::KeyPress(code) => state.handle_key(code),
            }
        }
        if last_sample.elapsed() >= Duration::from_secs(1) {
            let added = ev.rescan();
            if added > 0 {
                println!("[xeno-desktop] hotplugged {added} evdev input device(s) (total={})", ev.device_count());
            }
            if let (Some(prev), Some(cur)) = (prev_cpu, xeno_hal::compute::read_cpu_times()) {
                let pct = xeno_hal::compute::cpu_delta_percent(prev, cur);
                state.push_cpu_sample(pct);
                prev_cpu = Some(cur);
                if state.windows.iter().any(|win| win.app == AppKind::Monitor && !win.minimized) {
                    state.dirty = true;
                }
            }
            if last_hal.elapsed() >= Duration::from_secs(3) {
                state.refresh_hal();
                last_hal = Instant::now();
            }
            let cur_min = apps::read_system_clock().hh_mm;
            if cur_min != last_minute {
                last_minute = cur_min;
                state.dirty = true;
            }
            last_sample = Instant::now();
        }
        if let Some(bs) = bus.try_recv() {
            if bs.connected != state.bus_connected || bs.services_ok != state.bus_services_ok {
                println!(
                    "[xeno-desktop] sysbus connected={} services={}/12",
                    bs.connected, bs.services_ok
                );
            }
            state.bus_connected = bs.connected;
            state.bus_services_ok = bs.services_ok;
            state.dirty = true;
        }
        let was_locked = state.locked;
        let splash_anim = splash.tick(dt);
        if state.locked != was_locked {
            bus.send_async("session", if state.locked { "lock" } else { "unlock" }, "");
        }
        if !splash_logged_done && !splash.is_active() {
            println!(
                "[xeno-desktop] splash transitioned -> desktop active in {}ms (services={})",
                start.elapsed().as_millis(),
                splash.ready_services
            );
            splash_logged_done = true;
            state.dirty = true;
        }
        let animating = state.tick_animations(dt) || splash_anim;
        if state.dirty || animating {
            if splash.is_active() && splash.fade_out == 0.0 {
                splash.render(&mut cv);
            } else {
                state.render(&mut cv);
                if splash.is_active() {
                    splash.render(&mut cv);
                }
            }
            disp.present(&cv.pixels, w, h);
            state.dirty = false;
        }

        if state.exit_requested {
            break;
        }
        if let Some(limit) = max_secs
            && start.elapsed().as_secs() >= limit
        {
            break;
        }
        let spent = frame_start.elapsed();
        if spent < frame_budget {
            thread::sleep(frame_budget - spent);
        }
    }
    println!("[xeno-desktop] exited cleanly");
}
