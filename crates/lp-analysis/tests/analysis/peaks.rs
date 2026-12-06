use lp_analysis::{PEAK_BUCKETS, Peak, peaks};

use crate::common::{mono, sine, stereo};

fn pairs(pairs: &[(i8, i8)]) -> Vec<Peak> {
    pairs.iter().map(|&(low, high)| Peak { low, high }).collect()
}

#[test]
fn each_bucket_holds_the_lowest_and_highest_value_of_its_span() {
    let cases = [
        ("one bucket", mono(&[0.0, 0.5, -0.25, 1.0]), 1, pairs(&[(-32, 127)])),
        ("two spans", mono(&[0.0, 0.5, -0.25, -1.0]), 2, pairs(&[(0, 64), (-127, -32)])),
        ("uneven spans", mono(&[0.1, 0.2, 0.3, 0.4, 0.5]), 2, pairs(&[(13, 25), (38, 64)])),
        ("a bucket per frame", mono(&[0.5, -0.5]), 8, pairs(&[(64, 64), (-64, -64)])),
        ("all channels", stereo(&[0.5, -1.0, 0.25, 0.75]), 1, pairs(&[(-127, 95)])),
        ("stereo frames", stereo(&[0.5, -1.0, 0.25, 0.75]), 2, pairs(&[(-127, 64), (32, 95)])),
        ("clamped", mono(&[4.0, -4.0]), 1, pairs(&[(-127, 127)])),
        ("no audio", mono(&[]), 4, pairs(&[])),
        ("no buckets", mono(&[0.5]), 0, pairs(&[])),
    ];
    for (name, audio, buckets, expected) in cases {
        assert_eq!(peaks(&audio, buckets).pairs(), expected, "{name}");
    }
}

#[test]
fn a_long_sample_fills_every_bucket_of_the_overview() {
    let overview = peaks(&mono(&sine(48_000, 100.0, 100_001, 1.0)), PEAK_BUCKETS);
    assert_eq!(overview.pairs().len(), 2048);
    assert!(overview.pairs().iter().all(|peak| peak.low <= peak.high));
    assert_eq!(overview.pairs().iter().map(|peak| peak.high).max(), Some(127));
    assert_eq!(overview.pairs().iter().map(|peak| peak.low).min(), Some(-127));
}
