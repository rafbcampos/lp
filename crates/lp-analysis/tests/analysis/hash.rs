use lp_analysis::hash;

use crate::common::{mono, stereo};

#[test]
fn the_hash_of_known_audio_never_changes() {
    let cases = [
        (mono(&[]), "48fc721fbbc172e0925fa27af1671de225ba927134802998b10a1568a188652b"),
        (
            mono(&[0.0, 0.5, -0.5, 1.0]),
            "987497dc793c6e8f741794dc1c019fb78aa53ae6056cfd68e535259ecb47c287",
        ),
        (
            stereo(&[0.0, 0.5, -0.5, 1.0]),
            "d036402cc8a9e6561fd9771bba77580e76b0661be3910d9af101cfe5f6d2dcfb",
        ),
    ];
    for (audio, expected) in cases {
        assert_eq!(hash(&audio), expected);
    }
}

#[test]
fn the_hash_is_blake3_of_the_channel_count_then_the_little_endian_samples() {
    let mut bytes = vec![2];
    bytes.extend(0.25_f32.to_le_bytes());
    bytes.extend((-0.75_f32).to_le_bytes());
    assert_eq!(hash(&stereo(&[0.25, -0.75])), blake3::hash(&bytes).to_hex().to_string());
}

#[test]
fn any_changed_sample_changes_the_hash() {
    assert_ne!(hash(&mono(&[0.0, 0.5])), hash(&mono(&[0.0, 0.5 + f32::EPSILON])));
    assert_ne!(hash(&mono(&[0.0])), hash(&mono(&[-0.0])));
}
