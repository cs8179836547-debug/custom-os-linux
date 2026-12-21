use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use xeno_ipc::{DEFAULT_SOCKET_PATH, DEFAULT_TIMEOUT_MS, IpcRequest};

#[derive(Debug, Clone, Default)]
pub struct BusSnapshot {
    pub connected: bool,
    pub hw_changes: u64,
    pub services_ok: usize,
    pub last_error: Option<String>,
}

/// Asynchronous non-blocking client to `xeno-sysbusd`.
/// Never blocks the 60 FPS compositor thread even if `xeno-sysbusd` is stopped or slow.
pub struct AsyncBusClient {
    rx: Receiver<BusSnapshot>,
    cmd_tx: Sender<IpcRequest>,
}

impl AsyncBusClient {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel();
        let (cmd_tx, cmd_rx) = mpsc::channel::<IpcRequest>();
        let sock = PathBuf::from(DEFAULT_SOCKET_PATH);
        let timeout = Duration::from_millis(DEFAULT_TIMEOUT_MS);

        thread::spawn(move || {
            loop {
                // Drain any pending fire-and-forget commands (e.g., session.lock / notify.push)
                while let Ok(req) = cmd_rx.try_recv() {
                    let _ = xeno_ipc::call(&sock, &req, timeout);
                }

                // Poll monitor + session status safely with bounded timeout
                let mut snap = BusSnapshot::default();
                let mut ok_count = 0usize;
                for svc in ["display", "audio", "network", "bluetooth", "power", "usb", "input", "monitor", "notify", "session", "packages", "privacy"] {
                    match xeno_ipc::call(&sock, &IpcRequest::new(svc, "status", ""), timeout) {
                        Ok(resp) if resp.ok => {
                            ok_count += 1;
                            if svc == "monitor"
                                && let Some(v) = resp.fields.get("hw_changes")
                            {
                                snap.hw_changes = v.parse().unwrap_or(0);
                            }
                        }
                        Ok(resp) => {
                            snap.last_error = Some(resp.status);
                        }
                        Err(e) => {
                            snap.last_error = Some(e.to_string());
                            break;
                        }
                    }
                }
                snap.services_ok = ok_count;
                snap.connected = ok_count == 12;
                let sleep_secs = if snap.connected { 4 } else { 1 };
                if tx.send(snap).is_err() {
                    break;
                }
                thread::sleep(Duration::from_secs(sleep_secs));
            }
        });

        Self { rx, cmd_tx }
    }

    pub fn try_recv(&self) -> Option<BusSnapshot> {
        let mut latest = None;
        while let Ok(s) = self.rx.try_recv() {
            latest = Some(s);
        }
        latest
    }

    pub fn send_async(&self, service: &str, method: &str, arg: &str) {
        let _ = self.cmd_tx.send(IpcRequest::new(service, method, arg));
    }
}
