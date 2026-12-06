// Ported from mi-plaits-dsp-rs `src/engine2/string_machine_engine.rs` (MIT, (c) 2022 Oliver
// Rockstedt), itself based on MIT-licensed code (c) 2021 by Emilie Gillet.

pub(crate) const STOPS: usize = 8;
const TABLE_STOPS: usize = 6;
const TABLE_SIZE: usize = 11;
const LAST_POSITION: f32 = 9.999;

const REGISTRATIONS: [[f32; TABLE_STOPS]; TABLE_SIZE] = [
    [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.5, 0.0, 0.5, 0.0, 0.0, 0.0],
    [0.4, 0.0, 0.2, 0.0, 0.4, 0.0],
    [0.3, 0.0, 0.0, 0.3, 0.0, 0.4],
    [0.3, 0.0, 0.0, 0.0, 0.0, 0.7],
    [0.2, 0.0, 0.0, 0.2, 0.0, 0.6],
    [0.0, 0.2, 0.1, 0.0, 0.2, 0.5],
    [0.0, 0.3, 0.0, 0.3, 0.0, 0.4],
    [0.0, 0.4, 0.0, 0.3, 0.0, 0.3],
    [0.0, 0.5, 0.0, 0.5, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
];

pub(crate) fn amplitudes(registration: f32) -> [f32; STOPS] {
    let position = registration.clamp(0.0, 1.0) * LAST_POSITION;
    let integral = lp_dsp::math::to_usize(position).min(TABLE_SIZE - 2);
    let fractional = position - lp_dsp::math::from_usize(integral);
    let mut amplitudes = [0.0; STOPS];
    let (Some(below), Some(above)) = (REGISTRATIONS.get(integral), REGISTRATIONS.get(integral + 1))
    else {
        return amplitudes;
    };
    for ((amplitude, a), b) in amplitudes.iter_mut().zip(below).zip(above) {
        *amplitude = a + (b - a) * fractional;
    }
    amplitudes
}
