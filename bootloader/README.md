# bootloader/

GRUB bootloader configurations (`grub.cfg`) and ISO boot layout assets for Custom-Linux-OS.

- **Staging Layout:** `boot-image/boot/grub/grub.cfg` (kernel binary `boot-image/boot/vmlinuz-custom` is ignored by `.gitignore`)
- **Generated ISO:** `../custom-linux-os.iso` (`28M`, generated via `grub-mkrescue`, ignored by `.gitignore`)
- **Note:** Never modifies the host Ubuntu bootloader or `/boot`.
