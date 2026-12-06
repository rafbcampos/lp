use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command as Process;
use std::time::Instant;

use lp_engine::command::{
    self, ChainPlace, Command, InstrumentId, LiveNoteOff, LiveNoteOn, ModuleNumber, ParamPlace,
    RowId, SampleId, SampleMode, SamplerBegin, SamplerSlice, SetInsert, SetInstrument, SetParam,
    SetTrack, SlotId, TRACK_MELODIC, TrackId,
};
use lp_engine::reply::{self, Reply};
use lp_engine::{Audio, Control, Engine, Limits, module_number};
use lp_module::{Cost, Descriptor, Flags, Kind, MODULE_HELP, Param, ParamId};
use serde::Deserialize;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, Stats};

use crate::{Error, golden, preset_file, synthetic};

const TRACK: TrackId = TrackId(0);
const INSTRUMENT: InstrumentId = InstrumentId(0);
const SLOT: SlotId = SlotId(0);
const QUANTUM: usize = 128;
const SECOND: usize = 48_000;
const SOURCE_BUDGET: f64 = 0.05;
const EFFECT_BUDGET: f64 = 0.02;
const VOICES: u8 = 8;
const PLAIN_VOICE_RUNS: usize = 3;
const COST_TOLERANCE: f64 = 1.2;
const RETRIGGER_QUANTA: usize = 38;
const KEY_QUANTA: usize = 40;
const KEY_HELD_QUANTA: usize = 25;
const MINIMUM_SOURCE_PRESETS: usize = 12;
const DEFAULTS: &str = "defaults";
const PLAIN_SYNTH: &str = "lp.va";
const SAMPLE: SampleId = SampleId(0);
const SAMPLE_BURSTS: u16 = 24;
const SAMPLE_BURST_FRAMES: u16 = 6_000;
const SAMPLE_MODES: [SampleMode; 2] = [SampleMode::Pitched { root: 60 }, SampleMode::Sliced];

fn is_sampled(descriptor: &Descriptor) -> bool {
    descriptor.flags.contains(Flags::SAMPLED)
}

fn ways_to_play(descriptor: &Descriptor) -> Vec<Option<SampleMode>> {
    if is_sampled(descriptor) { SAMPLE_MODES.map(Some).into() } else { vec![None] }
}

#[derive(Deserialize)]
struct Help {
    what: String,
    listen: String,
    when: String,
}

struct Rig {
    control: Control,
    audio: Audio,
    sounding: Option<u32>,
}

impl Rig {
    fn new(descriptor: &Descriptor, module: ModuleNumber, sample: Option<SampleMode>) -> Self {
        match descriptor.kind {
            Kind::Source => Self::playing(Some(module), None, sample),
            Kind::Effect => Self::playing(module_number(PLAIN_SYNTH), Some(module), sample),
        }
    }

    fn playing(
        source: Option<ModuleNumber>,
        insert: Option<ModuleNumber>,
        sample: Option<SampleMode>,
    ) -> Self {
        let (control, audio) = Engine::new(&Limits::FULL);
        let mut rig = Self { control, audio, sounding: None };
        rig.send(&Command::SetInstrument(SetInstrument {
            instrument: INSTRUMENT,
            module: source.unwrap_or(ModuleNumber::NONE),
        }));
        if let Some(mode) = sample {
            rig.play_sample(mode);
        }
        rig.send(&Command::SetTrack(SetTrack {
            track: TRACK,
            kind: TRACK_MELODIC,
            instrument: INSTRUMENT,
        }));
        if let Some(module) = insert {
            rig.send(&Command::SetInsert(SetInsert {
                chain: ChainPlace::Track(TRACK),
                slot: SLOT,
                module,
            }));
        }
        rig
    }

    fn play_sample(&mut self, mode: SampleMode) {
        let bursts = synthetic::bursts(SAMPLE_BURSTS, SAMPLE_BURST_FRAMES, true);
        let mut records = Vec::new();
        command::sample(&mut records, SAMPLE, bursts.channels, &bursts.pcm);
        self.control.push(&records);
        self.send(&Command::SamplerBegin(SamplerBegin {
            instrument: INSTRUMENT,
            sample: SAMPLE,
            mode,
        }));
        for frame in bursts.starts {
            self.send(&Command::SamplerSlice(SamplerSlice { frame }));
        }
        self.send(&Command::SamplerEnd);
    }

    fn send(&mut self, command: &Command) {
        let mut records = Vec::new();
        command.encode(&mut records);
        self.control.push(&records);
    }

    fn note(&mut self, pitch: u8, on: bool) {
        self.send(&if on {
            Command::LiveNoteOn(LiveNoteOn { track: TRACK, row: RowId(0), pitch, velocity: 110 })
        } else {
            Command::LiveNoteOff(LiveNoteOff { track: TRACK, row: RowId(0), pitch })
        });
    }

    fn set(&mut self, descriptor: &Descriptor, param: ParamId, value: f32) {
        let place = match descriptor.kind {
            Kind::Source => ParamPlace::InstrumentSource(INSTRUMENT),
            Kind::Effect => ParamPlace::TrackInsert(TRACK, SLOT),
        };
        self.send(&Command::SetParam(SetParam { place, param, value }));
    }

    fn quantum(&mut self) -> Result<(), Error> {
        let mut left = [0.0; QUANTUM];
        let mut right = [0.0; QUANTUM];
        let region = Region::new(&INSTRUMENTED_SYSTEM);
        self.audio.process(&mut left, &mut right);
        if allocates(&region.change()) {
            return Err("allocates while it processes".into());
        }
        let mut replies = [0; 8192];
        let written = self.control.drain(&mut replies);
        for reply in reply::decode(replies.get(..written).unwrap_or(&[])) {
            if let Reply::Telemetry(telemetry) = reply {
                self.sounding = Some(telemetry.active_voices);
            }
        }
        if left.iter().chain(&right).all(|sample| sample.is_finite()) {
            Ok(())
        } else {
            Err("produced NaN or infinity".into())
        }
    }
}

fn allocates(change: &Stats) -> bool {
    change.allocations + change.deallocations + change.reallocations > 0
}

fn held(change: &Stats) -> isize {
    let signed = |bytes: usize| isize::try_from(bytes).unwrap_or(isize::MAX);
    signed(change.bytes_allocated) - signed(change.bytes_deallocated) + change.bytes_reallocated
}

fn counts_allocations() -> bool {
    let region = Region::new(&INSTRUMENTED_SYSTEM);
    drop(std::hint::black_box(Box::new(0_u64)));
    region.change().allocations > 0
}

struct Memory {
    engine: isize,
    instance: isize,
}

fn memory(descriptor: &Descriptor, module: ModuleNumber) -> Memory {
    let mut region = Region::new(&INSTRUMENTED_SYSTEM);
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    let engine = held(&region.change());
    let command = match descriptor.kind {
        Kind::Source => Command::SetInstrument(SetInstrument { instrument: INSTRUMENT, module }),
        Kind::Effect => {
            Command::SetInsert(SetInsert { chain: ChainPlace::Track(TRACK), slot: SLOT, module })
        }
    };
    let mut records = Vec::new();
    command.encode(&mut records);
    let (mut left, mut right) = ([0.0; QUANTUM], [0.0; QUANTUM]);
    let mut replies = vec![0; 8192];
    region.reset();
    control.push(&records);
    while !control.is_settled() {
        audio.process(&mut left, &mut right);
        control.drain(&mut replies);
    }
    Memory { engine, instance: held(&region.change()) }
}

#[expect(clippy::cast_precision_loss, reason = "a size shown to three figures")]
fn size(bytes: isize) -> String {
    let kib = bytes as f64 / 1024.0;
    if kib >= 1024.0 { format!("{:.2} MiB", kib / 1024.0) } else { format!("{kib:.1} KiB") }
}

struct Random(u32);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    fn below(&mut self, limit: usize) -> usize {
        usize::try_from(self.next()).unwrap_or(0) % limit.max(1)
    }

    fn unit(&mut self) -> f32 {
        let value = u16::try_from(self.next() >> 16).unwrap_or(0);
        match value % 8 {
            0 => 0.0,
            1 => 1.0,
            _ => f32::from(value) / f32::from(u16::MAX),
        }
    }
}

#[derive(Default)]
struct Fingers {
    held: Option<u8>,
}

impl Fingers {
    fn at(&mut self, quantum: usize, random: &mut Random) -> Option<(u8, bool)> {
        match quantum % KEY_QUANTA {
            0 => {
                let pitch = u8::try_from(random.below(128)).unwrap_or(0);
                self.held = Some(pitch);
                Some((pitch, true))
            }
            KEY_HELD_QUANTA => self.held.take().map(|pitch| (pitch, false)),
            _ => None,
        }
    }
}

fn sweep(descriptor: &Descriptor, module: ModuleNumber) -> Result<(), Error> {
    ways_to_play(descriptor)
        .into_iter()
        .try_for_each(|sample| sweep_playing(descriptor, module, sample))
}

fn sweep_playing(
    descriptor: &Descriptor,
    module: ModuleNumber,
    sample: Option<SampleMode>,
) -> Result<(), Error> {
    let mut rig = Rig::new(descriptor, module, sample);
    let mut random = Random(0x9E37_79B9);
    let mut fingers = Fingers::default();
    for quantum in 0..20 * SECOND / QUANTUM {
        if quantum % 4 == 0 && !descriptor.params.is_empty() {
            let index = random.below(descriptor.params.len());
            if let Some(param) = descriptor.params.get(index) {
                rig.set(descriptor, param.id, random.unit());
            }
        }
        if let Some((pitch, on)) = fingers.at(quantum, &mut random) {
            rig.note(pitch, on);
        }
        rig.quantum()?;
    }
    Ok(())
}

#[derive(Debug, PartialEq)]
struct Corner {
    name: String,
    values: Vec<(ParamId, f32)>,
}

impl Corner {
    fn every(name: &str, params: &[Param], value: impl Fn(&Param) -> f32) -> Self {
        Self {
            name: name.to_owned(),
            values: params.iter().map(|param| (param.id, value(param))).collect(),
        }
    }
}

fn corners(params: &[Param]) -> Vec<Corner> {
    let mut corners = vec![
        Corner::every("every knob at its minimum", params, |_| 0.0),
        Corner::every("every knob at its maximum", params, |_| 1.0),
    ];
    for stepped in params {
        let Some(steps) = stepped.steps else { continue };
        let last = f32::from(steps - 1);
        let at_default = stepped.position(stepped.default);
        for position in (0..steps).filter(|position| *position != at_default) {
            let label = stepped
                .labels
                .get(usize::from(position))
                .map_or_else(|| (position + 1).to_string(), |label| (*label).to_owned());
            let name = format!("{} at {label}", stepped.name);
            corners.push(Corner::every(&name, params, |param| {
                if param.id == stepped.id { f32::from(position) / last } else { param.default }
            }));
        }
    }
    corners
}

#[derive(Debug, Clone, Copy)]
struct Timing {
    share: f64,
    fewest_voices: u32,
}

struct Costliest {
    corner: String,
    timing: Timing,
}

fn worst(
    defaults: Timing,
    corners: &[Corner],
    mut measure: impl FnMut(&Corner) -> Result<Timing, Error>,
) -> Result<Costliest, Error> {
    let mut costliest = Costliest { corner: DEFAULTS.to_owned(), timing: defaults };
    for corner in corners {
        let timing = measure(corner).map_err(|error| format!("{}: {error}", corner.name))?;
        if timing.share > costliest.timing.share {
            costliest = Costliest { corner: corner.name.clone(), timing };
        }
    }
    Ok(costliest)
}

fn voices(descriptor: &Descriptor) -> u8 {
    if descriptor.kind == Kind::Source { VOICES } else { 1 }
}

fn cost(descriptor: &Descriptor, module: ModuleNumber, corner: &Corner) -> Result<Timing, Error> {
    let mut costliest: Option<Timing> = None;
    for sample in ways_to_play(descriptor) {
        let timing = cost_playing(descriptor, module, corner, sample)?;
        if costliest.is_none_or(|known| timing.share > known.share) {
            costliest = Some(timing);
        }
    }
    costliest.ok_or_else(|| "nothing was measured".into())
}

fn cost_playing(
    descriptor: &Descriptor,
    module: ModuleNumber,
    corner: &Corner,
    sample: Option<SampleMode>,
) -> Result<Timing, Error> {
    let mut rig = Rig::new(descriptor, module, sample);
    for (param, value) in &corner.values {
        rig.set(descriptor, *param, *value);
    }
    let voices = voices(descriptor);
    let (full, fewest_voices) = timed(&mut rig, voices)?;
    let share = match descriptor.kind {
        Kind::Source => full,
        Kind::Effect => {
            let mut baseline = Rig::playing(module_number(PLAIN_SYNTH), None, sample);
            (full - timed(&mut baseline, voices)?.0).max(0.0)
        }
    };
    Ok(Timing { share, fewest_voices })
}

fn timed(rig: &mut Rig, voices: u8) -> Result<(f64, u32), Error> {
    let mut fewest = u32::from(voices);
    let start = Instant::now();
    for quantum in 0..4 * SECOND / QUANTUM {
        if quantum % RETRIGGER_QUANTA == 0 {
            for voice in 0..voices {
                rig.note(48 + voice, true);
            }
        }
        rig.quantum()?;
        fewest = fewest.min(rig.sounding.unwrap_or(fewest));
    }
    Ok((start.elapsed().as_secs_f64() / 4.0, fewest))
}

fn cost_holds(declared: Cost, voices: f64) -> bool {
    let (fewest, most) = declared.voices();
    voices >= fewest / COST_TOLERANCE && voices < most * COST_TOLERANCE
}

fn plain_voice() -> Result<f64, Error> {
    let mut shortest = f64::INFINITY;
    for _ in 0..PLAIN_VOICE_RUNS {
        let mut rig = Rig::playing(module_number(PLAIN_SYNTH), None, None);
        shortest = shortest.min(timed(&mut rig, 1)?.0);
    }
    Ok(shortest)
}

fn steadiest(
    descriptor: &Descriptor,
    module: ModuleNumber,
    corner: &Corner,
) -> Result<Timing, Error> {
    let first = cost(descriptor, module, corner)?;
    let second = cost(descriptor, module, corner)?;
    Ok(if second.share < first.share { second } else { first })
}

fn costliest(descriptor: &Descriptor, module: ModuleNumber) -> Result<(Timing, Costliest), Error> {
    let voices = u32::from(voices(descriptor));
    let defaults = steadiest(
        descriptor,
        module,
        &Corner::every(DEFAULTS, descriptor.params, |param| param.default),
    )?;
    if defaults.fewest_voices < voices {
        return Err(
            format!("only {} of {voices} voices were measured", defaults.fewest_voices).into()
        );
    }
    let costliest = worst(defaults, &corners(descriptor.params), |corner| {
        steadiest(descriptor, module, corner)
    })?;
    Ok((defaults, costliest))
}

fn help(dir: &Path, descriptor: &Descriptor) -> Result<(), Error> {
    let help: BTreeMap<String, Help> = toml::from_str(&fs::read_to_string(dir.join("help.toml"))?)?;
    let keys = descriptor.params.iter().map(|param| param.help).chain([MODULE_HELP]);
    for key in keys {
        let text = help.get(key).ok_or_else(|| format!("no help for {key}"))?;
        if [&text.what, &text.listen, &text.when].iter().any(|text| text.trim().is_empty()) {
            return Err(format!("help for {key} is incomplete").into());
        }
    }
    let unknown = help.keys().find(|key| {
        *key != MODULE_HELP && descriptor.params.iter().all(|param| param.help != **key)
    });
    match unknown {
        Some(key) => Err(format!("help for a parameter that does not exist: {key}").into()),
        None => Ok(()),
    }
}

fn preset(text: &str, descriptor: &Descriptor) -> Result<String, Error> {
    let preset = preset_file::read(text)?;
    if preset.module != descriptor.id {
        return Err(format!("written for {}", preset.module).into());
    }
    for (key, value) in &preset.source {
        let known = descriptor.params.iter().any(|param| param.help == key);
        if !known || !(0.0..=1.0).contains(value) {
            return Err(format!("bad value for {key}").into());
        }
    }
    Ok(preset.name)
}

fn presets(dir: &Path, descriptor: &Descriptor) -> Result<usize, Error> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir.join("presets"))? {
        let path = entry?.path();
        let name = preset(&fs::read_to_string(&path)?, descriptor)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        names.push(name);
    }
    if !names.iter().any(|name| name == "Init") {
        return Err("no preset named Init".into());
    }
    let made_of_presets = descriptor.kind == Kind::Source && !is_sampled(descriptor);
    if made_of_presets && names.len() < MINIMUM_SOURCE_PRESETS {
        return Err(format!("only {} presets", names.len()).into());
    }
    Ok(names.len())
}

fn builds_without_std(dir: &Path) -> Result<(), Error> {
    let status = Process::new(env!("CARGO"))
        .args(["build", "--quiet", "--target", "thumbv7em-none-eabihf", "--manifest-path"])
        .arg(dir.join("Cargo.toml"))
        .status()?;
    if status.success() { Ok(()) } else { Err("does not build without std".into()) }
}

pub fn check(dir: &Path) -> Result<Vec<String>, Error> {
    if !counts_allocations() {
        return Err("allocations are not counted; run module-check through lp-cli".into());
    }
    let name = dir.file_name().and_then(|name| name.to_str()).ok_or("not a module directory")?;
    let id = format!("lp.{name}");
    let descriptor = lp_engine::module(&id).ok_or_else(|| format!("{id} is not compiled in"))?;
    let module = module_number(&id).ok_or_else(|| format!("{id} has no number"))?;
    descriptor.check().map_err(|error| format!("{id}: {error:?}"))?;
    help(dir, descriptor)?;
    let presets = presets(dir, descriptor)?;
    sweep(descriptor, module)?;
    let logs = golden::logs(&dir.join("golden"))?;
    if logs.is_empty() {
        return Err(format!("{id} has no golden audio").into());
    }
    for log in &logs {
        golden::check(log)?;
    }
    builds_without_std(dir)?;
    let played = if is_sampled(descriptor) { ", a sample played in every mode" } else { "" };
    let mut report = vec![format!(
        "ok {id}: {} parameters, {presets} presets, {} goldens, no allocation, finite output, no_std{played}",
        descriptor.params.len(),
        logs.len()
    )];
    let memory = memory(descriptor, module);
    report.push(format!(
        "   {id}: one instance holds {} after it is built, beside the engine's own {}",
        size(memory.instance),
        size(memory.engine)
    ));
    if cfg!(debug_assertions) {
        report.push(format!("   {id}: CPU is only measured in release builds"));
    } else {
        let (defaults, costliest) = costliest(descriptor, module)?;
        let used = costliest.timing.share * 100.0;
        let budget = if descriptor.kind == Kind::Source { SOURCE_BUDGET } else { EFFECT_BUDGET };
        let worst = format!(
            "{used:.2}% of real time at its costliest, {} ({} of {} voices sounding); {:.2}% at its defaults",
            costliest.corner,
            costliest.timing.fewest_voices,
            voices(descriptor),
            defaults.share * 100.0
        );
        if costliest.timing.share > budget {
            return Err(format!("{id} uses {worst}, over its {:.0}% budget", budget * 100.0).into());
        }
        report.push(format!("   {id}: {worst}"));
        let voices = costliest.timing.share / plain_voice()?;
        let declared = descriptor.cost;
        if !cost_holds(declared, voices) {
            return Err(format!(
                "{id} declares its cost {declared:?} but costs {voices:.2} plain synth voices"
            )
            .into());
        }
        report.push(format!("   {id}: that is {voices:.2} plain synth voices, {declared:?}"));
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use lp_module::{Curve, Range, Unit, Visual};

    use super::*;

    #[test]
    fn a_declared_cost_holds_only_near_what_was_measured() {
        let just_light = Cost::MEDIUM_FROM * 0.9;
        let just_heavy = Cost::HEAVY_FROM * 1.1;
        assert!(cost_holds(Cost::Light, 0.0) && cost_holds(Cost::Light, just_light));
        assert!(cost_holds(Cost::Medium, just_light), "noise at the edge is forgiven");
        assert!(cost_holds(Cost::Medium, just_heavy) && cost_holds(Cost::Heavy, just_heavy));
        assert!(!cost_holds(Cost::Light, Cost::MEDIUM_FROM * COST_TOLERANCE));
        assert!(!cost_holds(Cost::Light, just_heavy) && !cost_holds(Cost::Heavy, just_light));
        assert!(!cost_holds(Cost::Medium, Cost::MEDIUM_FROM / COST_TOLERANCE * 0.99));
        assert!(cost_holds(Cost::Heavy, 50.0));
    }

    #[test]
    fn every_effect_falls_in_one_of_three_classes_and_they_are_not_all_the_same() {
        let effects = ["chorus", "compressor", "delay", "distortion", "drive", "filter", "grain"]
            .map(|name| lp_engine::module(&format!("lp.{name}")).expect("compiled in").cost);
        for class in [Cost::Light, Cost::Medium, Cost::Heavy] {
            assert!(effects.contains(&class), "no effect is {class:?}");
        }
    }

    #[test]
    fn a_preset_with_an_unknown_field_or_written_for_another_version_fails_the_check() {
        let descriptor = lp_engine::module("lp.delay").expect("the delay is compiled in");
        let version = descriptor.version;
        let text = |extra: &str| {
            format!(r#"{{"name": "Init", "module": "lp.delay", "version": {version}{extra}}}"#)
        };
        assert!(preset(&text(""), descriptor).is_ok());
        assert!(preset(&text(r#", "colour": 1"#), descriptor).is_err());
        let older =
            format!(r#"{{"name": "Init", "module": "lp.delay", "version": {}}}"#, version - 1);
        assert!(preset(&older, descriptor).is_err());
        assert!(preset(&text(r#", "source": {"no_such_knob": 0.5}"#), descriptor).is_err());
    }

    #[test]
    fn every_key_the_sweep_presses_is_let_go_before_the_next() {
        let mut random = Random(7);
        let mut fingers = Fingers::default();
        let mut down = Vec::new();
        let mut pressed = 0;
        for quantum in 0..4_000 {
            match fingers.at(quantum, &mut random) {
                Some((pitch, true)) => {
                    assert!(down.is_empty(), "{down:?} still held");
                    down.push(pitch);
                    pressed += 1;
                }
                Some((pitch, false)) => assert_eq!(down.pop(), Some(pitch)),
                None => {}
            }
        }
        assert_eq!((pressed, down.len()), (100, 0));
    }

    const fn param(id: u16, name: &'static str, default: f32, steps: Option<u16>) -> Param {
        Param {
            id: ParamId(id),
            name,
            unit: Unit::None,
            range: Range { min: 0.0, max: 1.0 },
            curve: Curve::Linear,
            default,
            steps,
            labels: &[],
            page: 0,
            main: true,
            visual: Visual::Level,
            help: name,
        }
    }

    const PARAMS: &[Param] = &[
        param(0, "Tone", 0.3, None),
        Param { labels: &["Saw", "Square", "Noise"], ..param(1, "Shape", 0.5, Some(3)) },
        param(2, "Voices", 0.0, Some(4)),
    ];

    fn settings(corners: &[Corner]) -> Vec<(&str, Vec<f32>)> {
        corners
            .iter()
            .map(|corner| {
                let ids: Vec<ParamId> = corner.values.iter().map(|(id, _)| *id).collect();
                assert_eq!(ids, [ParamId(0), ParamId(1), ParamId(2)], "{}", corner.name);
                (corner.name.as_str(), corner.values.iter().map(|(_, value)| *value).collect())
            })
            .collect()
    }

    #[test]
    fn beside_the_defaults_the_corners_are_both_ends_and_every_other_stepped_position() {
        let third = 1.0 / 3.0;
        assert_eq!(
            settings(&corners(PARAMS)),
            [
                ("every knob at its minimum", vec![0.0, 0.0, 0.0]),
                ("every knob at its maximum", vec![1.0, 1.0, 1.0]),
                ("Shape at Saw", vec![0.3, 0.0, 0.0]),
                ("Shape at Noise", vec![0.3, 1.0, 0.0]),
                ("Voices at 2", vec![0.3, 0.5, third]),
                ("Voices at 3", vec![0.3, 0.5, 2.0 * third]),
                ("Voices at 4", vec![0.3, 0.5, 1.0]),
            ]
        );
    }

    fn corner(name: &str) -> Corner {
        Corner { name: name.to_owned(), values: Vec::new() }
    }

    #[test]
    fn the_figure_is_the_costliest_corner_and_names_it() {
        let shares = [("every knob at its maximum", 0.031), ("Shape at Noise", 0.022)];
        let all: Vec<Corner> = shares.iter().map(|(name, _)| corner(name)).collect();
        let at_defaults = Timing { share: 0.010, fewest_voices: 8 };
        let costliest = worst(at_defaults, &all, |corner| {
            let share =
                shares.iter().find(|(name, _)| *name == corner.name).map(|(_, share)| *share);
            Ok(Timing { share: share.expect("a known corner"), fewest_voices: 8 })
        })
        .expect("every corner measured");
        assert_eq!(costliest.corner, "every knob at its maximum");
        assert!((costliest.timing.share - 0.031).abs() < 1e-12);
    }

    #[test]
    fn the_defaults_are_the_figure_when_no_corner_costs_more() {
        let at_defaults = Timing { share: 0.040, fewest_voices: 8 };
        let costliest = worst(at_defaults, &[corner("Shape at Noise")], |_| {
            Ok(Timing { share: 0.022, fewest_voices: 8 })
        })
        .expect("every corner measured");
        assert_eq!(costliest.corner, DEFAULTS);
        assert!((costliest.timing.share - 0.040).abs() < 1e-12);
    }

    #[test]
    fn a_corner_that_fails_fails_the_check_and_is_named() {
        let at_defaults = Timing { share: 0.01, fewest_voices: 8 };
        let all = [corner("Shape at Noise"), corner("every knob at its minimum")];
        let costliest = worst(at_defaults, &all, |corner| {
            if corner.name == "Shape at Noise" {
                Ok(at_defaults)
            } else {
                Err("produced NaN or infinity".into())
            }
        });
        let error = costliest.err().map(|error| error.to_string());
        assert_eq!(error.as_deref(), Some("every knob at its minimum: produced NaN or infinity"));
    }

    #[test]
    fn the_cost_of_every_source_is_that_of_sounding_voices() {
        for descriptor in lp_engine::modules() {
            let module = module_number(descriptor.id).expect("a number");
            let defaults = Corner::every(DEFAULTS, descriptor.params, |param| param.default);
            let timing = cost(descriptor, module, &defaults).expect("a measurement");
            assert_eq!(timing.fewest_voices, u32::from(voices(descriptor)), "{}", descriptor.id);
        }
    }
}
