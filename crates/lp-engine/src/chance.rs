const ONE_TO_TWO_EXPONENT: u32 = 0x3F80_0000;

pub(crate) fn mix(seed: u32, with: u32) -> u32 {
    let mut hash = seed ^ with.wrapping_mul(0x9E37_79B9).rotate_left(15);
    hash = (hash ^ (hash >> 16)).wrapping_mul(0x85EB_CA6B);
    hash = (hash ^ (hash >> 13)).wrapping_mul(0xC2B2_AE35);
    hash ^ (hash >> 16)
}

pub(crate) const PLAYS: u32 = 1;
pub(crate) const NOTE: u32 = 2;
pub(crate) const LOCK: u32 = 3;
pub(crate) const ARP: u32 = 0x4000;

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "both halves of the position are mixed in, so nothing is lost"
)]
pub(crate) fn of_step(seed: u32, track: u8, lane: u8, ticks_since_start: i64) -> u32 {
    let place = mix(mix(seed, u32::from(track)), u32::from(lane));
    mix(mix(place, ticks_since_start as u32), (ticks_since_start >> 32) as u32)
}

pub(crate) fn unit(hash: u32) -> f32 {
    f32::from_bits(ONE_TO_TWO_EXPONENT | (hash >> 9)) - 1.0
}

pub(crate) fn bipolar(hash: u32) -> f32 {
    2.0 * unit(hash) - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_cover_their_range_evenly() {
        let draws: alloc::vec::Vec<f32> = (0..10_000).map(|draw| unit(mix(77, draw))).collect();
        assert!(draws.iter().all(|draw| (0.0..1.0).contains(draw)));
        for tenth in 0..10_u8 {
            let low = f32::from(tenth) / 10.0;
            let inside = draws.iter().filter(|draw| (low..low + 0.1).contains(*draw)).count();
            assert!((850..1_150).contains(&inside), "{tenth}: {inside}");
        }
    }

    #[test]
    fn a_draw_depends_on_both_of_its_inputs_and_nothing_else() {
        assert_eq!(mix(3, 4), mix(3, 4));
        assert_ne!(mix(3, 4), mix(4, 3));
        assert_ne!(mix(3, 4), mix(3, 5));
        assert_ne!(mix(0, 0), mix(0, 1));
    }
}
