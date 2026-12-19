#!/usr/bin/env python3
"""QEMU integration runner for Xeno OS Phase 4."""

import os
import pty
import select
import socket
import subprocess
import sys
import time
from PIL import Image

ROOT = "/home/chandu/os/Custom-Linux-OS"
ISO = os.path.join(ROOT, "xeno-os-phase4.iso")
DISK = os.path.join(ROOT, "build/test-disk.img")
LOG_DIR = os.path.join(ROOT, "tests/logs")
SHOT_DIR = os.path.join(ROOT, "documentation/screenshots")
ART_DIR = "/home/chandu/.gemini/antigravity/brain/1e9732a2-a89e-4794-b35b-dd8672a14e95"


def kvm_args() -> list[str]:
    return ["-enable-kvm"] if os.access("/dev/kvm", os.R_OK | os.W_OK) else []


def mon_cmd(sock_path: str, cmd: str) -> None:
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(5)
        s.connect(sock_path)
        try:
            s.recv(4096)
        except OSError:
            pass
        s.sendall((cmd + "\n").encode())
        time.sleep(0.2)


def run_interactive_phase4() -> int:
    os.makedirs(LOG_DIR, exist_ok=True)
    os.makedirs(SHOT_DIR, exist_ok=True)
    sock = "/tmp/xeno_p4_int.sock"
    ppm = "/tmp/xeno_p4_int.ppm"
    for p in (sock, ppm):
        if os.path.exists(p):
            os.remove(p)

    master_fd, slave_fd = pty.openpty()
    cmd = [
        "qemu-system-x86_64",
        *kvm_args(),
        "-m", "4096",
        "-smp", "2",
        "-cdrom", ISO,
        "-boot", "d",
        "-drive", f"file={DISK},if=virtio,format=raw",
        "-netdev", "user,id=net0",
        "-device", "virtio-net-pci,netdev=net0",
        "-device", "qemu-xhci",
        "-device", "usb-kbd",
        "-serial", "stdio",
        "-no-reboot",
        "-display", "none",
        "-monitor", f"unix:{sock},server,nowait",
    ]
    proc = subprocess.Popen(cmd, stdin=slave_fd, stdout=slave_fd, stderr=slave_fd, close_fds=True)
    os.close(slave_fd)

    buf = bytearray()
    sent = False
    captured = False
    start = time.monotonic()

    try:
        while time.monotonic() - start < 40.0:
            r, _, _ = select.select([master_fd], [], [], 0.25)
            if master_fd in r:
                try:
                    chunk = os.read(master_fd, 4096)
                except OSError:
                    break
                if not chunk:
                    break
                buf.extend(chunk)
                txt = buf.decode(errors="replace")
                if not sent and "[custom-init] launching interactive /bin/sh" in txt:
                    time.sleep(0.5)
                    probe = (
                        "{ printf '\\033[2J\\033[H'; "
                        "/usr/bin/xeno-mon; "
                        "echo '--- Managed Services ---'; "
                        "/usr/bin/xeno-svc status; "
                        "echo 'P4_INTERACTIVE_OK'; } | tee /dev/tty0\n"
                    )
                    os.write(master_fd, probe.encode())
                    sent = True
                elif sent and not captured and "P4_INTERACTIVE_OK" in txt:
                    time.sleep(0.4)
                    if os.path.exists(sock):
                        mon_cmd(sock, f"screendump {ppm}")
                        if os.path.exists(ppm):
                            img = Image.open(ppm)
                            img.save(os.path.join(SHOT_DIR, "xeno_phase4_monitor.png"))
                            img.save(os.path.join(ART_DIR, "xeno_phase4_monitor.png"))
                            os.remove(ppm)
                    captured = True
                    os.write(master_fd, b"kill -TERM 1\n")
            if proc.poll() is not None:
                break
    finally:
        os.close(master_fd)
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=5)
        if os.path.exists(sock):
            os.remove(sock)

    txt = buf.decode(errors="replace").replace("\r\n", "\n").replace("\r", "")
    with open(os.path.join(LOG_DIR, "xeno_phase4_interactive.log"), "w") as f:
        f.write(txt)
    ok = ("P4_INTERACTIVE_OK" in txt) and ("reboot: Power down" in txt)
    print(f"[phase4-interactive] exit={proc.returncode} ok={ok}")
    return 0 if ok else 1


def run_suite_phase4() -> int:
    os.makedirs(LOG_DIR, exist_ok=True)
    log_path = os.path.join(LOG_DIR, "xeno_phase4_suite.log")
    sock = "/tmp/xeno_p4_suite.sock"
    for p in (log_path, sock):
        if os.path.exists(p):
            os.remove(p)

    cmd = [
        "qemu-system-x86_64",
        *kvm_args(),
        "-m", "4096",
        "-smp", "2",
        "-cdrom", ISO,
        "-boot", "d",
        "-drive", f"file={DISK},if=virtio,format=raw",
        "-netdev", "user,id=net0",
        "-device", "virtio-net-pci,netdev=net0",
        "-device", "qemu-xhci",
        "-device", "usb-kbd",
        "-serial", f"file:{log_path}",
        "-no-reboot",
        "-display", "none",
        "-monitor", f"unix:{sock},server,nowait",
    ]
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    start = time.monotonic()
    try:
        for _ in range(40):
            if os.path.exists(sock):
                break
            time.sleep(0.1)
        time.sleep(1.0)
        mon_cmd(sock, "sendkey down")
        mon_cmd(sock, "sendkey ret")
        while time.monotonic() - start < 45.0:
            if proc.poll() is not None:
                break
            if os.path.exists(log_path):
                with open(log_path, "r", errors="replace") as f:
                    if "reboot: Power down" in f.read():
                        time.sleep(0.3)
                        break
            time.sleep(0.25)
        if proc.poll() is None:
            try:
                mon_cmd(sock, "quit")
            except OSError:
                proc.terminate()
            proc.wait(timeout=10)
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        if os.path.exists(sock):
            os.remove(sock)

    with open(log_path, "r", errors="replace") as f:
        txt = f.read().replace("\r\n", "\n").replace("\r", "")
    with open(log_path, "w") as f:
        f.write(txt)
    ok = ("XENO_PHASE4_SUITE_END" in txt) and ("reboot: Power down" in txt)
    print(f"[phase4-suite] exit={proc.returncode} lines={len(txt.splitlines())} ok={ok}")
    return 0 if ok else 1


if __name__ == "__main__":
    rc1 = run_interactive_phase4()
    rc2 = run_suite_phase4()
    sys.exit(0 if (rc1 == 0 and rc2 == 0) else 1)
