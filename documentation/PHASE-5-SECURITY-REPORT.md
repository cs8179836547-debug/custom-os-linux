# Xeno OS — Phase 5 Security Architecture & System Protection Report

**Date:** 2026-12-19  
**Project Directory:** `/home/chandu/os/Custom-Linux-OS`  
**Phase 5 ISO:** `/home/chandu/os/Custom-Linux-OS/xeno-os-phase5.iso`  
**Disclaimer:** This report documents implemented and tested engineering controls inside the Xeno OS prototype. **No formal security certification or external audit compliance is claimed.**

---

## 1. Security Architecture Overview

New workspace crate: **`security/xeno-sec`** (`target/release/xeno-sec`, `1.6M`, `x86-64` `static-pie linked`, stripped) integrated alongside `xeno-core`, `custom-init`, `xeno-svcd`, and `xenoctl`.

Modules in `security/xeno-sec/src/`:
- `auth.rs` — Password hashing (`libxcrypt` `yescrypt $y$`), constant-time verification, account status/lockout, session management
- `users.rs` — Standard user & group management (`/etc/passwd`, `/etc/group`)
- `sandbox.rs` — Process isolation (`PR_SET_NO_NEW_PRIVS`, `setrlimit`, `unshare` namespaces, UID/GID drop, ownership-checked termination)
- `fs_guard.rs` — Protected directory/config permission auditing and enforcement (`fs-audit`)
- `firewall.rs` — `nftables` policy loader/status, `/proc/net/tcp`/`udp` socket monitoring, DNS & kernel security auditing
- `monitor.rs` — `xeno-secmon` background security monitoring service

---

## 2. Authentication Implementation (`auth.rs`)

- **Cryptographic Library:** Links statically against system **`libxcrypt` (`libcrypt.a`)** via `crypt_gensalt_rn` and `crypt_rn` (`yescrypt` `$y$` prefix with 32 bytes of `/dev/urandom` entropy) — **zero custom cryptography**.
- **Password Storage:** Stored in `/etc/xeno/shadow.db` (`mode 0600`, `root:root`). Format: `username:hash:status:failed_attempts`. Verified **zero plaintext passwords** on disk and **zero credential leaks** in logs.
- **Buffer Hygiene:** Passphrase and `crypt_data` scratch buffers are wiped with volatile zero writes (`zeroize`).
- **Brute-Force Protection:** Auto-locks account (`status=locked`) after `3` consecutive failed attempts; verified even the correct password is rejected while locked until unlocked (`xeno-sec auth unlock`).
- **Sessions:** `128-bit` random hex tokens from `/dev/urandom`, stored in `/run/xeno/sessions/<token>.sess` (`0600`) inside `/run/xeno/sessions` (`0700`). Supports `login`, `verify-session`, and `logout`.

---

## 3. Permission Model & User/Group Management

| Account | UID:GID | Purpose |
| --- | --- | --- |
| `root` | `0:0` | PID 1 init, supervisor, shadow/session administration |
| `xenosvc` | `1000:1000` | Unprivileged service account for `xeno-logd`, `xeno-monitord`, and `xeno-secmon` |
| `alice` | `1001:1001` | Standard unprivileged user (`/home/alice`, `0700`) |

- All 3 managed background services run as **UID `1000` (`xenosvc`)**, verified live via `/proc/<pid>/status`.
- Verified `alice` (`uid=1001`) is denied access to `/etc/xeno/shadow.db` (`0600 root:root`), `/etc/xeno/xeno.conf` (`0640 root:xenosvc`), and terminating `root` processes.
- Dynamic user/group creation verified (`xeno-sec user add bob 1002 1002 /home/bob /bin/sh`).

---

## 4. Process Isolation (`sandbox.rs`)

- Enforces `PR_SET_NO_NEW_PRIVS` (`NoNewPrivs: 1`), `RLIMIT_CORE=0`, and configurable `RLIMIT_NOFILE`.
- Supports Linux namespace `unshare` (`--uts`, `--ipc`, `--net`) and UID/GID privilege drop via `setgid`/`setuid`.
- Ownership-verified termination (`xeno-sec sandbox kill`) rejects cross-user kills and `pid <= 1`.
- Verified live in QEMU: `SANDBOX_NONEWPRIVS=1`, `SANDBOX_UID=1001`, `SANDBOX_UTS_NS=PASS`, host hostname remained `xeno-os`.

---

## 5. Filesystem Protection (`fs_guard.rs`)

Verified live via `xeno-sec fs-audit`:
- `/etc/xeno` — `mode=0750` (`root:xenosvc`) **PASS**
- `/etc/xeno/xeno.conf` — `mode=0640` (`root:xenosvc`) **PASS**
- `/etc/xeno/shadow.db` — `mode=0600` (`root:root`) **PASS**
- `/etc/xeno/firewall/xeno.nft` — `mode=0640` (`root:xenosvc`) **PASS**
- `/run/xeno/sessions` — `mode=0700` (`root:root`) **PASS**
- `/tmp` — `mode=1777` (sticky bit) **PASS**
- Symlinks on protected paths are flagged as audit failures.

---

## 6. Network Security & Firewall (`configs/xeno/firewall/xeno.nft`)

- Staged declarative `nftables` policy (`input`/`forward` default `drop`, allow `lo`, `established,related`, rate-limited ICMP, `output accept`) at `/etc/xeno/firewall/xeno.nft` (`0640`).
- Zero unnecessary listening TCP/UDP services exposed inside Xeno OS (verified via `xeno-sec fw sockets`).
- **Status Note (`PARTIAL`):** Current `7.4.0-rc7` `x86_64_defconfig` kernel enables `CONFIG_NETFILTER=y`, `CONFIG_NETFILTER_XTABLES=y`, `CONFIG_IP_NF_IPTABLES=y`, and `CONFIG_IP6_NF_IPTABLES=y`, but does **not** yet enable `CONFIG_NF_TABLES=y`, and the `nft` userspace binary is not bundled in the initramfs. Recommended kernel fragment saved at `configs/xeno/kernel-security.fragment`.
- Host `nft -c -f` dry-run returned `Operation not permitted` on `flush ruleset` because unprivileged netlink requires `CAP_NET_ADMIN` (host firewall was never modified).

---

## 7. Security Monitoring Service (`xeno-secmon`)

- Runs under `xeno-svcd` as non-root `xenosvc` (`UID 1000`).
- Verified live `/run/xeno/secmon.status`:
  - `secmon_uid=1000`
  - `auth_failures=4` (detected all failed login attempts)
  - `failed_services=0`
  - `suspicious_tmp_exec=0`
  - `config_drift=2` (detected runtime `/etc/passwd` & `/etc/group` updates when `bob` was added)

---

## 8. Kernel Security Configuration Audit

### Enabled in Compiled `kernel/linux-kernel/.config`
- `CONFIG_SECURITY=y`, `CONFIG_SECURITY_SELINUX=y`
- `CONFIG_LSM="landlock,lockdown,yama,loadpin,safesetid,selinux,smack,tomoyo,apparmor,ipe,bpf"`
- `CONFIG_SECCOMP=y`, `CONFIG_RANDOMIZE_BASE=y` (`randomize_va_space=2` active at runtime)
- `CONFIG_STACKPROTECTOR=y`, `CONFIG_STACKPROTECTOR_STRONG=y`
- `CONFIG_STRICT_KERNEL_RWX=y`, `CONFIG_INIT_STACK_ALL_ZERO=y`
- `CONFIG_CGROUPS=y`, `CONFIG_NAMESPACES=y` (`UTS`, `IPC`, `PID`, `NET`)

### Optional Hardening Not Yet Enabled (Recorded in `configs/xeno/kernel-security.fragment`)
- `CONFIG_NF_TABLES=y`, `CONFIG_USER_NS=y`, `CONFIG_MODULE_SIG=y`, `CONFIG_SECURITY_APPARMOR=y`, `CONFIG_HARDENED_USERCOPY=y`, `CONFIG_INIT_ON_ALLOC_DEFAULT_ON=y`.
- Runtime sysctls currently at defaults inside guest (`kptr_restrict=0`, `dmesg_restrict=0`, `protected_hardlinks=0`, `protected_symlinks=0`) — ready to tighten in `/etc/init.d/rcS` in a hardening pass.

---

## 9. Security Test Results

- **Cargo Workspace Unit Tests (`cargo test --workspace`):** **25 passed, 0 failed** (`custom-init`: 6, `xeno-core`: 12, `xeno-sec`: 3, `xeno-svcd`: 2, `xenoctl`: 2).
- **Automated QEMU Security Suite ([xeno_phase5_security_tests.sh](file:///home/chandu/os/Custom-Linux-OS/tests/xeno_phase5_security_tests.sh)):**
  `PASS=25 | FAIL=0 | BLOCKED=0 | SKIPPED=0 | PARTIAL=1` (`exit code 0`, seccomp-hardened QEMU `-sandbox on,...`, `-nic none`, `readonly=on`)
- Full raw log: [xeno_phase5_security.log](file:///home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase5_security.log).

---

## 10. Known Limitations & Vulnerabilities to Address Next

1. **In-Guest Firewall Enforcement (`PARTIAL`):** `xeno.nft` policy is staged, but requires enabling `CONFIG_NF_TABLES=y` and bundling a static/packaged `nft` binary (or `iptables` static rules) for live packet filtering.
2. **Sysctl Hardening Defaults:** `kptr_restrict`, `dmesg_restrict`, `protected_hardlinks`, and `protected_symlinks` are still `0` inside the guest until explicitly set in `rcS` / `sysctl`.
3. **LSM Policy Loading:** `securityfs` (`/sys/kernel/security`) is not mounted in the initramfs yet, and no SELinux/AppArmor policy bundle is loaded.
4. **Ephemeral Rootfs:** `/etc/xeno/shadow.db` and `/var/log/xeno/*` reside in initramfs RAM unless persisted onto an encrypted/protected block disk.
5. **No `USER_NS` in Defconfig Kernel:** Unprivileged namespace isolation uses root-initiated `unshare` (`--uts`, `--ipc`, `--net`) followed by UID/GID drop until `CONFIG_USER_NS=y` is enabled.
