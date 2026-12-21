use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    Keyboard,
    Mouse,
    Touchpad,
    Touchscreen,
    Tablet,
    PowerButton,
    Other,
}

impl InputKind {
    pub fn label(self) -> &'static str {
        match self {
            InputKind::Keyboard => "Keyboard",
            InputKind::Mouse => "Mouse",
            InputKind::Touchpad => "Touchpad",
            InputKind::Touchscreen => "Touchscreen",
            InputKind::Tablet => "Tablet",
            InputKind::PowerButton => "Power Button",
            InputKind::Other => "Input",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputDeviceInfo {
    pub id: String,
    pub name: String,
    pub kind: InputKind,
}

pub fn classify_input_name(name: &str) -> InputKind {
    let low = name.to_lowercase();
    if low.contains("power button") || low.contains("sleep button") {
        InputKind::PowerButton
    } else if low.contains("touchscreen") || low.contains("touch screen") {
        InputKind::Touchscreen
    } else if low.contains("touchpad") || low.contains("synaptics") || low.contains("elan") {
        InputKind::Touchpad
    } else if low.contains("tablet") {
        InputKind::Tablet
    } else if low.contains("keyboard") || low.contains("kbd") {
        InputKind::Keyboard
    } else if low.contains("mouse") || low.contains("pointer") {
        InputKind::Mouse
    } else {
        InputKind::Other
    }
}

pub fn probe_inputs() -> Vec<InputDeviceInfo> {
    let mut out = Vec::new();
    let base = Path::new("/sys/class/input");
    let Ok(rd) = fs::read_dir(base) else {
        return out;
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let id = entry.file_name().to_string_lossy().into_owned();
        if !id.starts_with("input") {
            continue;
        }
        let name = fs::read_to_string(entry.path().join("name"))
            .unwrap_or_default()
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }
        out.push(InputDeviceInfo {
            id,
            kind: classify_input_name(&name),
            name,
        });
    }
    out
}
