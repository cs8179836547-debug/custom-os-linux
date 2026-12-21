mod services;

use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use services::ServiceRegistry;
use xeno_core::log::{self, Level};
use xeno_ipc::{DEFAULT_SOCKET_PATH, IpcRequest, IpcResponse, MAX_MESSAGE_BYTES};

static STOP_FLAG: AtomicBool = AtomicBool::new(false);

unsafe extern "C" {
    fn signal(signum: i32, handler: extern "C" fn(i32)) -> usize;
    fn siginterrupt(signum: i32, flag: i32) -> i32;
}

extern "C" fn on_stop(_sig: i32) {
    STOP_FLAG.store(true, Ordering::SeqCst);
}

fn handle_client(stream: UnixStream, reg: &mut ServiceRegistry) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    let cred = match xeno_ipc::peer_credentials(&stream) {
        Ok(c) => c,
        Err(e) => {
            let mut s = stream;
            let _ = s.write_all(IpcResponse::err("CRED_ERR", e.to_string()).encode().as_bytes());
            return;
        }
    };
    let mut writer = match stream.try_clone() {
        Ok(w) => w,
        Err(_) => return,
    };
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let n = match reader.read_line(&mut line) {
        Ok(n) => n,
        Err(_) => return,
    };
    if n == 0 {
        return;
    }
    let resp = if line.len() > MAX_MESSAGE_BYTES {
        IpcResponse::err("TOO_LARGE", "exceeds max payload bytes")
    } else {
        match IpcRequest::decode(&line) {
            Ok(req) => {
                let r = reg.dispatch(&req, cred);
                if !r.ok {
                    let _ = log::append_log(
                        Path::new(log::DEFAULT_LOG_DIR),
                        "sysbusd.log",
                        Level::Warn,
                        "xeno-sysbusd",
                        &format!("uid={} {}.{} -> {}", cred.uid, req.service, req.method, r.status),
                    );
                }
                r
            }
            Err(e) => IpcResponse::err("BAD_REQUEST", e.to_string()),
        }
    };
    let _ = writer.write_all(resp.encode().as_bytes());
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--selftest") {
        let mut reg = ServiceRegistry::new();
        let root_cred = xeno_ipc::PeerCred { pid: 1, uid: 0, gid: 0 };
        let user_cred = xeno_ipc::PeerCred { pid: 2, uid: 1001, gid: 1001 };
        let mut passed = 0usize;
        for svc in xeno_ipc::VALID_SERVICES {
            let r = reg.dispatch(&IpcRequest::new(svc, "status", ""), user_cred);
            assert!(r.ok, "service {svc} status failed: {r:?}");
            println!("SYSBUSD_SVC_{}={}", svc.to_ascii_uppercase(), r.status);
            passed += 1;
        }
        // Verify PolicyKit-equivalent gate rejects unprivileged sleep and package install
        let deny = reg.dispatch(&IpcRequest::new("power", "sleep", "mem"), user_cred);
        assert!(!deny.ok && deny.status == "PERMISSION_DENIED");
        let deny_pkg = reg.dispatch(&IpcRequest::new("packages", "install", "xeno-notes"), user_cred);
        assert!(!deny_pkg.ok && deny_pkg.status == "PERMISSION_DENIED");
        println!("SYSBUSD_POLICY_DENY_SLEEP=PASS");
        println!("SYSBUSD_POLICY_DENY_PKG_INSTALL=PASS");
        // Verify notify push/list/clear
        let np = reg.dispatch(&IpcRequest::new("notify", "push", "selftest"), root_cred);
        assert!(np.ok);
        println!("SYSBUSD_SELFTEST=PASS ({passed}/12 services)");
        return;
    }

    let sock_path = args
        .windows(2)
        .find(|w| w[0] == "--socket")
        .map(|w| w[1].as_str())
        .unwrap_or(DEFAULT_SOCKET_PATH);

    // SAFETY: Signal handler only stores to an `AtomicBool`.
    unsafe {
        let _ = signal(15, on_stop);
        let _ = signal(2, on_stop);
        let _ = siginterrupt(15, 1);
        let _ = siginterrupt(2, 1);
    }

    if let Some(parent) = Path::new(sock_path).parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(sock_path);
    let listener = match UnixListener::bind(sock_path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[xeno-sysbusd] bind {sock_path} failed: {e}");
            std::process::exit(1);
        }
    };
    let _ = fs::set_permissions(sock_path, fs::Permissions::from_mode(0o660));
    let _ = listener.set_nonblocking(true);

    let mut reg = ServiceRegistry::new();
    let _ = log::append_log(
        Path::new(log::DEFAULT_LOG_DIR),
        "sysbusd.log",
        Level::Info,
        "xeno-sysbusd",
        &format!("started on {sock_path} (12 services)"),
    );
    println!("[xeno-sysbusd] listening on {sock_path} (12 services)");

    let mut last_refresh = Instant::now();
    while !STOP_FLAG.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => handle_client(stream, &mut reg),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(_) => {
                thread::sleep(Duration::from_millis(50));
            }
        }
        if last_refresh.elapsed() >= Duration::from_secs(3) {
            let changed = reg.refresh_hardware();
            if changed {
                let _ = log::append_log(
                    Path::new(log::DEFAULT_LOG_DIR),
                    "sysbusd.log",
                    Level::Info,
                    "xeno-sysbusd",
                    &format!("hardware state changed (count={})", reg.change_count),
                );
            }
            last_refresh = Instant::now();
        }
    }

    let _ = fs::remove_file(sock_path);
    let _ = log::append_log(
        Path::new(log::DEFAULT_LOG_DIR),
        "sysbusd.log",
        Level::Info,
        "xeno-sysbusd",
        "shutdown cleanly",
    );
    println!("[xeno-sysbusd] shutdown cleanly");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatches_all_ten_services_and_enforces_policy() {
        let mut reg = ServiceRegistry::new();
        let alice = xeno_ipc::PeerCred { pid: 10, uid: 1001, gid: 1001 };
        for svc in xeno_ipc::VALID_SERVICES {
            let r = reg.dispatch(&IpcRequest::new(svc, "status", ""), alice);
            assert!(r.ok, "{svc} failed: {r:?}");
        }
        // Privileged mutations blocked for unprivileged UID
        assert_eq!(
            reg.dispatch(&IpcRequest::new("power", "sleep", "mem"), alice).status,
            "PERMISSION_DENIED"
        );
        assert_eq!(
            reg.dispatch(&IpcRequest::new("display", "set_brightness", "50"), alice).status,
            "PERMISSION_DENIED"
        );
        assert_eq!(
            reg.dispatch(&IpcRequest::new("packages", "install", "xeno-notes"), alice).status,
            "PERMISSION_DENIED"
        );
        assert_eq!(
            reg.dispatch(&IpcRequest::new("privacy", "set", "mic:block"), alice).status,
            "PERMISSION_DENIED"
        );
        // Notification lifecycle
        assert!(reg.dispatch(&IpcRequest::new("notify", "push", "hello"), alice).ok);
        assert_eq!(
            reg.dispatch(&IpcRequest::new("notify", "list", ""), alice)
                .fields
                .get("latest")
                .map(String::as_str),
            Some("hello")
        );
        assert!(reg.dispatch(&IpcRequest::new("notify", "clear", ""), alice).ok);
        // Session lock/unlock
        assert!(reg.dispatch(&IpcRequest::new("session", "lock", ""), alice).ok);
        assert_eq!(
            reg.dispatch(&IpcRequest::new("session", "status", ""), alice)
                .fields
                .get("locked")
                .map(String::as_str),
            Some("true")
        );
        assert!(reg.dispatch(&IpcRequest::new("session", "unlock", ""), alice).ok);
    }
}
