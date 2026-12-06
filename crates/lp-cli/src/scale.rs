use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use lp_editor::host::{HostRequest, HostResponse, ListOutcome, ReadOutcome};
use lp_editor::{Editor, Entropy, Output, Paced};
use serde_json::{Map, Value, json};

use crate::Error;

const SONG_KEY: &str = "song-1.json";
const KIT_TRACK: u64 = 0;
const KIT_LANES: u64 = 8;
const FIRST_SYNTH: u64 = KIT_LANES;
const TRACKS: u64 = 16;
const STEPS_PER_BAR: u64 = 16;
const REPEATS: usize = 21;
const KNOB_MOVES: u32 = 60;
const AUTOSAVE_MS: u64 = 1_000;

struct Size {
    name: &'static str,
    melodic_tracks: u64,
    patterns: u64,
    clips_shared_by: u64,
    bars: u64,
    kit_hit_every: u64,
    melodic_step_every: u64,
    notes: u64,
    locks: u64,
    commands: usize,
    song_rows: u64,
}

const SIZES: [Size; 3] = [
    Size {
        name: "a new song",
        melodic_tracks: 0,
        patterns: 1,
        clips_shared_by: 1,
        bars: 1,
        kit_hit_every: 0,
        melodic_step_every: 0,
        notes: 0,
        locks: 0,
        commands: 0,
        song_rows: 1,
    },
    Size {
        name: "a full song (8 tracks, 24 patterns of 2 bars, 48 song rows)",
        melodic_tracks: 7,
        patterns: 24,
        clips_shared_by: 1,
        bars: 2,
        kit_hit_every: 4,
        melodic_step_every: 2,
        notes: 2,
        locks: 1,
        commands: 0,
        song_rows: 48,
    },
    Size {
        name: "every limit reached (16 tracks, 128 patterns of 8 bars, 1024 clips, every step full)",
        melodic_tracks: 15,
        patterns: 128,
        clips_shared_by: 2,
        bars: 8,
        kit_hit_every: 1,
        melodic_step_every: 1,
        notes: 6,
        locks: 8,
        commands: 3,
        song_rows: 256,
    },
];

#[derive(Default)]
struct Disk {
    files: BTreeMap<String, Vec<u8>>,
    journaled_bytes: usize,
    written_bytes: usize,
}

impl Disk {
    fn answer(&mut self, request: HostRequest) -> Option<HostResponse> {
        match request {
            HostRequest::List => Some(HostResponse::Listed {
                outcome: ListOutcome::Keys(self.files.keys().cloned().collect()),
            }),
            HostRequest::Read { key } => {
                let stored = self.files.get(&key).cloned();
                let outcome = stored.map_or(ReadOutcome::Missing, ReadOutcome::Stored);
                Some(HostResponse::Read { key, outcome })
            }
            HostRequest::Journal { bytes, .. } => {
                self.journaled_bytes += bytes.len();
                None
            }
            HostRequest::Write { key, bytes } => {
                self.written_bytes += bytes.len();
                self.files.insert(key.clone(), Vec::clone(&bytes));
                Some(HostResponse::Written { key, ok: true })
            }
            HostRequest::Replace { from, to } => {
                let bytes = self.files.remove(&from);
                let ok = bytes.is_some();
                if let Some(bytes) = bytes {
                    self.files.insert(to.clone(), bytes);
                }
                Some(HostResponse::Replaced { to, ok })
            }
            HostRequest::Delete { key } => {
                self.files.remove(&key);
                Some(HostResponse::Deleted { key, ok: true })
            }
            HostRequest::RenderNext { run } => Some(HostResponse::RenderReady { run }),
            HostRequest::Forget { .. }
            | HostRequest::SaveFile { .. }
            | HostRequest::PickFile
            | HostRequest::PickSample
            | HostRequest::FetchKit { .. }
            | HostRequest::KeepSample { .. }
            | HostRequest::EstimateStorage
            | HostRequest::UploadSample { .. }
            | HostRequest::AppendFile { .. }
            | HostRequest::FinishFile { .. }
            | HostRequest::DiscardFile => None,
        }
    }
}

#[derive(Default)]
struct Cost {
    editor: Duration,
    encoding: Duration,
    events: usize,
    event_bytes: usize,
    largest: Option<String>,
    engine_bytes: usize,
}

struct Rig {
    editor: Editor,
    disk: Disk,
}

impl Rig {
    fn started(disk: Disk) -> Result<Self, Error> {
        let mut rig = Self { editor: Editor::new(Entropy(0)), disk };
        rig.act(&json!({ "type": "start" }))?;
        rig.act(&json!({ "type": "engine_ready" }))?;
        Ok(rig)
    }

    fn act(&mut self, action: &Value) -> Result<Cost, Error> {
        let json = serde_json::to_string(action)?;
        let mut cost = Cost::default();
        let start = Instant::now();
        let fast = self.editor.fast_path_json(&json);
        let output = self.editor.dispatch_json(&json);
        cost.editor = start.elapsed();
        cost.engine_bytes = fast.len();
        self.deliver(output, &mut cost)?;
        Ok(cost)
    }

    fn deliver(&mut self, output: Output, cost: &mut Cost) -> Result<(), Error> {
        let mut waiting = vec![output];
        while let Some(output) = waiting.pop() {
            cost.engine_bytes += output.engine_commands.len();
            let start = Instant::now();
            let encoded: Vec<String> =
                output.events.iter().map(serde_json::to_string).collect::<Result<_, _>>()?;
            cost.encoding += start.elapsed();
            for json in encoded {
                cost.events += 1;
                cost.event_bytes += json.len();
                if cost.largest.as_ref().is_none_or(|largest| json.len() > largest.len()) {
                    cost.largest = Some(json);
                }
            }
            for request in output.host_requests {
                if let Some(response) = self.disk.answer(request) {
                    let start = Instant::now();
                    let answered = self.editor.host_response(response);
                    cost.editor += start.elapsed();
                    waiting.push(answered);
                }
            }
        }
        Ok(())
    }

    fn tick(&mut self, now_ms: u64) -> Result<Cost, Error> {
        self.act(&json!({ "type": "tick", "now_ms": now_ms }))
    }
}

fn kind_of(json: &str) -> String {
    let kind = serde_json::from_str::<Value>(json)
        .ok()
        .and_then(|value| value.get("type").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_default();
    if kind == "rejected" { format!("{kind} {json}") } else { kind }
}

fn note(pitch: u64) -> Value {
    json!({ "pitch": pitch, "velocity": 100, "gate_ticks": 240, "offset_ticks": 0 })
}

fn lock(param: u64) -> Value {
    json!({
        "target": { "type": "shell" },
        "param": param,
        "value": 0.5,
        "mode": "absolute",
        "ramp": false,
        "random": 0.0,
    })
}

fn commands() -> [Value; 3] {
    [
        json!({ "type": "glide", "time": 0.3 }),
        json!({ "type": "vibrato", "rate": 0.5, "depth": 0.5 }),
        json!({ "type": "retrig", "count": 2, "velocity_ramp": 0.5 }),
    ]
}

fn step(size: &Size, pitches: impl Iterator<Item = u64>, melodic: bool) -> Value {
    let locks = if melodic { size.locks } else { 0 };
    let commands: Vec<Value> =
        commands().into_iter().take(if melodic { size.commands } else { 0 }).collect();
    json!({
        "notes": pitches.map(note).collect::<Vec<Value>>(),
        "instrument": null,
        "probability": 100,
        "condition": { "type": "always" },
        "locks": (0..locks).map(lock).collect::<Vec<Value>>(),
        "commands": commands,
    })
}

fn lane(steps: u64, every: u64, step: &Value) -> Value {
    let mut lane = Map::new();
    if every > 0 {
        for at in (0..steps).step_by(usize::try_from(every).unwrap_or(1)) {
            lane.insert(at.to_string(), step.clone());
        }
    }
    Value::Object(lane)
}

fn clip(size: &Size, melodic: bool) -> Value {
    let steps = size.bars * STEPS_PER_BAR;
    let lanes: Vec<Value> = if melodic {
        let pitches = (0..size.notes).map(|index| 48 + 2 * index);
        vec![lane(steps, size.melodic_step_every, &step(size, pitches, true))]
    } else {
        let hit = step(size, std::iter::once(36), false);
        (0..KIT_LANES).map(|_| lane(steps, size.kit_hit_every, &hit)).collect()
    };
    json!({ "step": "sixteenth", "length": null, "lanes": lanes })
}

fn grown(stored: &[u8], size: &Size) -> Result<Vec<u8>, Error> {
    let mut file: Value = serde_json::from_slice(stored)?;
    let project = file.get_mut("project").ok_or("a stored song has a project")?;
    let template = project
        .get("patterns")
        .and_then(|patterns| patterns.get(0))
        .cloned()
        .ok_or("a new song has a pattern")?;
    let playing_tracks = 1 + size.melodic_tracks;
    let pattern_groups = size.patterns.div_ceil(size.clips_shared_by);
    let mut clips = Vec::new();
    let mut patterns = Vec::new();
    for pattern in 0..size.patterns {
        let group = pattern / size.clips_shared_by;
        let refs: Vec<Value> = (0..TRACKS)
            .map(|track| {
                if track < playing_tracks {
                    json!(group * playing_tracks + track)
                } else {
                    Value::Null
                }
            })
            .collect();
        let mut next = template.clone();
        if let Some(fields) = next.as_object_mut() {
            fields.insert("name".to_owned(), json!(format!("P{pattern}")));
            fields.insert("bars".to_owned(), json!(size.bars));
            fields.insert("clips".to_owned(), Value::Array(refs));
        }
        patterns.push(next);
    }
    for _ in 0..pattern_groups {
        for track in 0..playing_tracks {
            clips.push(clip(size, track != KIT_TRACK));
        }
    }
    let rows: Vec<Value> = (0..size.song_rows)
        .map(|row| {
            json!({
                "pattern": row % size.patterns,
                "repeats": 1,
                "muted_tracks": 0,
                "transpose": 0,
                "fill": false,
            })
        })
        .collect();
    if let Some(fields) = project.as_object_mut() {
        fields.insert("clips".to_owned(), Value::Array(clips));
        fields.insert("patterns".to_owned(), Value::Array(patterns));
        fields.insert("song".to_owned(), Value::Array(rows));
    }
    Ok(serde_json::to_vec(&file)?)
}

fn stored_song(size: &Size) -> Result<Vec<u8>, Error> {
    let mut rig = Rig::started(Disk::default())?;
    rig.act(&json!({ "type": "new_song" }))?;
    for _ in 0..size.melodic_tracks {
        rig.act(&json!({ "type": "add_track", "role": "lead" }))?;
    }
    rig.act(&json!({ "type": "save" }))?;
    let stored = rig.disk.files.get(SONG_KEY).ok_or("a new song is stored")?;
    grown(stored, size)
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times.get(times.len() / 2).copied().unwrap_or_default()
}

fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1_000.0
}

fn kilobytes(bytes: usize) -> String {
    format!("{} KB", bytes.div_ceil(1024))
}

fn line(report: &mut String, what: &str, cost: &Cost) -> Result<(), Error> {
    let largest = cost.largest.as_ref().map_or_else(String::new, |json| {
        format!(", largest {} {}", kind_of(json), kilobytes(json.len()))
    });
    writeln!(
        report,
        "  {what}: editor {:.2} ms, encoding events {:.2} ms; {} events {}{largest}; engine {}",
        milliseconds(cost.editor),
        milliseconds(cost.encoding),
        cost.events,
        kilobytes(cost.event_bytes),
        kilobytes(cost.engine_bytes),
    )?;
    Ok(())
}

fn typical(costs: Vec<Cost>) -> Cost {
    let editor = median(costs.iter().map(|cost| cost.editor).collect());
    let encoding = median(costs.iter().map(|cost| cost.encoding).collect());
    let mut last = costs.into_iter().last().unwrap_or_default();
    last.editor = editor;
    last.encoding = encoding;
    last
}

fn toggle_step(rig: &mut Rig, on: bool) -> Result<Cost, Error> {
    let kind = if on { "put_step" } else { "clear_step" };
    rig.act(&json!({ "type": kind, "track": KIT_TRACK, "row": 0, "step": 1 }))
}

fn knob_gesture(rig: &mut Rig, address: &Value, gesture: u32) -> Result<Cost, Error> {
    let mut moves = Vec::new();
    for turn in 0..KNOB_MOVES {
        moves.push(rig.act(&json!({
            "type": "set_param",
            "address": address,
            "value": f64::from(turn) / f64::from(KNOB_MOVES),
            "gesture_id": gesture,
        }))?);
    }
    Ok(typical(moves))
}

fn measure_size(size: &Size, out_dir: &Path, report: &mut String) -> Result<(), Error> {
    let stored = stored_song(size)?;
    let file = out_dir.join(format!("scale-{}.json", size.patterns));
    fs::write(&file, &stored)?;
    writeln!(report, "{}: {} stored, {}", size.name, kilobytes(stored.len()), file.display())?;
    let mut disk = Disk::default();
    disk.files.insert(SONG_KEY.to_owned(), stored);
    let mut rig = Rig::started(disk)?;
    let opened = rig.act(&json!({ "type": "open_song", "song": 1 }))?;
    line(report, "open", &opened)?;
    let mut now_ms = 0;
    rig.tick(now_ms)?;

    let mut edits = Vec::new();
    for repeat in 0..REPEATS {
        edits.push(toggle_step(&mut rig, repeat % 2 == 0)?);
    }
    line(report, "one step edit, no save due", &typical(edits))?;

    let (journaled, written) = (rig.disk.journaled_bytes, rig.disk.written_bytes);
    let mut saves = Vec::new();
    for repeat in 0..REPEATS {
        let edit = toggle_step(&mut rig, repeat % 2 == 1)?;
        now_ms += AUTOSAVE_MS;
        let mut both = rig.tick(now_ms)?;
        both.editor += edit.editor;
        saves.push(both);
    }
    line(report, "one step edit and the autosave it brings", &typical(saves))?;
    writeln!(
        report,
        "    each autosave journals {} and writes {}",
        kilobytes((rig.disk.journaled_bytes - journaled) / REPEATS),
        kilobytes((rig.disk.written_bytes - written) / REPEATS),
    )?;

    let level = json!({ "type": "track_mix", "track": KIT_TRACK, "param": 0 });
    line(report, "one mixer knob move in a gesture", &knob_gesture(&mut rig, &level, 1)?)?;
    if size.melodic_tracks > 0 {
        let synth = json!({ "type": "instrument_source", "instrument": FIRST_SYNTH, "param": 0 });
        line(report, "one synth knob move in a gesture", &knob_gesture(&mut rig, &synth, 2)?)?;
    }

    let undone = rig.act(&json!({ "type": "undo" }))?;
    line(report, "undo", &undone)?;

    let start = Instant::now();
    let state = rig.editor.state();
    let mut whole = Cost { editor: start.elapsed(), ..Cost::default() };
    rig.deliver(Output { events: state, ..Output::default() }, &mut whole)?;
    line(report, "the whole state for a new mirror", &whole)?;
    let behind = queued_turns(Paced::new(rig.editor), &level)?;
    writeln!(
        report,
        "  one mixer knob move while the editor is behind: heard after {:.3} ms, applied once",
        milliseconds(behind),
    )?;
    Ok(())
}

fn queued_turns(mut paced: Paced, address: &Value) -> Result<Duration, Error> {
    let mut times = Vec::new();
    for turn in 0..KNOB_MOVES {
        let json = serde_json::to_string(&json!({
            "type": "set_param",
            "address": address,
            "value": f64::from(turn) / f64::from(KNOB_MOVES),
            "gesture_id": 3,
        }))?;
        let start = Instant::now();
        paced.dispatch_json(&json, &mut |_| {});
        times.push(start.elapsed());
    }
    Ok(median(times))
}

pub fn measure(out_dir: &Path) -> Result<String, Error> {
    fs::create_dir_all(out_dir)?;
    let mut report = String::new();
    if cfg!(debug_assertions) {
        writeln!(report, "times are only meaningful in release builds")?;
    }
    for size in &SIZES {
        measure_size(size, out_dir, &mut report)?;
    }
    Ok(report)
}
