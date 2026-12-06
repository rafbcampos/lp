use lp_model::ScaleId;

pub const BRIGHTEST_FIRST: [ScaleId; 9] = [
    ScaleId::Lydian,
    ScaleId::Major,
    ScaleId::MajorPentatonic,
    ScaleId::Mixolydian,
    ScaleId::Dorian,
    ScaleId::MinorPentatonic,
    ScaleId::HarmonicMinor,
    ScaleId::NaturalMinor,
    ScaleId::Phrygian,
];

#[must_use]
pub fn intervals(scale: ScaleId) -> &'static [u8] {
    match scale {
        ScaleId::Major => &[0, 2, 4, 5, 7, 9, 11],
        ScaleId::NaturalMinor => &[0, 2, 3, 5, 7, 8, 10],
        ScaleId::Dorian => &[0, 2, 3, 5, 7, 9, 10],
        ScaleId::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
        ScaleId::Lydian => &[0, 2, 4, 6, 7, 9, 11],
        ScaleId::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
        ScaleId::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
        ScaleId::MinorPentatonic => &[0, 3, 5, 7, 10],
        ScaleId::MajorPentatonic => &[0, 2, 4, 7, 9],
        ScaleId::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    }
}

#[must_use]
pub fn brightness(scale: ScaleId) -> Option<u8> {
    BRIGHTEST_FIRST.into_iter().rev().zip(0..).find_map(|(s, rank)| (s == scale).then_some(rank))
}

#[must_use]
pub fn brighter(scale: ScaleId) -> Option<ScaleId> {
    let rank = brightness(scale)?;
    BRIGHTEST_FIRST.into_iter().rev().find(|s| brightness(*s) > Some(rank))
}

#[must_use]
pub fn darker(scale: ScaleId) -> Option<ScaleId> {
    let rank = brightness(scale)?;
    BRIGHTEST_FIRST.into_iter().find(|s| brightness(*s) < Some(rank))
}

#[must_use]
pub fn harmony(scale: ScaleId) -> ScaleId {
    match scale {
        ScaleId::MinorPentatonic => ScaleId::NaturalMinor,
        ScaleId::MajorPentatonic | ScaleId::Chromatic => ScaleId::Major,
        seven_notes => seven_notes,
    }
}

#[must_use]
pub fn is_minor(scale: ScaleId) -> bool {
    intervals(harmony(scale)).contains(&3)
}
