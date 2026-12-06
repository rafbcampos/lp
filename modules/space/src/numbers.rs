#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "every value truncated here is a delay length or offset, positive and far below usize::MAX, as the C cast it ports"
)]
pub(crate) fn truncate(x: f64) -> usize {
    x as usize
}

pub(crate) fn widen(x: usize) -> f64 {
    f64::from(u32::try_from(x).unwrap_or(u32::MAX))
}

#[expect(clippy::cast_possible_truncation, reason = "audio leaves the wash as f32 samples")]
pub(crate) fn narrow(x: f64) -> f32 {
    x as f32
}
