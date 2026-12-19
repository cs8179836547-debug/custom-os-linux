use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ProcEntry {
    pub pid: i32,
    pub ppid: i32,
    pub uid: u32,
    pub state: char,
    pub comm: String,
    pub rss_kb: u64,
}

mod sys {
    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }

    pub fn send_signal(pid: i32, sig: i32) -> std::io::Result<()> {
        // SAFETY: Sending a signal to a validated positive PID (`pid > 1`).
        let rc = unsafe { kill(pid, sig) };
        if rc == 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }
}

pub fn list_processes() -> io::Result<Vec<ProcEntry>> {
    let mut out = Vec::new();
    for entry in fs::read_dir("/proc")? {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else { continue };
        let Ok(pid) = name_str.parse::<i32>() else { continue };
        if let Some(proc_info) = read_proc_entry(&entry.path(), pid) {
            out.push(proc_info);
        }
    }
    out.sort_by_key(|p| p.pid);
    Ok(out)
}

fn read_proc_entry(proc_dir: &Path, pid: i32) -> Option<ProcEntry> {
    let status = fs::read_to_string(proc_dir.join("status")).ok()?;
    parse_proc_status(pid, &status)
}

pub fn parse_proc_status(pid: i32, status: &str) -> Option<ProcEntry> {
    let mut comm = String::new();
    let mut state = '?';
    let mut ppid = 0;
    let mut uid = 0;
    let mut rss_kb = 0;

    for line in status.lines() {
        let Some((key, rest)) = line.split_once(':') else { continue };
        let val = rest.trim();
        match key {
            "Name" => comm = val.to_string(),
            "State" => state = val.chars().next().unwrap_or('?'),
            "PPid" => ppid = val.parse().unwrap_or(0),
            "Uid" => uid = val.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0),
            "VmRSS" => rss_kb = val.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0),
            _ => {}
        }
    }
    if comm.is_empty() {
        return None;
    }
    Some(ProcEntry {
        pid,
        ppid,
        uid,
        state,
        comm,
        rss_kb,
    })
}

pub fn signal_process(pid: i32, sig: i32) -> io::Result<()> {
    if pid <= 1 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "refusing to signal PID <= 1 from userspace tool",
        ));
    }
    sys::send_signal(pid, sig)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_status_correctly() {
        let sample = "Name:\txeno-logd\nState:\tS (sleeping)\nPid:\t120\nPPid:\t65\nUid:\t1000\t1000\t1000\t1000\nVmRSS:\t2048 kB\n";
        let entry = parse_proc_status(120, sample).unwrap();
        assert_eq!(entry.comm, "xeno-logd");
        assert_eq!(entry.ppid, 65);
        assert_eq!(entry.uid, 1000);
        assert_eq!(entry.state, 'S');
        assert_eq!(entry.rss_kb, 2048);
    }

    #[test]
    fn refuses_signaling_pid_1() {
        assert!(signal_process(1, 15).is_err());
        assert!(signal_process(0, 15).is_err());
    }
}
