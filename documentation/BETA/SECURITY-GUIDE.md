# Xeno OS 1.5.0-beta.1 — Security Guide

## 1. User Accounts & Permissions
- `root` (`UID 0`): administrative tasks and recovery only.
- `xenosvc` (`UID/GID 1000`): non-root daemon account running `xeno-logd`, `xeno-monitord`, `xeno-secmon`, and `xeno-sysbusd`.
- `alice` (`UID/GID 1001`): example standard user account (`/home/alice`, mode `0700`).
- `/etc/xeno/shadow.db` is mode `0600` (`root:root`) and **empty** in release ISOs (zero default passwords or private keys shipped).
- Authentication uses **`libxcrypt` `yescrypt ($y$)`** with 3-attempt lockout and root-gated password reset (`xeno-sec auth reset-password`). *(Argon2id library is not installed in the build environment.)*

## 2. File Integrity & System Protection
- **SHA-256 FIM baseline:** `/var/lib/xeno-sec/fim-baseline.sha256` covers 7 critical files (`/etc/passwd`, `/etc/group`, `/etc/xeno/xeno.conf`, `/etc/xeno/firewall/xeno.nft`, `/etc/xeno/trusted-repo.sha256`, `/etc/dbus-1/system.d/org.xeno.SystemBus.conf`, `/usr/share/polkit-1/actions/org.xeno.desktop.policy`).
- **Media integrity:** `/etc/xeno/media.sha256` validates core live binaries (`init`, `xeno-desktop`, `xeno-installer`, `xeno-sysbusd`, `xeno-pkg`, `xeno-sec`).
- **Service isolation:** `xeno-sysbusd` listens on `/run/xeno/sysbus.sock` (`0660`) and gates privileged mutations with `SO_PEERCRED`.
- **Least-privilege sandbox:** `xeno-sec sandbox --uid 1001 --gid 1001 --nofile 64 -- <cmd>` applies UID/GID drop and `RLIMIT_NOFILE`.
- **Host-disk safety:** `xeno-installer` blocks planning or formatting against any disk hosting `/`, `/etc`, `/usr`, `/var`, `/boot`, `/boot/efi`, or `/home*`.

## 3. Encryption & Secure Boot Status
- Full-disk LUKS2 encryption and UEFI Secure Boot signing are documented in [`../SECURITY/LUKS2-AND-SECUREBOOT-GUIDE.md`](../SECURITY/LUKS2-AND-SECUREBOOT-GUIDE.md).
- `CONFIG_DM_CRYPT`, `CONFIG_CRYPTO_XTS`, `CONFIG_MODULE_SIG`, and host `cryptsetup` are **not yet enabled** in Beta 1; do not treat Beta 1 as providing active LUKS2 or Secure Boot enforcement.

## 4. Application Isolation & Security Updates
- `xeno-pkg` verifies every `.xpkg` payload against `/etc/xeno/trusted-repo.sha256`, blocks untrusted `install_script` entries, enforces reverse-dependency checks, and keeps rollback snapshots.
- Optional `bwrap` sandboxing and `gpg --verify` are supported on hosts providing those binaries; inside the static-pie initramfs they are absent (`bwrap=false`, `gpg=false`).

## 5. Diagnostic Privacy Guarantees
- `xeno-bugreport` **never** reads `/etc/shadow`, `/etc/xeno/shadow.db`, `~/.ssh`, `/home/*`, or key files.
- All outputs pass through `redact_sensitive()` (stripping `password=`, `pass_hash=`, `token=`, `secret=`, `api_key=`, `$y$`/`$6$`/`$argon2` hashes, and `BEGIN ... PRIVATE KEY` blocks) and display a mandatory **REVIEW BEFORE SHARING** banner.
- Beta build staging is audited automatically for accidental private keys or non-empty `shadow.db`.
