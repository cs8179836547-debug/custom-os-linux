use std::fs;
use std::path::Path;

use crate::Capability;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioInfo {
    pub cards: Vec<String>,
    pub pipewire_available: bool,
    pub volume_pct: Option<u8>,
    pub muted: Option<bool>,
}

pub fn probe_audio() -> Capability<AudioInfo> {
    let cards = read_alsa_cards(Path::new("/proc/asound/cards"));
    let pw = Path::new("/run/user/1000/pipewire-0").exists()
        || Path::new("/run/pipewire/pipewire-0").exists();
    if cards.is_empty() && !pw {
        return Capability::Unavailable("No audio cards or PipeWire".into());
    }
    Capability::Available(AudioInfo {
        cards,
        pipewire_available: pw,
        volume_pct: None, // Never fabricate volume without live PipeWire/ALSA query
        muted: None,
    })
}

pub fn read_alsa_cards(path: &Path) -> Vec<String> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    if raw.contains("--- no soundcards ---") {
        return Vec::new();
    }
    raw.lines()
        .filter(|l| l.trim_start().chars().next().is_some_and(|c| c.is_ascii_digit()))
        .map(|l| l.trim().to_string())
        .collect()
}
