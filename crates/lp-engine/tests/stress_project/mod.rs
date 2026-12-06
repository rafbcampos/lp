use lp_engine::command::{
    BusId, ChainPlace, ChokeGroup, ClipBegin, ClipId, ClipLock, ClipNote, Command, InstrumentId,
    LockTarget, ModuleNumber, ParamPlace, PatternId, Play, RowId, SetInsert, SetInsertMix,
    SetInstrument, SetKitRow, SetParam, SetPattern, SetTrack, SlotId, TRACK_KIT, TRACK_MELODIC,
    TRACKS, TrackId,
};
use lp_engine::params::{
    EQ_BAND_PARAMS, EQ_BANDS, MIX_LEVEL, MIX_PAN, MIX_SEND_A, MIX_SEND_B, RELEASE, SUSTAIN,
};
use lp_engine::{Limits, module, module_number};
use lp_module::ParamId;

pub const SETTLED_FRAMES: usize = 48_000;

const KIT: TrackId = TrackId(15);
const KIT_INSTRUMENT: InstrumentId = InstrumentId(15);
const BAR: u32 = 3_840;
const STEP: i32 = 240;
const CHORD: [u8; 4] = [0, 7, 12, 16];

fn set(place: ParamPlace, param: ParamId, value: f32) -> Command {
    Command::SetParam(SetParam { place, param, value })
}

fn parameter(id: &str, help: &str) -> ParamId {
    let params = module(id).map_or(&[][..], |descriptor| descriptor.params);
    params.iter().find(|param| param.help == help).map_or(ParamId(u16::MAX), |param| param.id)
}

pub const SPACE: [&str; 4] = ["lp.reverb", "lp.delay", "lp.reverb", "lp.delay"];
pub const MIXED: [&str; 4] = ["lp.distortion", "lp.delay", "lp.compressor", "lp.chorus"];

fn chain(place: ChainPlace, effects: [&str; 4]) -> Vec<Command> {
    let mut commands: Vec<Command> = (0..Limits::FULL.inserts)
        .zip(effects)
        .flat_map(|(slot, id)| {
            let slot = SlotId::from_index(usize::from(slot)).unwrap_or(SlotId::NONE);
            let module = module_number(id).unwrap_or(ModuleNumber::NONE);
            [
                Command::SetInsert(SetInsert { chain: place, slot, module }),
                Command::SetInsertMix(SetInsertMix { chain: place, slot, bypass: false, wet: 0.5 }),
            ]
        })
        .collect();
    let eq = match place {
        ChainPlace::Track(track) => ParamPlace::TrackEq(track),
        ChainPlace::Bus(bus) => ParamPlace::BusEq(bus),
        ChainPlace::Master => ParamPlace::MasterEq,
    };
    commands.extend((0..EQ_BANDS).filter_map(|band| {
        let gain = u16::try_from(band * EQ_BAND_PARAMS + 1).ok()?;
        Some(set(eq, ParamId(gain), if band % 2 == 0 { 0.6 } else { 0.4 }))
    }));
    commands
}

fn instrument(id: InstrumentId, module: &str) -> Command {
    let module = module_number(module).unwrap_or(ModuleNumber::NONE);
    Command::SetInstrument(SetInstrument { instrument: id, module })
}

fn melodic(track: TrackId) -> Vec<Command> {
    let id = InstrumentId(u16::from(track.0));
    let source =
        |help, value| set(ParamPlace::InstrumentSource(id), parameter("lp.va", help), value);
    let shell = |param, value| set(ParamPlace::InstrumentShell(id), param, value);
    let mut commands = vec![
        instrument(id, "lp.va"),
        Command::SetTrack(SetTrack { track, kind: TRACK_MELODIC, instrument: id }),
        source("unison", 1.0),
        source("sub", 0.8),
        source("sub_tone", 0.5),
        source("noise", 0.6),
        source("drift", 1.0),
        shell(SUSTAIN, 1.0),
        shell(RELEASE, 0.6),
    ];
    let clip = ClipId(u16::from(track.0));
    commands.push(Command::ClipBegin(ClipBegin { clip, length: 0 }));
    for step in 0..8_u8 {
        for interval in CHORD {
            commands.push(Command::ClipNote(ClipNote {
                lane: RowId(0),
                pitch: 36 + track.0 + interval + step % 3,
                velocity: 100,
                tick: i32::from(step) * 2 * STEP,
                gate: 480,
                instrument: InstrumentId::NONE,
            }));
            commands.extend(locks(f32::from(step) / 8.0));
        }
    }
    commands.push(Command::ClipEnd);
    commands
}

fn locks(value: f32) -> Vec<Command> {
    let feedback = parameter("lp.delay", "feedback");
    [
        (LockTarget::Source, parameter("lp.va", "shape")),
        (LockTarget::Shell, lp_engine::params::CUTOFF),
        (LockTarget::TrackMix, MIX_PAN),
        (LockTarget::TrackEq, ParamId(4)),
        (LockTarget::Insert(SlotId(1)), feedback),
        (LockTarget::BusInsert(BusId(0), SlotId(1)), feedback),
        (LockTarget::MasterInsert(SlotId(1)), feedback),
    ]
    .map(|(target, param)| {
        Command::ClipLock(ClipLock {
            target,
            param,
            value: 0.2 + 0.6 * value,
            relative: false,
            ramp: false,
            random: 0.0,
        })
    })
    .into()
}

fn kit() -> Vec<Command> {
    let mut commands = vec![
        instrument(KIT_INSTRUMENT, "lp.drum"),
        Command::SetTrack(SetTrack { track: KIT, kind: TRACK_KIT, instrument: InstrumentId::NONE }),
    ];
    for row in 0..16 {
        commands.push(Command::SetKitRow(SetKitRow {
            track: KIT,
            row: RowId(row),
            instrument: KIT_INSTRUMENT,
            choke: ChokeGroup::NONE,
        }));
        let place = ParamPlace::KitRowMix(KIT, RowId(row));
        commands.extend([set(place, MIX_SEND_A, 0.4), set(place, MIX_SEND_B, 0.4)]);
    }
    commands.push(Command::ClipBegin(ClipBegin { clip: ClipId(u16::from(KIT.0)), length: 0 }));
    for step in 0..16_u8 {
        for hit in 0..4 {
            commands.push(Command::ClipNote(ClipNote {
                lane: RowId((step + hit * 4) % 16),
                pitch: 36,
                velocity: 110,
                tick: i32::from(step) * STEP,
                gate: 120,
                instrument: InstrumentId::NONE,
            }));
            let lock = ClipLock {
                target: LockTarget::Source,
                param: parameter("lp.drum", "model"),
                value: f32::from(hit) / 4.0,
                relative: false,
                ramp: false,
                random: 0.0,
            };
            commands.push(Command::ClipLock(lock));
        }
    }
    commands.push(Command::ClipEnd);
    commands
}

pub fn commands(effects: [&str; 4]) -> Vec<Command> {
    let mut commands = Vec::new();
    let mut clips = [ClipId::NONE; TRACKS];
    for (track, clip) in (0..).map(TrackId).zip(&mut clips) {
        *clip = ClipId(u16::from(track.0));
        commands.extend(if track == KIT { kit() } else { melodic(track) });
        commands.extend(chain(ChainPlace::Track(track), effects));
        let mix = ParamPlace::TrackMix(track);
        commands.extend([
            set(mix, MIX_LEVEL, 0.85),
            set(mix, MIX_SEND_A, 0.5),
            set(mix, MIX_SEND_B, 0.5),
        ]);
    }
    for bus in 0..2 {
        commands.extend(chain(ChainPlace::Bus(BusId(bus)), effects));
    }
    commands.extend(chain(ChainPlace::Master, effects));
    commands.push(Command::SetPattern(SetPattern {
        pattern: PatternId(0),
        length: BAR,
        bar: BAR,
        swing_interval: 240,
        swing_delay: 60,
        clips,
    }));
    commands.push(Command::Play(Play { pattern: PatternId(0), seed: 1 }));
    commands
}
