use lp_editor::protocol::{Action, Event, GestureId, ParamAddress, PresetId, SongId};
use lp_engine::params::CUTOFF;
use lp_engine::reply::{self, Reply};
use lp_engine::{Audio, Control, Engine, Limits};
use lp_model::{InstrumentId, Lock, TrackId};

use crate::support::{Rig, rejection};

const BASS: TrackId = TrackId(1);

pub struct Live {
    pub rig: Rig,
    control: Control,
    audio: Audio,
}

impl Live {
    pub fn house() -> Self {
        let (control, audio) = Engine::new(&Limits::FULL);
        let mut live = Self { rig: Rig::with_house_stored(), control, audio };
        live.act(Action::EngineReady);
        live.act(Action::OpenSong { song: SongId(1) });
        live.run(600);
        live
    }

    pub fn act(&mut self, action: Action) -> Vec<Event> {
        if action.gesture().is_some() {
            let fast = self.rig.editor.fast_path(&action);
            self.control.push(&fast);
        }
        let output = self.rig.editor.dispatch(action);
        self.control.push(&output.engine_commands);
        self.rig.disk.serve(&mut self.rig.editor, output)
    }

    pub fn run(&mut self, quanta: usize) {
        for _ in 0..quanta {
            let (mut left, mut right) = ([0.0_f32; 128], [0.0_f32; 128]);
            self.control.push(&[]);
            self.audio.process(&mut left, &mut right);
            let mut bytes = [0_u8; 8192];
            let written = self.control.drain(&mut bytes);
            let forwarded = |reply: &Reply| {
                matches!(reply, Reply::ParamStamp(_) | Reply::NoteStamp(_) | Reply::SongEnded(_))
            };
            let mut stamps = Vec::new();
            for reply in reply::decode(&bytes[..written]).filter(forwarded) {
                reply.encode(&mut stamps);
            }
            if !stamps.is_empty() {
                let output = self.rig.editor.engine_reply(&stamps);
                self.control.push(&output.engine_commands);
                self.rig.disk.serve(&mut self.rig.editor, output);
            }
        }
    }

    pub fn all_locks(&self) -> Vec<(usize, u16, Lock)> {
        let project = self.rig.editor.project().expect("open");
        let mut found = Vec::new();
        for (index, clip) in project.clips.iter().enumerate() {
            for lane in &clip.lanes {
                for (at, step) in lane {
                    found.extend(step.locks.iter().map(|lock| (index, *at, *lock)));
                }
            }
        }
        found
    }

    fn bass(&self) -> InstrumentId {
        let project = self.rig.editor.project().expect("open");
        project.tracks[BASS.index()].instrument(0).expect("a bass")
    }

    fn cutoff(&self) -> ParamAddress {
        ParamAddress::InstrumentShell { instrument: self.bass(), param: CUTOFF.into() }
    }

    fn recording() -> Self {
        let mut live = Self::house();
        live.act(Action::FocusTrack { track: BASS });
        live.act(Action::SetRecordArm { armed: true });
        live.act(Action::Play);
        live.run(40);
        live
    }
}

#[test]
fn with_a_real_engine_a_turned_knob_is_recorded_as_a_lock() {
    let mut live = Live::recording();
    let address = live.cutoff();
    live.act(Action::SetParam { address, value: 0.3, gesture_id: Some(GestureId(3)) });
    live.run(40);
    assert_eq!(live.all_locks().len(), 1, "{:?}", live.all_locks());
}

#[test]
fn with_a_real_engine_choosing_a_preset_while_recording_writes_no_locks() {
    let mut live = Live::recording();
    let instrument = live.bass();
    let preset = PresetId("va/plucky-bass".to_owned());
    let events = live.act(Action::ApplyPreset { instrument, preset });
    assert_eq!(rejection(&events), None);
    live.run(40);
    assert_eq!(live.all_locks(), [], "a preset is not a knob the user turned");
}

#[test]
fn with_a_real_engine_undo_while_recording_writes_no_locks() {
    let mut live = Live::house();
    live.act(Action::FocusTrack { track: BASS });
    let address = live.cutoff();
    live.act(Action::SetParam { address, value: 0.3, gesture_id: None });
    live.act(Action::SetRecordArm { armed: true });
    live.act(Action::Play);
    live.run(40);
    live.act(Action::Undo);
    live.run(40);
    assert_eq!(live.all_locks(), [], "undo is not a knob the user turned");
    assert_eq!(live.rig.rejection(Action::Redo), None, "and the undone turn can still be redone");
}

#[test]
fn with_a_real_engine_the_end_of_a_take_writes_nothing_more() {
    let mut live = Live::recording();
    let address = live.cutoff();
    live.act(Action::SetParam { address, value: 0.3, gesture_id: None });
    live.run(40);
    let recorded = live.all_locks();
    live.act(Action::SetRecordArm { armed: false });
    live.act(Action::SetRecordArm { armed: true });
    live.run(40);
    assert_eq!(live.all_locks(), recorded, "letting go of record and arming again turns no knob");
}

#[test]
fn with_a_real_engine_arming_again_a_moment_later_writes_nothing_more() {
    let mut live = Live::recording();
    let address = live.cutoff();
    live.act(Action::SetParam { address, value: 0.3, gesture_id: None });
    live.run(40);
    let recorded = live.all_locks();
    live.act(Action::SetRecordArm { armed: false });
    live.run(1);
    live.act(Action::SetRecordArm { armed: true });
    live.run(40);
    assert_eq!(live.all_locks(), recorded);
}
