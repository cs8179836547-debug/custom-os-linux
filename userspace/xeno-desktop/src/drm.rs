use std::fs::{File, OpenOptions};
use std::io;
use std::os::unix::io::AsRawFd;
use std::ptr;

const DRM_IOCTL_SET_MASTER: u64 = 0x641e;
const DRM_IOCTL_MODE_GETRESOURCES: u64 = 0xc040_64a0;
const DRM_IOCTL_MODE_GETCONNECTOR: u64 = 0xc050_64a7;
const DRM_IOCTL_MODE_GETENCODER: u64 = 0xc014_64a6;
const DRM_IOCTL_MODE_CREATE_DUMB: u64 = 0xc020_64b2;
const DRM_IOCTL_MODE_MAP_DUMB: u64 = 0xc010_64b3;
const DRM_IOCTL_MODE_DESTROY_DUMB: u64 = 0xc004_64b4;
const DRM_IOCTL_MODE_ADDFB: u64 = 0xc01c_64ae;
const DRM_IOCTL_MODE_SETCRTC: u64 = 0xc068_64a2;
const DRM_IOCTL_MODE_DIRTYFB: u64 = 0xc018_64b1;

const PROT_READ: i32 = 1;
const PROT_WRITE: i32 = 2;
const MAP_SHARED: i32 = 1;
const MAP_FAILED: *mut u8 = usize::MAX as *mut u8;

unsafe extern "C" {
    fn ioctl(fd: i32, request: u64, ...) -> i32;
    fn mmap(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, offset: i64) -> *mut u8;
    fn munmap(addr: *mut u8, len: usize) -> i32;
}

#[repr(C)]
#[derive(Default)]
struct ModeCardRes {
    fb_id_ptr: u64,
    crtc_id_ptr: u64,
    connector_id_ptr: u64,
    encoder_id_ptr: u64,
    count_fbs: u32,
    count_crtcs: u32,
    count_connectors: u32,
    count_encoders: u32,
    min_width: u32,
    max_width: u32,
    min_height: u32,
    max_height: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ModeModeInfo {
    clock: u32,
    hdisplay: u16,
    hsync_start: u16,
    hsync_end: u16,
    htotal: u16,
    hskew: u16,
    vdisplay: u16,
    vsync_start: u16,
    vsync_end: u16,
    vtotal: u16,
    vscan: u16,
    vrefresh: u32,
    flags: u32,
    kind: u32,
    name: [u8; 32],
}

#[repr(C)]
#[derive(Default)]
struct ModeGetConnector {
    encoders_ptr: u64,
    modes_ptr: u64,
    props_ptr: u64,
    prop_values_ptr: u64,
    count_modes: u32,
    count_props: u32,
    count_encoders: u32,
    encoder_id: u32,
    connector_id: u32,
    connector_type: u32,
    connector_type_id: u32,
    connection: u32,
    mm_width: u32,
    mm_height: u32,
    subpixel: u32,
    pad: u32,
}

#[repr(C)]
#[derive(Default)]
struct ModeGetEncoder {
    encoder_id: u32,
    encoder_type: u32,
    crtc_id: u32,
    possible_crtcs: u32,
    possible_clones: u32,
}

#[repr(C)]
#[derive(Default)]
struct ModeCreateDumb {
    height: u32,
    width: u32,
    bpp: u32,
    flags: u32,
    handle: u32,
    pitch: u32,
    size: u64,
}

#[repr(C)]
#[derive(Default)]
struct ModeMapDumb {
    handle: u32,
    pad: u32,
    offset: u64,
}

#[repr(C)]
#[derive(Default)]
struct ModeDestroyDumb {
    handle: u32,
}

#[repr(C)]
#[derive(Default)]
struct ModeFbCmd {
    fb_id: u32,
    width: u32,
    height: u32,
    pitch: u32,
    bpp: u32,
    depth: u32,
    handle: u32,
}

#[repr(C)]
#[derive(Default)]
struct ModeCrtc {
    set_connectors_ptr: u64,
    count_connectors: u32,
    crtc_id: u32,
    fb_id: u32,
    x: u32,
    y: u32,
    gamma_size: u32,
    mode_valid: u32,
    mode: ModeModeInfo,
}

#[repr(C)]
#[derive(Default)]
struct ModeFbDirtyCmd {
    fb_id: u32,
    flags: u32,
    color: u32,
    num_clips: u32,
    clips_ptr: u64,
}

pub struct DrmDisplay {
    file: File,
    pub width: u32,
    pub height: u32,
    pub pitch_px: usize,
    fb_id: u32,
    handle: u32,
    map_ptr: *mut u8,
    map_size: usize,
    crtc_id: u32,
    conn_id: u32,
}

impl DrmDisplay {
    pub fn open_first() -> io::Result<Self> {
        let mut last_err = io::Error::new(io::ErrorKind::NotFound, "no /dev/dri/card* found");
        for idx in 0..4 {
            let path = format!("/dev/dri/card{idx}");
            match OpenOptions::new().read(true).write(true).open(&path) {
                Ok(file) => match Self::init_on_file(file) {
                    Ok(disp) => return Ok(disp),
                    Err(e) => last_err = e,
                },
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }

    fn init_on_file(file: File) -> io::Result<Self> {
        let fd = file.as_raw_fd();
        // SAFETY: Best-effort DRM master request on an open DRM device fd.
        unsafe {
            let _ = ioctl(fd, DRM_IOCTL_SET_MASTER, 0u64);
        }

        let mut res = ModeCardRes::default();
        // SAFETY: `res` matches `struct drm_mode_card_res` (64 bytes).
        if unsafe { ioctl(fd, DRM_IOCTL_MODE_GETRESOURCES, &mut res) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let mut crtcs = vec![0u32; res.count_crtcs as usize];
        let mut conns = vec![0u32; res.count_connectors as usize];
        let mut encs = vec![0u32; res.count_encoders as usize];
        let mut fbs = vec![0u32; res.count_fbs as usize];
        res.crtc_id_ptr = crtcs.as_mut_ptr() as u64;
        res.connector_id_ptr = conns.as_mut_ptr() as u64;
        res.encoder_id_ptr = encs.as_mut_ptr() as u64;
        res.fb_id_ptr = fbs.as_mut_ptr() as u64;
        // SAFETY: All output arrays are sized per the first `GETRESOURCES` call.
        if unsafe { ioctl(fd, DRM_IOCTL_MODE_GETRESOURCES, &mut res) } != 0 {
            return Err(io::Error::last_os_error());
        }

        let mut chosen: Option<(u32, u32, ModeModeInfo)> = None;
        for &cid in &conns {
            let mut conn = ModeGetConnector {
                connector_id: cid,
                ..Default::default()
            };
            // SAFETY: First call queries array counts for connector `cid`.
            if unsafe { ioctl(fd, DRM_IOCTL_MODE_GETCONNECTOR, &mut conn) } != 0 {
                continue;
            }
            if conn.connection != 1 || conn.count_modes == 0 {
                continue;
            }
            let mut modes = vec![ModeModeInfo::default(); conn.count_modes as usize];
            let mut c_encs = vec![0u32; conn.count_encoders as usize];
            let mut props = vec![0u32; conn.count_props as usize];
            let mut pvals = vec![0u64; conn.count_props as usize];
            conn.modes_ptr = modes.as_mut_ptr() as u64;
            conn.encoders_ptr = c_encs.as_mut_ptr() as u64;
            conn.props_ptr = props.as_mut_ptr() as u64;
            conn.prop_values_ptr = pvals.as_mut_ptr() as u64;
            // SAFETY: Buffers sized per previous `GETCONNECTOR` call.
            if unsafe { ioctl(fd, DRM_IOCTL_MODE_GETCONNECTOR, &mut conn) } != 0 {
                continue;
            }

            // Pick 1024x768 or 1280x800 if available, otherwise first mode
            let mode = modes
                .iter()
                .find(|m| (m.hdisplay == 1024 && m.vdisplay == 768) || (m.hdisplay == 1280 && m.vdisplay == 800))
                .copied()
                .unwrap_or(modes[0]);

            let mut crtc_id = 0u32;
            if conn.encoder_id != 0 {
                let mut enc = ModeGetEncoder {
                    encoder_id: conn.encoder_id,
                    ..Default::default()
                };
                // SAFETY: `enc` matches `struct drm_mode_get_encoder` (20 bytes).
                if unsafe { ioctl(fd, DRM_IOCTL_MODE_GETENCODER, &mut enc) } == 0 && enc.crtc_id != 0 {
                    crtc_id = enc.crtc_id;
                }
            }
            if crtc_id == 0 && !crtcs.is_empty() {
                crtc_id = crtcs[0];
            }
            if crtc_id != 0 {
                chosen = Some((cid, crtc_id, mode));
                break;
            }
        }

        let Some((conn_id, crtc_id, mode)) = chosen else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no connected DRM display"));
        };

        let width = mode.hdisplay as u32;
        let height = mode.vdisplay as u32;

        let mut create = ModeCreateDumb {
            width,
            height,
            bpp: 32,
            ..Default::default()
        };
        // SAFETY: `create` matches `struct drm_mode_create_dumb` (32 bytes).
        if unsafe { ioctl(fd, DRM_IOCTL_MODE_CREATE_DUMB, &mut create) } != 0 {
            return Err(io::Error::last_os_error());
        }

        let mut fb = ModeFbCmd {
            width,
            height,
            pitch: create.pitch,
            bpp: 32,
            depth: 24,
            handle: create.handle,
            ..Default::default()
        };
        // SAFETY: `fb` matches `struct drm_mode_fb_cmd` (28 bytes).
        if unsafe { ioctl(fd, DRM_IOCTL_MODE_ADDFB, &mut fb) } != 0 {
            return Err(io::Error::last_os_error());
        }

        let mut map = ModeMapDumb {
            handle: create.handle,
            ..Default::default()
        };
        // SAFETY: `map` matches `struct drm_mode_map_dumb` (16 bytes).
        if unsafe { ioctl(fd, DRM_IOCTL_MODE_MAP_DUMB, &mut map) } != 0 {
            return Err(io::Error::last_os_error());
        }

        // SAFETY: `map.offset` and `create.size` come directly from `MAP_DUMB` / `CREATE_DUMB`.
        let map_ptr = unsafe {
            mmap(
                ptr::null_mut(),
                create.size as usize,
                PROT_READ | PROT_WRITE,
                MAP_SHARED,
                fd,
                map.offset as i64,
            )
        };
        if map_ptr == MAP_FAILED || map_ptr.is_null() {
            return Err(io::Error::last_os_error());
        }

        let mut conn_arr = [conn_id];
        let mut crtc = ModeCrtc {
            set_connectors_ptr: conn_arr.as_mut_ptr() as u64,
            count_connectors: 1,
            crtc_id,
            fb_id: fb.fb_id,
            x: 0,
            y: 0,
            gamma_size: 0,
            mode_valid: 1,
            mode,
        };
        // SAFETY: `crtc` matches `struct drm_mode_crtc` (104 bytes) and `conn_arr` stays alive.
        if unsafe { ioctl(fd, DRM_IOCTL_MODE_SETCRTC, &mut crtc) } != 0 {
            return Err(io::Error::last_os_error());
        }

        Ok(Self {
            file,
            width,
            height,
            pitch_px: (create.pitch / 4) as usize,
            fb_id: fb.fb_id,
            handle: create.handle,
            map_ptr,
            map_size: create.size as usize,
            crtc_id,
            conn_id,
        })
    }

    pub fn present(&mut self, src: &[u32], src_w: usize, src_h: usize) {
        let dst_w = self.width as usize;
        let dst_h = self.height as usize;
        let copy_w = src_w.min(dst_w);
        let copy_h = src_h.min(dst_h);
        // SAFETY: `self.map_ptr` points to a valid `self.map_size`-byte mmap buffer.
        let dst = unsafe { std::slice::from_raw_parts_mut(self.map_ptr as *mut u32, self.map_size / 4) };
        if src_w == dst_w && src_h == dst_h && self.pitch_px == dst_w {
            let n = dst_w * dst_h;
            dst[..n].copy_from_slice(&src[..n]);
        } else {
            for y in 0..copy_h {
                let s_off = y * src_w;
                let d_off = y * self.pitch_px;
                dst[d_off..d_off + copy_w].copy_from_slice(&src[s_off..s_off + copy_w]);
            }
        }
        let mut dirty = ModeFbDirtyCmd {
            fb_id: self.fb_id,
            ..Default::default()
        };
        // SAFETY: `DIRTYFB` flushes virtio-gpu dumb buffer updates to the QEMU scanout.
        unsafe {
            let _ = ioctl(self.file.as_raw_fd(), DRM_IOCTL_MODE_DIRTYFB, &mut dirty);
        }
    }

    pub fn info(&self) -> String {
        format!("{}x{} (DRM/KMS crtc={} conn={})", self.width, self.height, self.crtc_id, self.conn_id)
    }
}

impl Drop for DrmDisplay {
    fn drop(&mut self) {
        if !self.map_ptr.is_null() && self.map_ptr != MAP_FAILED {
            // SAFETY: Matches successful `mmap` in `init_on_file`.
            unsafe {
                let _ = munmap(self.map_ptr, self.map_size);
            }
        }
        let mut destroy = ModeDestroyDumb { handle: self.handle };
        // SAFETY: Destroys the dumb buffer handle owned by this display instance.
        unsafe {
            let _ = ioctl(self.file.as_raw_fd(), DRM_IOCTL_MODE_DESTROY_DUMB, &mut destroy);
        }
    }
}
