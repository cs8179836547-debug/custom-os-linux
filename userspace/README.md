# userspace/

Custom userspace utilities, PID 1 init, and shared system libraries implemented in safe, modular Rust:
- `xeno-core/`: Shared Rust library (`sysinfo`, `proc`, `mem`, `storage`, `devices`, `fs`, `net`, `config`, `log`, `security`)
- `custom-init/`: Rust PID 1 `/init`
- `xenoctl/`: Unified Rust CLI, interactive shell, and 11 multicall utilities (`xeno-sysinfo`, `xeno-ps`, `xeno-mem`, `xeno-df`, `xeno-log`, `xeno-cfg`, `xeno-hw`, `xeno-fs`, `xeno-net`, `xeno-mon`, `xeno-svc`)
- `xeno-desktop/`: Pure-Rust DRM/KMS + `evdev` desktop environment (window manager, launcher, dock, notification center, file manager, system monitor, system settings, security center, console)
