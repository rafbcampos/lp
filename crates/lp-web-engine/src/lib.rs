use core::cell::UnsafeCell;
use core::ptr;

use lp_engine::{Audio, Control, Engine, Limits};

const MAX_FRAMES: usize = 128;

const COMMAND_BYTES: usize = 8192;

const REPLY_BYTES: usize = 8188;

struct Host {
    control: Control,
    audio: Audio,
    commands: [u8; COMMAND_BYTES],
    replies: [u8; REPLY_BYTES],
    left: [f32; MAX_FRAMES],
    right: [f32; MAX_FRAMES],
}

struct Global(UnsafeCell<Option<Host>>);

#[expect(unsafe_code, reason = "a WASM instance has no threads to synchronise with")]
unsafe impl Sync for Global {}

static HOST: Global = Global(UnsafeCell::new(None));

#[expect(unsafe_code, reason = "the single global behind the raw exports")]
fn host() -> Option<&'static mut Host> {
    unsafe { (*HOST.0.get()).as_mut() }
}

fn capacity(bytes: usize) -> u32 {
    u32::try_from(bytes).unwrap_or(u32::MAX)
}

#[unsafe(no_mangle)]
#[expect(unsafe_code, reason = "raw export and the single global behind it")]
pub extern "C" fn lp_start() {
    let (control, audio) = Engine::new(&Limits::FULL);
    let host = Host {
        control,
        audio,
        commands: [0; COMMAND_BYTES],
        replies: [0; REPLY_BYTES],
        left: [0.0; MAX_FRAMES],
        right: [0.0; MAX_FRAMES],
    };
    unsafe { *HOST.0.get() = Some(host) };
}

#[unsafe(no_mangle)]
#[expect(unsafe_code, reason = "raw export")]
pub extern "C" fn lp_command_ptr() -> *mut u8 {
    host().map_or(ptr::null_mut(), |host| host.commands.as_mut_ptr())
}

#[unsafe(no_mangle)]
#[expect(unsafe_code, reason = "raw export")]
pub extern "C" fn lp_command_capacity() -> u32 {
    capacity(COMMAND_BYTES)
}

#[unsafe(no_mangle)]
#[expect(unsafe_code, reason = "raw export")]
pub extern "C" fn lp_push(len: u32) {
    let Some(host) = host() else { return };
    let len = usize::try_from(len).unwrap_or(usize::MAX);
    match host.commands.get(..len) {
        Some(records) => host.control.push(records),
        None => host.audio.refuse_batch(),
    }
}

#[unsafe(no_mangle)]
#[expect(unsafe_code, reason = "raw export")]
pub extern "C" fn lp_max_frames() -> u32 {
    capacity(MAX_FRAMES)
}

#[unsafe(no_mangle)]
#[expect(unsafe_code, reason = "raw export")]
pub extern "C" fn lp_process(frames: u32) -> u32 {
    let Some(host) = host() else { return 0 };
    let frames = usize::try_from(frames).unwrap_or(usize::MAX).min(MAX_FRAMES);
    let (Some(left), Some(right)) = (host.left.get_mut(..frames), host.right.get_mut(..frames))
    else {
        return 0;
    };
    host.audio.process(left, right);
    capacity(frames)
}

#[unsafe(no_mangle)]
#[expect(unsafe_code, reason = "raw export")]
pub extern "C" fn lp_set_load(share_of_real_time: f32) {
    if let Some(host) = host() {
        host.audio.set_load(share_of_real_time);
    }
}

#[unsafe(no_mangle)]
#[expect(unsafe_code, reason = "raw export")]
pub extern "C" fn lp_left_ptr() -> *const f32 {
    host().map_or(ptr::null(), |host| host.left.as_ptr())
}

#[unsafe(no_mangle)]
#[expect(unsafe_code, reason = "raw export")]
pub extern "C" fn lp_right_ptr() -> *const f32 {
    host().map_or(ptr::null(), |host| host.right.as_ptr())
}

#[unsafe(no_mangle)]
#[expect(unsafe_code, reason = "raw export")]
pub extern "C" fn lp_reply_ptr() -> *const u8 {
    host().map_or(ptr::null(), |host| host.replies.as_ptr())
}

#[unsafe(no_mangle)]
#[expect(unsafe_code, reason = "raw export")]
pub extern "C" fn lp_reply_capacity() -> u32 {
    capacity(REPLY_BYTES)
}

#[unsafe(no_mangle)]
#[expect(unsafe_code, reason = "raw export")]
pub extern "C" fn lp_drain() -> u32 {
    let Some(host) = host() else { return 0 };
    capacity(host.control.drain(&mut host.replies))
}
