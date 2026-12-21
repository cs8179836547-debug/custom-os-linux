use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct ThermalReading {
    pub label: String,
    pub temp_c: f32,
}

#[derive(Debug, Clone, Default)]
pub struct SensorsInfo {
    pub thermals: Vec<ThermalReading>,
}

pub fn probe_sensors() -> SensorsInfo {
    let mut thermals = Vec::new();
    read_thermal_zones(Path::new("/sys/class/thermal"), &mut thermals);
    if thermals.is_empty() {
        read_hwmon_temps(Path::new("/sys/class/hwmon"), &mut thermals);
    }
    SensorsInfo { thermals }
}

pub fn read_thermal_zones(base: &Path, out: &mut Vec<ThermalReading>) {
    let Ok(rd) = fs::read_dir(base) else {
        return;
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("thermal_zone") {
            continue;
        }
        let p = entry.path();
        let Ok(raw_temp) = fs::read_to_string(p.join("temp")) else {
            continue;
        };
        let Ok(milli_c) = raw_temp.trim().parse::<i64>() else {
            continue;
        };
        if !(-40_000..=150_000).contains(&milli_c) {
            continue;
        }
        let label = fs::read_to_string(p.join("type"))
            .unwrap_or_else(|_| name.clone())
            .trim()
            .to_string();
        out.push(ThermalReading {
            label,
            temp_c: milli_c as f32 / 1000.0,
        });
    }
}

pub fn read_hwmon_temps(base: &Path, out: &mut Vec<ThermalReading>) {
    let Ok(rd) = fs::read_dir(base) else {
        return;
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let p = entry.path();
        let chip = fs::read_to_string(p.join("name"))
            .unwrap_or_else(|_| "hwmon".into())
            .trim()
            .to_string();
        if let Ok(raw) = fs::read_to_string(p.join("temp1_input"))
            && let Ok(milli_c) = raw.trim().parse::<i64>()
            && (-40_000..=150_000).contains(&milli_c)
        {
            out.push(ThermalReading {
                label: chip,
                temp_c: milli_c as f32 / 1000.0,
            });
        }
    }
}
