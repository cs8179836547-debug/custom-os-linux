use std::env;
use xeno_hal::{Capability, HardwareSnapshot, compat, perf};

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--compat") {
        let r = compat::probe_compat();
        println!("COMPAT_CPU_VENDOR={} FLAGS={}", r.cpu_caps.vendor, r.cpu_caps.flags.join(","));
        println!("COMPAT_PCI_COUNT={} MISSING_DRIVERS={} FALLBACKS={}", r.pci_devices.len(), r.missing_driver_count(), r.fallback_count());
        for d in &r.pci_devices {
            println!(
                "  PCI {} [{}] {} {}:{} driver={} status={} note={}",
                d.slot,
                d.category,
                d.manufacturer,
                d.vendor_id,
                d.device_id,
                d.driver.as_deref().unwrap_or("none"),
                d.status.label(),
                d.recommendation
            );
        }
        println!("COMPAT_STORAGE_COUNT={}", r.block_devices.len());
        for b in &r.block_devices {
            println!("  BLK {} [{}] {} MiB removable={} model={}", b.name, b.kind, b.size_mib, b.removable, b.model);
        }
        println!("COMPAT_LID={}", r.laptop.lid_state.as_deref().unwrap_or("unavailable"));
        println!(
            "COMPAT_KBD_BACKLIGHT={}",
            match (&r.laptop.kbd_backlight_name, r.laptop.kbd_backlight_pct) {
                (Some(n), Some(p)) => format!("{n} ({p}%)"),
                (Some(n), None) => n.clone(),
                _ => "unavailable".into(),
            }
        );
        return;
    }
    if args.iter().any(|a| a == "--perf") {
        let p = perf::probe_perf();
        println!("PERF_CPU_DRIVER={}", p.cpu_driver.as_deref().unwrap_or("unavailable"));
        println!("PERF_CPU_GOVERNOR={}", p.cpu_governor.as_deref().unwrap_or("unavailable"));
        println!("PERF_CPU_MHZ={}/{}", p.cpu_cur_mhz.map(|v| v.to_string()).unwrap_or_else(|| "na".into()), p.cpu_max_mhz.map(|v| v.to_string()).unwrap_or_else(|| "na".into()));
        println!("PERF_EPP={} writable={}", p.epp_current.as_deref().unwrap_or("unavailable"), p.epp_writable);
        println!("PERF_GPU_BUSY_PCT={}", p.gpu_busy_pct.map(|v| v.to_string()).unwrap_or_else(|| "unavailable".into()));
        println!("PERF_SWAP_MIB={}/{} zram={}", p.swap_used_mib, p.swap_total_mib, p.zram_present);
        println!("PERF_MEM_PSI={}", p.mem_pressure.as_deref().unwrap_or("unavailable"));
        println!("PERF_DISK_IO=read_sectors:{} write_sectors:{}", p.disk_read_sectors, p.disk_write_sectors);
        if let Some(bt) = p.boot_uptime_secs {
            println!("PERF_BOOT_UPTIME_SECS={bt:.2}");
        }
        return;
    }
    let snap = HardwareSnapshot::probe_all();
    println!("=== XENO OS Hardware Abstraction Layer (xeno-hal) ===");
    println!(
        "HAL_CPU={} ({} cores)",
        snap.compute.cpu_model, snap.compute.cpu_cores
    );
    println!(
        "HAL_RAM={} / {} MiB ({:.1}%)",
        snap.compute.mem_used_mib, snap.compute.mem_total_mib, snap.compute.mem_used_pct
    );
    match &snap.battery {
        Capability::Available(b) => println!(
            "HAL_BATTERY=AVAILABLE {} {}% ({}, ac={})",
            b.name, b.capacity_pct, b.status, b.ac_online
        ),
        other => println!("HAL_BATTERY={}", other.status_label()),
    }
    println!(
        "HAL_SLEEP_STATES={}",
        if snap.sleep_states.is_empty() {
            "none".into()
        } else {
            snap.sleep_states.join(",")
        }
    );
    match &snap.backlight {
        Capability::Available(bl) => println!(
            "HAL_BACKLIGHT=AVAILABLE {} {}% (writable={})",
            bl.device, bl.percent, bl.writable
        ),
        other => println!("HAL_BACKLIGHT={}", other.status_label()),
    }
    println!("HAL_DRM_CONNECTORS={}", snap.display_modes.len());
    for c in &snap.display_modes {
        println!(
            "  DRM {} status={} modes={}",
            c.name,
            c.status,
            c.modes.join(",")
        );
    }
    match &snap.audio {
        Capability::Available(a) => println!(
            "HAL_AUDIO=AVAILABLE cards={} pipewire={}",
            a.cards.len(),
            a.pipewire_available
        ),
        other => println!("HAL_AUDIO={}", other.status_label()),
    }
    match &snap.wifi {
        Capability::Available(w) => println!(
            "HAL_WIFI=AVAILABLE {} ({}, nm={})",
            w.interface, w.operstate, w.nm_available
        ),
        other => println!("HAL_WIFI={}", other.status_label()),
    }
    match &snap.bluetooth {
        Capability::Available(b) => println!(
            "HAL_BLUETOOTH=AVAILABLE {:?} (bluez={})",
            b.controllers, b.bluez_available
        ),
        other => println!("HAL_BLUETOOTH={}", other.status_label()),
    }
    println!("HAL_INPUT_COUNT={}", snap.input_devices.len());
    for inp in &snap.input_devices {
        println!("  INPUT {} [{}] {}", inp.id, inp.kind.label(), inp.name);
    }
    println!("HAL_USB_COUNT={}", snap.usb_devices.len());
    for u in &snap.usb_devices {
        println!("  USB {} {}:{} {}", u.bus_id, u.vendor_id, u.product_id, u.name);
    }
    println!("HAL_THERMAL_COUNT={}", snap.sensors.thermals.len());
    for t in &snap.sensors.thermals {
        println!("  THERMAL {}={:.1}C", t.label, t.temp_c);
    }
    println!(
        "HAL_DAEMONS=active:{}/6 dbus={} nm={} bluez={} pipewire={} upower={} udev={}",
        snap.daemons.active_count(),
        snap.daemons.dbus_system,
        snap.daemons.network_manager,
        snap.daemons.bluez,
        snap.daemons.pipewire,
        snap.daemons.upower,
        snap.daemons.udevd
    );
}
