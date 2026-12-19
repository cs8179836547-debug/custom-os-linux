use std::ffi::CString;
use std::fs;
use std::io;
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};

static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);
static REBOOT_REQUESTED: AtomicBool = AtomicBool::new(false);
static CHILD_EXITED: AtomicBool = AtomicBool::new(false);

mod sys {
    use std::ffi::{CStr, CString};
    use std::io;
    use std::ptr;

    pub const SIGINT: i32 = 2;
    pub const SIGUSR1: i32 = 10;
    pub const SIGUSR2: i32 = 12;
    pub const SIGTERM: i32 = 15;
    pub const SIGCHLD: i32 = 17;

    pub const WNOHANG: i32 = 1;
    pub const EBUSY: i32 = 16;
    pub const ECHILD: i32 = 10;
    pub const EINTR: i32 = 4;

    pub const MS_NODEV: usize = 4;
    pub const MS_NOEXEC: usize = 8;
    pub const MS_NOSUID: usize = 2;

    pub const LINUX_REBOOT_MAGIC1: u32 = 0xfee1_dead;
    pub const LINUX_REBOOT_MAGIC2: u32 = 672_274_793;
    pub const LINUX_REBOOT_CMD_RESTART: u32 = 0x0123_4567;
    pub const LINUX_REBOOT_CMD_POWER_OFF: u32 = 0x4321_fedc;

    pub type Sighandler = extern "C" fn(i32);

    unsafe extern "C" {
        fn getpid() -> i32;
        fn fork() -> i32;
        fn execv(path: *const i8, argv: *const *const i8) -> i32;
        fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
        fn kill(pid: i32, sig: i32) -> i32;
        fn setsid() -> i32;
        fn mount(
            source: *const i8,
            target: *const i8,
            filesystemtype: *const i8,
            mountflags: usize,
            data: *const u8,
        ) -> i32;
        fn sethostname(name: *const i8, len: usize) -> i32;
        fn sync();
        fn reboot(cmd: i32) -> i32;
        fn syscall(num: isize, ...) -> isize;
        fn signal(signum: i32, handler: Sighandler) -> usize;
        fn siginterrupt(signum: i32, flag: i32) -> i32;
        fn _exit(status: i32) -> !;
    }

    pub fn current_pid() -> i32 {
        // SAFETY: `getpid` is always safe to call and has no pointer arguments.
        unsafe { getpid() }
    }

    pub fn install_signal(signum: i32, handler: Sighandler, interrupt_syscalls: bool) -> io::Result<()> {
        // SAFETY: `handler` is a valid `extern "C" fn(i32)` containing only async-signal-safe atomic stores.
        let ret = unsafe { signal(signum, handler) };
        if ret == usize::MAX {
            return Err(io::Error::last_os_error());
        }
        if interrupt_syscalls {
            // SAFETY: Clearing SA_RESTART via `siginterrupt` ensures blocking `waitpid` breaks with EINTR.
            let rc = unsafe { siginterrupt(signum, 1) };
            if rc != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    pub fn send_signal(pid: i32, sig: i32) {
        if pid > 1 {
            // SAFETY: `pid > 1` targets a non-init child process with a standard POSIX signal.
            unsafe {
                let _ = kill(pid, sig);
            }
        }
    }

    pub fn mount_fs(source: &str, target: &str, fstype: &str, flags: usize) -> io::Result<()> {
        let c_src = CString::new(source).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let c_tgt = CString::new(target).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let c_fs = CString::new(fstype).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        // SAFETY: All string pointers are NUL-terminated `CString` buffers valid for the duration of the syscall.
        let rc = unsafe { mount(c_src.as_ptr(), c_tgt.as_ptr(), c_fs.as_ptr(), flags, ptr::null()) };
        if rc == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub fn set_hostname(name: &str) -> io::Result<()> {
        let c_name = CString::new(name).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        // SAFETY: `c_name` is a valid pointer with exact byte length `name.len()`.
        let rc = unsafe { sethostname(c_name.as_ptr(), name.len()) };
        if rc == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub fn spawn_child(program: &CStr, args: &[&CStr]) -> io::Result<i32> {
        let mut argv: Vec<*const i8> = args.iter().map(|s| s.as_ptr()).collect();
        argv.push(ptr::null());

        // SAFETY: `fork` duplicates the process; the child immediately calls `setsid` and `execv`
        // using pre-allocated NUL-terminated pointers and exits via `_exit` on failure.
        let pid = unsafe { fork() };
        if pid < 0 {
            return Err(io::Error::last_os_error());
        }
        if pid == 0 {
            // SAFETY: Child process creates a new session and executes the requested binary.
            unsafe {
                let _ = setsid();
                execv(program.as_ptr(), argv.as_ptr());
                _exit(127);
            }
        }
        Ok(pid)
    }

    pub fn wait_pid(pid: i32, options: i32) -> io::Result<Option<(i32, i32)>> {
        let mut status: i32 = 0;
        // SAFETY: `status` points to a valid mutable `i32` on the stack.
        let ret = unsafe { waitpid(pid, &mut status, options) };
        if ret < 0 {
            return Err(io::Error::last_os_error());
        }
        if ret == 0 {
            Ok(None)
        } else {
            Ok(Some((ret, status)))
        }
    }

    pub fn system_power(reboot_instead: bool) -> ! {
        // SAFETY: `sync` takes no arguments and flushes filesystem buffers before power transition.
        unsafe { sync() };
        let cmd = if reboot_instead {
            LINUX_REBOOT_CMD_RESTART
        } else {
            LINUX_REBOOT_CMD_POWER_OFF
        };
        // SAFETY: Direct Linux `reboot` syscall (`SYS_reboot = 169` on x86_64) with official magic constants.
        unsafe {
            let _ = syscall(
                169,
                LINUX_REBOOT_MAGIC1 as isize,
                LINUX_REBOOT_MAGIC2 as isize,
                cmd as isize,
                0usize,
            );
            let _ = reboot(cmd as i32);
            _exit(0);
        }
    }
}

extern "C" fn handle_shutdown(_sig: i32) {
    SHUTDOWN_REQUESTED.store(true, Ordering::SeqCst);
}

extern "C" fn handle_reboot(_sig: i32) {
    REBOOT_REQUESTED.store(true, Ordering::SeqCst);
    SHUTDOWN_REQUESTED.store(true, Ordering::SeqCst);
}

extern "C" fn handle_sigchld(_sig: i32) {
    CHILD_EXITED.store(true, Ordering::SeqCst);
}

fn should_ignore_mount_error(err: &io::Error) -> bool {
    err.raw_os_error() == Some(sys::EBUSY)
}

fn decode_wait_status(raw_status: i32) -> (Option<i32>, Option<i32>) {
    let sig = raw_status & 0x7f;
    if sig == 0 {
        (Some((raw_status >> 8) & 0xff), None)
    } else if sig != 0x7f {
        (None, Some(sig))
    } else {
        (None, None)
    }
}

fn parse_cmdline_value(cmdline: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}=");
    cmdline
        .split_whitespace()
        .find_map(|tok| tok.strip_prefix(&prefix).map(ToString::to_string))
}

fn validate_hostname(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
}

fn ensure_dir(path: &str) {
    if let Err(err) = fs::create_dir_all(path)
        && err.kind() != io::ErrorKind::AlreadyExists
    {
        eprintln!("[custom-init] warn: mkdir {path}: {err}");
    }
}

fn mount_essential_filesystems() {
    let dirs = ["/proc", "/sys", "/dev", "/tmp", "/run", "/mnt", "/root"];
    for dir in dirs {
        ensure_dir(dir);
    }

    let common_flags = sys::MS_NOSUID | sys::MS_NOEXEC | sys::MS_NODEV;
    let mounts = [
        ("proc", "/proc", "proc", common_flags),
        ("sysfs", "/sys", "sysfs", common_flags),
        ("devtmpfs", "/dev", "devtmpfs", sys::MS_NOSUID),
        ("tmpfs", "/tmp", "tmpfs", sys::MS_NOSUID | sys::MS_NODEV),
        ("tmpfs", "/run", "tmpfs", sys::MS_NOSUID | sys::MS_NODEV),
    ];

    for (src, tgt, fstype, flags) in mounts {
        match sys::mount_fs(src, tgt, fstype, flags) {
            Ok(()) => println!("[custom-init] mounted {fstype} on {tgt}"),
            Err(err) if should_ignore_mount_error(&err) => {
                println!("[custom-init] {tgt} already mounted ({fstype})")
            }
            Err(err) => eprintln!("[custom-init] warn: mount {fstype} on {tgt}: {err}"),
        }
    }

    ensure_dir("/dev/pts");
    match sys::mount_fs("devpts", "/dev/pts", "devpts", sys::MS_NOSUID | sys::MS_NOEXEC) {
        Ok(()) => println!("[custom-init] mounted devpts on /dev/pts"),
        Err(err) if should_ignore_mount_error(&err) => {
            println!("[custom-init] /dev/pts already mounted (devpts)")
        }
        Err(err) => eprintln!("[custom-init] warn: mount devpts on /dev/pts: {err}"),
    }
}

fn reap_zombies(primary_pid: i32) -> Option<i32> {
    let mut primary_status = None;
    loop {
        match sys::wait_pid(-1, sys::WNOHANG) {
            Ok(Some((pid, status))) => {
                if pid == primary_pid {
                    primary_status = Some(status);
                } else {
                    let (code, sig) = decode_wait_status(status);
                    println!("[custom-init] reaped child pid={pid} exit={code:?} sig={sig:?}");
                }
            }
            Ok(None) => break,
            Err(err) if err.raw_os_error() == Some(sys::ECHILD) => break,
            Err(err) if err.raw_os_error() == Some(sys::EINTR) => continue,
            Err(err) => {
                eprintln!("[custom-init] waitpid error: {err}");
                break;
            }
        }
    }
    primary_status
}

fn run_supervised(program: &str, args: &[&str]) -> io::Result<i32> {
    let c_prog = CString::new(program).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let c_args: Vec<CString> = args
        .iter()
        .map(|s| CString::new(*s))
        .collect::<Result<_, _>>()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let arg_refs: Vec<&std::ffi::CStr> = c_args.iter().map(CString::as_c_str).collect();

    let child_pid = sys::spawn_child(c_prog.as_c_str(), &arg_refs)?;
    println!("[custom-init] started supervised child pid={child_pid} ({program})");

    loop {
        if SHUTDOWN_REQUESTED.load(Ordering::SeqCst) {
            sys::send_signal(child_pid, sys::SIGTERM);
            let _ = reap_zombies(child_pid);
            return Ok(0);
        }
        if let Some(status) = reap_zombies(child_pid) {
            let (code, sig) = decode_wait_status(status);
            println!("[custom-init] primary pid={child_pid} exited code={code:?} sig={sig:?}");
            return Ok(code.unwrap_or(1));
        }
        match sys::wait_pid(-1, 0) {
            Ok(Some((pid, status))) if pid == child_pid => {
                let (code, sig) = decode_wait_status(status);
                println!("[custom-init] primary pid={child_pid} exited code={code:?} sig={sig:?}");
                return Ok(code.unwrap_or(1));
            }
            Ok(Some((pid, status))) => {
                let (code, sig) = decode_wait_status(status);
                println!("[custom-init] reaped child pid={pid} exit={code:?} sig={sig:?}");
            }
            Ok(None) => {}
            Err(err) if err.raw_os_error() == Some(sys::EINTR) => continue,
            Err(err) if err.raw_os_error() == Some(sys::ECHILD) => return Ok(0),
            Err(err) => return Err(err),
        }
    }
}

fn install_signal_handlers() {
    let handlers = [
        (sys::SIGTERM, handle_shutdown as sys::Sighandler, true),
        (sys::SIGINT, handle_shutdown as sys::Sighandler, true),
        (sys::SIGUSR1, handle_shutdown as sys::Sighandler, true),
        (sys::SIGUSR2, handle_reboot as sys::Sighandler, true),
        (sys::SIGCHLD, handle_sigchld as sys::Sighandler, false),
    ];
    for (sig, handler, interrupt) in handlers {
        if let Err(err) = sys::install_signal(sig, handler, interrupt) {
            eprintln!("[custom-init] warn: failed to install handler for sig={sig}: {err}");
        }
    }
}

fn resolve_hostname(etc_hostname: Option<&str>) -> String {
    if let Some(raw) = etc_hostname {
        let trimmed = raw.trim();
        if validate_hostname(trimmed) {
            return trimmed.to_string();
        }
    }
    "custom-linux-os".to_string()
}

fn has_cmdline_flag(cmdline: &str, key: &str) -> bool {
    parse_cmdline_value(cmdline, key).as_deref() == Some("1")
}

fn main() {
    let pid = sys::current_pid();
    println!("[custom-init] Xeno / Custom Linux OS Rust init starting (pid={pid})");

    if pid != 1 {
        eprintln!("[custom-init] refusing privileged PID 1 setup because pid={pid} != 1");
        process::exit(0);
    }

    install_signal_handlers();
    mount_essential_filesystems();

    let etc_hostname = fs::read_to_string("/etc/hostname").ok();
    let hostname = resolve_hostname(etc_hostname.as_deref());
    if validate_hostname(&hostname) {
        if let Err(err) = sys::set_hostname(&hostname) {
            eprintln!("[custom-init] warn: sethostname failed: {err}");
        } else {
            println!("[custom-init] hostname set to {hostname}");
        }
    }

    let cmdline = fs::read_to_string("/proc/cmdline").unwrap_or_default();
    if let Some(test_script) = parse_cmdline_value(&cmdline, "custom_test") {
        println!("[custom-init] running test script: {test_script}");
        match run_supervised("/bin/sh", &["/bin/sh", &test_script]) {
            Ok(code) => println!("[custom-init] test script finished with code={code}"),
            Err(err) => eprintln!("[custom-init] failed to run test script: {err}"),
        }
        let _ = reap_zombies(-1);
        println!("[custom-init] powering off cleanly");
        sys::system_power(false);
    }

    if has_cmdline_flag(&cmdline, "xeno_recovery") {
        println!("[custom-init] RECOVERY MODE active (skipping /etc/init.d/rcS)");
    } else if std::path::Path::new("/etc/init.d/rcS").exists() {
        println!("[custom-init] executing startup script /etc/init.d/rcS");
        match run_supervised("/bin/sh", &["/bin/sh", "/etc/init.d/rcS"]) {
            Ok(code) => println!("[custom-init] /etc/init.d/rcS completed with code={code}"),
            Err(err) => eprintln!("[custom-init] warn: /etc/init.d/rcS failed: {err}"),
        }
    }

    loop {
        if SHUTDOWN_REQUESTED.load(Ordering::SeqCst) {
            break;
        }
        println!("[custom-init] launching interactive /bin/sh");
        if let Err(err) = run_supervised("/bin/sh", &["/bin/sh", "-l"]) {
            eprintln!("[custom-init] shell error: {err}");
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        let _ = reap_zombies(-1);
        if SHUTDOWN_REQUESTED.load(Ordering::SeqCst) {
            break;
        }
        println!("[custom-init] shell exited; respawning (send SIGTERM/poweroff to halt)");
    }

    let reboot_instead = REBOOT_REQUESTED.load(Ordering::SeqCst);
    println!(
        "[custom-init] shutting down cleanly (reboot={reboot_instead})"
    );
    sys::system_power(reboot_instead);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_custom_test_cmdline_param() {
        let cmdline = "BOOT_IMAGE=/boot/vmlinuz-custom console=ttyS0,115200n8 custom_test=/etc/tests/run.sh quiet";
        assert_eq!(
            parse_cmdline_value(cmdline, "custom_test").as_deref(),
            Some("/etc/tests/run.sh")
        );
        assert_eq!(parse_cmdline_value(cmdline, "missing"), None);
    }

    #[test]
    fn resolves_hostname_with_fallback() {
        assert_eq!(resolve_hostname(Some("xeno-os\n")), "xeno-os");
        assert_eq!(resolve_hostname(Some("invalid host!")), "custom-linux-os");
        assert_eq!(resolve_hostname(None), "custom-linux-os");
    }

    #[test]
    fn detects_recovery_flag() {
        assert!(has_cmdline_flag("console=ttyS0 single xeno_recovery=1", "xeno_recovery"));
        assert!(!has_cmdline_flag("console=ttyS0", "xeno_recovery"));
    }

    #[test]
    fn decodes_exit_and_signal_statuses() {
        assert_eq!(decode_wait_status(0), (Some(0), None));
        assert_eq!(decode_wait_status(42 << 8), (Some(42), None));
        assert_eq!(decode_wait_status(9), (None, Some(9)));
        assert_eq!(decode_wait_status(0x7f), (None, None));
    }

    #[test]
    fn ignores_ebusy_mount_error_only() {
        let busy = io::Error::from_raw_os_error(sys::EBUSY);
        let perm = io::Error::from_raw_os_error(1);
        assert!(should_ignore_mount_error(&busy));
        assert!(!should_ignore_mount_error(&perm));
    }

    #[test]
    fn validates_hostnames() {
        assert!(validate_hostname("custom-linux-os"));
        assert!(!validate_hostname(""));
        assert!(!validate_hostname("bad host!"));
    }
}
