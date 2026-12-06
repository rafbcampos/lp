use std::fs;
use std::path::{Path, PathBuf};

use lp_cli::{golden, synthetic};
use lp_engine::command::*;
use lp_engine::log::CommandLog;
use lp_engine::{module_number, params};
use lp_module::ParamId;

fn on(pitch: u8, velocity: u8) -> Command {
    Command::NoteOn(NoteOn { pitch, velocity })
}

fn off(pitch: u8) -> Command {
    Command::NoteOff(NoteOff { pitch })
}

fn cases() -> Vec<(&'static str, CommandLog)> {
    let mut single = CommandLog::new(48_000);
    single.at(0, &[on(69, 100)]).at(24_000, &[off(69)]);

    let mut chord = CommandLog::new(72_000);
    chord
        .at(0, &[on(48, 110)])
        .at(6_016, &[on(55, 90)])
        .at(12_032, &[on(64, 70)])
        .at(24_000, &[on(48, 127)])
        .at(36_096, &[off(48), off(55)])
        .at(48_000, &[off(64)]);

    vec![("single-note", single), ("chord-and-retrigger", chord)]
}

fn parameter(module: &str, help: &str) -> ParamId {
    let descriptor = lp_engine::module(module);
    let params = descriptor.map_or(&[][..], |descriptor| descriptor.params);
    let param = params.iter().find(|param| param.help == help);
    param.unwrap_or_else(|| panic!("{module} has no {help}")).id
}

fn instrument(instrument: u16, id: &str) -> Command {
    let module = module_number(id).expect("compiled in");
    Command::SetInstrument(SetInstrument { instrument: InstrumentId(instrument), module })
}

fn source(instrument: u16, param: ParamId, value: f32) -> Command {
    Command::SetParam(SetParam {
        place: ParamPlace::InstrumentSource(InstrumentId(instrument)),
        param,
        value,
    })
}

fn melodic(track: u8, number: u16) -> Command {
    Command::SetTrack(SetTrack {
        track: TrackId(track),
        kind: TRACK_MELODIC,
        instrument: InstrumentId(number),
    })
}

fn kit(track: u8) -> Command {
    Command::SetTrack(SetTrack {
        track: TrackId(track),
        kind: TRACK_KIT,
        instrument: InstrumentId::NONE,
    })
}

fn kit_row(track: u8, row: u8, instrument: u16, choke: u8) -> Command {
    Command::SetKitRow(SetKitRow {
        track: TrackId(track),
        row: RowId(row),
        instrument: InstrumentId(instrument),
        choke: ChokeGroup(choke),
    })
}

fn clip(clip: u16, length: u32, notes: &[(u8, u8, i32, u32)]) -> Vec<Command> {
    let mut commands = vec![Command::ClipBegin(ClipBegin { clip: ClipId(clip), length })];
    commands
        .extend(notes.iter().map(|(lane, pitch, tick, gate)| note(*lane, *pitch, *tick, *gate)));
    commands.push(Command::ClipEnd);
    commands
}

fn pattern(clips: &[u16], swing_delay: u16) -> Command {
    let mut slots = [ClipId::NONE; TRACKS];
    for (slot, clip) in slots.iter_mut().zip(clips) {
        *slot = ClipId(*clip);
    }
    Command::SetPattern(SetPattern {
        pattern: PatternId(0),
        length: 3_840,
        bar: 3_840,
        swing_interval: 240,
        swing_delay,
        clips: slots,
    })
}

fn live(pitch: u8, velocity: u8) -> Command {
    Command::LiveNoteOn(LiveNoteOn { track: TrackId(0), row: RowId(0), pitch, velocity })
}

fn live_off(pitch: u8) -> Command {
    Command::LiveNoteOff(LiveNoteOff { track: TrackId(0), row: RowId(0), pitch })
}

fn swung_pattern() -> CommandLog {
    let mut setup = vec![
        instrument(0, "lp.va"),
        instrument(1, "lp.drum"),
        melodic(0, 0),
        kit(1),
        kit_row(1, 0, 1, 0),
        kit_row(1, 1, 1, 0),
        Command::SetTempo(SetTempo { cbpm: 12_650 }),
    ];
    setup.extend(clip(0, 0, &[(0, 45, 0, 200), (0, 57, 240, 100), (0, 48, 730, 400)]));
    setup.extend(clip(1, 1_200, &[(0, 36, 0, 60), (1, 42, 240, 60), (0, 36, 480, 60)]));
    setup.push(pattern(&[0, 1], 60));
    let mut log = CommandLog::new(240_000);
    log.at(0, &setup)
        .at(1_024, &[Command::Play(Play { pattern: PatternId(0), seed: 7 })])
        .at(40_000, &[live(64, 90)])
        .at(52_000, &[live_off(64)])
        .at(90_000, &[Command::Stop]);
    log
}

fn insert(chain: ChainPlace, slot: u8, id: &str) -> Command {
    let module = module_number(id).expect("compiled in");
    Command::SetInsert(SetInsert { chain, slot: SlotId(slot), module })
}

fn set(place: ParamPlace, param: ParamId, value: f32) -> Command {
    Command::SetParam(SetParam { place, param, value })
}

fn lock(target: LockTarget, param: ParamId, value: f32, relative: bool) -> Command {
    Command::ClipLock(ClipLock { target, param, value, relative, ramp: false, random: 0.0 })
}

fn note(lane: u8, pitch: u8, tick: i32, gate: u32) -> Command {
    Command::ClipNote(ClipNote {
        lane: RowId(lane),
        pitch,
        velocity: 100,
        tick,
        gate,
        instrument: InstrumentId::NONE,
    })
}

const TRACK: TrackId = TrackId(0);
const CLOSED_HAT: f32 = 4.0 / 7.0;
const OPEN_HAT: f32 = 5.0 / 7.0;
const CLAP: f32 = 6.0 / 7.0;
const FIRST: ChainPlace = ChainPlace::Track(TRACK);
const BUS_A: BusId = BusId(0);
const BUS_B: BusId = BusId(1);

fn play(pattern: u16) -> Command {
    Command::Play(Play { pattern: PatternId(pattern), seed: 3 })
}

fn locks() -> CommandLog {
    let feedback = parameter("lp.delay", "feedback");
    let shape = parameter("lp.va", "shape");
    let steps: [&[Command]; 6] = [
        &[],
        &[lock(LockTarget::Source, shape, 1.0, false)],
        &[
            lock(LockTarget::Shell, params::CUTOFF, -0.5, true),
            lock(LockTarget::Shell, params::RELEASE, 0.2, false),
        ],
        &[
            lock(LockTarget::TrackMix, params::MIX_PAN, 0.1, false),
            lock(LockTarget::TrackEq, ParamId(1), 0.9, false),
        ],
        &[
            lock(LockTarget::Insert(SlotId(0)), feedback, 0.3, true),
            lock(LockTarget::BusInsert(BUS_A, SlotId(0)), feedback, 0.7, false),
        ],
        &[lock(LockTarget::MasterInsert(SlotId(0)), feedback, 0.5, false)],
    ];
    let mut setup = vec![
        instrument(0, "lp.va"),
        melodic(0, 0),
        insert(FIRST, 0, "lp.delay"),
        insert(ChainPlace::Bus(BUS_A), 0, "lp.delay"),
        insert(ChainPlace::Master, 0, "lp.delay"),
        set(ParamPlace::TrackMix(TRACK), params::MIX_SEND_A, 0.6),
        Command::ClipBegin(ClipBegin { clip: ClipId(0), length: 1_440 }),
    ];
    for (step, locks) in (0_i32..).zip(steps) {
        setup.push(note(0, 50, step * 240, 120));
        setup.extend_from_slice(locks);
    }
    setup.extend([Command::ClipEnd, pattern(&[0], 0), play(0)]);
    let mut log = CommandLog::new(84_000);
    log.at(0, &setup).at(48_000, &[Command::Stop]);
    log
}

fn eq() -> CommandLog {
    let boosted = |place, value| {
        (0..params::EQ_BANDS).filter_map(move |band| {
            let id = u16::try_from(band * params::EQ_BAND_PARAMS + 1).ok()?;
            Some(set(place, ParamId(id), if band % 2 == 0 { value } else { 1.0 - value }))
        })
    };
    let mut setup = vec![
        instrument(0, "lp.va"),
        melodic(0, 0),
        set(ParamPlace::TrackMix(TRACK), params::MIX_SEND_B, 1.0),
        live(43, 110),
    ];
    setup.extend(boosted(ParamPlace::TrackEq(TRACK), 0.9));
    setup.extend(boosted(ParamPlace::BusEq(BUS_B), 0.2));
    setup.extend(boosted(ParamPlace::MasterEq, 0.7));
    let mut log = CommandLog::new(60_000);
    log.at(0, &setup)
        .at(16_000, &[set(ParamPlace::TrackEq(TRACK), ParamId(3), 0.8)])
        .at(30_000, &[live_off(43)]);
    log
}

fn limiter() -> CommandLog {
    let mut setup = vec![instrument(0, "lp.va"), melodic(0, 0)];
    setup.push(set(ParamPlace::TrackMix(TRACK), params::MIX_LEVEL, 1.0));
    setup.push(set(ParamPlace::InstrumentShell(InstrumentId(0)), params::LEVEL, 1.0));
    setup.extend([36, 43, 48, 52, 55, 60].map(|pitch| live(pitch, 127)));
    let mut log = CommandLog::new(60_000);
    log.at(0, &setup).at(24_000, &[36, 43, 48, 52, 55, 60].map(live_off));
    log
}

fn sends_and_buses() -> CommandLog {
    let row = |row| ParamPlace::KitRowMix(TrackId(1), RowId(row));
    let mut log = CommandLog::new(96_000);
    log.at(
        0,
        &[
            instrument(0, "lp.va"),
            instrument(1, "lp.drum"),
            melodic(0, 0),
            kit(1),
            kit_row(1, 0, 1, 0),
            kit_row(1, 1, 1, 1),
            insert(ChainPlace::Bus(BUS_A), 0, "lp.reverb"),
            insert(ChainPlace::Bus(BUS_B), 0, "lp.delay"),
            set(ParamPlace::TrackMix(TRACK), params::MIX_SEND_A, 0.7),
            set(ParamPlace::TrackMix(TRACK), params::MIX_PAN, 0.8),
            set(row(0), params::MIX_SEND_B, 0.8),
            set(row(1), params::MIX_LEVEL, 0.7),
            set(row(1), params::MIX_PAN, 0.2),
        ],
    )
    .at(4_096, &[live(57, 100)])
    .at(9_600, &[live_off(57)])
    .at(
        14_400,
        &[0, 1].map(|row| {
            Command::LiveNoteOn(LiveNoteOn {
                track: TrackId(1),
                row: RowId(row),
                pitch: 36,
                velocity: 110,
            })
        }),
    )
    .at(40_000, &[set(ParamPlace::TrackMix(TRACK), params::MIX_SEND_A, 0.0), live(62, 90)])
    .at(50_000, &[live_off(62)]);
    log
}

fn inserts() -> CommandLog {
    let mix = |slot, bypass, wet| {
        Command::SetInsertMix(SetInsertMix { chain: FIRST, slot: SlotId(slot), bypass, wet })
    };
    let removed = SetInsert { chain: FIRST, slot: SlotId(2), module: ModuleNumber::NONE };
    let mut log = CommandLog::new(96_000);
    log.at(
        0,
        &[
            instrument(0, "lp.va"),
            melodic(0, 0),
            insert(FIRST, 0, "lp.delay"),
            insert(FIRST, 2, "lp.reverb"),
            mix(0, false, 0.4),
            mix(2, false, 0.5),
        ],
    )
    .at(4_096, &[live(52, 110)])
    .at(16_000, &[live_off(52)])
    .at(24_000, &[mix(0, true, 0.4), live(59, 100)])
    .at(36_000, &[insert(FIRST, 0, "lp.reverb"), live_off(59)])
    .at(48_000, &[Command::SetInsert(removed), live(64, 100)])
    .at(60_000, &[mix(0, false, 1.0), live_off(64)]);
    log
}

fn numbered(number: u16, clips: &[u16], swing_delay: u16) -> Command {
    match pattern(clips, swing_delay) {
        Command::SetPattern(set) => {
            Command::SetPattern(SetPattern { pattern: PatternId(number), ..set })
        }
        other => other,
    }
}

fn song_row(row: u16, pattern: u16, repeats: u8, muted_tracks: u16, transpose: i8) -> Command {
    Command::SetSongRow(SetSongRow {
        row,
        pattern: PatternId(pattern),
        repeats,
        muted_tracks,
        transpose,
        fill: 0,
    })
}

fn song_mode() -> CommandLog {
    let mut setup = vec![
        instrument(0, "lp.va"),
        instrument(1, "lp.drum"),
        melodic(0, 0),
        kit(1),
        kit_row(1, 0, 1, 0),
        Command::SetTempo(SetTempo { cbpm: 23_950 }),
        numbered(0, &[0, 1], 60),
        numbered(1, &[2, 1], 0),
        song_row(0, 0, 2, 0b10, 0),
        song_row(1, 9, 4, 0, 0),
        song_row(2, 1, 1, 0, -5),
        song_row(3, 0, 1, 0b01, 0),
        song_row(4, 1, 4, 0b10, 7),
        Command::SetSongLength(SetSongLength { rows: 5 }),
    ];
    setup.extend(clip(0, 0, &[(0, 45, 0, 200), (0, 57, 240, 200), (0, 52, 1_920, 3_000)]));
    setup.extend(clip(1, 960, &[(0, 36, 0, 60), (0, 36, -100, 60), (0, 36, 720, 60)]));
    setup.extend(clip(2, 1_200, &[(0, 60, -240, 200), (0, 48, 0, 200), (0, 55, 480, 5_000)]));
    let mut log = CommandLog::new(330_000);
    log.at(0, &setup)
        .at(1_024, &[Command::PlaySong(PlaySong { row: 0, seed: 3, run: 11 })])
        .at(60_000, &[live(64, 90)])
        .at(66_000, &[live_off(64)])
        .at(215_000, &[song_row(4, 1, 2, 0b10, 7)]);
    log
}

fn pattern_queueing() -> CommandLog {
    let mut setup = vec![
        instrument(0, "lp.va"),
        melodic(0, 0),
        Command::SetTempo(SetTempo { cbpm: 24_000 }),
        numbered(0, &[0], 0),
        numbered(1, &[1], 0),
    ];
    setup.extend(clip(0, 0, &[(0, 45, 0, 200), (0, 57, -120, 100), (0, 52, 1_920, 3_000)]));
    setup.extend(clip(1, 960, &[(0, 48, 0, 200), (0, 60, -240, 200), (0, 55, 480, 200)]));
    setup.push(play(0));
    let mut log = CommandLog::new(150_000);
    log.at(0, &setup)
        .at(20_000, &[Command::QueuePattern(QueuePattern { pattern: PatternId(1) })])
        .at(60_000, &[Command::QueuePattern(QueuePattern { pattern: PatternId(0) })])
        .at(130_000, &[Command::Stop]);
    log
}

fn choke_groups() -> CommandLog {
    let model = parameter("lp.drum", "model");
    let hit = |row| {
        Command::LiveNoteOn(LiveNoteOn { track: TRACK, row: RowId(row), pitch: 36, velocity: 110 })
    };
    let mut log = CommandLog::new(144_000);
    log.at(
        0,
        &[
            instrument(0, "lp.drum"),
            instrument(1, "lp.drum"),
            instrument(2, "lp.drum"),
            kit(0),
            kit_row(0, 0, 0, 1),
            kit_row(0, 1, 1, 1),
            kit_row(0, 2, 2, 2),
            source(0, model, CLOSED_HAT),
            source(1, model, OPEN_HAT),
            source(1, parameter("lp.drum", "decay"), 1.0),
            source(2, model, CLAP),
        ],
    )
    .at(4_096, &[hit(1), hit(2)])
    .at(8_000, &[hit(0)])
    .at(20_000, &[hit(1)])
    .at(30_000, &[hit(2)])
    .at(40_000, &[hit(1)])
    .at(48_000, &[hit(0), hit(2)]);
    log
}

fn mono_with_glide() -> CommandLog {
    let shell = |param, value| set(ParamPlace::InstrumentShell(InstrumentId(0)), param, value);
    let mut log = CommandLog::new(96_000);
    log.at(
        0,
        &[
            instrument(0, "lp.va"),
            melodic(0, 0),
            shell(params::VOICE_MODE, 0.5),
            shell(params::GLIDE, 0.15),
        ],
    )
    .at(4_096, &[live(40, 110)])
    .at(16_000, &[live(52, 90)])
    .at(28_000, &[live_off(52)])
    .at(34_000, &[live(45, 110)])
    .at(44_000, &[shell(params::VOICE_MODE, 1.0), live(57, 100)])
    .at(60_000, &[live_off(57), live_off(45)]);
    log
}

fn struck(pitch: u8, step: i32, gate: u32, velocity: u8) -> Command {
    Command::ClipNote(ClipNote {
        lane: RowId(0),
        pitch,
        velocity,
        tick: step * 240,
        gate,
        instrument: InstrumentId::NONE,
    })
}

fn acid_line() -> CommandLog {
    let shell = |param, value| set(ParamPlace::InstrumentShell(InstrumentId(0)), param, value);
    let acid = |help, value| source(0, parameter("lp.acid", help), value);
    let line: [(u8, u8); 16] = [
        (36, 127),
        (36, 127),
        (48, 127),
        (36, 90),
        (43, 127),
        (43, 127),
        (36, 127),
        (39, 90),
        (36, 127),
        (36, 127),
        (36, 127),
        (36, 127),
        (46, 90),
        (36, 127),
        (48, 127),
        (36, 90),
    ];
    let mut setup = vec![
        instrument(0, "lp.acid"),
        melodic(0, 0),
        shell(params::VOICE_MODE, 1.0),
        shell(params::VELOCITY, 0.0),
        acid("accent", 1.0),
        acid("env_mod", 0.6),
        acid("resonance", 0.8),
        Command::ClipBegin(ClipBegin { clip: ClipId(0), length: 3_840 }),
    ];
    setup.extend((0_i32..).zip(line).map(|(step, (pitch, velocity))| {
        let gate = if step == 9 { 300 } else { 120 };
        struck(pitch, step, gate, velocity)
    }));
    setup.extend([Command::ClipEnd, pattern(&[0], 0), play(0)]);
    let mut log = CommandLog::new(120_000);
    log.at(0, &setup).at(96_000, &[Command::Stop]);
    log
}

fn mono_self_enveloped() -> CommandLog {
    let shell =
        |number, param, value| set(ParamPlace::InstrumentShell(InstrumentId(number)), param, value);
    let mut setup = vec![
        instrument(0, "lp.string"),
        melodic(0, 0),
        shell(0, params::VOICE_MODE, 0.5),
        instrument(1, "lp.drum"),
        melodic(1, 1),
        shell(1, params::VOICE_MODE, 0.5),
        instrument(2, "lp.string"),
        melodic(2, 2),
        shell(2, params::VOICE_MODE, 1.0),
        source(0, parameter("lp.string", "decay"), 0.0),
        source(2, parameter("lp.string", "decay"), 0.0),
        Command::ClipBegin(ClipBegin { clip: ClipId(0), length: 3_840 }),
    ];
    let strings: [(u8, u32); 8] =
        [(48, 120), (55, 300), (52, 120), (60, 300), (48, 300), (50, 120), (55, 120), (43, 300)];
    setup.extend(
        (0_i32..).zip(strings).map(|(step, (pitch, gate))| struck(pitch, step * 2, gate, 110)),
    );
    setup.push(Command::ClipEnd);
    setup.push(Command::ClipBegin(ClipBegin { clip: ClipId(1), length: 3_840 }));
    setup.extend((0..16).map(|step| struck(36, step, 60, 100 + u8::try_from(step).unwrap_or(0))));
    setup.push(Command::ClipEnd);
    setup.extend(clip(2, 3_840, &[(0, 60, 0, 600), (0, 64, 480, 600), (0, 67, 960, 300)]));
    setup.extend([pattern(&[0, 1, 2], 0), play(0)]);
    let mut log = CommandLog::new(192_000);
    log.at(0, &setup).at(96_000, &[Command::Stop]);
    log
}

fn shell_ladder() -> CommandLog {
    let shell = |param, value| set(ParamPlace::InstrumentShell(InstrumentId(0)), param, value);
    let mut log = CommandLog::new(96_000);
    log.at(
        0,
        &[
            instrument(0, "lp.va"),
            melodic(0, 0),
            shell(params::FILTER_MODE, 1.0),
            shell(params::CUTOFF, 0.35),
            shell(params::RESONANCE, 0.8),
            shell(params::DRIVE, 0.5),
            shell(params::KEY_TRACK, 1.0),
        ],
    )
    .at(4_096, &[live(36, 120)])
    .at(24_000, &[shell(params::CUTOFF, 0.6), live(60, 90)])
    .at(40_000, &[shell(params::RESONANCE, 1.0), live_off(36)])
    .at(60_000, &[live_off(60)]);
    log
}

fn filter_ladder() -> CommandLog {
    let mut log = effect_module("lp.filter");
    let place = ParamPlace::TrackInsert(TrackId(0), SlotId(0));
    let filter = |help, value| set(place, parameter("lp.filter", help), value);
    log.at(0, &[filter("type", 1.0), filter("resonance", 0.8), filter("drive", 0.6)])
        .at(6_000, &[filter("cutoff", 0.4)]);
    log
}

fn source_module(id: &str, sweep: &str) -> CommandLog {
    let mut log = CommandLog::new(240_000);
    log.at(0, &[instrument(0, id), melodic(0, 0)])
        .at(4_096, &[live(36, 120)])
        .at(24_000, &[source(0, parameter(id, sweep), 0.9), live(48, 60)])
        .at(40_000, &[live_off(36)])
        .at(60_000, &[live_off(48), source(0, parameter(id, sweep), 0.1), live(60, 100)])
        .at(80_000, &[live_off(60)]);
    log
}

fn acid_slide_and_accent() -> CommandLog {
    let shell = |param, value| set(ParamPlace::InstrumentShell(InstrumentId(0)), param, value);
    let mut log = CommandLog::new(96_000);
    log.at(
        0,
        &[
            instrument(0, "lp.acid"),
            melodic(0, 0),
            shell(params::VOICE_MODE, 1.0),
            shell(params::VELOCITY, 0.0),
        ],
    )
    .at(4_096, &[live(36, 90)])
    .at(10_000, &[live(48, 90)])
    .at(10_112, &[live_off(36)])
    .at(16_000, &[live_off(48)])
    .at(22_000, &[live(43, 120)])
    .at(28_000, &[live_off(43)])
    .at(34_000, &[live(43, 120)])
    .at(40_000, &[live(46, 120)])
    .at(40_112, &[live_off(43)])
    .at(46_000, &[live_off(46)]);
    log
}

fn effect_module(id: &str) -> CommandLog {
    let module = module_number(id).expect("compiled in");
    let mut log = CommandLog::new(144_000);
    log.at(
        0,
        &[
            instrument(0, "lp.va"),
            melodic(0, 0),
            Command::SetInsert(SetInsert {
                chain: ChainPlace::Track(TrackId(0)),
                slot: SlotId(0),
                module,
            }),
        ],
    )
    .at(4_096, &[live(57, 110)])
    .at(9_600, &[live_off(57)]);
    log
}

fn effect_module_set_to(id: &str, help: &str, value: f32) -> CommandLog {
    let mut log = effect_module(id);
    let place = ParamPlace::TrackInsert(TrackId(0), SlotId(0));
    log.at(0, &[set(place, parameter(id, help), value)]);
    log
}

fn sampler(number: u16) -> [Command; 3] {
    let shell = |param: ParamId, value: f32| {
        set(ParamPlace::InstrumentShell(InstrumentId(number)), param, value)
    };
    [instrument(number, "lp.sampler"), shell(params::ATTACK, 0.0), shell(params::SUSTAIN, 1.0)]
}

fn told(instrument: u16, sample: u16, mode: SampleMode, slices: &[u32]) -> Vec<Command> {
    let mut commands = vec![Command::SamplerBegin(SamplerBegin {
        instrument: InstrumentId(instrument),
        sample: SampleId(sample),
        mode,
    })];
    commands
        .extend(slices.iter().map(|frame| Command::SamplerSlice(SamplerSlice { frame: *frame })));
    commands.push(Command::SamplerEnd);
    commands
}

fn sampled(instrument: u16, help: &str, value: f32) -> Command {
    source(instrument, parameter("lp.sampler", help), value)
}

fn played(track: u8, pitch: u8) -> Command {
    Command::LiveNoteOn(LiveNoteOn { track: TrackId(track), row: RowId(0), pitch, velocity: 110 })
}

fn let_go(track: u8, pitch: u8) -> Command {
    Command::LiveNoteOff(LiveNoteOff { track: TrackId(track), row: RowId(0), pitch })
}

const PITCHED_AT_60: SampleMode = SampleMode::Pitched { root: 60 };

fn pitched_sampler() -> CommandLog {
    let voice = synthetic::bursts(6, 2_000, false);
    let mut log = CommandLog::new(48_000);
    log.at(0, &sampler(0)).at(0, &[melodic(0, 0)]).at(0, &told(0, 0, PITCHED_AT_60, &[]));
    voice.load(&mut log, 0, SampleId(0));
    log.at(2_048, &[played(0, 60)])
        .at(8_000, &[let_go(0, 60), played(0, 72)])
        .at(14_000, &[let_go(0, 72), played(0, 48)])
        .at(26_000, &[let_go(0, 48), played(0, 67), played(0, 53)])
        .at(30_000, &[sampled(0, "pitch", 0.75)])
        .at(38_000, &[let_go(0, 67), let_go(0, 53)]);
    log
}

fn looped_sampler() -> CommandLog {
    let voice = synthetic::bursts(6, 2_000, true);
    let looped = [sampled(0, "start", 0.1), sampled(0, "end", 0.3), sampled(0, "loop", 1.0)];
    let mut log = CommandLog::new(48_000);
    log.at(0, &sampler(0))
        .at(0, &[melodic(0, 0)])
        .at(0, &told(0, 0, PITCHED_AT_60, &[]))
        .at(0, &looped);
    voice.load(&mut log, 0, SampleId(0));
    log.at(2_048, &[played(0, 55)])
        .at(14_000, &[sampled(0, "pitch", 0.7)])
        .at(26_000, &[sampled(0, "loop", 0.0)])
        .at(30_000, &[let_go(0, 55), sampled(0, "loop", 1.0), played(0, 64)])
        .at(40_000, &[let_go(0, 64)]);
    log
}

fn reversed_sampler() -> CommandLog {
    let hit = synthetic::bursts(3, 3_000, true);
    let mut log = CommandLog::new(40_000);
    log.at(0, &sampler(0))
        .at(0, &[melodic(0, 0)])
        .at(0, &told(0, 0, PITCHED_AT_60, &[]))
        .at(0, &[sampled(0, "reverse", 1.0)]);
    hit.load(&mut log, 0, SampleId(0));
    log.at(2_048, &[played(0, 60)])
        .at(12_000, &[let_go(0, 60), sampled(0, "start", 0.4), played(0, 65)])
        .at(20_000, &[let_go(0, 65)]);
    log
}

fn sliced_sampler() -> CommandLog {
    let voice = synthetic::bursts(6, 2_000, false);
    let hit = synthetic::bursts(1, 3_000, true);
    let mut log = CommandLog::new(64_000);
    log.at(0, &sampler(0)).at(0, &sampler(1));
    log.at(0, &[melodic(0, 0), kit(1), kit_row(1, 0, 1, 0)])
        .at(0, &told(0, 0, SampleMode::Sliced, &voice.starts))
        .at(0, &told(1, 1, SampleMode::Sliced, &[]));
    voice.load(&mut log, 0, SampleId(0));
    hit.load(&mut log, 0, SampleId(1));
    log.at(2_048, &[played(0, 36)])
        .at(6_000, &[played(0, 38)])
        .at(10_000, &[played(0, 41), played(0, 50)])
        .at(14_000, &[let_go(0, 36), let_go(0, 38), let_go(0, 41), let_go(0, 50)])
        .at(16_000, &[played(1, 36)])
        .at(16_512, &[let_go(1, 36)]);
    let master = Command::RecordStart(RecordStart { source: RecordSource::Master });
    let track = Command::RecordStart(RecordStart { source: RecordSource::Track(TrackId(0)) });
    log.at(30_000, &[master, played(1, 36), played(0, 39)])
        .at(34_000, &[played(0, 37)])
        .at(38_000, &[Command::RecordStop, track, played(1, 36), played(0, 40)])
        .at(42_048, &[Command::RecordStop]);
    log
}

fn sampler_module() -> CommandLog {
    let bursts = synthetic::bursts(4, 3_000, true);
    let pitched = SampleMode::Pitched { root: 48 };
    let mut log = CommandLog::new(80_000);
    log.at(0, &sampler(0)).at(0, &[melodic(0, 0)]).at(0, &told(0, 0, pitched, &bursts.starts));
    bursts.load(&mut log, 0, SampleId(0));
    log.at(2_048, &[live(48, 120)]).at(12_000, &[live_off(48)]);
    let looped =
        [sampled(0, "start", 0.25), sampled(0, "end", 0.5), sampled(0, "loop", 1.0), live(55, 100)];
    log.at(14_080, &looped)
        .at(18_000, &[sampled(0, "pitch", 0.75)])
        .at(26_000, &[sampled(0, "pitch", 0.4)])
        .at(34_000, &[live_off(55)]);
    log.at(52_000, &told(0, 0, SampleMode::Sliced, &bursts.starts))
        .at(52_000, &[sampled(0, "start", 0.0), sampled(0, "end", 1.0), sampled(0, "pitch", 0.5)])
        .at(52_128, &[live(36, 120)])
        .at(56_000, &[live(38, 100)])
        .at(60_000, &[live(39, 127)])
        .at(64_000, &[live(37, 127), sampled(0, "reverse", 1.0)])
        .at(66_000, &[live(36, 90)]);
    log
}

fn main_parameter(id: &str) -> &'static str {
    let descriptor = lp_engine::module(id);
    let params = descriptor.map_or(&[][..], |descriptor| descriptor.params);
    params.iter().find(|param| param.main).map(|param| param.help).expect("a main parameter")
}

fn module_cases() -> Vec<(&'static str, Vec<(&'static str, CommandLog)>)> {
    vec![
        ("va", vec![("notes-and-sweep", source_module("lp.va", main_parameter("lp.va")))]),
        ("drum", vec![("notes-and-sweep", source_module("lp.drum", main_parameter("lp.drum")))]),
        ("fm", vec![("notes-and-sweep", source_module("lp.fm", "amount"))]),
        ("wavetable", vec![("notes-and-sweep", source_module("lp.wavetable", "position"))]),
        (
            "acid",
            vec![
                ("notes-and-sweep", source_module("lp.acid", main_parameter("lp.acid"))),
                ("slide-and-accent", acid_slide_and_accent()),
            ],
        ),
        (
            "string",
            vec![("notes-and-sweep", source_module("lp.string", main_parameter("lp.string")))],
        ),
        ("pad", vec![("notes-and-sweep", source_module("lp.pad", main_parameter("lp.pad")))]),
        ("sampler", vec![("notes-and-sweep", sampler_module())]),
        ("reverb", vec![("one-note", effect_module("lp.reverb"))]),
        ("delay", vec![("one-note", effect_module("lp.delay"))]),
        (
            "chorus",
            vec![
                ("one-note", effect_module("lp.chorus")),
                ("ensemble", effect_module_set_to("lp.chorus", "mode", 1.0)),
            ],
        ),
        (
            "drive",
            vec![
                ("one-note", effect_module("lp.drive")),
                ("tube", effect_module_set_to("lp.drive", "type", 0.5)),
                ("console", effect_module_set_to("lp.drive", "type", 1.0)),
            ],
        ),
        (
            "distortion",
            vec![
                ("one-note", effect_module("lp.distortion")),
                ("fold", effect_module_set_to("lp.distortion", "type", 1.0 / 3.0)),
                ("rate", effect_module_set_to("lp.distortion", "type", 2.0 / 3.0)),
                ("bits", effect_module_set_to("lp.distortion", "type", 1.0)),
            ],
        ),
        ("filter", vec![("one-note", effect_module("lp.filter")), ("ladder", filter_ladder())]),
        ("compressor", vec![("one-note", effect_module("lp.compressor"))]),
        ("space", vec![("one-note", effect_module("lp.space"))]),
        ("resonator", vec![("one-note", effect_module("lp.resonator"))]),
        ("grain", vec![("one-note", effect_module("lp.grain"))]),
    ]
}

fn check_cases(dir: &Path, cases: &[(&str, CommandLog)]) {
    let bless = std::env::var_os("LP_BLESS").is_some();
    for (name, log) in cases {
        let path = dir.join(name).with_extension(golden::LOG_EXTENSION);
        if bless {
            fs::create_dir_all(dir).expect("golden directory");
            fs::write(&path, log.encode()).expect("write log");
            golden::bless(&path).expect("write references");
        }
        let committed = fs::read(&path).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(committed, log.encode(), "{name}: the committed log is not this case");
        if let Err(error) = golden::check(&path) {
            panic!("{error}");
        }
    }
    let committed = golden::logs(dir).expect("golden directory").len();
    assert_eq!(committed, cases.len(), "a committed log has no case here");
}

#[test]
fn engine_goldens_match() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../lp-engine/golden");
    let mut all = cases();
    all.extend([
        ("swung-pattern", swung_pattern()),
        ("locks", locks()),
        ("eq", eq()),
        ("limiter", limiter()),
        ("sends-and-buses", sends_and_buses()),
        ("inserts", inserts()),
        ("pattern-queueing", pattern_queueing()),
        ("choke-groups", choke_groups()),
        ("mono-with-glide", mono_with_glide()),
        ("acid-line", acid_line()),
        ("mono-self-enveloped", mono_self_enveloped()),
        ("shell-ladder", shell_ladder()),
        ("song-mode", song_mode()),
        ("sampler-pitched", pitched_sampler()),
        ("sampler-looped", looped_sampler()),
        ("sampler-reversed", reversed_sampler()),
        ("sampler-sliced", sliced_sampler()),
    ]);
    check_cases(&dir, &all);
}

#[test]
fn module_goldens_match() {
    let modules = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../modules");
    for (module, cases) in module_cases() {
        check_cases(&modules.join(module).join("golden"), &cases);
    }
}
