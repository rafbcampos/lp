use crate::support::*;
use lp_engine::command::*;
use lp_engine::params::{LEVEL, VELOCITY, VOICE_MODE};
use lp_mod_acid::Acid;
use lp_module::{Block, Init, ParamBlock, Source, Stereo};

const GATE: u32 = 120;
const GATE_FRAMES: usize = GATE as usize * FRAMES_PER_TICK;
const SUB_BLOCK: usize = 16;
const ACCENTED: u8 = 127;
const PLAIN: u8 = 90;
const OPENING: core::ops::Range<usize> = 400..1_600;

const LINE: [(u8, u8); 8] = [
    (36, ACCENTED),
    (36, ACCENTED),
    (36, ACCENTED),
    (36, ACCENTED),
    (43, PLAIN),
    (36, ACCENTED),
    (48, ACCENTED),
    (36, ACCENTED),
];

const SETTINGS: [(&str, f32); 3] = [("accent", 1.0), ("env_mod", 0.5), ("resonance", 0.6)];

fn acid_values() -> Vec<f32> {
    let descriptor = Acid::DESCRIPTOR;
    descriptor
        .params
        .iter()
        .map(|param| {
            let set = SETTINGS.iter().find(|(help, _)| *help == param.help);
            set.map_or(param.default, |(_, value)| *value)
        })
        .collect()
}

fn engine_line() -> Vec<f32> {
    let mut rig = Rig::new();
    rig.send(&[
        instrument(0, "lp.acid"),
        shell(0, VOICE_MODE, 1.0),
        shell(0, VELOCITY, 0.0),
        shell(0, LEVEL, 0.6),
        Command::SetTrack(SetTrack {
            track: TrackId(0),
            kind: TRACK_MELODIC,
            instrument: InstrumentId(0),
        }),
    ]);
    for (help, value) in SETTINGS {
        rig.send(&[source(0, param_of("lp.acid", help), value)]);
    }
    let mut commands = vec![Command::ClipBegin(ClipBegin { clip: ClipId(0), length: BAR })];
    commands.extend((0_i32..).zip(LINE).map(|(step, (pitch, velocity))| {
        Command::ClipNote(ClipNote {
            lane: RowId(0),
            pitch,
            velocity,
            tick: step * 240,
            gate: GATE,
            instrument: InstrumentId::NONE,
        })
    }));
    commands.extend([Command::ClipEnd, Command::SetPattern(pattern(0, 1, &[(0, 0)])), play(0)]);
    rig.send(&commands);
    let out = rig.run(LINE.len() * STEP_FRAMES + STEP_FRAMES);
    let first = out.iter().position(|sample| *sample != 0.0).expect("the line sounds");
    out[first..first + LINE.len() * STEP_FRAMES].to_vec()
}

fn one_voice_struck_in_place() -> Vec<f32> {
    let values = acid_values();
    let params = ParamBlock { start: &values, end: &values };
    let mut shared = Acid::build(&Init::at(48_000.0));
    let mut voice = <Acid as Source>::Voice::default();
    let mut out = vec![0.0; LINE.len() * STEP_FRAMES];
    for (step, (pitch, velocity)) in LINE.iter().enumerate() {
        let note = lp_module::NoteOn {
            pitch: f32::from(*pitch),
            velocity: f32::from(*velocity) / 127.0,
            accent: 0.0,
            legato: false,
            seed: 1,
        };
        Acid::note_on(&mut voice, &shared, &note, &params);
        let span = &mut out[step * STEP_FRAMES..(step + 1) * STEP_FRAMES];
        for (frame, chunk) in (0..).step_by(SUB_BLOCK).zip(span.chunks_mut(SUB_BLOCK)) {
            if frame == GATE_FRAMES / SUB_BLOCK * SUB_BLOCK {
                Acid::note_off(&mut voice);
            }
            let mut right = [0.0; SUB_BLOCK];
            let ctx = Block { frames: chunk.len(), tempo_cbpm: 12_000, tick: 0, playing: true };
            Acid::update(&mut shared, &ctx, &params);
            let mut stereo = Stereo { l: chunk, r: &mut right[..] };
            Acid::render(&mut voice, &shared, &ctx, &params, &mut stereo);
        }
    }
    out
}

fn openings(line: &[f32]) -> Vec<f32> {
    line.chunks(STEP_FRAMES).map(|step| brightness(&step[OPENING])).collect()
}

fn edge_roughness(line: &[f32], edge: usize) -> f32 {
    let around = &line[edge.saturating_sub(48)..edge + 96];
    let roughest = around
        .windows(3)
        .map(|three| (three[0] - 2.0 * three[1] + three[2]).abs())
        .fold(0.0, f32::max);
    roughest / peak(around).max(f32::MIN_POSITIVE)
}

#[test]
fn accents_in_a_row_build_up_through_the_engine_as_one_voice_struck_in_place_does() {
    let engine = openings(&engine_line());
    let source = openings(&one_voice_struck_in_place());
    assert!(source[1] > 1.1 * source[0], "the source builds up: {source:?}");
    for (step, (heard, built)) in engine.iter().zip(&source).enumerate() {
        let (heard, built) = (heard / engine[0], built / source[0]);
        assert!((heard / built - 1.0).abs() < 0.02, "step {step}: {engine:?} against {source:?}");
    }
}

#[test]
fn an_acid_line_struck_in_place_adds_no_click_at_its_note_edges() {
    let engine = engine_line();
    let source = one_voice_struck_in_place();
    let edges = (0..LINE.len()).flat_map(|step| {
        let start = step * STEP_FRAMES;
        [start.max(48), start + GATE_FRAMES]
    });
    for edge in edges {
        let (heard, made) = (edge_roughness(&engine, edge), edge_roughness(&source, edge));
        assert!(heard < 1.25 * made + 0.01, "frame {edge}: {heard} against the source's {made}");
    }
}
