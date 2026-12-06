use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use lp_editor::Content;
use lp_editor::protocol::Purpose;
use lp_engine::command::{
    self, ChainPlace, ChokeGroup, Command, InstrumentId, LiveNoteOff, LiveNoteOn, ModKind,
    ModSlotId, ModTarget, ParamPlace, RowId, SampleId, SampleMode, SamplerBegin, SetInsert,
    SetInsertMix, SetInstrument, SetKitRow, SetModSlot, SetParam, SetTrack, SlotId, TRACK_KIT,
    TRACK_MELODIC, TrackId,
};
use lp_engine::log::{CommandLog, QUANTUM, Rendered};
use lp_engine::params::{
    CUTOFF, DECAY, ENVELOPE, LFO, MIX, MIX_LEVEL, MIX_PAN, SHELL, SUSTAIN, VOICE_MODE, real_value,
};
use lp_engine::{Limits, module, module_number};
use lp_module::{Descriptor, Kind, ParamId};
use serde::Deserialize;

use crate::analysis::{self, Attack, Edge, Fault};
use crate::preset_file::{self, Preset, SlotKind, SlotTarget};
use crate::{Error, synthetic, wav};

const TRACK: TrackId = TrackId(0);
const INSTRUMENT: InstrumentId = InstrumentId(0);
const SLOT: SlotId = SlotId(0);
const SECOND: usize = 48_000;
const TAIL: usize = 10 * SECOND;
const BASS_CUTOFF_HZ: f32 = 2_400.0;
const BASS_ROOT: u8 = 33;
const ROOT: u8 = 57;
const MINOR_SEVENTH: [u8; 4] = [0, 3, 7, 10];
const LINE: [u8; 8] = [0, 7, 10, 12, 15, 12, 10, 7];
const HIT_PITCH: u8 = 36;
const SIXTEENTH: usize = SECOND / 8;
const DRUM_BARS: usize = 2;
const DRUM_KIT: [Purpose; 3] = [Purpose::Kick, Purpose::Snare, Purpose::ClosedHat];
const BASS_LINE: [u8; 8] = [0, 0, 12, 0, 7, 0, 10, 12];
const BASS_PART_CUTOFF: f32 = 0.4;
const MONO: f32 = 1.0;
const CHORD_ROOTS: [u8; 4] = [0, 0, 5, 3];
const MOMENT: usize = SECOND / 10;
const DIES_AWAY_DB: f32 = 20.0;
const HITS: [u8; 6] = [127, 45, 90, 20, 110, 127];
const HARD: usize = 0;
const SAMPLE: SampleId = SampleId(0);
const TONE_BURSTS: u16 = 1;
const TONE_FRAMES: u16 = 60_000;
const ONE_SHOT: &str = "modules/sampler/presets/one-shot.json";

#[derive(Deserialize)]
struct KitFile {
    #[serde(rename = "row")]
    rows: Vec<KitRowFile>,
}

#[derive(Deserialize)]
struct KitRowFile {
    file: String,
    purpose: Purpose,
    level_db: f32,
    pan: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Drums,
    Bass,
    Chords,
}

impl Part {
    const ALL: [Self; 3] = [Self::Drums, Self::Bass, Self::Chords];

    fn name(self) -> &'static str {
        match self {
            Self::Drums => "drums",
            Self::Bass => "bass",
            Self::Chords => "chords",
        }
    }

    fn edges_can_click(self) -> bool {
        self != Self::Drums
    }

    fn attack(self) -> Attack {
        match self {
            Self::Drums => Attack::Transient,
            Self::Bass | Self::Chords => Attack::Shaped,
        }
    }
}

struct Take {
    log: CommandLog,
    edges: Vec<Edge>,
    attack: Attack,
    measured: std::ops::Range<usize>,
    loudness: Loudness,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Loudness {
    LoudestMoment,
    Peak,
    Energy,
}

impl Loudness {
    fn of_attack(attack: Attack) -> Self {
        match attack {
            Attack::Shaped => Self::LoudestMoment,
            Attack::Transient => Self::Peak,
        }
    }

    fn measure(self) -> fn(&[f32]) -> f32 {
        match self {
            Self::LoudestMoment => analysis::loudest_moment,
            Self::Peak => analysis::peak,
            Self::Energy => analysis::rms,
        }
    }
}

struct Row {
    name: String,
    group: String,
    peak: f32,
    rms: f32,
    offset: f32,
    level: f32,
    peak_level: f32,
    dies_away: bool,
    against_dry: Option<f32>,
    faults: Vec<Fault>,
}

struct Dry {
    level: f32,
    clicks: Vec<Fault>,
}

struct Player {
    log: CommandLog,
    edges: Vec<Edge>,
    at: usize,
}

impl Player {
    fn new(setup: &[Command]) -> Self {
        let mut log = CommandLog::new(0);
        log.at(0, setup);
        Self { log, edges: Vec::new(), at: QUANTUM * 75 }
    }

    fn wait(&mut self, frames: usize) -> &mut Self {
        self.at += frames.next_multiple_of(QUANTUM);
        self
    }

    fn send(&mut self, commands: &[Command]) {
        self.log.at(u64::try_from(self.at).unwrap_or(u64::MAX), commands);
    }

    fn at(&mut self, frame: usize) -> &mut Self {
        self.at = frame.next_multiple_of(QUANTUM);
        self
    }

    fn press(&mut self, row: u8, pitches: &[u8], velocity: u8) -> &mut Self {
        let notes: Vec<Command> = pitches
            .iter()
            .map(|pitch| {
                let (track, row) = (TRACK, RowId(row));
                Command::LiveNoteOn(LiveNoteOn { track, row, pitch: *pitch, velocity })
            })
            .collect();
        self.send(&notes);
        self.edges.push(Edge::Start(self.at));
        self
    }

    fn release(&mut self, row: u8, pitches: &[u8]) -> &mut Self {
        let notes: Vec<Command> = pitches
            .iter()
            .map(|pitch| {
                let (track, row) = (TRACK, RowId(row));
                Command::LiveNoteOff(LiveNoteOff { track, row, pitch: *pitch })
            })
            .collect();
        self.send(&notes);
        self.edges.push(Edge::End(self.at));
        self
    }

    fn hold(&mut self, pitches: &[u8], frames: usize) -> &mut Self {
        self.press(0, pitches, 100).wait(frames).release(0, pitches)
    }

    fn finish(&mut self, attack: Attack, measured: std::ops::Range<usize>) -> Take {
        let mut log = std::mem::take(&mut self.log);
        log.frames = u64::try_from(self.at + TAIL).unwrap_or(u64::MAX);
        let edges = std::mem::take(&mut self.edges);
        Take { log, edges, attack, measured, loudness: Loudness::of_attack(attack) }
    }
}

fn set(place: ParamPlace, param: ParamId, value: f32) -> Command {
    Command::SetParam(SetParam { place, param, value })
}

fn values(
    descriptor: &Descriptor,
    place: ParamPlace,
    values: &BTreeMap<String, f32>,
) -> Result<Vec<Command>, Error> {
    values
        .iter()
        .map(|(help, value)| {
            let param = descriptor.params.iter().find(|param| param.help == help);
            let param = param.ok_or_else(|| format!("{} has no {help}", descriptor.id))?;
            Ok(set(place, param.id, *value))
        })
        .collect()
}

fn slot_descriptor(kind: SlotKind) -> &'static Descriptor {
    match kind {
        SlotKind::Lfo => &LFO,
        SlotKind::Envelope => &ENVELOPE,
    }
}

fn param_named(descriptor: &Descriptor, help: &str) -> Result<ParamId, Error> {
    let param = descriptor.params.iter().find(|param| param.help == help);
    Ok(param.ok_or_else(|| format!("{} has no {help}", descriptor.id))?.id)
}

fn slots(
    source: &Descriptor,
    preset: &Preset,
    instrument: InstrumentId,
) -> Result<Vec<Command>, Error> {
    let mut commands = Vec::new();
    for (slot, number) in preset.slots.iter().zip((0..).map(ModSlotId)) {
        let target = match &slot.target {
            SlotTarget::Source(help) => ModTarget::Source(param_named(source, help)?),
            SlotTarget::Shell(help) => ModTarget::Shell(param_named(&SHELL, help)?),
            SlotTarget::Slot(aimed, help) => {
                let other = preset.slots.get(usize::from(*aimed)).ok_or("no such slot")?;
                ModTarget::Slot(ModSlotId(*aimed), param_named(slot_descriptor(other.kind), help)?)
            }
        };
        let kind = match slot.kind {
            SlotKind::Lfo => ModKind::Lfo,
            SlotKind::Envelope => ModKind::Envelope,
        };
        commands.push(Command::SetModSlot(SetModSlot { instrument, slot: number, kind, target }));
        let place = ParamPlace::InstrumentSlot(instrument, number);
        commands.extend(values(slot_descriptor(slot.kind), place, &slot.params)?);
    }
    Ok(commands)
}

fn instrument(id: &str, instrument: InstrumentId) -> Result<Command, Error> {
    let module = module_number(id).ok_or_else(|| format!("{id} is not compiled in"))?;
    Ok(Command::SetInstrument(SetInstrument { instrument, module }))
}

fn sound(preset: &Preset, instrument: InstrumentId) -> Result<Vec<Command>, Error> {
    let descriptor =
        module(&preset.module).ok_or_else(|| format!("{} is not compiled in", preset.module))?;
    let mut setup = vec![self::instrument(descriptor.id, instrument)?];
    setup.extend(values(descriptor, ParamPlace::InstrumentSource(instrument), &preset.source)?);
    setup.extend(values(&SHELL, ParamPlace::InstrumentShell(instrument), &preset.shell)?);
    setup.extend(slots(descriptor, preset, instrument)?);
    Ok(setup)
}

fn melodic() -> Command {
    Command::SetTrack(SetTrack { track: TRACK, kind: TRACK_MELODIC, instrument: INSTRUMENT })
}

fn shell_value(preset: &Preset, id: ParamId) -> Result<f32, Error> {
    let param = SHELL.params.iter().find(|param| param.id == id).ok_or("no shell parameter")?;
    Ok(preset.shell.get(param.help).copied().unwrap_or(param.default))
}

fn is_bass(preset: &Preset) -> Result<bool, Error> {
    let cutoff = SHELL.params.iter().find(|param| param.id == CUTOFF).ok_or("no cutoff")?;
    let hertz = real_value(cutoff, shell_value(preset, CUTOFF)?);
    Ok(shell_value(preset, VOICE_MODE)? > 0.0 && hertz < BASS_CUTOFF_HZ)
}

fn melodic_take(preset: &Preset, setup: &[Command]) -> Result<Take, Error> {
    let root = if is_bass(preset)? { BASS_ROOT } else { ROOT };
    let mut player = Player::new(setup);
    let from = player.at;
    player.hold(&[root], 2 * SECOND).wait(2 * SECOND);
    let measured = from..player.at;
    if shell_value(preset, VOICE_MODE)? <= 0.0 {
        let chord = MINOR_SEVENTH.map(|interval| root + interval);
        player.hold(&chord, 2 * SECOND).wait(2 * SECOND);
    }
    for (step, interval) in LINE.into_iter().enumerate() {
        let gate = if step % 3 == 0 { SECOND / 8 } else { SECOND / 5 };
        player.hold(&[root + interval], gate).wait(SECOND / 4 - gate);
    }
    Ok(player.finish(Attack::Shaped, measured))
}

fn drum_take(setup: &[Command]) -> Take {
    let mut player = Player::new(setup);
    let from = player.at;
    let mut measured = from..from;
    for (index, velocity) in HITS.into_iter().enumerate() {
        player.press(0, &[HIT_PITCH], velocity).wait(SECOND / 10).release(0, &[HIT_PITCH]);
        player.wait(SECOND * 9 / 10);
        if index == HARD {
            measured = from..player.at;
        }
    }
    player.finish(Attack::Transient, measured)
}

fn kit_setup(kit: &[&Preset]) -> Result<Vec<Command>, Error> {
    let instrument = InstrumentId::NONE;
    let mut setup = vec![Command::SetTrack(SetTrack { track: TRACK, kind: TRACK_KIT, instrument })];
    for (row, preset) in (0..).zip(kit) {
        let instrument = InstrumentId(row);
        setup.extend(sound(preset, instrument)?);
        setup.push(Command::SetKitRow(SetKitRow {
            track: TRACK,
            row: RowId(u8::try_from(row).map_err(|_| "too many kit rows")?),
            instrument,
            choke: ChokeGroup::NONE,
        }));
    }
    Ok(setup)
}

fn part_setup(part: Part, kit: &[&Preset]) -> Result<Vec<Command>, Error> {
    let shell_place = ParamPlace::InstrumentShell(INSTRUMENT);
    Ok(match part {
        Part::Drums => kit_setup(kit)?,
        Part::Bass => vec![
            instrument("lp.va", INSTRUMENT)?,
            set(shell_place, VOICE_MODE, MONO),
            set(shell_place, CUTOFF, BASS_PART_CUTOFF),
            melodic(),
        ],
        Part::Chords => vec![
            instrument("lp.va", INSTRUMENT)?,
            set(shell_place, DECAY, 0.65),
            set(shell_place, SUSTAIN, 0.0),
            melodic(),
        ],
    })
}

fn play(part: Part, player: &mut Player) {
    let from = player.at;
    match part {
        Part::Drums => {
            for step in 0..DRUM_BARS * 16 {
                player.at(from + step * SIXTEENTH);
                if step % 4 == 0 {
                    player.press(0, &[HIT_PITCH], 110).wait(SECOND / 50).release(0, &[HIT_PITCH]);
                    player.at(from + step * SIXTEENTH);
                }
                if step % 8 == 4 {
                    player.press(1, &[HIT_PITCH], 100).wait(SECOND / 50).release(1, &[HIT_PITCH]);
                    player.at(from + step * SIXTEENTH);
                }
                if step % 2 == 0 {
                    player.press(2, &[HIT_PITCH], 80).wait(SECOND / 80).release(2, &[HIT_PITCH]);
                }
            }
            player.at(from + DRUM_BARS * 16 * SIXTEENTH);
        }
        Part::Bass => {
            for steps in BASS_LINE.iter().cycle().take(16) {
                player.hold(&[BASS_ROOT + steps], SIXTEENTH * 3 / 2).wait(SIXTEENTH / 2);
            }
        }
        Part::Chords => {
            for interval in CHORD_ROOTS {
                let chord = MINOR_SEVENTH.map(|step| ROOT + step + interval);
                player.hold(&chord, SECOND * 9 / 10).wait(SECOND / 10);
            }
        }
    }
}

fn dry_take(part: Part, kit: &[&Preset]) -> Result<Take, Error> {
    let mut player = Player::new(&part_setup(part, kit)?);
    let from = player.at;
    play(part, &mut player);
    if !part.edges_can_click() {
        player.edges.clear();
    }
    let measured = from..player.at + SECOND;
    Ok(Take { loudness: Loudness::Energy, ..player.finish(part.attack(), measured) })
}

fn effect_takes(preset: &Preset, kit: &[&Preset]) -> Result<Vec<(Part, Take)>, Error> {
    let descriptor =
        module(&preset.module).ok_or_else(|| format!("{} is not compiled in", preset.module))?;
    let module = module_number(descriptor.id).ok_or("no module number")?;
    let chain = ChainPlace::Track(TRACK);
    let mut takes = Vec::new();
    for part in Part::ALL {
        let mut setup = part_setup(part, kit)?;
        setup.push(Command::SetInsert(SetInsert { chain, slot: SLOT, module }));
        setup.push(Command::SetInsertMix(SetInsertMix {
            chain,
            slot: SLOT,
            bypass: false,
            wet: preset.wet,
        }));
        setup.extend(values(descriptor, ParamPlace::TrackInsert(TRACK, SLOT), &preset.source)?);
        let mut player = Player::new(&setup);
        let from = player.at;
        play(part, &mut player);
        if !part.edges_can_click() {
            player.edges.clear();
        }
        let measured = from..player.at + SECOND;
        let take = Take { loudness: Loudness::Energy, ..player.finish(part.attack(), measured) };
        takes.push((part, take));
    }
    Ok(takes)
}

fn plays(take: &mut Take, mode: SampleMode, channels: u8, pcm: &[f32]) {
    let mut records = Vec::new();
    command::sample(&mut records, SAMPLE, channels, pcm);
    take.log.records_at(0, records);
    let begin = SamplerBegin { instrument: INSTRUMENT, sample: SAMPLE, mode };
    take.log.at(0, &[Command::SamplerBegin(begin), Command::SamplerEnd]);
}

fn kit_hit(one_shot: &Preset, file: &Path, row: &KitRowFile) -> Result<Take, Error> {
    let mut setup = sound(one_shot, INSTRUMENT)?;
    setup.extend(one_row_kit());
    let place = ParamPlace::KitRowMix(TRACK, RowId(0));
    setup.push(set(place, MIX_LEVEL, normalised(&MIX, MIX_LEVEL, row.level_db)?));
    setup.push(set(place, MIX_PAN, normalised(&MIX, MIX_PAN, row.pan)?));
    let mut reader = hound::WavReader::open(file)?;
    let channels = u8::try_from(reader.spec().channels)?;
    let pcm = reader.samples::<f32>().collect::<Result<Vec<f32>, _>>()?;
    let mut take = drum_take(&setup);
    plays(&mut take, SampleMode::Sliced, channels, &pcm);
    Ok(take)
}

fn sampled_kit_rows(out: &Path, beside: Option<f32>) -> Result<Vec<Row>, Error> {
    let root = repository()?;
    let one_shot = preset_file::read(&fs::read_to_string(root.join(ONE_SHOT))?)?;
    let mut kits: Vec<PathBuf> = fs::read_dir(root.join("kits"))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|dir| dir.join("kit.toml").is_file())
        .collect();
    kits.sort();
    let mut rows = Vec::new();
    for dir in kits {
        let kit: KitFile = toml::from_str(&fs::read_to_string(dir.join("kit.toml"))?)?;
        let id = dir.file_name().and_then(|name| name.to_str()).unwrap_or("kit").to_owned();
        let mut judged = Vec::new();
        let mut balance = Vec::new();
        for row in &kit.rows {
            let stem = row.file.trim_end_matches(".wav");
            let take = kit_hit(&one_shot, &dir.join(&row.file), row)?;
            let rendered = take.log.replay(&Limits::FULL);
            let name = format!("kit-{id}-{stem}");
            wav::write(&out.join(format!("{name}.wav")), &rendered)?;
            let row_judged = judge(name, format!("kit {id}"), &take, &rendered, None);
            balance.push((row.purpose, row_judged.level));
            judged.push(row_judged);
        }
        let has_a_kick = balance.iter().any(|(purpose, _)| *purpose == Purpose::Kick);
        if let (false, Some(kick)) = (has_a_kick, beside) {
            balance.push((Purpose::Kick, kick));
        }
        for (row, fault) in judged.iter_mut().zip(analysis::kit_balance(&balance)) {
            row.faults.extend(fault);
        }
        rows.extend(judged);
    }
    Ok(rows)
}

fn one_row_kit() -> [Command; 2] {
    let instrument = InstrumentId::NONE;
    [
        Command::SetTrack(SetTrack { track: TRACK, kind: TRACK_KIT, instrument }),
        Command::SetKitRow(SetKitRow {
            track: TRACK,
            row: RowId(0),
            instrument: INSTRUMENT,
            choke: ChokeGroup::NONE,
        }),
    ]
}

fn source_take(preset: &Preset) -> Result<Take, Error> {
    let descriptor =
        module(&preset.module).ok_or_else(|| format!("{} is not compiled in", preset.module))?;
    let mut setup = sound(preset, INSTRUMENT)?;
    if descriptor.flags.contains(lp_module::Flags::ONE_SHOT) {
        setup.extend(one_row_kit());
        return Ok(drum_take(&setup));
    }
    setup.push(melodic());
    let mut take = melodic_take(preset, &setup)?;
    if descriptor.flags.contains(lp_module::Flags::SAMPLED) {
        let tone = synthetic::bursts(TONE_BURSTS, TONE_FRAMES, false);
        plays(&mut take, SampleMode::Pitched { root: ROOT }, tone.channels, &tone.pcm);
    }
    Ok(take)
}

fn judge(name: String, group: String, take: &Take, rendered: &Rendered, dry: Option<&Dry>) -> Row {
    let sides = [&rendered.left, &rendered.right];
    let either = |test: fn(&[f32]) -> bool| sides.iter().any(|side| test(side));
    let both = |test: fn(&[f32]) -> bool| sides.iter().all(|side| test(side));
    let louder = |measure: fn(&[f32]) -> f32, of: &std::ops::Range<usize>| {
        let on = |side: &&Vec<f32>| side.get(of.clone()).map_or(0.0, measure);
        sides.iter().map(on).fold(0.0, f32::max)
    };
    let whole = 0..rendered.left.len();
    let measure = take.loudness.measure();
    let heard_dry = |fault: &Fault| dry.is_some_and(|dry| dry.clicks.contains(fault));
    let mut faults: Vec<Fault> = take
        .edges
        .iter()
        .filter_map(|edge| analysis::click(rendered, *edge, take.attack))
        .filter(|fault| !heard_dry(fault))
        .collect();
    faults.extend(either(analysis::clips).then_some(Fault::Clipping));
    faults.extend(both(analysis::is_silent).then_some(Fault::Silence));
    faults.extend(either(analysis::never_ends).then_some(Fault::EndlessTail));
    let level = analysis::decibels(louder(measure, &take.measured));
    let first_release = take.edges.iter().find_map(|edge| match edge {
        Edge::End(frame) => Some(*frame),
        Edge::Start(_) => None,
    });
    let held =
        first_release.map(|frame| louder(analysis::rms, &(frame.saturating_sub(MOMENT)..frame)));
    let loudest = analysis::decibels(louder(analysis::loudest_moment, &take.measured));
    let dies_away = held.is_some_and(|held| loudest - analysis::decibels(held) > DIES_AWAY_DB);
    Row {
        name,
        group,
        peak: analysis::decibels(louder(analysis::peak, &whole)),
        rms: analysis::decibels(louder(analysis::sounding_level, &whole)),
        offset: louder(|side| analysis::offset(side).abs(), &whole),
        level,
        peak_level: analysis::decibels(louder(analysis::peak, &take.measured)),
        dies_away,
        against_dry: dry.map(|dry| level - dry.level),
        faults,
    }
}

fn find_uneven(rows: &mut [Row]) {
    let sources = |row: &&mut Row| row.against_dry.is_none();
    let groups: Vec<String> = rows.iter().map(|row| row.group.clone()).collect();
    for group in groups.iter().collect::<std::collections::BTreeSet<_>>() {
        let mut members: Vec<&mut Row> =
            rows.iter_mut().filter(|row| row.group == **group).filter(sources).collect();
        let dying = members.iter().filter(|row| row.dies_away).count();
        if 2 * dying > members.len() {
            for row in &mut members {
                row.level = row.peak_level;
            }
        }
        let levels: Vec<f32> = members.iter().map(|row| row.level).collect();
        for (row, fault) in members.iter_mut().zip(analysis::uneven(&levels)) {
            row.faults.extend(fault);
        }
    }
}

fn preset_files(root: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut files = Vec::new();
    for module in fs::read_dir(root.join("modules"))? {
        let dir = module?.path().join("presets");
        if dir.is_dir() {
            for entry in fs::read_dir(dir)? {
                files.push(entry?.path());
            }
        }
    }
    files.sort();
    Ok(files)
}

fn repository() -> Result<PathBuf, Error> {
    Ok(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize()?)
}

pub fn outside_repository(dir: &Path) -> Result<PathBuf, Error> {
    let root = repository()?;
    let wanted = std::path::absolute(dir)?;
    let existing = wanted.ancestors().find(|ancestor| ancestor.exists()).ok_or("no such place")?;
    if existing.canonicalize()?.starts_with(&root) {
        return Err(format!("{} is inside the repository", dir.display()).into());
    }
    fs::create_dir_all(&wanted)?;
    Ok(wanted.canonicalize()?)
}

fn report(rows: &[Row]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{:<44}{:>8}{:>8}{:>8}{:>8}{:>9}  flags",
        "render (dB)", "peak", "rms", "level", "vs dry", "offset"
    );
    for row in rows {
        let flags: Vec<String> = row.faults.iter().map(ToString::to_string).collect();
        let against = row.against_dry.map_or_else(String::new, |db| format!("{db:+.1}"));
        let _ = writeln!(
            out,
            "{:<44}{:>8.1}{:>8.1}{:>8.1}{:>8}{:>9.5}  {}",
            row.name,
            row.peak,
            row.rms,
            row.level,
            against,
            row.offset,
            flags.join(", ")
        );
    }
    out
}

fn kit(presets: &[(String, Preset)]) -> Result<Vec<&Preset>, Error> {
    DRUM_KIT
        .iter()
        .map(|role| {
            let found = presets
                .iter()
                .map(|(_, preset)| preset)
                .find(|preset| preset.module == "lp.drum" && preset.purpose == Some(*role));
            found.ok_or_else(|| "a drum preset for each part of the kit".into())
        })
        .collect()
}

fn level_group(preset: &Preset) -> String {
    match preset.purpose.filter(|purpose| purpose.is_drum()) {
        Some(role) => format!("{} {role:?}", preset.module),
        None => preset.module.clone(),
    }
}

fn normalised(descriptor: &Descriptor, id: ParamId, real: f32) -> Result<f32, Error> {
    let param = descriptor.params.iter().find(|param| param.id == id).ok_or("no such parameter")?;
    Ok((real - param.range.min) / (param.range.max - param.range.min))
}

fn factory_kit_rows<'a>(
    preset: impl Fn(&str) -> Option<&'a Preset>,
    out: &Path,
) -> Result<Vec<Row>, Error> {
    let mut rows = Vec::new();
    let mut balance = Vec::new();
    for row in Content::load().factory_kit() {
        let preset = preset(&row.preset.0).ok_or_else(|| {
            format!("the factory kit plays {}, which is not a preset", row.preset.0)
        })?;
        let purpose = preset.purpose.ok_or_else(|| format!("{} has no purpose", row.preset.0))?;
        let mut setup = sound(preset, INSTRUMENT)?;
        setup.extend(one_row_kit());
        let place = ParamPlace::KitRowMix(TRACK, RowId(0));
        setup.push(set(place, MIX_LEVEL, normalised(&MIX, MIX_LEVEL, row.level_db)?));
        setup.push(set(place, MIX_PAN, normalised(&MIX, MIX_PAN, row.pan)?));
        let take = drum_take(&setup);
        let rendered = take.log.replay(&Limits::FULL);
        let name = format!("kit-{}", row.name.to_lowercase().replace(' ', "-"));
        wav::write(&out.join(format!("{name}.wav")), &rendered)?;
        let judged = judge(name, String::from("kit"), &take, &rendered, None);
        balance.push((purpose, judged.level));
        rows.push(judged);
    }
    for (row, fault) in rows.iter_mut().zip(analysis::kit_balance(&balance)) {
        row.faults.extend(fault);
    }
    Ok(rows)
}

pub fn render_all(out: &Path) -> Result<(String, usize), Error> {
    let out = outside_repository(out)?;
    let mut presets = Vec::new();
    let mut ids = BTreeMap::new();
    for path in preset_files(&repository()?)? {
        let preset = preset_file::read(&fs::read_to_string(&path)?)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or(&preset.name);
        let dir = path.parent().and_then(Path::parent).and_then(Path::file_name);
        let dir = dir.and_then(|dir| dir.to_str()).unwrap_or_default();
        ids.insert(format!("{dir}/{stem}"), presets.len());
        presets.push((format!("{}-{stem}", preset.module), preset));
    }
    let kit = kit(&presets)?;
    let mut dry = BTreeMap::new();
    let mut dry_rows = Vec::new();
    for part in Part::ALL {
        let take = dry_take(part, &kit)?;
        let rendered = take.log.replay(&Limits::FULL);
        let name = format!("dry-{}", part.name());
        wav::write(&out.join(format!("{name}.wav")), &rendered)?;
        let row = judge(name, String::from("dry"), &take, &rendered, None);
        let clicks = row.faults.clone();
        dry.insert(part.name(), Dry { level: row.level, clicks });
        dry_rows.push(Row { faults: Vec::new(), ..row });
    }
    let mut takes = Vec::new();
    let mut rows = Vec::new();
    for (name, preset) in &presets {
        let descriptor = module(&preset.module)
            .ok_or_else(|| format!("{} is not compiled in", preset.module))?;
        if descriptor.kind == Kind::Effect {
            for (part, take) in effect_takes(preset, &kit)? {
                let group = format!("{} on {}", preset.module, part.name());
                takes.push((format!("{name}-{}", part.name()), group, take, Some(part)));
            }
        } else {
            takes.push((name.clone(), level_group(preset), source_take(preset)?, None));
        }
    }
    for (name, group, take, part) in takes {
        let rendered = take.log.replay(&Limits::FULL);
        wav::write(&out.join(format!("{name}.wav")), &rendered)?;
        let against = part.and_then(|part| dry.get(part.name()));
        rows.push(judge(name, group, &take, &rendered, against));
    }
    find_uneven(&mut rows);
    let by_id =
        |id: &str| ids.get(id).and_then(|index| presets.get(*index)).map(|(_, preset)| preset);
    let factory = factory_kit_rows(by_id, &out)?;
    let factory_kick = factory
        .iter()
        .zip(Content::load().factory_kit())
        .filter_map(|(row, kit_row)| {
            let purpose = by_id(&kit_row.preset.0).and_then(|preset| preset.purpose);
            (purpose == Some(Purpose::Kick)).then_some(row.level)
        })
        .reduce(f32::max);
    rows.extend(factory);
    rows.extend(sampled_kit_rows(&out, factory_kick)?);
    dry_rows.extend(rows);
    let rows = dry_rows;
    let flagged = rows.iter().filter(|row| !row.faults.is_empty()).count();
    Ok((report(&rows), flagged))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_written_inside_the_repository() {
        let root = repository().expect("a repository");
        for inside in [root.clone(), root.join("target/new/dir"), root.join("a/../b")] {
            assert!(outside_repository(&inside).is_err(), "{}", inside.display());
            assert!(inside == root || !inside.exists());
        }
        let outside = std::env::temp_dir().join(format!("lp-presets-{}", std::process::id()));
        assert!(outside_repository(&outside).is_ok_and(|dir| dir.is_dir()));
        fs::remove_dir(outside).expect("an empty directory");
    }

    fn preset_for(module: &str, purpose: Purpose) -> Preset {
        Preset {
            name: String::new(),
            module: module.to_owned(),
            version: 1,
            purpose: Some(purpose),
            about: String::new(),
            wet: 1.0,
            source: BTreeMap::new(),
            shell: BTreeMap::new(),
            slots: Vec::new(),
        }
    }

    #[test]
    fn drum_presets_are_held_against_their_role_and_other_presets_against_their_engine() {
        let group = |module, purpose| level_group(&preset_for(module, purpose));
        assert_eq!(group("lp.drum", Purpose::Kick), group("lp.drum", Purpose::Kick));
        assert_ne!(group("lp.drum", Purpose::Kick), group("lp.drum", Purpose::ClosedHat));
        assert_ne!(group("lp.drum", Purpose::ClosedHat), group("lp.drum", Purpose::OpenHat));
        assert_eq!(group("lp.fm", Purpose::Bass), group("lp.fm", Purpose::Pad));
        assert_ne!(group("lp.fm", Purpose::Bass), group("lp.va", Purpose::Bass));
    }

    #[test]
    fn basses_are_the_mono_presets_with_a_closed_filter() {
        let preset = |cutoff, voice_mode| {
            let shell = [("cutoff", cutoff), ("voice_mode", voice_mode)]
                .map(|(key, value)| (key.to_owned(), value));
            Preset {
                name: String::new(),
                module: String::new(),
                version: 1,
                purpose: None,
                about: String::new(),
                wet: 1.0,
                source: BTreeMap::new(),
                shell: shell.into(),
                slots: Vec::new(),
            }
        };
        assert!(is_bass(&preset(0.4, 1.0)).expect("shell"));
        assert!(!is_bass(&preset(0.4, 0.0)).expect("shell"));
        assert!(!is_bass(&preset(0.9, 1.0)).expect("shell"));
    }
}
