# XENO OS Application SDK Guide

**Version:** `0.9-phase9`  
**Package Manager:** `xeno-pkg` (`/usr/bin/xeno-pkg`)  
**System Bus IPC:** `xeno-sysbusd` (`/run/xeno/sysbus.sock`, 11 services)

---

## 1. Application Formats & Compatibility

| Format | Runtime Support | Notes |
| --- | --- | --- |
| `.xpkg` (native verified manifest + payload) | **Supported everywhere** (initramfs + host) | SHA-256 verified against `/etc/xeno/trusted-repo.sha256`, transactional staging + rollback |
| `.deb` (`dpkg` / `apt`) | Host Ubuntu / full dynamic builds only | Detected automatically via `xeno-pkg backends`; never overwritten or bypassed |
| Flatpak | Optional future runtime | Detected via `/usr/bin/flatpak` (not installed on current host/initramfs) |
| AppImage (Type-2 ELF) | Header validation built in (`\x7fELF` + `AI\x02`) | Requires `/dev/fuse` for execution |

---

## 2. Manifest Specification (`app.manifest`)

```ini
id=my-xeno-app
name=My Xeno App
version=1.0.0
category=Utilities
description=Short plain-text summary
publisher=Your Team
source=repo.xeno-os.local
format=xpkg
payload=my-xeno-app-1.0.0.xpkg
sha256=<64-hex-sha256>
size_kb=2
deps=xeno-core-libs
permissions=filesystem,notifications
exec=/usr/local/share/xeno-apps/my-xeno-app/app.txt
autostart=false
install_script=none
```

### Security Rules (Enforced by `xeno-pkg`)
- `id`: lowercase ASCII `[a-z0-9_-]`, max 48 chars.
- `payload`: relative path only (no leading `/`, no `..`, no shell metacharacters).
- `source`: must be listed in `ALLOWED_SOURCES` (`repo.xeno-os.local`, `local-bundle`).
- `install_script`: untrusted installation scripts are **blocked** and never executed automatically.
- `sha256`: must match `sha256sum` output AND `/etc/xeno/trusted-repo.sha256` (when present). Detached `.asc` signatures are verified with `gpg --verify` when `gpg` is installed.
- Sandboxing: When `bwrap` (bubblewrap) is installed, `xeno-pkg` runs apps with `--ro-bind /usr`, `--ro-bind /lib`, `--tmpfs /tmp`, `--unshare-pid`, and `--unshare-net` unless `network` permission is explicitly granted.

---

## 3. System Bus IPC API (`xeno-ipc`)

Connect to `/run/xeno/sysbus.sock` (Unix stream socket, mode `0660`).  
Wire format: `service|method|arg\n` → `OK|status|k=v;...\n` or `ERR|status|reason=...\n`.

Read-only `packages.status` and `packages.updates` are allowed for all local users.  
Mutating methods (`packages.install`, `packages.update`, `packages.remove`, `packages.rollback`) require `SO_PEERCRED` UID `0`/`1000` or GID `1000`.

---

## 4. Building & Debugging with the Starter Template

Copy [`tools/xeno-app-template/`](../../tools/xeno-app-template/) to start a new Rust utility:

```bash
cp -r tools/xeno-app-template my-app && cd my-app
cargo test && cargo build --release
sha256sum target/release/xeno-sample-app
```

Register your package into an isolated test root without touching host system directories:

```bash
xeno-pkg --root /tmp/xeno-dev-root install my-app
xeno-pkg --root /tmp/xeno-dev-root verify my-app
xeno-pkg --root /tmp/xeno-dev-root storage
xeno-pkg --root /tmp/xeno-dev-root history
```

---

## 5. XENO OS Design Guidelines
- Use minimal dark charcoal (`#121214` / `#181c24`), soft white (`#f4f4f5`), muted grey (`#9ca3af`), and subtle blue accents (`#3b82f6`).
- Avoid neon colours, flashing animations, or visual clutter.
- Handle missing hardware/daemons gracefully with explicit status messages — never fabricate status.
