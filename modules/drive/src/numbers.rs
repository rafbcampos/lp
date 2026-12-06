#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the C (int) cast of a positive value well inside usize, as the code it ports"
)]
pub(crate) fn floor_index(x: f64) -> usize {
    x as usize
}

pub(crate) fn unit(x: usize) -> f64 {
    f64::from(u32::try_from(x).unwrap_or(u32::MAX))
}

#[expect(clippy::cast_possible_truncation, reason = "audio leaves the ports as f32 samples")]
pub(crate) fn narrow(x: f64) -> f32 {
    x as f32
}
