use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbDeviceInfo {
    pub bus_id: String,
    pub vendor_id: String,
    pub product_id: String,
    pub name: String,
}

pub fn probe_usb() -> Vec<UsbDeviceInfo> {
    let mut out = Vec::new();
    let base = Path::new("/sys/bus/usb/devices");
    let Ok(rd) = fs::read_dir(base) else {
        return out;
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let bus_id = entry.file_name().to_string_lossy().into_owned();
        if bus_id.contains(':') {
            continue; // skip USB interface sub-entries
        }
        let p = entry.path();
        let Ok(vendor_id) = fs::read_to_string(p.join("idVendor")) else {
            continue;
        };
        let Ok(product_id) = fs::read_to_string(p.join("idProduct")) else {
            continue;
        };
        let product = fs::read_to_string(p.join("product"))
            .unwrap_or_else(|_| "USB Device".into())
            .trim()
            .to_string();
        out.push(UsbDeviceInfo {
            bus_id,
            vendor_id: vendor_id.trim().to_string(),
            product_id: product_id.trim().to_string(),
            name: product,
        });
    }
    out
}
