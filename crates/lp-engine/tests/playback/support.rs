use lp_engine::command::*;
use lp_engine::reply::{self, NoteStamp, Reply, Telemetry};
use lp_engine::{Audio, Control, Engine, Limits, module_number};
use lp_module::ParamId;

pub const FRAMES_PER_TICK: usize = 25;
pub const STEP: u32 = 240;
pub const STEP_FRAMES: usize = 6_000;
pub const BAR: u32 = 3_840;

pub struct Rig {
    pub control: Control,
    pub audio: Audio,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub replies: Vec<Reply>,
}

impl Rig {
    pub fn new() -> Self {
        Self::with(&Limits::FULL)
    }

    pub fn with(limits: &Limits) -> Self {
        let (control, audio) = Engine::new(limits);
        Self { control, audio, left: Vec::new(), right: Vec::new(), replies: Vec::new() }
    }

    pub fn send(&mut self, commands: &[Command]) -> &mut Self {
        let mut records = Vec::new();
        for command in commands {
            command.encode(&mut records);
        }
        self.control.push(&records);
        self
    }

    pub fn run(&mut self, frames: usize) -> Vec<f32> {
        self.run_in(frames, 128)
    }

    pub fn run_in(&mut self, frames: usize, chunk: usize) -> Vec<f32> {
        let start = self.left.len();
        let mut done = 0;
        let mut bytes = vec![0; 1 << 14];
        while done < frames {
            let count = chunk.min(frames - done);
            let (mut left, mut right) = (vec![0.0; count], vec![0.0; count]);
            self.audio.process(&mut left, &mut right);
            self.left.extend(left);
            self.right.extend(right);
            done += count;
            let written = self.control.drain(&mut bytes);
            self.replies.extend(reply::decode(&bytes[..written]));
        }
        self.left[start..].to_vec()
    }

    pub fn telemetry(&self) -> Vec<Telemetry> {
        self.replies
            .iter()
            .filter_map(|reply| match reply {
                Reply::Telemetry(telemetry) => Some(*telemetry),
                Reply::NoteStamp(_)
                | Reply::Scope(_)
                | Reply::SongEnded(_)
                | Reply::ParamStamp(_)
                | Reply::RecordChunk(_)
                | Reply::RecordStopped(_)
                | Reply::SampleRefused(_)
                | Reply::Lost(_) => None,
            })
            .collect()
    }

    pub fn ended_runs(&self) -> Vec<u32> {
        self.replies
            .iter()
            .filter_map(|reply| match reply {
                Reply::SongEnded(ended) => Some(ended.run),
                Reply::Telemetry(_)
                | Reply::NoteStamp(_)
                | Reply::Scope(_)
                | Reply::ParamStamp(_)
                | Reply::RecordChunk(_)
                | Reply::RecordStopped(_)
                | Reply::SampleRefused(_)
                | Reply::Lost(_) => None,
            })
            .collect()
    }

    pub fn last(&self) -> Telemetry {
        *self.telemetry().last().expect("telemetry")
    }

    pub fn stamps(&self) -> Vec<NoteStamp> {
        self.replies
            .iter()
            .filter_map(|reply| match reply {
                Reply::NoteStamp(stamp) => Some(*stamp),
                Reply::Telemetry(_)
                | Reply::Scope(_)
                | Reply::SongEnded(_)
                | Reply::ParamStamp(_)
                | Reply::RecordChunk(_)
                | Reply::RecordStopped(_)
                | Reply::SampleRefused(_)
                | Reply::Lost(_) => None,
            })
            .collect()
    }
}

pub fn song_row(row: u16, pattern: u16, repeats: u8) -> SetSongRow {
    SetSongRow { row, pattern: PatternId(pattern), repeats, muted_tracks: 0, transpose: 0, fill: 0 }
}

pub fn song(rows: &[SetSongRow]) -> Vec<Command> {
    let length = u16::try_from(rows.len()).expect("a short song");
    let mut commands: Vec<Command> = rows.iter().copied().map(Command::SetSongRow).collect();
    commands.push(Command::SetSongLength(SetSongLength { rows: length }));
    commands
}

pub fn play_song(row: u16, run: u32) -> Command {
    Command::PlaySong(PlaySong { row, seed: 1, run })
}

pub fn queue(pattern: u16) -> Command {
    Command::QueuePattern(QueuePattern { pattern: PatternId(pattern) })
}

pub fn module(id: &str) -> ModuleNumber {
    module_number(id).unwrap_or_else(|| panic!("{id} is not compiled in"))
}

pub fn param_of(module_id: &str, help: &str) -> ParamId {
    let descriptor = lp_engine::modules()
        .iter()
        .find(|descriptor| descriptor.id == module_id)
        .unwrap_or_else(|| panic!("{module_id} is not compiled in"));
    let param = descriptor.params.iter().find(|param| param.help == help);
    param.unwrap_or_else(|| panic!("{module_id} has no {help}")).id
}

pub fn instrument(instrument: u16, module_id: &str) -> Command {
    Command::SetInstrument(SetInstrument {
        instrument: InstrumentId(instrument),
        module: module(module_id),
    })
}

pub fn shell(instrument: u16, param: ParamId, value: f32) -> Command {
    Command::SetParam(SetParam {
        place: ParamPlace::InstrumentShell(InstrumentId(instrument)),
        param,
        value,
    })
}

pub fn source(instrument: u16, param: ParamId, value: f32) -> Command {
    Command::SetParam(SetParam {
        place: ParamPlace::InstrumentSource(InstrumentId(instrument)),
        param,
        value,
    })
}

pub fn mix(track: u8, param: ParamId, value: f32) -> Command {
    Command::SetParam(SetParam { place: ParamPlace::TrackMix(TrackId(track)), param, value })
}

pub fn melodic(track: u8, number: u16) -> Vec<Command> {
    use lp_engine::params::{ATTACK, RELEASE, SUSTAIN};
    vec![
        instrument(number, "lp.va"),
        shell(number, ATTACK, 0.0),
        shell(number, SUSTAIN, 1.0),
        shell(number, RELEASE, 0.0),
        Command::SetTrack(SetTrack {
            track: TrackId(track),
            kind: TRACK_MELODIC,
            instrument: InstrumentId(number),
        }),
    ]
}

pub fn kit(track: u8) -> Command {
    Command::SetTrack(SetTrack {
        track: TrackId(track),
        kind: TRACK_KIT,
        instrument: InstrumentId::NONE,
    })
}

pub fn kit_row(track: u8, row: u8, instrument: u16, choke: ChokeGroup) -> Command {
    Command::SetKitRow(SetKitRow {
        track: TrackId(track),
        row: RowId(row),
        instrument: InstrumentId(instrument),
        choke,
    })
}

pub type Note = (u8, u8, i32, u32);

pub fn clip(clip: u16, length: u32, notes: &[Note]) -> Vec<Command> {
    let mut commands = vec![Command::ClipBegin(ClipBegin { clip: ClipId(clip), length })];
    commands.extend(notes.iter().map(|note| clip_note(*note)));
    commands.push(Command::ClipEnd);
    commands
}

pub fn clip_note((lane, pitch, tick, gate): Note) -> Command {
    Command::ClipNote(ClipNote {
        lane: RowId(lane),
        pitch,
        velocity: 127,
        tick,
        gate,
        instrument: InstrumentId::NONE,
    })
}

pub fn pattern(pattern: u16, bars: u32, clips: &[(usize, u16)]) -> SetPattern {
    let mut slots = [ClipId::NONE; TRACKS];
    for (track, clip) in clips {
        slots[*track] = ClipId(*clip);
    }
    SetPattern {
        pattern: PatternId(pattern),
        length: bars * BAR,
        bar: BAR,
        swing_interval: 0,
        swing_delay: 0,
        clips: slots,
    }
}

pub fn play(pattern: u16) -> Command {
    Command::Play(Play { pattern: PatternId(pattern), seed: 1 })
}

pub fn live_on(track: u8, row: u8, pitch: u8) -> Command {
    Command::LiveNoteOn(LiveNoteOn { track: TrackId(track), row: RowId(row), pitch, velocity: 127 })
}

pub fn live_off(track: u8, row: u8, pitch: u8) -> Command {
    Command::LiveNoteOff(LiveNoteOff { track: TrackId(track), row: RowId(row), pitch })
}

pub fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, sample| peak.max(sample.abs()))
}

pub fn onsets(samples: &[f32], gap: usize) -> Vec<usize> {
    let mut onsets = Vec::new();
    let mut quiet = gap;
    for (frame, sample) in samples.iter().enumerate() {
        if sample.abs() > 1.0e-5 {
            if quiet >= gap {
                onsets.push(frame);
            }
            quiet = 0;
        } else {
            quiet += 1;
        }
    }
    onsets
}

pub fn assert_onsets(samples: &[f32], expected: &[usize]) {
    let found = onsets(samples, 400);
    let close = found.len() == expected.len()
        && found
            .iter()
            .zip(expected)
            .all(|(found, expected)| *found + 16 >= *expected && *found <= *expected + 48);
    assert!(close, "expected onsets near {expected:?}, found {found:?}");
}

pub fn mod_slot(instrument: u16, slot: u8, kind: ModKind, target: ModTarget) -> Command {
    Command::SetModSlot(SetModSlot {
        instrument: InstrumentId(instrument),
        slot: ModSlotId(slot),
        kind,
        target,
    })
}

pub fn slot_param(instrument: u16, slot: u8, param: ParamId, value: f32) -> Command {
    Command::SetParam(SetParam {
        place: ParamPlace::InstrumentSlot(InstrumentId(instrument), ModSlotId(slot)),
        param,
        value,
    })
}

pub fn brightness(samples: &[f32]) -> f32 {
    let moved: f32 = samples.windows(2).map(|pair| (pair[1] - pair[0]).powi(2)).sum();
    let size: f32 = samples.iter().map(|sample| sample * sample).sum();
    if size == 0.0 { 0.0 } else { moved / size }
}

pub fn loudness(samples: &[f32]) -> f32 {
    let squares: f32 = samples.iter().map(|sample| sample * sample).sum();
    let count: f32 = samples.iter().map(|_| 1.0).sum();
    (squares / count.max(1.0)).sqrt()
}

pub fn step(lane: u8, tick: i32, probability: u8, condition: Condition) -> Command {
    Command::ClipStep(ClipStep { lane: RowId(lane), tick, length: 240, probability, condition })
}

pub fn plain_lock(target: LockTarget, param: ParamId, value: f32) -> ClipLock {
    ClipLock { target, param, value, relative: false, ramp: false, random: 0.0 }
}

pub fn stepped_clip(number: u16, steps: &[Vec<Command>]) -> Vec<Command> {
    let mut commands = vec![Command::ClipBegin(ClipBegin { clip: ClipId(number), length: 0 })];
    commands.extend(steps.iter().flatten().copied());
    commands.push(Command::ClipEnd);
    commands
}

pub fn play_seeded(pattern: u16, seed: u32) -> Command {
    Command::Play(Play { pattern: PatternId(pattern), seed })
}

pub fn sounding_steps(samples: &[f32], steps: usize) -> Vec<bool> {
    samples.chunks(STEP_FRAMES).take(steps).map(|step| peak(&step[64..3_000]) > 1.0e-3).collect()
}

impl Rig {
    pub fn param_stamps(&self) -> Vec<reply::ParamStamp> {
        self.replies
            .iter()
            .filter_map(|reply| match reply {
                Reply::ParamStamp(stamp) => Some(*stamp),
                _ => None,
            })
            .collect()
    }
}

pub fn hertz(samples: &[f32]) -> f32 {
    let rising: Vec<f32> = samples
        .windows(2)
        .zip(0_u16..)
        .filter(|(pair, _)| pair[0] <= 0.0 && pair[1] > 0.0)
        .map(|(pair, frame)| f32::from(frame) + pair[0] / (pair[0] - pair[1]))
        .collect();
    let (Some(first), Some(last)) = (rising.first(), rising.last()) else { return 0.0 };
    let periods: f32 = rising.iter().skip(1).map(|_| 1.0).sum();
    if periods == 0.0 { 0.0 } else { 48_000.0 * periods / (last - first) }
}
