use std::collections::BTreeMap;

use lp_editor::protocol::Purpose;
use serde::Deserialize;

use crate::Error;

fn fully_wet() -> f32 {
    1.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub name: String,
    pub module: String,
    pub version: u16,
    pub purpose: Option<Purpose>,
    #[serde(default)]
    pub about: String,
    #[serde(default = "fully_wet")]
    pub wet: f32,
    #[serde(default)]
    pub source: BTreeMap<String, f32>,
    #[serde(default)]
    pub shell: BTreeMap<String, f32>,
    #[serde(default)]
    pub slots: Vec<Slot>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    pub kind: SlotKind,
    pub target: SlotTarget,
    #[serde(default)]
    pub params: BTreeMap<String, f32>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum SlotKind {
    Lfo,
    Envelope,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotTarget {
    Source(String),
    Shell(String),
    Slot(u8, String),
}

pub fn read(text: &str) -> Result<Preset, Error> {
    let preset: Preset = serde_json::from_str(text)?;
    let descriptor = lp_engine::module(&preset.module)
        .ok_or_else(|| format!("{} is not compiled in", preset.module))?;
    if preset.version != descriptor.version {
        return Err(format!(
            "{} is written for version {} of {}, not {}",
            preset.name, preset.version, descriptor.id, descriptor.version
        )
        .into());
    }
    Ok(preset)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delay(extra: &str) -> String {
        format!(r#"{{"name": "Init", "module": "lp.delay"{extra}}}"#)
    }

    #[test]
    fn a_preset_is_read_only_when_every_field_is_known_and_its_version_is_current() {
        let current = lp_engine::module("lp.delay").map_or(0, |module| module.version);
        assert!(read(&delay(&format!(r#", "version": {current}"#))).is_ok());
        assert!(read(&delay(&format!(r#", "version": {}"#, current + 1))).is_err());
        assert!(read(&delay(&format!(r#", "version": {current}, "colour": 1"#))).is_err());
        assert!(read(&delay("")).is_err(), "a preset states its version");
    }
}
