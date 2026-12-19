use std::ffi::{CStr, CString};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use xeno_core::log::{self, Level};
use xeno_core::{security, sysinfo};

pub const DEFAULT_SHADOW_PATH: &str = "/etc/xeno/shadow.db";
pub const DEFAULT_SESSION_DIR: &str = "/run/xeno/sessions";
pub const MAX_FAILED_ATTEMPTS: u32 = 3;

const CRYPT_DATA_SIZE: usize = 32768;
const CRYPT_GENSALT_SIZE: usize = 192;

#[link(name = "crypt")]
unsafe extern "C" {
    fn crypt_gensalt_rn(
        prefix: *const i8,
        count: u64,
        rbytes: *const u8,
        nrbytes: i32,
        output: *mut i8,
        output_size: i32,
    ) -> *mut i8;

    fn crypt_rn(phrase: *const i8, setting: *const i8, data: *mut u8, size: i32) -> *mut i8;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountStatus {
    Active,
    Locked,
    Disabled,
}

impl AccountStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccountStatus::Active => "active",
            AccountStatus::Locked => "locked",
            AccountStatus::Disabled => "disabled",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "active" => Some(AccountStatus::Active),
            "locked" => Some(AccountStatus::Locked),
            "disabled" => Some(AccountStatus::Disabled),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ShadowEntry {
    pub username: String,
    pub hash: String,
    pub status: AccountStatus,
    pub failed_attempts: u32,
}

impl ShadowEntry {
    pub fn to_line(&self) -> String {
        format!(
            "{}:{}:{}:{}",
            self.username,
            self.hash,
            self.status.as_str(),
            self.failed_attempts
        )
    }

    pub fn from_line(line: &str) -> Option<Self> {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() != 4 {
            return None;
        }
        Some(Self {
            username: parts[0].to_string(),
            hash: parts[1].to_string(),
            status: AccountStatus::parse(parts[2])?,
            failed_attempts: parts[3].parse().ok()?,
        })
    }
}

fn read_random_bytes(buf: &mut [u8]) -> io::Result<()> {
    let mut f = File::open("/dev/urandom")?;
    f.read_exact(buf)
}

fn zeroize(buf: &mut [u8]) {
    for b in buf {
        // SAFETY: Volatile write prevents compiler from eliding sensitive buffer clearing.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn hash_password(password: &str) -> io::Result<String> {
    if password.len() < 6 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "password must be at least 6 characters",
        ));
    }
    if password.contains('\0') {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "password contains NUL"));
    }
    let mut rbytes = [0u8; 32];
    read_random_bytes(&mut rbytes)?;
    let prefix = CString::new("$y$").expect("static");
    let mut salt = [0i8; CRYPT_GENSALT_SIZE];

    // SAFETY: `prefix` is NUL-terminated, `rbytes` holds 32 random bytes, `salt` is writable 192-byte buffer.
    let salt_ptr = unsafe {
        crypt_gensalt_rn(
            prefix.as_ptr(),
            0,
            rbytes.as_ptr(),
            rbytes.len() as i32,
            salt.as_mut_ptr(),
            salt.len() as i32,
        )
    };
    zeroize(&mut rbytes);
    if salt_ptr.is_null() {
        return Err(io::Error::other("libxcrypt crypt_gensalt_rn failed"));
    }

    let mut phrase_bytes = password.as_bytes().to_vec();
    let c_phrase = CString::new(phrase_bytes.clone())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid passphrase"))?;
    let mut data = vec![0u8; CRYPT_DATA_SIZE];

    // SAFETY: `c_phrase` and `salt_ptr` are valid NUL-terminated C strings; `data` is 32768 bytes per crypt.h.
    let out_ptr = unsafe { crypt_rn(c_phrase.as_ptr(), salt_ptr, data.as_mut_ptr(), CRYPT_DATA_SIZE as i32) };
    let res = if out_ptr.is_null() {
        Err(io::Error::other("libxcrypt crypt_rn failed"))
    } else {
        // SAFETY: `crypt_rn` returned a valid NUL-terminated hash inside `data`.
        let hashed = unsafe { CStr::from_ptr(out_ptr) }
            .to_string_lossy()
            .into_owned();
        if hashed.starts_with('*') || !hashed.starts_with("$y$") {
            Err(io::Error::other("unexpected libxcrypt hash output"))
        } else {
            Ok(hashed)
        }
    };
    zeroize(&mut phrase_bytes);
    zeroize(&mut data);
    res
}

pub fn verify_password(password: &str, stored_hash: &str) -> bool {
    if password.is_empty() || stored_hash.is_empty() || stored_hash.starts_with('*') {
        return false;
    }
    let Ok(c_phrase) = CString::new(password) else { return false };
    let Ok(c_setting) = CString::new(stored_hash) else { return false };
    let mut data = vec![0u8; CRYPT_DATA_SIZE];

    // SAFETY: `c_phrase` and `c_setting` are valid NUL-terminated strings; `data` is 32768 bytes.
    let out_ptr = unsafe { crypt_rn(c_phrase.as_ptr(), c_setting.as_ptr(), data.as_mut_ptr(), CRYPT_DATA_SIZE as i32) };
    let ok = if out_ptr.is_null() {
        false
    } else {
        // SAFETY: `crypt_rn` succeeded and returned a valid NUL-terminated string inside `data`.
        let computed = unsafe { CStr::from_ptr(out_ptr) }.to_bytes();
        constant_time_eq(computed, stored_hash.as_bytes())
    };
    zeroize(&mut data);
    ok
}

pub fn load_shadow(path: &Path) -> io::Result<Vec<ShadowEntry>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(path)?;
    Ok(raw
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(ShadowEntry::from_line)
        .collect())
}

pub fn save_shadow(path: &Path, entries: &[ShadowEntry]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = String::new();
    for e in entries {
        out.push_str(&e.to_line());
        out.push('\n');
    }
    fs::write(path, out)?;
    security::set_mode(path, 0o600)?;
    Ok(())
}

pub fn set_user_password(shadow_path: &Path, username: &str, password: &str) -> io::Result<()> {
    if !security::is_valid_identifier(username) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid username"));
    }
    let hash = hash_password(password)?;
    let mut entries = load_shadow(shadow_path)?;
    if let Some(e) = entries.iter_mut().find(|e| e.username == username) {
        e.hash = hash;
        e.status = AccountStatus::Active;
        e.failed_attempts = 0;
    } else {
        entries.push(ShadowEntry {
            username: username.to_string(),
            hash,
            status: AccountStatus::Active,
            failed_attempts: 0,
        });
    }
    save_shadow(shadow_path, &entries)
}

pub fn set_account_status(shadow_path: &Path, username: &str, status: AccountStatus) -> io::Result<()> {
    let mut entries = load_shadow(shadow_path)?;
    let Some(e) = entries.iter_mut().find(|e| e.username == username) else {
        return Err(io::Error::new(io::ErrorKind::NotFound, "account not found"));
    };
    e.status = status;
    if e.status == AccountStatus::Active {
        e.failed_attempts = 0;
    }
    save_shadow(shadow_path, &entries)
}

pub fn authenticate(
    shadow_path: &Path,
    log_dir: &Path,
    username: &str,
    password: &str,
) -> Result<(), String> {
    if !security::is_valid_identifier(username) {
        return Err("authentication failed".to_string());
    }
    let mut entries = load_shadow(shadow_path).map_err(|_| "authentication failed".to_string())?;
    let Some(entry) = entries.iter_mut().find(|e| e.username == username) else {
        let _ = log::append_log(
            log_dir,
            "security.log",
            Level::Warn,
            "xeno-auth",
            &format!("auth_failure user={username} reason=unknown_account"),
        );
        return Err("authentication failed".to_string());
    };

    if entry.status != AccountStatus::Active {
        let _ = log::append_log(
            log_dir,
            "security.log",
            Level::Warn,
            "xeno-auth",
            &format!("auth_failure user={username} reason=account_{}", entry.status.as_str()),
        );
        return Err("authentication failed".to_string());
    }

    if verify_password(password, &entry.hash) {
        entry.failed_attempts = 0;
        let _ = save_shadow(shadow_path, &entries);
        let _ = log::append_log(
            log_dir,
            "audit.log",
            Level::Audit,
            "xeno-auth",
            &format!("auth_success user={username}"),
        );
        Ok(())
    } else {
        entry.failed_attempts = entry.failed_attempts.saturating_add(1);
        let locked_now = entry.failed_attempts >= MAX_FAILED_ATTEMPTS;
        if locked_now {
            entry.status = AccountStatus::Locked;
        }
        let fails = entry.failed_attempts;
        let _ = save_shadow(shadow_path, &entries);
        let _ = log::append_log(
            log_dir,
            "security.log",
            Level::Warn,
            "xeno-auth",
            &format!("auth_failure user={username} attempts={fails} locked={locked_now}"),
        );
        Err("authentication failed".to_string())
    }
}

pub fn create_session(session_dir: &Path, username: &str, uid: u32, gid: u32) -> io::Result<String> {
    fs::create_dir_all(session_dir)?;
    security::set_mode(session_dir, 0o700)?;
    let mut raw = [0u8; 16];
    read_random_bytes(&mut raw)?;
    let token: String = raw.iter().map(|b| format!("{b:02x}")).collect();
    let up = sysinfo::read_uptime_secs().unwrap_or(0.0);
    let path: PathBuf = session_dir.join(format!("{token}.sess"));
    fs::write(
        &path,
        format!("username={username}\nuid={uid}\ngid={gid}\ncreated_uptime={up:.2}\n"),
    )?;
    security::set_mode(&path, 0o600)?;
    Ok(token)
}

pub fn verify_session(session_dir: &Path, token: &str) -> Option<String> {
    if token.len() != 32 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let path = session_dir.join(format!("{token}.sess"));
    fs::read_to_string(path).ok()
}

pub fn destroy_session(session_dir: &Path, token: &str) -> io::Result<()> {
    if token.len() != 32 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid session token"));
    }
    let path = session_dir.join(format!("{token}.sess"));
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn hashes_and_verifies_password_without_plaintext_storage() {
        let dir = std::env::temp_dir().join(format!("xeno_auth_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let shadow = dir.join("shadow.db");
        let log_dir = dir.join("logs");

        let secret = "CorrectHorseBattery!";
        set_user_password(&shadow, "alice", secret).unwrap();
        let raw = fs::read_to_string(&shadow).unwrap();
        assert!(!raw.contains(secret), "plaintext password must never be stored");
        assert!(raw.contains("$y$"), "expected libxcrypt yescrypt hash");
        assert_eq!(fs::metadata(&shadow).unwrap().permissions().mode() & 0o777, 0o600);

        assert!(authenticate(&shadow, &log_dir, "alice", secret).is_ok());
        assert!(authenticate(&shadow, &log_dir, "alice", "wrong1").is_err());
        assert!(authenticate(&shadow, &log_dir, "alice", "wrong2").is_err());
        assert!(authenticate(&shadow, &log_dir, "alice", "wrong3").is_err());
        // Locked after 3 failures even with correct password
        assert!(authenticate(&shadow, &log_dir, "alice", secret).is_err());

        set_account_status(&shadow, "alice", AccountStatus::Active).unwrap();
        assert!(authenticate(&shadow, &log_dir, "alice", secret).is_ok());

        let sess_dir = dir.join("sessions");
        let tok = create_session(&sess_dir, "alice", 1001, 1001).unwrap();
        assert!(verify_session(&sess_dir, &tok).unwrap().contains("username=alice"));
        destroy_session(&sess_dir, &tok).unwrap();
        assert!(verify_session(&sess_dir, &tok).is_none());

        let _ = fs::remove_dir_all(&dir);
    }
}
