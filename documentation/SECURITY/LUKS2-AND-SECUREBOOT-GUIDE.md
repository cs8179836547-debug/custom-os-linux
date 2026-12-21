# XENO OS — LUKS2 Full-Disk Encryption & Secure Boot Guide

**Status (Phase 10):** Documentation & readiness audit. Neither `cryptsetup` nor kernel `CONFIG_DM_CRYPT` / `CONFIG_CRYPTO_XTS` is enabled inside the current `static-pie` QEMU initramfs. Do **not** alter host Ubuntu disk partitions or UEFI keys.

---

## 1. Kernel Requirements for LUKS2 Full-Disk Encryption
Enable these options in a future custom kernel build before attempting encrypted rootfs boot:
- `CONFIG_DM_CRYPT=y`
- `CONFIG_CRYPTO_AES_NI_INTEL=y`
- `CONFIG_CRYPTO_XTS=y`
- `CONFIG_CRYPTO_SHA256=y`
- `CONFIG_KEY_DH_OPERATIONS=y`
- Userspace tool: `cryptsetup` (`luksFormat --type luks2 --pbkdf argon2id`).

## 2. Recommended Provisioning & Recovery Workflow (Target Disk Only)

```bash
# Format a dedicated target partition (NEVER the host OS disk!)
sudo cryptsetup luksFormat --type luks2 --pbkdf argon2id --cipher aes-xts-plain64 --key-size 512 /dev/sdX2

# Export an encrypted/offline LUKS2 header backup immediately
sudo cryptsetup luksHeaderBackup /dev/sdX2 --header-backup-file xeno-luks2-header.bak

# Verify header backup integrity
sudo cryptsetup luksDump xeno-luks2-header.bak

# Add a recovery passphrase or TPM2 enrollment
sudo cryptsetup luksAddKey /dev/sdX2
```

## 3. Secure Boot Signing Readiness
Host tools detected during Phase 10 inspection: `/usr/bin/sbsign`, `/usr/bin/sbverify`, `/usr/bin/openssl`.
Recommended kernel/bootloader additions:
- Enable `CONFIG_MODULE_SIG=y` and `CONFIG_SECURITY_LOCKDOWN_LSM=y`.
- Sign `vmlinuz-xeno` and GRUB EFI binary with a local Machine Owner Key (MOK):

```bash
sbsign --key MOK.key --cert MOK.crt --output vmlinuz-xeno.signed vmlinuz-xeno
sbverify --cert MOK.crt vmlinuz-xeno.signed
```

## 4. Backup & Password Reset Guidance
- Store LUKS2 header backups offline in two separate secure locations.
- Keep `shadow.db` mode `0600` (`root:root`). Local root password reset uses `xeno-sec auth reset-password <user>` (audits `password_reset` to `/var/log/xeno/security.log`).
- Preserve the GRUB **Diagnostic / Recovery Mode** entry for emergency recovery.
