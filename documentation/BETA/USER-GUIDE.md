# Xeno OS 1.5.0-beta.1 — User Guide

> **Beta Notice:** `Xeno OS 1.5.0-beta.1` is **BETA software — not stable**. Test only inside virtual machines (QEMU) or on dedicated disposable hardware with full backups.

## 1. Verifying the Download
Before booting or flashing the ISO, verify its SHA-256 checksum:
```bash
cd releases/beta/v1.5.0-beta.1
sha256sum -c SHA256SUMS
```

## 2. Booting & Installation
1. **QEMU (Recommended for Beta Evaluation):**
   ```bash
   qemu-system-x86_64 -enable-kvm -m 2048 -smp 2 \
     -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
     -drive if=pflash,format=raw,file=/tmp/xeno_vars.fd \
     -vga none -device virtio-gpu-pci \
     -device qemu-xhci -device usb-kbd -device usb-tablet \
     -drive file=releases/beta/v1.5.0-beta.1/xeno-os-1.5.0-beta.1-x86_64.iso,media=cdrom,readonly=on,if=ide \
     -boot d -nic none
   ```
2. **GRUB Boot Menu:**
   - **Xeno OS 1.5.0-beta.1 (BETA - Not Stable)** — animated `乂` splash → graphical desktop.
   - **Xeno OS 1.5.0-beta.1 (Beta Verification Suite)** — automated self-test over serial console.
   - **XENO Recovery Environment** — single-user diagnostics and recovery shell.
3. **Graphical Installer (`I`):**
   - Walks through 11 steps: Welcome → Language → Keyboard → Network → Requirements → Disk Selection → Partitioning → User Setup → Progress → Done → Restart.
   - Never formats a disk automatically; requires explicit confirmation (`ERASE-<disk>`) and blocks the disk hosting `/`, `/etc`, `/usr`, `/var`, `/boot`, `/boot/efi`, or `/home*`.

## 3. Desktop Navigation & Keyboard Shortcuts
| Key | Action |
| --- | --- |
| `Super` / `Space` | Open Application Launcher |
| `S` / `D` | Open Settings (Personalization) / Compatibility tab |
| `Tab` / `Up` / `Down` | Navigate the 13-category Settings rail |
| `T` / `W` | Cycle Theme (`Hyper Charcoal`, `Hyper Light`, `High Contrast`, etc.) / Wallpaper |
| `F` / `M` / `C` / `B` | Open Files / System Monitor / Console / Network Status |
| `A` / `X` | Open XENO App Center / Security & Privacy Center |
| `I` / `R` | Open XENO Installer / XENO Recovery |
| `Q` / `L` / `P` | Toggle Quick Settings / Lock Screen / Session Power Modal |
| `1`–`4` | Switch Workspaces 1–4 |
| `Left` / `Right` / `Enter` | Scrub dock magnification & launch focused app |
| `Esc` | Dismiss active modal, drawer, or launcher |

## 4. Wi-Fi, Bluetooth & Audio
- Hardware status is read honestly from Linux sysfs (`/sys/class/net`, `/sys/class/bluetooth`, `/proc/asound`).
- Inside QEMU (`-nic none`), Wi-Fi, Bluetooth, and Audio display `No adapter` / `No device` instead of simulated toggles.
- `NetworkManager`, `BlueZ`, and `PipeWire` daemons are not bundled in the minimal static-pie initramfs.

## 5. Application Management (`xeno-pkg` & App Center)
- Open **XENO App Center** (`A`) or run:
  ```sh
  xeno-pkg list
  xeno-pkg verify xeno-calc
  xeno-pkg install xeno-calc
  xeno-pkg update xeno-notes
  xeno-pkg rollback xeno-notes
  xeno-pkg remove xeno-calc
  ```
- Every package is checked against `/etc/xeno/trusted-repo.sha256` before installation; untrusted install scripts are blocked automatically.

## 6. Reporting Bugs Safely
Run the privacy-redacting bug reporter inside Xeno OS or on your host:
```sh
xeno-bugreport diagnose --include-logs --out /tmp/xeno-diag.txt
xeno-bugreport create --title "Short summary" --severity Medium \
  --description "What happened" --steps "1. ..." \
  --expected "..." --actual "..." --with-diagnostics --out /tmp/bug.md
```
Always review `/tmp/xeno-diag.txt` and `/tmp/bug.md` before sharing. Passwords, `shadow.db`, `/home` files, and private keys are never collected.

## 7. Recovery Options
- Select **XENO Recovery Environment** from GRUB, or press **`R`** inside the desktop.
- Read-only diagnostics and safe repair plans:
  ```sh
  xeno-installer verify-media
  xeno-installer recovery diagnostics --root /mnt
  xeno-installer recovery repair-plan
  xeno-installer recovery restore-config --root /mnt --confirm
  ```
