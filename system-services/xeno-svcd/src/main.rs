use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use xeno_core::log::{self, Level};
use xeno_core::{config, mem, net, proc as xproc, security, storage, sysinfo};

const DEFAULT_SERVICES_DIR: &str = "/etc/xeno/services";
const DEFAULT_RUN_DIR: &str = "/run/xeno/services";
const DEFAULT_METRICS_FILE: &str = "/run/xeno/metrics.status";

static STOP_DAEMON: AtomicBool = AtomicBool::new(false);

mod sys {
    unsafe extern "C" {
        fn signal(signum: i32, handler: extern "C" fn(i32)) -> usize;
        fn siginterrupt(signum: i32, flag: i32) -> i32;
    }

    pub const SIGINT: i32 = 2;
    pub const SIGTERM: i32 = 15;

    pub fn install_stop_handler(signum: i32, handler: extern "C" fn(i32)) {
        // SAFETY: `handler` is async-signal-safe and only stores to an `AtomicBool`.
        unsafe {
            let _ = signal(signum, handler);
            let _ = siginterrupt(signum, 1);
        }
    }
}

extern "C" fn on_stop_signal(_sig: i32) {
    STOP_DAEMON.store(true, Ordering::SeqCst);
}

#[derive(Debug, Clone)]
pub struct ServiceSpec {
    pub name: String,
    pub exec: String,
    pub args: Vec<String>,
    pub user: String,
    pub restart: String,
    pub description: String,
}

impl ServiceSpec {
    pub fn from_file(path: &Path) -> io::Result<Self> {
        let kv = config::load_kv_config(path)?;
        Self::from_map(&kv)
    }

    pub fn from_map(kv: &BTreeMap<String, String>) -> io::Result<Self> {
        let name = kv
            .get("name")
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing service name"))?;
        if !security::is_valid_identifier(name) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid service name '{name}'"),
            ));
        }
        let exec = kv
            .get("exec")
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing service exec"))?;
        if !exec.starts_with('/') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "service exec must be an absolute path",
            ));
        }
        let args = kv
            .get("args")
            .map(|s| s.split_whitespace().map(ToString::to_string).collect())
            .unwrap_or_default();
        let user = kv.get("user").cloned().unwrap_or_else(|| "root".to_string());
        let restart = kv.get("restart").cloned().unwrap_or_else(|| "no".to_string());
        let description = kv.get("description").cloned().unwrap_or_default();

        Ok(Self {
            name: name.clone(),
            exec: exec.clone(),
            args,
            user,
            restart,
            description,
        })
    }
}

fn load_services(dir: &Path) -> io::Result<Vec<ServiceSpec>> {
    let mut specs = Vec::new();
    if !dir.exists() {
        return Ok(specs);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("conf") {
            match ServiceSpec::from_file(&path) {
                Ok(spec) => specs.push(spec),
                Err(e) => {
                    let _ = log::append_log(
                        Path::new(log::DEFAULT_LOG_DIR),
                        "errors.log",
                        Level::Error,
                        "xeno-svcd",
                        &format!("invalid service file {}: {e}", path.display()),
                    );
                }
            }
        }
    }
    specs.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(specs)
}

fn spawn_service(spec: &ServiceSpec, run_dir: &Path, log_dir: &Path) -> io::Result<Child> {
    fs::create_dir_all(run_dir)?;
    let mut cmd = Command::new(&spec.exec);
    cmd.args(&spec.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    if spec.user != "root" && security::current_euid() == 0 {
        let (uid, gid) = security::lookup_user_ids(&spec.user).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("service user '{}' not found in /etc/passwd", spec.user),
            )
        })?;
        // SAFETY: `pre_exec` runs after `fork` and before `exec` in the child, dropping privileges
        // to the configured non-root UID/GID.
        unsafe {
            cmd.pre_exec(move || security::drop_privileges(uid, gid));
        }
    }

    let child = cmd.spawn()?;
    let pid = child.id();
    let _ = fs::remove_file(run_dir.join(format!("{}.disabled", spec.name)));
    let _ = fs::write(run_dir.join(format!("{}.pid", spec.name)), format!("{pid}\n"));
    let _ = fs::write(run_dir.join(format!("{}.state", spec.name)), "running\n");
    let _ = log::append_log(
        log_dir,
        "svcd.log",
        Level::Info,
        "xeno-svcd",
        &format!("started service={} pid={pid} user={}", spec.name, spec.user),
    );
    let _ = log::append_log(
        log_dir,
        "audit.log",
        Level::Audit,
        "xeno-svcd",
        &format!(
            "action=start service={} pid={pid} target_user={} actor_uid={}",
            spec.name,
            spec.user,
            security::current_uid()
        ),
    );
    Ok(child)
}

fn read_pid(run_dir: &Path, name: &str) -> Option<i32> {
    fs::read_to_string(run_dir.join(format!("{name}.pid")))
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok())
}

fn is_pid_alive(pid: i32) -> bool {
    pid > 1 && Path::new(&format!("/proc/{pid}")).exists()
}

fn stop_service(name: &str, run_dir: &Path, log_dir: &Path) -> io::Result<()> {
    if !security::is_valid_identifier(name) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid service name"));
    }
    fs::create_dir_all(run_dir)?;
    let _ = fs::write(run_dir.join(format!("{name}.disabled")), "1\n");
    let Some(pid) = read_pid(run_dir, name) else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("no pidfile for service '{name}'"),
        ));
    };
    if is_pid_alive(pid) {
        xproc::signal_process(pid, sys::SIGTERM)?;
        for _ in 0..20 {
            if !is_pid_alive(pid) {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
    if read_pid(run_dir, name) == Some(pid) {
        let _ = fs::remove_file(run_dir.join(format!("{name}.pid")));
        let _ = fs::write(run_dir.join(format!("{name}.state")), "stopped\n");
    }
    let _ = log::append_log(
        log_dir,
        "svcd.log",
        Level::Info,
        "xeno-svcd",
        &format!("stopped service={name} pid={pid}"),
    );
    let _ = log::append_log(
        log_dir,
        "audit.log",
        Level::Audit,
        "xeno-svcd",
        &format!("action=stop service={name} pid={pid} actor_uid={}", security::current_uid()),
    );
    Ok(())
}

fn run_daemon(svc_dir: &Path, run_dir: &Path, log_dir: &Path) -> io::Result<()> {
    sys::install_stop_handler(sys::SIGTERM, on_stop_signal);
    sys::install_stop_handler(sys::SIGINT, on_stop_signal);
    fs::create_dir_all(run_dir)?;
    fs::create_dir_all(log_dir)?;
    if let Some((uid, gid)) = security::lookup_user_ids("xenosvc")
        && security::current_euid() == 0
    {
        let _ = security::chown_path(log_dir, uid, gid);
        if let Some(parent) = Path::new(DEFAULT_METRICS_FILE).parent() {
            let _ = fs::create_dir_all(parent);
            let _ = security::chown_path(parent, uid, gid);
        }
    }

    let specs = load_services(svc_dir)?;
    let mut children: Vec<(ServiceSpec, Option<Child>)> = Vec::new();
    for spec in specs {
        match spawn_service(&spec, run_dir, log_dir) {
            Ok(child) => children.push((spec, Some(child))),
            Err(e) => {
                let _ = log::append_log(
                    log_dir,
                    "errors.log",
                    Level::Error,
                    "xeno-svcd",
                    &format!("failed to start {}: {e}", spec.name),
                );
                let _ = fs::write(run_dir.join(format!("{}.state", spec.name)), "failed\n");
                children.push((spec, None));
            }
        }
    }

    while !STOP_DAEMON.load(Ordering::SeqCst) {
        for (spec, child_opt) in &mut children {
            let exited = match child_opt {
                Some(ch) => match ch.try_wait() {
                    Ok(Some(st)) => {
                        let _ = log::append_log(
                            log_dir,
                            "svcd.log",
                            Level::Warn,
                            "xeno-svcd",
                            &format!("service={} exited with {st}", spec.name),
                        );
                        true
                    }
                    Ok(None) => false,
                    Err(_) => true,
                },
                None => false,
            };
            if exited {
                *child_opt = None;
                let disabled = run_dir.join(format!("{}.disabled", spec.name)).exists();
                let _ = fs::write(run_dir.join(format!("{}.state", spec.name)), "stopped\n");
                if spec.restart == "always" && !disabled && !STOP_DAEMON.load(Ordering::SeqCst) {
                    if let Ok(new_ch) = spawn_service(spec, run_dir, log_dir) {
                        *child_opt = Some(new_ch);
                    }
                }
            } else if child_opt.is_none()
                && spec.restart == "always"
                && !run_dir.join(format!("{}.disabled", spec.name)).exists()
                && !STOP_DAEMON.load(Ordering::SeqCst)
                && read_pid(run_dir, &spec.name).is_none_or(|p| !is_pid_alive(p))
            {
                if let Ok(new_ch) = spawn_service(spec, run_dir, log_dir) {
                    *child_opt = Some(new_ch);
                }
            }
        }
        thread::sleep(Duration::from_millis(250));
    }

    for (spec, child_opt) in &mut children {
        if let Some(mut ch) = child_opt.take() {
            let pid = ch.id() as i32;
            let _ = xproc::signal_process(pid, sys::SIGTERM);
            let _ = ch.wait();
            let _ = fs::remove_file(run_dir.join(format!("{}.pid", spec.name)));
            let _ = fs::write(run_dir.join(format!("{}.state", spec.name)), "stopped\n");
            let _ = log::append_log(
                log_dir,
                "svcd.log",
                Level::Info,
                "xeno-svcd",
                &format!("shutdown stopped service={} pid={pid}", spec.name),
            );
        }
    }
    Ok(())
}

fn run_logger_service(log_dir: &Path) -> io::Result<()> {
    sys::install_stop_handler(sys::SIGTERM, on_stop_signal);
    sys::install_stop_handler(sys::SIGINT, on_stop_signal);
    let _ = log::append_log(
        log_dir,
        "logger.log",
        Level::Info,
        "xeno-logd",
        &format!("logging service online uid={} euid={}", security::current_uid(), security::current_euid()),
    );
    while !STOP_DAEMON.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_secs(2));
    }
    let _ = log::append_log(log_dir, "logger.log", Level::Info, "xeno-logd", "logging service stopped");
    Ok(())
}

fn run_monitor_service(log_dir: &Path, metrics_path: &Path) -> io::Result<()> {
    sys::install_stop_handler(sys::SIGTERM, on_stop_signal);
    sys::install_stop_handler(sys::SIGINT, on_stop_signal);
    let _ = log::append_log(
        log_dir,
        "monitor.log",
        Level::Info,
        "xeno-monitord",
        &format!("monitoring service online uid={} euid={}", security::current_uid(), security::current_euid()),
    );
    while !STOP_DAEMON.load(Ordering::SeqCst) {
        let si = sysinfo::read_sysinfo();
        let mi = mem::read_meminfo().unwrap_or_default();
        let procs = xproc::list_processes().map(|v| v.len()).unwrap_or(0);
        let ifaces = net::list_interfaces().len();
        let mounts = storage::list_mounts().map(|v| v.len()).unwrap_or(0);
        let snap = format!(
            "hostname={}\nuptime_secs={:.2}\nload_1m={}\nmem_total_kb={}\nmem_used_kb={}\nmem_used_pct={:.1}\nproc_count={procs}\nnet_ifaces={ifaces}\nmounts={mounts}\ncollector_uid={}\n",
            si.hostname,
            si.uptime_secs,
            si.load_1m,
            mi.total_kb,
            mi.used_kb(),
            mi.used_percent(),
            security::current_uid()
        );
        if let Some(parent) = metrics_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(metrics_path, snap);
        if mi.used_percent() > 90.0 {
            let _ = log::append_log(
                log_dir,
                "errors.log",
                Level::Warn,
                "xeno-monitord",
                &format!("high memory utilization: {:.1}%", mi.used_percent()),
            );
        }
        thread::sleep(Duration::from_secs(2));
    }
    let _ = log::append_log(log_dir, "monitor.log", Level::Info, "xeno-monitord", "monitoring service stopped");
    Ok(())
}

fn print_status(svc_dir: &Path, run_dir: &Path) -> io::Result<()> {
    let specs = load_services(svc_dir)?;
    println!("{:<16} {:<10} {:<10} {:<8} {}", "SERVICE", "USER", "STATE", "PID", "DESCRIPTION");
    for spec in specs {
        let pid = read_pid(run_dir, &spec.name).unwrap_or(0);
        let state = if is_pid_alive(pid) {
            "active".to_string()
        } else {
            fs::read_to_string(run_dir.join(format!("{}.state", spec.name)))
                .unwrap_or_else(|_| "inactive".to_string())
                .trim()
                .to_string()
        };
        let pid_str = if pid > 0 && state == "active" {
            pid.to_string()
        } else {
            "-".to_string()
        };
        println!("{:<16} {:<10} {:<10} {:<8} {}", spec.name, spec.user, state, pid_str, spec.description);
    }
    Ok(())
}

fn arg_after(args: &[String], flag: &str) -> Option<PathBuf> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| PathBuf::from(&w[1]))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let svc_dir = arg_after(&args, "--dir").unwrap_or_else(|| PathBuf::from(DEFAULT_SERVICES_DIR));
    let run_dir = arg_after(&args, "--run-dir").unwrap_or_else(|| PathBuf::from(DEFAULT_RUN_DIR));
    let log_dir = arg_after(&args, "--log-dir").unwrap_or_else(|| PathBuf::from(log::DEFAULT_LOG_DIR));
    let metrics_file = arg_after(&args, "--metrics").unwrap_or_else(|| PathBuf::from(DEFAULT_METRICS_FILE));

    let sub = args.get(1).map(String::as_str).unwrap_or("status");
    let res: io::Result<()> = match sub {
        "daemon" => run_daemon(&svc_dir, &run_dir, &log_dir),
        "run-logger" => run_logger_service(&log_dir),
        "run-monitor" => run_monitor_service(&log_dir, &metrics_file),
        "status" | "list" => print_status(&svc_dir, &run_dir),
        "start" => {
            let Some(name) = args.get(2) else {
                eprintln!("usage: xeno-svcd start <service>");
                std::process::exit(2);
            };
            let specs = load_services(&svc_dir).unwrap_or_default();
            if let Some(spec) = specs.into_iter().find(|s| &s.name == name) {
                if let Some(pid) = read_pid(&run_dir, name)
                    && is_pid_alive(pid)
                {
                    println!("service {name} already active (pid={pid})");
                    Ok(())
                } else {
                    match spawn_service(&spec, &run_dir, &log_dir) {
                        Ok(ch) => {
                            let pid = ch.id();
                            std::mem::forget(ch);
                            println!("started {name} (pid={pid})");
                            Ok(())
                        }
                        Err(e) => Err(e),
                    }
                }
            } else {
                Err(io::Error::new(io::ErrorKind::NotFound, format!("unknown service '{name}'")))
            }
        }
        "stop" => {
            let Some(name) = args.get(2) else {
                eprintln!("usage: xeno-svcd stop <service>");
                std::process::exit(2);
            };
            stop_service(name, &run_dir, &log_dir).map(|()| println!("stopped {name}"))
        }
        _ => {
            eprintln!("usage: xeno-svcd <daemon|status|start|stop|run-logger|run-monitor>");
            std::process::exit(2);
        }
    };

    if let Err(err) = res {
        eprintln!("[xeno-svcd] error: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_service_spec_with_non_root_user() {
        let raw = "name=xeno-logd\nexec=/usr/bin/xeno-svcd\nargs=run-logger\nuser=xenosvc\nrestart=always\ndescription=Xeno Logger\n";
        let kv = config::parse_kv_str(raw).unwrap();
        let spec = ServiceSpec::from_map(&kv).unwrap();
        assert_eq!(spec.name, "xeno-logd");
        assert_eq!(spec.user, "xenosvc");
        assert_eq!(spec.args, vec!["run-logger"]);
        assert_eq!(spec.restart, "always");
    }

    #[test]
    fn rejects_relative_exec_and_invalid_service_name() {
        let mut kv = BTreeMap::new();
        kv.insert("name".into(), "../bad".into());
        kv.insert("exec".into(), "/bin/true".into());
        assert!(ServiceSpec::from_map(&kv).is_err());

        kv.insert("name".into(), "good-svc".into());
        kv.insert("exec".into(), "relative/bin".into());
        assert!(ServiceSpec::from_map(&kv).is_err());
    }
}
