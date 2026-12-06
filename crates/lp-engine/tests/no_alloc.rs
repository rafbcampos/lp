use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use lp_engine::command::{Command, NoteOff, NoteOn};
use lp_engine::{Engine, Limits};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

#[test]
fn process_never_allocates_while_notes_start_steal_and_end() {
    let limits = Limits { voices: 4, ..Limits::FULL };
    let (mut control, mut audio) = Engine::new(&limits);
    let mut left = [0.0; 128];
    let mut right = [0.0; 128];
    let mut replies = [0; 4096];
    for quantum in 0_u32..2000 {
        let mut records = Vec::new();
        let pitch = 40 + u8::try_from(quantum % 24).expect("below 24");
        if quantum % 3 == 0 {
            Command::NoteOn(NoteOn { pitch, velocity: 100 }).encode(&mut records);
        }
        if quantum % 7 == 0 {
            Command::NoteOff(NoteOff { pitch }).encode(&mut records);
        }
        control.push(&records);
        assert_no_alloc(|| audio.process(&mut left, &mut right));
        control.drain(&mut replies);
    }
}
