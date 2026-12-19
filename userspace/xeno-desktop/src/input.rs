use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

const O_NONBLOCK: i32 = 0o4000;
const EV_KEY: u16 = 0x01;
const EV_REL: u16 = 0x02;
const EV_ABS: u16 = 0x03;

const REL_X: u16 = 0x00;
const REL_Y: u16 = 0x01;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const BTN_LEFT: u16 = 0x110;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RawInputEvent {
    tv_sec: i64,
    tv_usec: i64,
    ev_type: u16,
    code: u16,
    value: i32,
}

#[derive(Debug, Clone)]
pub enum DesktopEvent {
    MouseMove(i32, i32),
    MouseButton { down: bool },
    KeyPress(u16),
}

pub struct EvdevReader {
    files: Vec<File>,
    opened: HashSet<PathBuf>,
    screen_w: i32,
    screen_h: i32,
    mx: i32,
    my: i32,
}

impl EvdevReader {
    pub fn open_all(screen_w: i32, screen_h: i32) -> Self {
        let mut r = Self {
            files: Vec::new(),
            opened: HashSet::new(),
            screen_w,
            screen_h,
            mx: screen_w / 2,
            my: screen_h / 2,
        };
        r.rescan();
        r
    }

    pub fn rescan(&mut self) -> usize {
        let mut added = 0;
        if let Ok(entries) = fs::read_dir("/dev/input") {
            let mut paths: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|s| s.starts_with("event"))
                })
                .collect();
            paths.sort();
            for p in paths {
                if self.opened.contains(&p) {
                    continue;
                }
                if let Ok(f) = OpenOptions::new().read(true).custom_flags(O_NONBLOCK).open(&p) {
                    self.opened.insert(p);
                    self.files.push(f);
                    added += 1;
                }
            }
        }
        added
    }

    pub fn device_count(&self) -> usize {
        self.files.len()
    }

    pub fn poll(&mut self) -> Vec<DesktopEvent> {
        let mut out = Vec::new();
        let mut buf = [0u8; std::mem::size_of::<RawInputEvent>()];
        for f in &mut self.files {
            loop {
                match f.read(&mut buf) {
                    Ok(n) if n == buf.len() => {
                        // SAFETY: `RawInputEvent` is `#[repr(C)]` plain integer fields matching Linux `input_event`.
                        let ev: RawInputEvent = unsafe { std::ptr::read_unaligned(buf.as_ptr() as *const RawInputEvent) };
                        match ev.ev_type {
                            EV_ABS => {
                                if ev.code == ABS_X {
                                    self.mx = ((ev.value as i64 * self.screen_w as i64) / 32767) as i32;
                                    out.push(DesktopEvent::MouseMove(self.mx, self.my));
                                } else if ev.code == ABS_Y {
                                    self.my = ((ev.value as i64 * self.screen_h as i64) / 32767) as i32;
                                    out.push(DesktopEvent::MouseMove(self.mx, self.my));
                                }
                            }
                            EV_REL => {
                                if ev.code == REL_X {
                                    self.mx = (self.mx + ev.value).clamp(0, self.screen_w - 1);
                                    out.push(DesktopEvent::MouseMove(self.mx, self.my));
                                } else if ev.code == REL_Y {
                                    self.my = (self.my + ev.value).clamp(0, self.screen_h - 1);
                                    out.push(DesktopEvent::MouseMove(self.mx, self.my));
                                }
                            }
                            EV_KEY => {
                                if ev.code == BTN_LEFT {
                                    out.push(DesktopEvent::MouseButton { down: ev.value != 0 });
                                } else if ev.value == 1 {
                                    out.push(DesktopEvent::KeyPress(ev.code));
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => break,
                }
            }
        }
        out
    }
}
