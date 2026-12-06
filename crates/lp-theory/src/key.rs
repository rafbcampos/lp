use lp_model::{Key, PitchClass};

use crate::{raised, scale};

#[must_use]
pub fn contains(key: Key, pitch: u8) -> bool {
    contains_class(key, PitchClass::of(pitch))
}

#[must_use]
pub fn contains_class(key: Key, class: PitchClass) -> bool {
    scale::intervals(key.scale).contains(&class.above(key.tonic))
}

#[must_use]
pub fn pitch_classes(key: Key) -> Vec<PitchClass> {
    scale::intervals(key.scale).iter().map(|i| raised(key.tonic, *i)).collect()
}

#[must_use]
pub fn harmony(key: Key) -> Key {
    Key { scale: scale::harmony(key.scale), ..key }
}

#[must_use]
pub fn is_minor(key: Key) -> bool {
    scale::is_minor(key.scale)
}
