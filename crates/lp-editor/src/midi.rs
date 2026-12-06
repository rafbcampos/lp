use lp_engine::params::{
    ATTACK, CUTOFF, MIX_LEVEL, MIX_PAN, MIX_SEND_A, MIX_SEND_B, RELEASE, RESONANCE,
};
use lp_model::{Project, TrackId, TrackKind, limits};
use lp_module::ParamId;

use crate::edit;
use crate::protocol::{Action, ParamAddress, Reason};

const PAUSE_MS: f64 = 1_000.0;

#[derive(Debug, Clone, Copy)]
enum Place {
    Mix(ParamId),
    Shell(ParamId),
}

fn place(controller: u8) -> Option<Place> {
    match controller {
        7 => Some(Place::Mix(MIX_LEVEL)),
        10 => Some(Place::Mix(MIX_PAN)),
        71 => Some(Place::Shell(RESONANCE)),
        72 => Some(Place::Shell(RELEASE)),
        73 => Some(Place::Shell(ATTACK)),
        74 => Some(Place::Shell(CUTOFF)),
        91 => Some(Place::Mix(MIX_SEND_A)),
        94 => Some(Place::Mix(MIX_SEND_B)),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Turned {
    pub(crate) address: ParamAddress,
    pub(crate) value: f32,
}

impl Turned {
    pub(crate) fn action(self) -> Action {
        Action::SetParam { address: self.address, value: self.value, gesture_id: None }
    }
}

pub(crate) fn turned(
    project: &Project,
    focus: Option<TrackId>,
    controller: u8,
    value: u8,
) -> Result<Option<Turned>, Reason> {
    if controller > limits::MIDI_MAX || value > limits::MIDI_MAX {
        return Err(Reason::OutOfRange);
    }
    let Some(track) = focus else { return Ok(None) };
    let kind = project.track(track).map(|track| &track.kind);
    let address = match (place(controller), kind) {
        (Some(Place::Mix(param)), Some(_)) => ParamAddress::TrackMix { track, param: param.into() },
        (
            Some(Place::Shell(param)),
            Some(TrackKind::Melodic { instrument, .. } | TrackKind::Chords { instrument, .. }),
        ) => ParamAddress::InstrumentShell { instrument: *instrument, param: param.into() },
        _ => return Ok(None),
    };
    let value = edit::velocity_share(value);
    Ok(Some(Turned { address, value }))
}

#[derive(Debug)]
struct Turn {
    turned: ParamAddress,
    last_ms: f64,
    run: u32,
}

#[derive(Debug, Default)]
pub(crate) struct Turning {
    turns: Vec<Turn>,
    runs: u32,
}

impl Turning {
    pub(crate) fn forget(&mut self) {
        self.turns.clear();
    }

    pub(crate) fn run(&mut self, turned: ParamAddress, at_ms: f64) -> u32 {
        self.turns.retain(|turn| (0.0..=PAUSE_MS).contains(&(at_ms - turn.last_ms)));
        if let Some(turn) = self.turns.iter_mut().find(|turn| turn.turned == turned) {
            turn.last_ms = at_ms;
            return turn.run;
        }
        self.runs = self.runs.wrapping_add(1);
        self.turns.push(Turn { turned, last_ms: at_ms, run: self.runs });
        self.runs
    }
}
