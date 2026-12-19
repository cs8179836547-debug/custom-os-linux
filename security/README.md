# security/

Security architecture implemented in `security/xeno-sec/` and `userspace/xeno-core/src/security.rs`:
- `xeno-sec/`: Authentication (`libxcrypt` `yescrypt $y$`, account lockout, `/dev/urandom` sessions), user/group management, process isolation (`PR_SET_NO_NEW_PRIVS`, `setrlimit`, `unshare`, UID/GID drop), `fs-audit`, `fw` (`xeno.nft` policy + socket monitoring), `kernel-audit`, and `xeno-secmon` daemon.
- Non-root service account `xenosvc` (`1000:1000`) for `xeno-logd`, `xeno-monitord`, and `xeno-secmon`.
- Strict permissions: `/etc/xeno` (`0750`), `xeno.conf`/`*.conf`/`xeno.nft` (`0640`), `shadow.db` (`0600`), `/run/xeno/sessions` (`0700`), `/tmp` (`1777`).
