#!/usr/bin/env python3
"""QEMU test harness for Custom-Linux-OS verification suites."""

import argparse
import os
import pty
import select
import socket
import subprocess
import sys
import time

ROOT = "/home/chandu/os/Custom-Linux-OS"
LOG_DIR = os.path.join(ROOT, "tests/logs")
ORIG_ISO = os.path.join(ROOT, "custom-linux-os.iso")
BB_ISO = os.path.join(ROOT, "build/test-busybox-os.iso")
RUST_ISO = os.path.join(ROOT, "build/test-rust-init-os.iso")
DISK_IMG = os.path.join(ROOT, "build/test-disk.img")


def kvm_args() -> list[str]:
    if os.access("/dev/kvm", os.R_OK | os.W_OK):
        return ["-enable-kvm"]
    return []


def mon_cmd(sock_path: str, cmd: str) -> None:
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(5)
        s.connect(sock_path)
        try:
            s.recv(4096)
        except OSError:
            pass
        s.sendall((cmd + "\n").encode())
        time.sleep(0.15)


def run_serial_capture(iso: str, log_file: str, menu_index: int = 0,
                       extra_args: list[str] | None = None,
                       stop_marker: str | None = None,
                       timeout_s: float = 30.0) -> tuple[int, str]:
    os.makedirs(LOG_DIR, exist_ok=True)
    sock_path = f"/tmp/vm_run_{os.getpid()}.sock"
    for p in (log_file, sock_path):
        if os.path.exists(p):
            os.remove(p)

    cmd = [
        "qemu-system-x86_64",
        *kvm_args(),
        "-m", "4096",
        "-smp", "2",
        "-cdrom", iso,
        "-boot", "d",
        "-serial", f"file:{log_file}",
        "-no-reboot",
        "-no-shutdown",
        "-display", "none",
        "-monitor", f"unix:{sock_path},server,nowait",
    ]
    if extra_args:
        cmd.extend(extra_args)

    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    start = time.monotonic()
    try:
        for _ in range(40):
            if os.path.exists(sock_path):
                break
            time.sleep(0.1)
        if menu_index > 0:
            time.sleep(0.7)
            for _ in range(menu_index):
                mon_cmd(sock_path, "sendkey down")
            mon_cmd(sock_path, "sendkey ret")

        while time.monotonic() - start < timeout_s:
            if proc.poll() is not None:
                break
            if stop_marker and os.path.exists(log_file):
                with open(log_file, "r", errors="replace") as f:
                    if stop_marker in f.read():
                        time.sleep(0.4)
                        break
            time.sleep(0.25)

        if proc.poll() is None:
            try:
                mon_cmd(sock_path, "quit")
            except OSError:
                proc.terminate()
            proc.wait(timeout=10)
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        if os.path.exists(sock_path):
            os.remove(sock_path)

    content = ""
    if os.path.exists(log_file):
        with open(log_file, "r", errors="replace") as f:
            content = f.read().replace("\r\n", "\n").replace("\r", "")
        with open(log_file, "w") as f:
            f.write(content)
    return proc.returncode or 0, content


def run_interactive_shell_test(log_file: str, timeout_s: float = 25.0) -> tuple[int, str]:
    os.makedirs(LOG_DIR, exist_ok=True)
    master_fd, slave_fd = pty.openpty()
    cmd = [
        "qemu-system-x86_64",
        *kvm_args(),
        "-m", "2048",
        "-smp", "2",
        "-cdrom", RUST_ISO,
        "-boot", "d",
        "-serial", "stdio",
        "-no-reboot",
        "-display", "none",
    ]
    proc = subprocess.Popen(
        cmd,
        stdin=slave_fd,
        stdout=slave_fd,
        stderr=slave_fd,
        close_fds=True,
    )
    os.close(slave_fd)

    buf = bytearray()
    sent_probe = False
    sent_term = False
    start = time.monotonic()

    try:
        while time.monotonic() - start < timeout_s:
            r, _, _ = select.select([master_fd], [], [], 0.25)
            if master_fd in r:
                try:
                    chunk = os.read(master_fd, 4096)
                except OSError:
                    break
                if not chunk:
                    break
                buf.extend(chunk)
                text = buf.decode(errors="replace")
                if not sent_probe and "[custom-init] launching interactive /bin/sh" in text:
                    time.sleep(0.5)
                    os.write(
                        master_fd,
                        b"echo SHELL_PID=$$; echo PID1_COMM=$(cat /proc/1/comm); echo KERNEL_REL=$(uname -r); echo INTERACTIVE_SHELL_OK\n",
                    )
                    sent_probe = True
                elif sent_probe and not sent_term and "INTERACTIVE_SHELL_OK" in text and "PID1_COMM=init" in text:
                    time.sleep(0.2)
                    os.write(master_fd, b"kill -TERM 1\n")
                    sent_term = True
            if proc.poll() is not None:
                break
    finally:
        os.close(master_fd)
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=5)

    text = buf.decode(errors="replace").replace("\r\n", "\n").replace("\r", "")
    with open(log_file, "w") as f:
        f.write(text)
    return proc.returncode or 0, text


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "mode",
        choices=["baseline", "busybox", "rust-interactive", "rust-suite", "all"],
    )
    args = parser.parse_args()

    if args.mode in ("baseline", "all"):
        rc, txt = run_serial_capture(
            ORIG_ISO,
            os.path.join(LOG_DIR, "baseline_boot.log"),
            menu_index=1,
            stop_marker="end Kernel panic",
            timeout_s=20.0,
        )
        print(f"[baseline] exit={rc} lines={len(txt.splitlines())} panic={'Unable to mount root fs' in txt}")

    if args.mode in ("busybox", "all"):
        rc, txt = run_serial_capture(
            BB_ISO,
            os.path.join(LOG_DIR, "busybox_boot.log"),
            menu_index=0,
            stop_marker="System halted",
            timeout_s=25.0,
        )
        print(f"[busybox] exit={rc} lines={len(txt.splitlines())} autotest_pass={'BUSYBOX_AUTOTEST_PASS' in txt}")

    if args.mode in ("rust-interactive", "all"):
        rc, txt = run_interactive_shell_test(
            os.path.join(LOG_DIR, "rust_interactive.log"),
            timeout_s=25.0,
        )
        ok = (
            "INTERACTIVE_SHELL_OK" in txt
            and "PID1_COMM=init" in txt
            and "[custom-init] Custom Linux OS Rust init starting (pid=1)" in txt
            and "shutting down cleanly" in txt
        )
        print(f"[rust-interactive] exit={rc} ok={ok}")

    if args.mode in ("rust-suite", "all"):
        extra = [
            "-drive", f"file={DISK_IMG},if=virtio,format=raw",
            "-netdev", "user,id=net0",
            "-device", "virtio-net-pci,netdev=net0",
        ]
        rc, txt = run_serial_capture(
            RUST_ISO,
            os.path.join(LOG_DIR, "in_vm_suite.log"),
            menu_index=1,
            extra_args=extra,
            stop_marker="reboot: Power down",
            timeout_s=45.0,
        )
        print(f"[rust-suite] exit={rc} lines={len(txt.splitlines())} suite_end={'IN_VM_SUITE_END' in txt}")

    return 0


if __name__ == "__main__":
    sys.exit(main())
