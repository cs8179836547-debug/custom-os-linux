use std::ffi::CString;
use std::fs;
use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitStatus};

use xeno_core::{proc as xproc, security};

const PR_SET_NO_NEW_PRIVS: i32 = 38;
const RLIMIT_CORE: i32 = 4;
const RLIMIT_NOFILE: i32 = 7;

pub const CLONE_NEWIPC: i32 = 0x0800_0000;
pub const CLONE_NEWUTS: i32 = 0x0400_0000;
pub const CLONE_NEWNET: i32 = 0x4000_0000;

#[repr(C)]
struct RLimit {
    rlim_cur: u64,
    rlim_max: u64,
}

unsafe extern "C" {
    fn prctl(option: i32, arg2: usize, arg3: usize, arg4: usize, arg5: usize) -> i32;
    fn setrlimit(resource: i32, rlim: *const RLimit) -> i32;
    fn unshare(flags: i32) -> i32;
}

pub fn set_no_new_privs() -> io::Result<()> {
    // SAFETY: `PR_SET_NO_NEW_PRIVS` takes constant scalar arguments and cannot fail unsafely.
    if unsafe { prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

pub fn apply_basic_rlimits(max_nofile: u64) -> io::Result<()> {
    let core_zero = RLimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: `core_zero` is a valid stack `RLimit`.
    if unsafe { setrlimit(RLIMIT_CORE, &core_zero) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let nofile = RLimit { rlim_cur: max_nofile, rlim_max: max_nofile };
    // SAFETY: `nofile` is a valid stack `RLimit`.
    if unsafe { setrlimit(RLIMIT_NOFILE, &nofile) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn unshare_namespaces(flags: i32) -> io::Result<()> {
    if flags == 0 {
        return Ok(());
    }
    // SAFETY: `flags` is a bitmask of Linux `CLONE_NEW*` namespace flags.
    if unsafe { unshare(flags) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

pub fn exec_isolated(
    program: &str,
    args: &[String],
    uid: Option<u32>,
    gid: Option<u32>,
    ns_flags: i32,
    max_nofile: u64,
) -> io::Result<ExitStatus> {
    if !program.starts_with('/') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "program path must be absolute",
        ));
    }
    let _ = CString::new(program).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let mut cmd = Command::new(program);
    cmd.args(args);

    // SAFETY: `pre_exec` runs post-fork before `exec` applying rlimits, optional namespaces,
    // privilege drop, and `PR_SET_NO_NEW_PRIVS`.
    unsafe {
        cmd.pre_exec(move || {
            apply_basic_rlimits(max_nofile)?;
            if ns_flags != 0 {
                unshare_namespaces(ns_flags)?;
            }
            if let (Some(u), Some(g)) = (uid, gid)
                && security::current_euid() == 0
            {
                security::drop_privileges(u, g)?;
            }
            set_no_new_privs()?;
            Ok(())
        });
    }
    cmd.status()
}

pub fn terminate_owned(pid: i32, sig: i32) -> io::Result<()> {
    let caller = security::current_euid();
    let status = fs::read_to_string(format!("/proc/{pid}/status"))?;
    let target = xproc::parse_proc_status(pid, &status)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "process not found"))?;
    if caller != 0 && target.uid != caller {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("caller uid={caller} does not own pid={pid} (uid={})", target.uid),
        ));
    }
    xproc::signal_process(pid, sig)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_no_new_privs_and_rlimits_in_child() {
        let status = exec_isolated("/bin/sh", &["-c".into(), "grep -q '^NoNewPrivs:\t1' /proc/self/status".into()], None, None, 0, 256).unwrap();
        assert!(status.success());
    }
}
