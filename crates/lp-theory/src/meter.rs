use lp_model::Meter;

#[must_use]
pub fn presets() -> Vec<Meter> {
    let meter = |numerator, denominator, grouping: &[u8]| Meter {
        numerator,
        denominator,
        grouping: grouping.to_vec(),
    };
    vec![
        meter(2, 4, &[1, 1]),
        meter(3, 4, &[1, 1, 1]),
        meter(4, 4, &[1, 1, 1, 1]),
        meter(5, 4, &[3, 2]),
        meter(6, 8, &[3, 3]),
        meter(7, 8, &[2, 2, 3]),
        meter(9, 8, &[3, 3, 3]),
        meter(12, 8, &[3, 3, 3, 3]),
    ]
}
