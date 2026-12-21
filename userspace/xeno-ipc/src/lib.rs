use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::io::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

pub const DEFAULT_SOCKET_PATH: &str = "/run/xeno/sysbus.sock";
pub const MAX_MESSAGE_BYTES: usize = 4096;
pub const DEFAULT_TIMEOUT_MS: u64 = 500;

/// Valid service namespaces on the Xeno System Bus.
pub const VALID_SERVICES: [&str; 12] = [
    "display",
    "audio",
    "network",
    "bluetooth",
    "power",
    "usb",
    "input",
    "monitor",
    "notify",
    "session",
    "packages",
    "privacy",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpcRequest {
    pub service: String,
    pub method: String,
    pub arg: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpcResponse {
    pub ok: bool,
    pub status: String,
    pub fields: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeerCred {
    pub pid: u32,
    pub uid: u32,
    pub gid: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IpcError {
    InvalidRequest(String),
    PermissionDenied(String),
    Unavailable(String),
    Timeout(String),
    Io(String),
}

impl std::fmt::Display for IpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IpcError::InvalidRequest(s) => write!(f, "invalid request: {s}"),
            IpcError::PermissionDenied(s) => write!(f, "permission denied: {s}"),
            IpcError::Unavailable(s) => write!(f, "unavailable: {s}"),
            IpcError::Timeout(s) => write!(f, "timeout: {s}"),
            IpcError::Io(s) => write!(f, "i/o error: {s}"),
        }
    }
}

fn sanitize(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\n' | '\r' | '\t' | '|' | '=' | '\0'))
        .collect()
}

pub fn validate_request(req: &IpcRequest) -> Result<(), IpcError> {
    if !VALID_SERVICES.contains(&req.service.as_str()) {
        return Err(IpcError::InvalidRequest(format!("unknown service '{}'", req.service)));
    }
    if req.method.is_empty()
        || req.method.len() > 32
        || !req
            .method
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(IpcError::InvalidRequest(format!("invalid method '{}'", req.method)));
    }
    if req.arg.len() > 256 || req.arg.chars().any(|c| c == '\n' || c == '\r' || c == '\0') {
        return Err(IpcError::InvalidRequest("invalid argument".into()));
    }
    Ok(())
}

/// Wire format: `service|method|arg\n`
impl IpcRequest {
    pub fn new(service: &str, method: &str, arg: &str) -> Self {
        Self {
            service: service.to_string(),
            method: method.to_string(),
            arg: arg.to_string(),
        }
    }

    pub fn encode(&self) -> Result<String, IpcError> {
        validate_request(self)?;
        let line = format!("{}|{}|{}\n", self.service, self.method, self.arg);
        if line.len() > MAX_MESSAGE_BYTES {
            return Err(IpcError::InvalidRequest("message exceeds max bytes".into()));
        }
        Ok(line)
    }

    pub fn decode(line: &str) -> Result<Self, IpcError> {
        if line.len() > MAX_MESSAGE_BYTES {
            return Err(IpcError::InvalidRequest("message exceeds max bytes".into()));
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        let mut parts = trimmed.splitn(3, '|');
        let service = parts.next().unwrap_or("");
        let method = parts.next().unwrap_or("");
        let arg = parts.next().unwrap_or("");
        let req = Self {
            service: service.to_string(),
            method: method.to_string(),
            arg: arg.to_string(),
        };
        validate_request(&req)?;
        Ok(req)
    }
}

/// Wire format: `OK|status|k=v;k2=v2\n` or `ERR|status|reason=...\n`
impl IpcResponse {
    pub fn ok(status: impl Into<String>, fields: BTreeMap<String, String>) -> Self {
        Self {
            ok: true,
            status: sanitize(&status.into()),
            fields,
        }
    }

    pub fn err(status: impl Into<String>, reason: impl Into<String>) -> Self {
        let mut fields = BTreeMap::new();
        fields.insert("reason".to_string(), sanitize(&reason.into()));
        Self {
            ok: false,
            status: sanitize(&status.into()),
            fields,
        }
    }

    pub fn encode(&self) -> String {
        let tag = if self.ok { "OK" } else { "ERR" };
        let kv = self
            .fields
            .iter()
            .map(|(k, v)| format!("{}={}", sanitize(k), sanitize(v).replace(';', ",")))
            .collect::<Vec<_>>()
            .join(";");
        let mut line = format!("{tag}|{}|{kv}\n", self.status);
        if line.len() > MAX_MESSAGE_BYTES {
            line.truncate(MAX_MESSAGE_BYTES - 1);
            line.push('\n');
        }
        line
    }

    pub fn decode(line: &str) -> Result<Self, IpcError> {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        let mut parts = trimmed.splitn(3, '|');
        let tag = parts.next().ok_or_else(|| IpcError::InvalidRequest("missing tag".into()))?;
        let status = parts.next().ok_or_else(|| IpcError::InvalidRequest("missing status".into()))?;
        let kv_str = parts.next().unwrap_or("");
        let ok = match tag {
            "OK" => true,
            "ERR" => false,
            _ => return Err(IpcError::InvalidRequest(format!("bad tag '{tag}'"))),
        };
        let mut fields = BTreeMap::new();
        for pair in kv_str.split(';') {
            if let Some((k, v)) = pair.split_once('=')
                && !k.is_empty()
            {
                fields.insert(k.to_string(), v.to_string());
            }
        }
        Ok(Self {
            ok,
            status: status.to_string(),
            fields,
        })
    }
}

/// Least-privilege PolicyKit-style authorization check for system bus methods.
/// Privileged mutations require root (UID 0) or service group (UID/GID 1000).
pub fn authorize(req: &IpcRequest, cred: PeerCred) -> Result<(), IpcError> {
    let privileged = matches!(
        (req.service.as_str(), req.method.as_str()),
        ("power", "sleep")
            | ("display", "set_brightness")
            | ("session", "shutdown")
            | ("packages", "install")
            | ("packages", "remove")
            | ("packages", "update")
            | ("packages", "rollback")
            | ("privacy", "set")
    );
    if privileged && cred.uid != 0 && cred.uid != 1000 && cred.gid != 1000 {
        return Err(IpcError::PermissionDenied(format!(
            "uid={} lacks PolicyKit-equivalent privilege for {}.{}",
            cred.uid, req.service, req.method
        )));
    }
    Ok(())
}

/// Query Linux kernel `SO_PEERCRED` on an accepted Unix domain socket.
pub fn peer_credentials(stream: &UnixStream) -> Result<PeerCred, IpcError> {
    #[repr(C)]
    struct UCred {
        pid: i32,
        uid: u32,
        gid: u32,
    }
    const SOL_SOCKET: i32 = 1;
    const SO_PEERCRED: i32 = 17;
    unsafe extern "C" {
        fn getsockopt(fd: i32, level: i32, optname: i32, optval: *mut UCred, optlen: *mut u32) -> i32;
    }
    let mut cred = UCred { pid: 0, uid: u32::MAX, gid: u32::MAX };
    let mut len = std::mem::size_of::<UCred>() as u32;
    // SAFETY: `cred` matches Linux `struct ucred`, `len` holds its exact size, and `stream` fd is open.
    let rc = unsafe { getsockopt(stream.as_raw_fd(), SOL_SOCKET, SO_PEERCRED, &mut cred, &mut len) };
    if rc != 0 {
        return Err(IpcError::Io(std::io::Error::last_os_error().to_string()));
    }
    Ok(PeerCred {
        pid: cred.pid.max(0) as u32,
        uid: cred.uid,
        gid: cred.gid,
    })
}

/// Timeout-bounded IPC client call against `xeno-sysbusd`.
pub fn call(socket_path: &Path, req: &IpcRequest, timeout: Duration) -> Result<IpcResponse, IpcError> {
    let encoded = req.encode()?;
    let mut stream = UnixStream::connect(socket_path)
        .map_err(|e| IpcError::Unavailable(format!("{}: {e}", socket_path.display())))?;
    stream.set_read_timeout(Some(timeout)).map_err(|e| IpcError::Io(e.to_string()))?;
    stream.set_write_timeout(Some(timeout)).map_err(|e| IpcError::Io(e.to_string()))?;
    stream.write_all(encoded.as_bytes()).map_err(|e| {
        if e.kind() == std::io::ErrorKind::TimedOut || e.kind() == std::io::ErrorKind::WouldBlock {
            IpcError::Timeout(e.to_string())
        } else {
            IpcError::Io(e.to_string())
        }
    })?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let n = reader.read_line(&mut line).map_err(|e| {
        if e.kind() == std::io::ErrorKind::TimedOut || e.kind() == std::io::ErrorKind::WouldBlock {
            IpcError::Timeout(e.to_string())
        } else {
            IpcError::Io(e.to_string())
        }
    })?;
    if n == 0 {
        return Err(IpcError::Unavailable("empty response from sysbusd".into()));
    }
    IpcResponse::decode(&line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_valid_request_and_response() {
        let req = IpcRequest::new("monitor", "status", "");
        let wire = req.encode().unwrap();
        assert_eq!(IpcRequest::decode(&wire).unwrap(), req);

        let mut fields = BTreeMap::new();
        fields.insert("cpu_cores".into(), "4".into());
        let resp = IpcResponse::ok("OK", fields);
        let rwire = resp.encode();
        let decoded = IpcResponse::decode(&rwire).unwrap();
        assert!(decoded.ok);
        assert_eq!(decoded.fields.get("cpu_cores").map(String::as_str), Some("4"));
    }

    #[test]
    fn rejects_invalid_services_and_injection() {
        assert!(IpcRequest::new("rootkit", "exec", "").encode().is_err());
        assert!(IpcRequest::new("power", "BAD;METHOD", "").encode().is_err());
        assert!(IpcRequest::new("notify", "push", "hello\nworld").encode().is_err());
    }

    #[test]
    fn enforces_least_privilege_policy_for_sensitive_methods() {
        let sleep_req = IpcRequest::new("power", "sleep", "mem");
        let alice = PeerCred { pid: 200, uid: 1001, gid: 1001 };
        let svc = PeerCred { pid: 100, uid: 1000, gid: 1000 };
        assert!(matches!(authorize(&sleep_req, alice), Err(IpcError::PermissionDenied(_))));
        assert!(authorize(&sleep_req, svc).is_ok());

        // Read-only queries permitted for standard users
        let read_req = IpcRequest::new("power", "status", "");
        assert!(authorize(&read_req, alice).is_ok());
    }
}
