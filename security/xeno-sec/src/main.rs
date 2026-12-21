use std::collections::BTreeMap;
use std::env;
use std::io::{self, Read};
use std::path::Path;

use xeno_core::log::{self, Level};
use xeno_core::{net, security};
use xeno_sec::{auth, firewall, fs_guard, integrity, monitor, privacy, sandbox, users};

fn read_stdin_line() -> io::Result<String> {
    let mut s = String::new();
    io::stdin().read_to_string(&mut s)?;
    Ok(s.trim_end_matches(&['\n', '\r'][..]).to_string())
}

fn cmd_auth(args: &[String]) -> i32 {
    let shadow = Path::new(auth::DEFAULT_SHADOW_PATH);
    let log_dir = Path::new(xeno_core::log::DEFAULT_LOG_DIR);
    let sess_dir = Path::new(auth::DEFAULT_SESSION_DIR);

    let sub = args.first().map(String::as_str).unwrap_or("");
    match sub {
        "set-password" => {
            let Some(user) = args.get(1) else { return 2; };
            let Ok(pass) = read_stdin_line() else { return 1; };
            match auth::set_user_password(shadow, user, &pass) {
                Ok(()) => {
                    println!("password updated for {user} (yescrypt hash stored in shadow.db mode 0600)");
                    0
                }
                Err(e) => {
                    eprintln!("auth set-password error: {e}");
                    1
                }
            }
        }
        "login" => {
            let Some(user) = args.get(1) else { return 2; };
            let Ok(pass) = read_stdin_line() else { return 1; };
            match auth::authenticate(shadow, log_dir, user, &pass) {
                Ok(()) => {
                    let (uid, gid) = security::lookup_user_ids(user).unwrap_or((1001, 1001));
                    match auth::create_session(sess_dir, user, uid, gid) {
                        Ok(tok) => {
                            println!("LOGIN_OK session={tok}");
                            0
                        }
                        Err(e) => {
                            eprintln!("session error: {e}");
                            1
                        }
                    }
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        "verify-session" => {
            let Some(tok) = args.get(1) else { return 2; };
            match auth::verify_session(sess_dir, tok) {
                Some(info) => {
                    print!("{info}");
                    0
                }
                None => {
                    eprintln!("invalid session");
                    1
                }
            }
        }
        "logout" => {
            let Some(tok) = args.get(1) else { return 2; };
            auth::destroy_session(sess_dir, tok).map(|_| 0).unwrap_or(1)
        }
        "lock" | "unlock" | "disable" => {
            let Some(user) = args.get(1) else { return 2; };
            let st = match sub {
                "lock" => auth::AccountStatus::Locked,
                "unlock" => auth::AccountStatus::Active,
                _ => auth::AccountStatus::Disabled,
            };
            auth::set_account_status(shadow, user, st)
                .map(|_| {
                    println!("account {user} set to {sub}");
                    0
                })
                .unwrap_or_else(|e| {
                    eprintln!("status error: {e}");
                    1
                })
        }
        "reset-password" => {
            if security::current_euid() != 0 {
                eprintln!("PERMISSION_DENIED: password reset requires root (UID 0)");
                return 1;
            }
            let Some(user) = args.get(1) else { return 2; };
            let Ok(pass) = read_stdin_line() else { return 1; };
            match auth::set_user_password(shadow, user, &pass) {
                Ok(()) => {
                    let _ = log::append_log(log_dir, "security.log", Level::Info, "xeno-sec", &format!("password_reset user={user} by_uid=0"));
                    println!("RESET_OK user={user} lockout_cleared=true algo=yescrypt");
                    0
                }
                Err(e) => {
                    eprintln!("reset-password error: {e}");
                    1
                }
            }
        }
        _ => {
            eprintln!("usage: xeno-sec auth <set-password|reset-password|login|verify-session|logout|lock|unlock|disable>");
            2
        }
    }
}

fn cmd_user(args: &[String]) -> i32 {
    let sub = args.first().map(String::as_str).unwrap_or("list");
    match sub {
        "list" => users::list_entries(Path::new("/etc/passwd"))
            .map(|ls| {
                for l in ls { println!("{l}"); }
                0
            })
            .unwrap_or(1),
        "add" => {
            if args.len() < 6 {
                eprintln!("usage: xeno-sec user add <name> <uid> <gid> <home> <shell>");
                return 2;
            }
            let Ok(uid) = args[2].parse::<u32>() else { return 2; };
            let Ok(gid) = args[3].parse::<u32>() else { return 2; };
            users::add_user(Path::new("/etc/passwd"), Path::new("/etc/group"), &args[1], uid, gid, &args[4], &args[5])
                .map(|_| {
                    println!("created user {}", args[1]);
                    0
                })
                .unwrap_or_else(|e| {
                    eprintln!("user add error: {e}");
                    1
                })
        }
        _ => 2,
    }
}

fn cmd_group(args: &[String]) -> i32 {
    let sub = args.first().map(String::as_str).unwrap_or("list");
    match sub {
        "list" => users::list_entries(Path::new("/etc/group"))
            .map(|ls| {
                for l in ls { println!("{l}"); }
                0
            })
            .unwrap_or(1),
        "add" => {
            if args.len() < 3 {
                eprintln!("usage: xeno-sec group add <name> <gid>");
                return 2;
            }
            let Ok(gid) = args[2].parse::<u32>() else { return 2; };
            users::add_group(Path::new("/etc/group"), &args[1], gid)
                .map(|_| {
                    println!("created group {}", args[1]);
                    0
                })
                .unwrap_or_else(|e| {
                    eprintln!("group add error: {e}");
                    1
                })
        }
        _ => 2,
    }
}

fn cmd_sandbox(args: &[String]) -> i32 {
    if args.first().map(String::as_str) == Some("kill") {
        let Some(pid_s) = args.get(1) else { return 2; };
        let Ok(pid) = pid_s.parse::<i32>() else { return 2; };
        return sandbox::terminate_owned(pid, 15).map(|_| 0).unwrap_or_else(|e| {
            eprintln!("terminate_owned error: {e}");
            1
        });
    }
    let mut uid = None;
    let mut gid = None;
    let mut ns_flags = 0i32;
    let mut max_nofile = 256u64;
    let mut i = 0;
    let mut cmd_start = None;
    while i < args.len() {
        match args[i].as_str() {
            "--uid" => { uid = args.get(i + 1).and_then(|s| s.parse().ok()); i += 2; }
            "--gid" => { gid = args.get(i + 1).and_then(|s| s.parse().ok()); i += 2; }
            "--nofile" => { max_nofile = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(256); i += 2; }
            "--uts" => { ns_flags |= sandbox::CLONE_NEWUTS; i += 1; }
            "--ipc" => { ns_flags |= sandbox::CLONE_NEWIPC; i += 1; }
            "--net" => { ns_flags |= sandbox::CLONE_NEWNET; i += 1; }
            "--" => { cmd_start = Some(i + 1); break; }
            _ => { cmd_start = Some(i); break; }
        }
    }
    let Some(start) = cmd_start else { return 2; };
    let Some(prog) = args.get(start) else { return 2; };
    match sandbox::exec_isolated(prog, &args[start + 1..], uid, gid, ns_flags, max_nofile) {
        Ok(st) => st.code().unwrap_or(1),
        Err(e) => {
            eprintln!("sandbox error: {e}");
            1
        }
    }
}

fn cmd_fs_audit(args: &[String]) -> i32 {
    let fix = args.iter().any(|a| a == "--fix");
    match fs_guard::audit_paths(fs_guard::PROTECTED_PATHS, fix) {
        Ok(results) => {
            let mut bad = 0;
            for (path, mode, ok) in results {
                println!("{:<32} mode={:04o} ok={ok}", path, mode);
                if !ok { bad += 1; }
            }
            if bad == 0 { 0 } else { 1 }
        }
        Err(e) => {
            eprintln!("fs-audit error: {e}");
            1
        }
    }
}

fn cmd_fw(args: &[String]) -> i32 {
    let sub = args.first().map(String::as_str).unwrap_or("status");
    match sub {
        "status" => {
            let (nft_bin, ipt_proc, pol_ok) = firewall::check_firewall_capabilities();
            println!("nft_binary={nft_bin}");
            println!("iptables_kernel_tables={ipt_proc}");
            println!("policy_file_present={pol_ok}");
            0
        }
        "show-policy" => match firewall::read_policy() {
            Some(p) => { print!("{p}"); 0 }
            None => { eprintln!("policy not found"); 1 }
        },
        "sockets" => {
            println!("--- TCP LISTEN ---");
            for s in firewall::list_listening_sockets("/proc/net/tcp") { println!("{s}"); }
            println!("--- UDP ---");
            for s in firewall::list_listening_sockets("/proc/net/udp") { println!("{s}"); }
            0
        }
        "dns" => {
            let dns = net::read_resolv_conf();
            println!("DNS_ENTRIES={}", if dns.is_empty() { "none".into() } else { dns.join(";") });
            0
        }
        _ => 2,
    }
}

fn cmd_kernel_audit() -> i32 {
    for (k, v) in firewall::check_kernel_security_status() {
        println!("{k}={v}");
    }
    0
}

fn cmd_privacy(args: &[String]) -> i32 {
    let sub = args.first().map(String::as_str).unwrap_or("status");
    let cfg = Path::new(privacy::DEFAULT_PRIVACY_CONFIG);
    let perms = Path::new("/etc/xeno/apps/permissions.conf");
    let autostart = Path::new("/etc/xeno/apps/autostart.conf");
    match sub {
        "status" => {
            let s = privacy::PrivacySnapshot::probe(cfg, perms, autostart);
            println!("MIC={} policy_blocked={}", s.mic_label(), s.mic_policy_blocked);
            println!("CAMERA={} policy_blocked={}", s.camera_label(), s.camera_policy_blocked);
            println!("LOCATION={} policy_blocked={}", s.location_label(), s.location_policy_blocked);
            println!("SOCKETS_TCP_LISTEN={} SOCKETS_UDP={}", s.listening_tcp, s.listening_udp);
            println!("ACTIVE_DAEMONS={} AUTOSTART_APPS={}", s.active_daemons, s.autostart_apps.len());
            for (app, p) in s.app_permissions {
                println!("APP_PERM_{}={}", app.to_ascii_uppercase().replace('-', "_"), p);
            }
            0
        }
        "set" => {
            let (Some(sensor), Some(mode)) = (args.get(1), args.get(2)) else {
                eprintln!("usage: xeno-sec privacy set <mic|camera|location> <allow|block>");
                return 2;
            };
            let blocked = match mode.as_str() {
                "block" => true,
                "allow" => false,
                _ => { eprintln!("mode must be allow or block"); return 2; }
            };
            match privacy::set_privacy_policy(cfg, sensor, blocked) {
                Ok(()) => {
                    let log_dir = Path::new(xeno_core::log::DEFAULT_LOG_DIR);
                    let _ = log::append_log(log_dir, "security.log", Level::Info, "xeno-sec", &format!("privacy_policy sensor={sensor} blocked={blocked}"));
                    println!("PRIVACY_SET {sensor}={mode}");
                    0
                }
                Err(e) => { eprintln!("privacy error: {e}"); 1 }
            }
        }
        _ => 2,
    }
}

fn cmd_fim(args: &[String]) -> i32 {
    let sub = args.first().map(String::as_str).unwrap_or("check");
    let baseline = Path::new(integrity::DEFAULT_BASELINE_PATH);
    match sub {
        "init" => match integrity::create_baseline(baseline, &integrity::CRITICAL_FILES) {
            Ok(n) => { println!("FIM_INIT_OK files={n}"); 0 }
            Err(e) => { eprintln!("fim init error: {e}"); 1 }
        },
        "check" => match integrity::verify_baseline(baseline) {
            Ok(r) => {
                println!("FIM_CHECK={} checked={} ok={} modified={} missing={}", if r.clean() { "PASS" } else { "FAIL" }, r.checked, r.ok, r.modified.len(), r.missing.len());
                for m in &r.modified { println!("FIM_MODIFIED={m}"); }
                for m in &r.missing { println!("FIM_MISSING={m}"); }
                if r.clean() { 0 } else { 1 }
            }
            Err(e) => { eprintln!("fim check error: {e}"); 1 }
        },
        _ => 2,
    }
}

fn cmd_report() -> i32 {
    println!("=== XENO OS SECURITY REPORT ===");
    println!("AUTH_ALGO=yescrypt (libxcrypt; Argon2id deferred - libargon2/argon2 CLI absent)");
    let priv_s = privacy::PrivacySnapshot::probe(
        Path::new(privacy::DEFAULT_PRIVACY_CONFIG),
        Path::new("/etc/xeno/apps/permissions.conf"),
        Path::new("/etc/xeno/apps/autostart.conf"),
    );
    println!("MIC={} CAMERA={} LOCATION={}", priv_s.mic_label(), priv_s.camera_label(), priv_s.location_label());
    println!("TCP_LISTEN={} UDP_SOCKETS={} DAEMONS={}", priv_s.listening_tcp, priv_s.listening_udp, priv_s.active_daemons);
    if let Ok(r) = integrity::verify_baseline(Path::new(integrity::DEFAULT_BASELINE_PATH)) {
        println!("FIM={} ({}/{})", if r.clean() { "PASS" } else { "FAIL" }, r.ok, r.checked);
    } else {
        println!("FIM=UNINITIALIZED");
    }
    let (nft_bin, ipt_proc, pol_ok) = firewall::check_firewall_capabilities();
    println!("FW nft_bin={nft_bin} ipt_tables={ipt_proc} policy_file={pol_ok}");
    for (k, v) in firewall::check_kernel_security_status() {
        println!("KERNEL_{k}={v}");
    }
    println!("LUKS2_TOOL=absent (host/initramfs guide at documentation/SECURITY/LUKS2-AND-SECUREBOOT-GUIDE.md)");
    0
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let sub = args.get(1).map(String::as_str).unwrap_or("help");
    let rest = if args.len() > 2 { &args[2..] } else { &[] };
    let code = match sub {
        "auth" => cmd_auth(rest),
        "user" => cmd_user(rest),
        "group" => cmd_group(rest),
        "sandbox" => cmd_sandbox(rest),
        "fs-audit" => cmd_fs_audit(rest),
        "fw" => cmd_fw(rest),
        "privacy" => cmd_privacy(rest),
        "fim" => cmd_fim(rest),
        "report" => cmd_report(),
        "kernel-audit" => cmd_kernel_audit(),
        "secmon" => {
            let mode = rest.first().map(String::as_str).unwrap_or("once");
            let log_dir = Path::new(xeno_core::log::DEFAULT_LOG_DIR);
            let status_path = Path::new("/run/xeno/secmon.status");
            if mode == "daemon" {
                monitor::run_daemon(log_dir, status_path).map(|_| 0).unwrap_or(1)
            } else {
                monitor::scan_once(log_dir, status_path, &BTreeMap::new()).map(|_| 0).unwrap_or(1)
            }
        }
        _ => {
            eprintln!("usage: xeno-sec <auth|user|group|sandbox|fs-audit|fw|privacy|fim|report|secmon|kernel-audit>");
            2
        }
    };
    std::process::exit(code);
}
