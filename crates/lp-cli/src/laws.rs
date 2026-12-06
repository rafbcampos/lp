use std::f64::consts::TAU;
use std::fmt::Write as _;

use lp_engine::params::{CUTOFF, FILTER_MODE, RESONANCE, SHELL};
use lp_engine::probe::{EffectProbe, ShellFilterProbe, SourceProbe};
use lp_module::{Descriptor, Param};

use crate::Error;

const RATE: f64 = 48_000.0;
const WINDOW: usize = 4_800;
const BIN_HZ: f64 = RATE / 4_800.0;
const SETTLE: usize = 24_000;
const TONE_LEVEL: f64 = 0.001;
const RESPONSE_TONES: usize = 24;
const LOWEST_HZ: f64 = 20.0;
const HIGHEST_HZ: f64 = 20_000.0;

pub struct Response {
    pub values: Vec<f32>,
    pub hz: Vec<f64>,
    pub db: Vec<f64>,
}

pub struct Curve {
    pub values: Vec<f32>,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}

pub struct Hold {
    pub values: Vec<f32>,
    pub frames: f64,
}

pub struct FoldTable {
    pub amounts: Vec<f64>,
    pub x: Vec<f64>,
    pub y: Vec<Vec<f64>>,
}

fn descriptor(id: &str) -> Result<&'static Descriptor, Error> {
    lp_engine::module(id).ok_or_else(|| format!("{id} is not compiled in").into())
}

fn param<'a>(descriptor: &'a Descriptor, name: &str) -> Result<&'a Param, Error> {
    descriptor
        .params
        .iter()
        .find(|param| param.name == name)
        .ok_or_else(|| format!("{} has no {name}", descriptor.id).into())
}

fn defaults(descriptor: &Descriptor) -> Vec<f32> {
    descriptor.params.iter().map(|param| param.default).collect()
}

fn with(descriptor: &Descriptor, mut values: Vec<f32>, changes: &[(&Param, f32)]) -> Vec<f32> {
    for (param, value) in changes {
        let place = descriptor.params.iter().position(|known| known.id == param.id);
        if let Some(stored) = place.and_then(|place| values.get_mut(place)) {
            *stored = *value;
        }
    }
    values
}

fn by_id(descriptor: &Descriptor, values: &[f32]) -> Vec<f32> {
    let length = descriptor.params.iter().map(|param| usize::from(param.id.0) + 1).max();
    let mut ids = vec![0.0; length.unwrap_or(0)];
    for (param, value) in descriptor.params.iter().zip(values) {
        if let Some(stored) = ids.get_mut(usize::from(param.id.0)) {
            *stored = *value;
        }
    }
    ids
}

fn position(param: &Param, step: u16) -> f32 {
    let last = param.steps.map_or(1, |steps| steps.saturating_sub(1)).max(1);
    f32::from(step) / f32::from(last)
}

fn frames(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

fn narrow(x: f64) -> f32 {
    #[expect(clippy::cast_possible_truncation, reason = "a test signal in f32's range")]
    let narrow = x as f32;
    narrow
}

fn tones() -> Vec<f64> {
    let mut hz: Vec<f64> = (0..RESPONSE_TONES)
        .map(|index| {
            let share = frames(index) / frames(RESPONSE_TONES - 1);
            let wanted = LOWEST_HZ * (HIGHEST_HZ / LOWEST_HZ).powf(share);
            (wanted / BIN_HZ).round().max(2.0) * BIN_HZ
        })
        .collect();
    hz.dedup_by(|one, other| (*one - *other).abs() < 0.5);
    hz
}

fn multitone(hz: &[f64], length: usize) -> Vec<f32> {
    (0..length)
        .map(|frame| {
            let at = frames(frame) / RATE;
            let sum: f64 = hz
                .iter()
                .enumerate()
                .map(|(index, hz)| (TAU * hz * at + frames(index) * 2.4).sin())
                .sum();
            narrow(TONE_LEVEL * sum)
        })
        .collect()
}

fn amplitude(signal: &[f32], hz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (frame, x) in signal.iter().enumerate() {
        let angle = TAU * hz * frames(frame) / RATE;
        re += f64::from(*x) * angle.cos();
        im -= f64::from(*x) * angle.sin();
    }
    2.0 * re.hypot(im) / frames(signal.len())
}

fn response_of(values: Vec<f32>, filter: impl FnOnce(&mut [f32])) -> Response {
    let hz = tones();
    let mut signal = multitone(&hz, SETTLE + WINDOW);
    filter(&mut signal);
    let measured = signal.get(SETTLE..).unwrap_or(&[]);
    let db = hz.iter().map(|hz| 20.0 * (amplitude(measured, *hz) / TONE_LEVEL).log10()).collect();
    Response { values, hz, db }
}

fn effect_response(descriptor: &Descriptor, values: &[f32]) -> Result<Response, Error> {
    let id = descriptor.id;
    let mut probe = EffectProbe::new(id).ok_or_else(|| format!("{id} is not an effect"))?;
    let mut failed = None;
    let response = response_of(by_id(descriptor, values), |signal| {
        let mut right = signal.to_vec();
        probe.process(values, signal, &mut right);
        if right != signal {
            failed = Some(format!("{id} filters its two sides differently"));
        }
    });
    failed.map_or(Ok(response), |problem| Err(problem.into()))
}

pub fn filter_responses() -> Result<Vec<Response>, Error> {
    let filter = descriptor("lp.filter")?;
    let (kind, cutoff, resonance, slope) = (
        param(filter, "Type")?,
        param(filter, "Cutoff")?,
        param(filter, "Resonance")?,
        param(filter, "Slope")?,
    );
    let mut shapes = Vec::new();
    for step in 0..kind.steps.unwrap_or(1) {
        let slopes: &[u16] = if step + 1 == kind.steps.unwrap_or(1) { &[1] } else { &[0, 1] };
        for steep in slopes {
            shapes.push((position(kind, step), position(slope, *steep)));
        }
    }
    let mut responses = Vec::new();
    for (kind_value, slope_value) in shapes {
        for cutoff_value in [0.25, 0.55, 0.85, 0.97] {
            for resonance_value in [0.0, 0.5, 0.8] {
                let values = with(
                    filter,
                    defaults(filter),
                    &[
                        (kind, kind_value),
                        (slope, slope_value),
                        (cutoff, cutoff_value),
                        (resonance, resonance_value),
                    ],
                );
                responses.push(effect_response(filter, &values)?);
            }
        }
    }
    Ok(responses)
}

pub fn delay_responses() -> Result<Vec<Response>, Error> {
    let delay = descriptor("lp.delay")?;
    let (time, repeats, tone, wobble, ping_pong) = (
        param(delay, "Time")?,
        param(delay, "Repeats")?,
        param(delay, "Tone")?,
        param(delay, "Wobble")?,
        param(delay, "Ping-pong")?,
    );
    let mut responses = Vec::new();
    for tone_value in [0.0, 0.3, 0.55, 0.8, 1.0] {
        let values = with(
            delay,
            defaults(delay),
            &[(time, 0.0), (repeats, 0.0), (wobble, 0.0), (ping_pong, 0.0), (tone, tone_value)],
        );
        responses.push(effect_response(delay, &values)?);
    }
    Ok(responses)
}

pub struct Echo {
    pub values: Vec<f32>,
    pub frames: f64,
}

pub fn delay_echoes() -> Result<Vec<Echo>, Error> {
    let delay = descriptor("lp.delay")?;
    let (time, repeats, wobble) =
        (param(delay, "Time")?, param(delay, "Repeats")?, param(delay, "Wobble")?);
    let mut echoes = Vec::new();
    for step in 0..time.steps.unwrap_or(1) {
        let values = with(
            delay,
            defaults(delay),
            &[(time, position(time, step)), (repeats, 0.0), (wobble, 0.0)],
        );
        let mut input = vec![0.0; 96_000];
        if let Some(first) = input.first_mut() {
            *first = 0.5;
        }
        let output = run_effect(delay.id, &values, &input)?;
        let loudest = output
            .iter()
            .enumerate()
            .max_by(|one, other| one.1.abs().total_cmp(&other.1.abs()))
            .map_or(0, |(frame, _)| frame);
        echoes.push(Echo { values: by_id(delay, &values), frames: frames(loudest) });
    }
    Ok(echoes)
}

pub struct Ring {
    pub values: Vec<f32>,
    pub seconds: f64,
}

const RING_WINDOW: usize = 480;
const LONGEST_RING_SECONDS: usize = 24;
const RING_PITCH: f32 = 60.0;
const RING_VELOCITY: f32 = 0.8;

fn level_of(left: &[f32], right: &[f32]) -> f64 {
    let power: f64 = left.iter().chain(right).map(|x| f64::from(*x) * f64::from(*x)).sum();
    10.0 * (power / frames(left.len() + right.len())).max(1e-30).log10()
}

fn ring_seconds(id: &str, values: &[f32]) -> Result<f64, Error> {
    let mut probe = SourceProbe::new(id, values).ok_or_else(|| format!("{id} is not a source"))?;
    probe.strike(RING_PITCH, RING_VELOCITY, values);
    let mut levels = Vec::new();
    let mut left = vec![0.0; RING_WINDOW];
    let mut right = vec![0.0; RING_WINDOW];
    for _ in 0..LONGEST_RING_SECONDS * 48_000 / RING_WINDOW {
        probe.render(values, &mut left, &mut right);
        levels.push(level_of(&left, &right));
        if has_fallen(&levels) {
            break;
        }
    }
    fall_time(id, &levels)
}

fn effect_ring_seconds(id: &str, values: &[f32]) -> Result<f64, Error> {
    let mut probe = EffectProbe::new(id).ok_or_else(|| format!("{id} is not an effect"))?;
    let mut levels = Vec::new();
    let mut left = vec![0.0; RING_WINDOW];
    let mut right = vec![0.0; RING_WINDOW];
    for window in 0..LONGEST_RING_SECONDS * 48_000 / RING_WINDOW {
        left.fill(0.0);
        right.fill(0.0);
        if window == 0 {
            for side in [&mut left, &mut right] {
                if let Some(first) = side.first_mut() {
                    *first = 0.5;
                }
            }
        }
        probe.process(values, &mut left, &mut right);
        levels.push(level_of(&left, &right));
        if has_fallen(&levels) {
            break;
        }
    }
    fall_time(id, &levels)
}

const FALLEN_DB: f64 = 45.0;

fn has_fallen(levels: &[f64]) -> bool {
    let loudest = levels.iter().copied().fold(f64::MIN, f64::max);
    levels.last().is_some_and(|last| *last < loudest - FALLEN_DB)
}

fn fall_time(id: &str, levels: &[f64]) -> Result<f64, Error> {
    let (loudest_at, loudest) = levels
        .iter()
        .copied()
        .enumerate()
        .max_by(|one, other| one.1.total_cmp(&other.1))
        .ok_or("nothing rendered")?;
    let fall_to = |db: f64| {
        levels.iter().skip(loudest_at).position(|level| *level < loudest - db).map(frames)
    };
    let window = frames(RING_WINDOW) / RATE;
    let start = fall_to(10.0).ok_or("never fell 10 dB")?;
    let (depth, end) = match fall_to(40.0) {
        Some(end) => (30.0, end),
        None => (20.0, fall_to(30.0).ok_or(format!("{id} rings longer than it was rendered"))?),
    };
    Ok((end - start) * window * 60.0 / depth)
}

pub fn reverb_rings() -> Result<Vec<Ring>, Error> {
    let reverb = descriptor("lp.reverb")?;
    let (size, decay) = (param(reverb, "Size")?, param(reverb, "Decay")?);
    let mut rings = Vec::new();
    for size_value in [0.0, 0.25, 0.5, 0.75, 1.0] {
        for decay_value in [0.0, 0.2, 0.4, 0.6, 0.8, 1.0] {
            let values =
                with(reverb, defaults(reverb), &[(size, size_value), (decay, decay_value)]);
            let seconds = effect_ring_seconds(reverb.id, &values)?;
            rings.push(Ring { values: by_id(reverb, &values), seconds });
        }
    }
    Ok(rings)
}

pub fn string_rings() -> Result<Vec<Ring>, Error> {
    let string = descriptor("lp.string")?;
    let (model, decay) = (param(string, "Model")?, param(string, "Decay")?);
    let mut rings = Vec::new();
    for step in 0..model.steps.unwrap_or(1) {
        for decay_value in [0.0, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1.0] {
            let values = with(
                string,
                defaults(string),
                &[(model, position(model, step)), (decay, decay_value)],
            );
            let seconds = ring_seconds(string.id, &values)?;
            rings.push(Ring { values: by_id(string, &values), seconds });
        }
    }
    Ok(rings)
}

#[must_use]
pub fn shell_responses() -> Vec<Response> {
    let mode = SHELL.params.get(usize::from(FILTER_MODE.0));
    let modes = mode.and_then(|mode| mode.steps).unwrap_or(1);
    let mut responses = Vec::new();
    for step in 0..modes {
        for cutoff in [0.25, 0.55, 0.85, 0.97] {
            for resonance in [0.0, 0.5, 0.8] {
                let mut values = defaults(&SHELL);
                for (id, value) in [
                    (FILTER_MODE, mode.map_or(0.0, |mode| position(mode, step))),
                    (CUTOFF, cutoff),
                    (RESONANCE, resonance),
                ] {
                    if let Some(stored) = values.get_mut(usize::from(id.0)) {
                        *stored = value;
                    }
                }
                let mut probe = ShellFilterProbe::new();
                let shell = values.clone();
                responses.push(response_of(by_id(&SHELL, &values), |signal| {
                    probe.process(&shell, 60.0, signal);
                }));
            }
        }
    }
    responses
}

fn sine(level: f64, hz: f64, length: usize) -> Vec<f32> {
    (0..length).map(|frame| narrow(level * (TAU * hz * frames(frame) / RATE).sin())).collect()
}

const CURVE_HZ: f64 = 10.0;
const DRIVE_CURVE_HZ: f64 = 150.0;
const CURVE_PEAK: f64 = 1.0;
const DISTORTION_DRAWN_PEAKS: [f64; 2] = [0.3, 0.45];
const FOLD_TABLE_PEAK: f64 = 0.45;
const LEVEL_SETTLING_SECONDS: f64 = 2.0;
const CURVE_CYCLES_AFTER_SETTLING: usize = 4;
const CURVE_POINTS: usize = 129;
const LONGEST_LAG: usize = 24;

fn run_effect(id: &str, values: &[f32], input: &[f32]) -> Result<Vec<f32>, Error> {
    let mut probe = EffectProbe::new(id).ok_or_else(|| format!("{id} is not an effect"))?;
    let mut left = input.to_vec();
    let mut right = input.to_vec();
    probe.process(values, &mut left, &mut right);
    Ok(left)
}

fn lag_of(input: &[f32], output: &[f32]) -> usize {
    let score = |lag: usize| -> f64 {
        input.iter().zip(output.iter().skip(lag)).map(|(x, y)| f64::from(*x) * f64::from(*y)).sum()
    };
    (0..LONGEST_LAG).max_by(|one, other| score(*one).total_cmp(&score(*other))).unwrap_or(0)
}

fn transfer(input: &[f32], output: &[f32], lag: usize, x: &[f64], hz: f64) -> Vec<f64> {
    let cycle = usize::try_from(f64_to_u64(RATE / hz)).unwrap_or(0);
    let start = input.len().saturating_sub(cycle * 2) + cycle * 3 / 4;
    let rising: Vec<(f64, f64)> = (start..start + cycle / 2)
        .filter_map(|frame| {
            let x = f64::from(*input.get(frame)?);
            let y = f64::from(*output.get(frame + lag)?);
            Some((x, y))
        })
        .collect();
    x.iter()
        .map(|wanted| {
            let after = rising.iter().position(|(x, _)| x >= wanted).unwrap_or(rising.len() - 1);
            let (x1, y1) = rising.get(after).copied().unwrap_or((0.0, 0.0));
            let (x0, y0) = rising.get(after.saturating_sub(1)).copied().unwrap_or((x1, y1));
            if (x1 - x0).abs() < 1e-12 { y1 } else { y0 + (y1 - y0) * (wanted - x0) / (x1 - x0) }
        })
        .collect()
}

fn f64_to_u64(x: f64) -> u64 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a positive whole number of frames"
    )]
    let whole = x.round() as u64;
    whole
}

fn curve_points(peak: f64) -> Vec<f64> {
    (0..CURVE_POINTS)
        .map(|point| -peak + 2.0 * peak * frames(point) / frames(CURVE_POINTS - 1))
        .collect()
}

struct Distortion {
    descriptor: &'static Descriptor,
    kind: &'static Param,
    amount: &'static Param,
    tone: &'static Param,
    output: &'static Param,
    hz: f64,
}

impl Distortion {
    fn new() -> Result<Self, Error> {
        Self::of("lp.distortion", "Amount", CURVE_HZ)
    }

    fn of(id: &str, amount: &str, hz: f64) -> Result<Self, Error> {
        let descriptor = descriptor(id)?;
        Ok(Self {
            descriptor,
            kind: param(descriptor, "Type")?,
            amount: param(descriptor, amount)?,
            tone: param(descriptor, "Tone")?,
            output: param(descriptor, "Output")?,
            hz,
        })
    }

    fn values(&self, kind: u16, amount: f32) -> Vec<f32> {
        let unity = -self.output.range.min / (self.output.range.max - self.output.range.min);
        with(
            self.descriptor,
            defaults(self.descriptor),
            &[
                (self.kind, position(self.kind, kind)),
                (self.amount, amount),
                (self.tone, 1.0),
                (self.output, unity),
            ],
        )
    }

    fn curve(&self, kind: u16, amount: f32) -> Result<Curve, Error> {
        self.curve_at(kind, amount, CURVE_PEAK)
    }

    fn curve_at(&self, kind: u16, amount: f32, peak: f64) -> Result<Curve, Error> {
        let cycle = usize::try_from(f64_to_u64(RATE / self.hz)).unwrap_or(0);
        let settling = usize::try_from(f64_to_u64(LEVEL_SETTLING_SECONDS * self.hz)).unwrap_or(0);
        let input = sine(peak, self.hz, cycle * (settling + CURVE_CYCLES_AFTER_SETTLING));
        let reference = run_effect(self.descriptor.id, &self.values(kind, 0.0), &input)?;
        let lag = lag_of(&input, &reference);
        let values = self.values(kind, amount);
        let output = run_effect(self.descriptor.id, &values, &input)?;
        let x = curve_points(peak);
        let y = transfer(&input, &output, lag, &x, self.hz);
        Ok(Curve { values: by_id(self.descriptor, &values), x, y })
    }
}

const OVERDRIVE: u16 = 0;
const FOLD: u16 = 1;
const RATE_TYPE: u16 = 2;
const BITS: u16 = 3;
const FOLD_AMOUNTS: usize = 65;
const IMAGE_TONE_HZ: f64 = 1_000.0;

pub fn distortion_curves() -> Result<Vec<Curve>, Error> {
    let distortion = Distortion::new()?;
    let mut curves = Vec::new();
    for peak in DISTORTION_DRAWN_PEAKS {
        for kind in [OVERDRIVE, FOLD, BITS] {
            for amount in [0.0, 0.2, 0.45, 0.7, 0.9, 1.0] {
                curves.push(distortion.curve_at(kind, amount, peak)?);
            }
        }
    }
    Ok(curves)
}

pub fn drive_curves() -> Result<Vec<Curve>, Error> {
    let drive = Distortion::of("lp.drive", "Drive", DRIVE_CURVE_HZ)?;
    let mut curves = Vec::new();
    for kind in 0..drive.kind.steps.unwrap_or(1) {
        for amount in [0.0, 0.3, 0.6, 1.0] {
            curves.push(drive.curve(kind, amount)?);
        }
    }
    Ok(curves)
}

const COMPRESSOR_TONE_HZ: f64 = 1_000.0;
const COMPRESSOR_LEVELS_DB: [f64; 9] = [-48.0, -40.0, -32.0, -24.0, -18.0, -12.0, -8.0, -4.0, 0.0];

pub fn compressor_curves() -> Result<Vec<Curve>, Error> {
    let compressor = descriptor("lp.compressor")?;
    let named = |name: &str| param(compressor, name);
    let (amount, ratio, knee, attack, release, average, character, low_cut, auto) = (
        named("Amount")?,
        named("Ratio")?,
        named("Knee")?,
        named("Attack")?,
        named("Release")?,
        named("Average")?,
        named("Character")?,
        named("Low cut")?,
        named("Auto release")?,
    );
    let mut curves = Vec::new();
    for (amount_value, ratio_value, knee_value) in
        [(0.5, 0.5, 0.0), (0.8, 1.0, 0.0), (0.5, 0.3, 0.5), (0.25, 0.8, 0.25), (1.0, 0.6, 1.0)]
    {
        let values = with(
            compressor,
            defaults(compressor),
            &[
                (amount, amount_value),
                (ratio, ratio_value),
                (knee, knee_value),
                (attack, 0.0),
                (release, 0.0),
                (average, 0.0),
                (character, 0.0),
                (low_cut, 0.0),
                (auto, 0.0),
            ],
        );
        let mut y = Vec::new();
        for level in COMPRESSOR_LEVELS_DB {
            let input = sine(10.0_f64.powf(level / 20.0), COMPRESSOR_TONE_HZ, SETTLE + WINDOW);
            let output = run_effect(compressor.id, &values, &input)?;
            let peak = output
                .get(SETTLE..)
                .unwrap_or(&[])
                .iter()
                .fold(0.0_f32, |peak, x| peak.max(x.abs()));
            y.push(20.0 * f64::from(peak).max(1e-9).log10());
        }
        curves.push(Curve {
            values: by_id(compressor, &values),
            x: COMPRESSOR_LEVELS_DB.to_vec(),
            y,
        });
    }
    Ok(curves)
}

pub fn distortion_fold() -> Result<FoldTable, Error> {
    let distortion = Distortion::new()?;
    let amounts: Vec<f64> =
        (0..FOLD_AMOUNTS).map(|index| frames(index) / frames(FOLD_AMOUNTS - 1)).collect();
    let mut y = Vec::new();
    for amount in &amounts {
        y.push(distortion.curve_at(FOLD, narrow(*amount), FOLD_TABLE_PEAK)?.y);
    }
    Ok(FoldTable { amounts, x: curve_points(FOLD_TABLE_PEAK), y })
}

pub fn distortion_holds() -> Result<Vec<Hold>, Error> {
    let distortion = Distortion::new()?;
    let input = sine(0.5, IMAGE_TONE_HZ, SETTLE + WINDOW);
    let mut holds = Vec::new();
    for amount in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let values = distortion.values(RATE_TYPE, amount);
        let output = run_effect(distortion.descriptor.id, &values, &input)?;
        let measured = output.get(SETTLE..).unwrap_or(&[]);
        let first = (IMAGE_TONE_HZ * 1.5 / BIN_HZ).round();
        let last = (RATE / 2.0 / BIN_HZ).round();
        let mut loudest = (0.0, 0.0);
        let mut bin = first;
        while bin < last {
            let level = amplitude(measured, bin * BIN_HZ);
            if level > loudest.1 {
                loudest = (bin * BIN_HZ, level);
            }
            bin += 1.0;
        }
        let rate = loudest.0 + IMAGE_TONE_HZ;
        holds.push(Hold { values: by_id(distortion.descriptor, &values), frames: RATE / rate });
    }
    Ok(holds)
}

fn list(values: impl IntoIterator<Item = f64>) -> String {
    let parts: Vec<String> = values.into_iter().map(|value| format!("{value:.5}")).collect();
    format!("[{}]", parts.join(", "))
}

fn values_list(values: &[f32]) -> String {
    list(values.iter().map(|value| f64::from(*value)))
}

fn response_table(name: &str, responses: &[Response]) -> String {
    let mut out = format!("export const {name}: readonly ResponseLaw[] = [\n");
    for response in responses {
        let _ = writeln!(
            out,
            "  {{ values: {}, hz: {}, db: {} }},",
            values_list(&response.values),
            list(response.hz.iter().copied()),
            list(response.db.iter().copied()),
        );
    }
    out.push_str("];\n\n");
    out
}

pub fn laws_table() -> Result<String, Error> {
    let mut out = String::from(crate::generate::HEADER);
    out.push_str(
        "\nexport interface ResponseLaw {\n  readonly values: readonly number[];\n  \
         readonly hz: readonly number[];\n  readonly db: readonly number[];\n}\n\n\
         export interface CurveLaw {\n  readonly values: readonly number[];\n  \
         readonly x: readonly number[];\n  readonly y: readonly number[];\n}\n\n\
         export interface HoldLaw {\n  readonly values: readonly number[];\n  \
         readonly frames: number;\n}\n\n",
    );
    out.push_str(&response_table("filterResponses", &filter_responses()?));
    out.push_str(&response_table("shellResponses", &shell_responses()));
    out.push_str(&response_table("delayResponses", &delay_responses()?));
    out.push_str("export const delayEchoes: readonly HoldLaw[] = [\n");
    for echo in delay_echoes()? {
        let _ = writeln!(
            out,
            "  {{ values: {}, frames: {:.5} }},",
            values_list(&echo.values),
            echo.frames
        );
    }
    out.push_str("];\n\n");
    out.push_str("export const distortionCurves: readonly CurveLaw[] = [\n");
    for curve in distortion_curves()? {
        let _ = writeln!(
            out,
            "  {{ values: {}, x: {}, y: {} }},",
            values_list(&curve.values),
            list(curve.x.iter().copied()),
            list(curve.y.iter().copied()),
        );
    }
    out.push_str("];\n\nexport const driveCurves: readonly CurveLaw[] = [\n");
    for curve in drive_curves()? {
        let _ = writeln!(
            out,
            "  {{ values: {}, x: {}, y: {} }},",
            values_list(&curve.values),
            list(curve.x.iter().copied()),
            list(curve.y.iter().copied()),
        );
    }
    out.push_str("];\n\nexport const compressorCurves: readonly CurveLaw[] = [\n");
    for curve in compressor_curves()? {
        let _ = writeln!(
            out,
            "  {{ values: {}, x: {}, y: {} }},",
            values_list(&curve.values),
            list(curve.x.iter().copied()),
            list(curve.y.iter().copied()),
        );
    }
    out.push_str("];\n\nexport const distortionHolds: readonly HoldLaw[] = [\n");
    for hold in distortion_holds()? {
        let _ = writeln!(
            out,
            "  {{ values: {}, frames: {:.5} }},",
            values_list(&hold.values),
            hold.frames
        );
    }
    out.push_str("];\n");
    Ok(out)
}

pub fn shapes_table() -> Result<String, Error> {
    let fold = distortion_fold()?;
    let mut reverb = String::new();
    for ring in reverb_rings()? {
        let _ = writeln!(
            reverb,
            "  {{ values: {}, seconds: {:.5} }},",
            values_list(&ring.values),
            ring.seconds
        );
    }
    let mut rings = String::new();
    for ring in string_rings()? {
        let _ = writeln!(
            rings,
            "  {{ values: {}, seconds: {:.5} }},",
            values_list(&ring.values),
            ring.seconds
        );
    }
    let rows: Vec<String> = fold.y.iter().map(|row| list(row.iter().copied())).collect();
    Ok(format!(
        "{}\nexport interface FoldLaw {{\n  readonly amounts: readonly number[];\n  \
         readonly x: readonly number[];\n  readonly y: readonly (readonly number[])[];\n}}\n\n\
         export const distortionFold: FoldLaw = {{\n  amounts: {},\n  x: {},\n  y: [\n    {},\n  ],\n}};\n\n\
         export interface RingLaw {{\n  readonly values: readonly number[];\n  readonly seconds: number;\n}}\n\n\
         export const stringRings: readonly RingLaw[] = [\n{rings}];\n\n\
         export const reverbRings: readonly RingLaw[] = [\n{reverb}];\n",
        crate::generate::HEADER,
        list(fold.amounts.iter().copied()),
        list(fold.x.iter().copied()),
        rows.join(",\n    "),
    ))
}
