use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;

use xeno_core::log::{self, Level};
use xeno_core::{config, devices, fs as xfs, mem, net, proc as xproc, security, storage, sysinfo};

fn parse_cpu_totals(stat: &str) -> Option<(u64, u64)> {
    let line = stat.lines().find(|l| l.starts_with("cpu "))?;
    let vals: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|s| s.parse().ok())
        .collect();
    if vals.len() < 4 {
        return None;
    }
    let total: u64 = vals.iter().sum();
    let idle = vals[3] + vals.get(4).copied().unwrap_or(0);
    Some((total, idle))
}

fn compute_cpu_usage_pct(prev: (u64, u64), curr: (u64, u64)) -> f64 {
    let dt = curr.0.saturating_sub(prev.0);
    let di = curr.1.saturating_sub(prev.1);
    if dt == 0 {
        0.0
    } else {
        ((dt.saturating_sub(di)) as f64 / dt as f64) * 100.0
    }
}

fn sample_cpu_usage_pct() -> f64 {
    let s1 = fs::read_to_string("/proc/stat").ok().and_then(|s| parse_cpu_totals(&s));
    thread::sleep(Duration::from_millis(150));
    let s2 = fs::read_to_string("/proc/stat").ok().and_then(|s| parse_cpu_totals(&s));
    match (s1, s2) {
        (Some(a), Some(b)) => compute_cpu_usage_pct(a, b),
        _ => 0.0,
    }
}

fn cmd_sysinfo() -> i32 {
    let info = sysinfo::read_sysinfo();
    println!("OS       : {}", info.os_name);
    println!("Hostname : {}", info.hostname);
    println!("Kernel   : {}", info.kernel_version);
    println!("Arch     : {}", info.arch);
    println!("Uptime   : {:.2}s", info.uptime_secs);
    println!("LoadAvg  : {}", info.load_1m);
    0
}

fn cmd_mem() -> i32 {
    match mem::read_meminfo() {
        Ok(m) => {
            println!("MemTotal     : {} MiB ({} kB)", m.total_kb / 1024, m.total_kb);
            println!("MemUsed      : {} MiB ({:.1}%)", m.used_kb() / 1024, m.used_percent());
            println!("MemFree      : {} MiB", m.free_kb / 1024);
            println!("MemAvailable : {} MiB", m.available_kb / 1024);
            println!("Buffers      : {} MiB", m.buffers_kb / 1024);
            println!("Cached       : {} MiB", m.cached_kb / 1024);
            println!("SwapTotal    : {} MiB", m.swap_total_kb / 1024);
            0
        }
        Err(e) => {
            eprintln!("mem error: {e}");
            1
        }
    }
}

fn cmd_ps() -> i32 {
    match xproc::list_processes() {
        Ok(procs) => {
            println!("{:<7} {:<7} {:<6} {:<5} {:<9} {}", "PID", "PPID", "UID", "STAT", "RSS(kB)", "COMMAND");
            for p in procs {
                println!("{:<7} {:<7} {:<6} {:<5} {:<9} {}", p.pid, p.ppid, p.uid, p.state, p.rss_kb, p.comm);
            }
            0
        }
        Err(e) => {
            eprintln!("ps error: {e}");
            1
        }
    }
}

fn cmd_kill(args: &[String]) -> i32 {
    let Some(pid_s) = args.first() else {
        eprintln!("usage: kill <pid> [sig]");
        return 2;
    };
    let Ok(pid) = pid_s.parse::<i32>() else {
        eprintln!("invalid pid '{pid_s}'");
        return 2;
    };
    let sig = args.get(1).and_then(|s| s.parse::<i32>().ok()).unwrap_or(15);
    match xproc::signal_process(pid, sig) {
        Ok(()) => {
            println!("sent signal {sig} to pid {pid}");
            0
        }
        Err(e) => {
            eprintln!("kill failed: {e}");
            1
        }
    }
}

fn cmd_storage() -> i32 {
    match storage::list_mounts() {
        Ok(mounts) => {
            println!("{:<18} {:<16} {:<10} {:<10} {:<10} {}", "SOURCE", "TARGET", "TYPE", "SIZE(MiB)", "AVAIL(MiB)", "");
            for m in mounts {
                println!(
                    "{:<18} {:<16} {:<10} {:<10} {:<10}",
                    m.source,
                    m.target,
                    m.fstype,
                    m.total_kb / 1024,
                    m.avail_kb / 1024
                );
            }
            0
        }
        Err(e) => {
            eprintln!("storage error: {e}");
            1
        }
    }
}

fn cmd_devices() -> i32 {
    let hw = devices::discover_hardware();
    println!("CPUs ({})        : {}", hw.cpu_count, hw.cpu_model);
    println!("Memory           : {} MiB", hw.mem_total_kb / 1024);
    println!("Storage Devices  : {}", if hw.block_devices.is_empty() { "none".into() } else { hw.block_devices.join(", ") });
    println!("PCI Devices ({}) : {}", hw.pci_devices.len(), hw.pci_devices.join("; "));
    println!("USB Devices ({}) : {}", hw.usb_devices.len(), if hw.usb_devices.is_empty() { "none".into() } else { hw.usb_devices.join("; ") });
    println!("Net Interfaces   : {}", hw.net_interfaces.join(", "));
    println!("Input Devices    : {}", hw.input_devices.join("; "));
    println!("Display Devices  : {}", hw.display_devices.join("; "));
    0
}

fn cmd_log(args: &[String]) -> i32 {
    let log_dir = Path::new(log::DEFAULT_LOG_DIR);
    let sub = args.first().map(String::as_str).unwrap_or("tail");
    match sub {
        "write" => {
            let msg = args.get(1..).map(|s| s.join(" ")).unwrap_or_default();
            if msg.is_empty() {
                eprintln!("usage: log write <message>");
                return 2;
            }
            match log::append_log(log_dir, "system.log", Level::Info, "xenoctl", &msg) {
                Ok(()) => {
                    println!("logged entry to system.log");
                    0
                }
                Err(e) => {
                    eprintln!("log write error: {e}");
                    1
                }
            }
        }
        "tail" | "errors" | "audit" => {
            let file = match sub {
                "errors" => "errors.log",
                "audit" => "audit.log",
                _ => args.get(1).map(String::as_str).unwrap_or("svcd.log"),
            };
            match log::read_tail(&log_dir.join(file), 20) {
                Ok(lines) => {
                    for l in lines {
                        println!("{l}");
                    }
                    0
                }
                Err(e) => {
                    eprintln!("log read error ({file}): {e}");
                    1
                }
            }
        }
        _ => {
            eprintln!("usage: log <write|tail|errors|audit>");
            2
        }
    }
}

fn cmd_config(args: &[String]) -> i32 {
    let cfg_path = Path::new(config::DEFAULT_CONFIG_PATH);
    let sub = args.first().map(String::as_str).unwrap_or("list");
    match sub {
        "list" | "validate" => match config::load_kv_config(cfg_path) {
            Ok(map) => {
                for (k, v) in &map {
                    println!("{k}={v}");
                }
                if sub == "validate" {
                    let secure = security::verify_secure_file_mode(cfg_path, 0).unwrap_or(false);
                    println!("config_valid=true world_read_disabled={secure}");
                }
                0
            }
            Err(e) => {
                eprintln!("config error: {e}");
                1
            }
        },
        "get" => {
            let Some(key) = args.get(1) else {
                eprintln!("usage: config get <key>");
                return 2;
            };
            match config::load_kv_config(cfg_path) {
                Ok(map) => match map.get(key) {
                    Some(v) => {
                        println!("{v}");
                        0
                    }
                    None => {
                        eprintln!("key '{key}' not found");
                        1
                    }
                },
                Err(e) => {
                    eprintln!("config error: {e}");
                    1
                }
            }
        }
        "set" => {
            let (Some(k), Some(v)) = (args.get(1), args.get(2)) else {
                eprintln!("usage: config set <key> <value>");
                return 2;
            };
            let mut map = config::load_kv_config(cfg_path).unwrap_or_default();
            map.insert(k.clone(), v.clone());
            match config::save_kv_config(cfg_path, &map) {
                Ok(()) => {
                    println!("updated {k}={v} (mode 0640)");
                    0
                }
                Err(e) => {
                    eprintln!("config save error: {e}");
                    1
                }
            }
        }
        _ => {
            eprintln!("usage: config <list|validate|get|set>");
            2
        }
    }
}

fn cmd_fs(args: &[String]) -> i32 {
    let sub = args.first().map(String::as_str).unwrap_or("mounts");
    match sub {
        "mounts" => cmd_storage(),
        "mkdir" => {
            let Some(p) = args.get(1) else { return 2; };
            xfs::ensure_dir(Path::new(p), 0o755).map(|_| 0).unwrap_or_else(|e| {
                eprintln!("mkdir error: {e}");
                1
            })
        }
        "write" => {
            let (Some(p), Some(txt)) = (args.get(1), args.get(2)) else { return 2; };
            xfs::write_file_secure(Path::new(p), txt, 0o640).map(|_| 0).unwrap_or_else(|e| {
                eprintln!("write error: {e}");
                1
            })
        }
        "read" => {
            let Some(p) = args.get(1) else { return 2; };
            match xfs::read_file_text(Path::new(p)) {
                Ok(t) => {
                    print!("{t}");
                    0
                }
                Err(e) => {
                    eprintln!("read error: {e}");
                    1
                }
            }
        }
        "rm" => {
            let Some(p) = args.get(1) else { return 2; };
            xfs::remove_path(Path::new(p)).map(|_| 0).unwrap_or_else(|e| {
                eprintln!("rm error: {e}");
                1
            })
        }
        _ => {
            eprintln!("usage: fs <mounts|mkdir|write|read|rm>");
            2
        }
    }
}

fn cmd_net(args: &[String]) -> i32 {
    let sub = args.first().map(String::as_str).unwrap_or("status");
    match sub {
        "status" => {
            for iface in net::list_interfaces() {
                println!(
                    "{:<10} state={:<8} mac={} mtu={}",
                    iface.name, iface.operstate, iface.address, iface.mtu
                );
            }
            let dns = net::read_resolv_conf();
            println!("DNS: {}", if dns.is_empty() { "none".into() } else { dns.join("; ") });
            0
        }
        "up" => {
            let Some(iface) = args.get(1) else { return 2; };
            match net::bring_up_interface(iface) {
                Ok(()) => {
                    println!("{iface} is up");
                    0
                }
                Err(e) => {
                    eprintln!("net up error: {e}");
                    1
                }
            }
        }
        "dhcp" => {
            let Some(iface) = args.get(1) else { return 2; };
            match net::run_dhcp(iface) {
                Ok(_) => {
                    println!("dhcp configured {iface}");
                    0
                }
                Err(e) => {
                    eprintln!("dhcp failed on {iface}: {e}");
                    1
                }
            }
        }
        _ => {
            eprintln!("usage: net <status|up|dhcp>");
            2
        }
    }
}

fn cmd_monitor() -> i32 {
    let info = sysinfo::read_sysinfo();
    let cpu = sample_cpu_usage_pct();
    let m = mem::read_meminfo().unwrap_or_default();
    let procs = xproc::list_processes().unwrap_or_default();
    let ifaces = net::list_interfaces();
    let mounts = storage::list_mounts().unwrap_or_default();

    println!("=== Xeno OS Live System Monitor ===");
    println!("Host: {} | Kernel: {} ({}) | Uptime: {:.1}s", info.hostname, info.kernel_version, info.arch, info.uptime_secs);
    println!("CPU Usage  : {:.1}% (Load 1m: {})", cpu, info.load_1m);
    println!("Memory     : {} / {} MiB ({:.1}%)", m.used_kb() / 1024, m.total_kb / 1024, m.used_percent());
    println!("Processes  : {} running/sleeping", procs.len());
    println!(
        "Network    : {}",
        ifaces
            .iter()
            .map(|i| format!("{}({})", i.name, i.operstate))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!(
        "Storage    : {}",
        mounts
            .iter()
            .filter(|mt| mt.total_kb > 0)
            .map(|mt| format!("{}:{}M/{}M", mt.target, mt.avail_kb / 1024, mt.total_kb / 1024))
            .collect::<Vec<_>>()
            .join(", ")
    );
    0
}

fn cmd_svc(args: &[String]) -> i32 {
    match Command::new("/usr/bin/xeno-svcd").args(args).status() {
        Ok(st) => st.code().unwrap_or(1),
        Err(e) => {
            eprintln!("failed to invoke xeno-svcd: {e}");
            1
        }
    }
}

fn resolve_multicall(argv0: &str) -> Option<&'static str> {
    let bin = Path::new(argv0).file_name()?.to_str()?;
    match bin {
        "xeno-sysinfo" => Some("sysinfo"),
        "xeno-ps" => Some("ps"),
        "xeno-mem" => Some("mem"),
        "xeno-df" => Some("storage"),
        "xeno-log" => Some("log"),
        "xeno-cfg" => Some("config"),
        "xeno-hw" => Some("devices"),
        "xeno-fs" => Some("fs"),
        "xeno-net" => Some("net"),
        "xeno-mon" => Some("monitor"),
        "xeno-svc" => Some("svc"),
        _ => None,
    }
}

fn dispatch(sub: &str, rest: &[String]) -> i32 {
    match sub {
        "sysinfo" => cmd_sysinfo(),
        "ps" => cmd_ps(),
        "kill" => cmd_kill(rest),
        "mem" => cmd_mem(),
        "storage" | "df" => cmd_storage(),
        "devices" | "hw" => cmd_devices(),
        "log" => cmd_log(rest),
        "config" => cmd_config(rest),
        "fs" => cmd_fs(rest),
        "net" => cmd_net(rest),
        "monitor" => cmd_monitor(),
        "svc" => cmd_svc(rest),
        "help" => {
            println!("Commands: sysinfo, ps, kill, mem, storage, devices, log, config, fs, net, monitor, svc, shell, exit");
            0
        }
        _ => {
            eprintln!("unknown command '{sub}' (try 'help')");
            2
        }
    }
}

fn cmd_shell() -> i32 {
    println!("Xeno OS Rust Shell (type 'help' or 'exit')");
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let parts: Vec<String> = line.split_whitespace().map(ToString::to_string).collect();
        if let Some((first, rest)) = parts.split_first() {
            if first == "exit" || first == "quit" {
                break;
            }
            let _ = dispatch(first, rest);
        }
        print!("xeno> ");
        let _ = stdout.flush();
    }
    0
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if let Some(sub) = args.first().and_then(|a| resolve_multicall(a)) {
        std::process::exit(dispatch(sub, &args[1..]));
    }
    let sub = args.get(1).map(String::as_str).unwrap_or("help");
    if sub == "shell" {
        print!("xeno> ");
        let _ = io::stdout().flush();
        std::process::exit(cmd_shell());
    }
    let rest = if args.len() > 2 { &args[2..] } else { &[] };
    std::process::exit(dispatch(sub, rest));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_cpu_percentage() {
        let p1 = parse_cpu_totals("cpu  100 0 50 850 0 0 0 0 0 0").unwrap();
        let p2 = parse_cpu_totals("cpu  200 0 100 900 0 0 0 0 0 0").unwrap();
        let pct = compute_cpu_usage_pct(p1, p2);
        assert!((pct - 75.0).abs() < 0.1);
    }

    #[test]
    fn resolves_multicall_names() {
        assert_eq!(resolve_multicall("/usr/bin/xeno-mem"), Some("mem"));
        assert_eq!(resolve_multicall("/usr/bin/xeno-hw"), Some("devices"));
        assert_eq!(resolve_multicall("/usr/bin/xenoctl"), None);
    }
}
