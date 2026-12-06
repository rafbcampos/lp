use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use lp_engine::command::{
    self, BusId, ChainPlace, Command, InstrumentId, ModuleNumber, SampleFree, SampleId, SampleMode,
    SamplerBegin, SetInsert, SetInstrument, SlotId, TrackId,
};
use lp_engine::{Audio, Control, Engine, Limits, WORKLET_MEMORY_BYTES, module_number, modules};
use lp_module::Kind;

struct Counting;

static HELD: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

#[expect(unsafe_code, reason = "counting what the engine holds needs a global allocator")]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let held = HELD.fetch_add(layout.size(), Ordering::SeqCst) + layout.size();
        MOST.fetch_max(held, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        HELD.fetch_sub(layout.size(), Ordering::SeqCst);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const SHARE_LEFT_TO_THE_ALLOCATOR: usize = 10;
const MEBIBYTE: usize = 1024 * 1024;

fn held() -> usize {
    HELD.load(Ordering::SeqCst)
}

struct Rig {
    control: Control,
    audio: Audio,
}

impl Rig {
    fn send(&mut self, commands: &[Command]) {
        let mut records = Vec::new();
        for command in commands {
            command.encode(&mut records);
        }
        self.control.push(&records);
    }

    fn settle(&mut self) {
        let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
        let mut replies = [0; 8192];
        for _ in 0..64 {
            self.audio.process(&mut left, &mut right);
            self.control.drain(&mut replies);
            if self.control.is_settled() {
                break;
            }
        }
        self.audio.process(&mut left, &mut right);
        self.control.drain(&mut replies);
    }
}

fn chains(limits: &Limits) -> Vec<ChainPlace> {
    let byte = |number: u16| u8::try_from(number).expect("a few");
    let tracks = (0..limits.tracks).map(|track| ChainPlace::Track(TrackId(byte(track))));
    let buses = (0..limits.buses).map(|bus| ChainPlace::Bus(BusId(byte(bus))));
    tracks.chain(buses).chain([ChainPlace::Master]).collect()
}

fn fill_every_slot(rig: &mut Rig, limits: &Limits, module: ModuleNumber) {
    for chain in chains(limits) {
        for slot in 0..limits.inserts {
            let slot = SlotId(u8::try_from(slot).expect("a few slots"));
            rig.send(&[Command::SetInsert(SetInsert { chain, slot, module })]);
        }
    }
}

fn footprint(build: impl FnOnce(&mut Rig)) -> usize {
    let (control, audio) = Engine::new(&Limits::FULL);
    let mut rig = Rig { control, audio };
    rig.settle();
    let before = held();
    build(&mut rig);
    rig.settle();
    held().saturating_sub(before)
}

fn largest(kind: Kind, build: impl Fn(&mut Rig, ModuleNumber)) -> (ModuleNumber, usize) {
    modules()
        .iter()
        .filter(|descriptor| descriptor.kind == kind)
        .filter_map(|descriptor| module_number(descriptor.id))
        .map(|module| (module, footprint(|rig| build(rig, module))))
        .max_by_key(|(_, bytes)| *bytes)
        .expect("modules of every kind")
}

fn mebibytes(bytes: usize) -> usize {
    bytes.div_ceil(MEBIBYTE)
}

#[test]
fn the_worst_a_song_can_ask_for_fits_the_worklet_with_room_for_its_allocator() {
    let _alone = ONE_AT_A_TIME.lock().expect("no test panicked holding it");
    let limits = Limits::FULL;
    let (effect, effect_bytes) = largest(Kind::Effect, |rig, module| {
        rig.send(&[Command::SetInsert(SetInsert {
            chain: ChainPlace::Master,
            slot: SlotId(0),
            module,
        })]);
    });
    let (source, _) = largest(Kind::Source, |rig, module| {
        rig.send(&[Command::SetInstrument(SetInstrument { instrument: InstrumentId(0), module })]);
    });
    let sampler = module_number("lp.sampler").expect("compiled in");

    MOST.store(held(), Ordering::SeqCst);
    let before = held();
    let (control, audio) = Engine::new(&limits);
    let mut rig = Rig { control, audio };
    for instrument in 0..limits.instruments {
        let module = if instrument < limits.samples { sampler } else { source };
        rig.send(&[Command::SetInstrument(SetInstrument {
            instrument: InstrumentId(instrument),
            module,
        })]);
    }
    fill_every_slot(&mut rig, &limits, effect);
    rig.settle();

    let frames = usize::try_from(limits.sample_frames).expect("a minute");
    let pool_values = usize::try_from(limits.sample_pool_bytes).expect("a pool") / 4;
    let longest = vec![0.25_f32; frames];
    let mut loaded = 0;
    let mut number = 0_u16;
    while loaded + frames <= pool_values {
        let mut records = Vec::new();
        command::sample(&mut records, SampleId(number), 1, &longest);
        rig.control.push(&records);
        let bound = InstrumentId(number % limits.instruments);
        rig.send(&[
            Command::SamplerBegin(SamplerBegin {
                instrument: bound,
                sample: SampleId(number),
                mode: SampleMode::Sliced,
            }),
            Command::SamplerEnd,
        ]);
        loaded += frames;
        number += 1;
    }
    rig.settle();
    for freed in 0..number {
        rig.send(&[Command::SampleFree(SampleFree { sample: SampleId(freed) })]);
    }
    let mut reloaded = 0;
    while reloaded < number {
        let mut records = Vec::new();
        command::sample(&mut records, SampleId(number + reloaded), 1, &longest);
        rig.control.push(&records);
        reloaded += 1;
    }
    fill_every_slot(&mut rig, &limits, effect);
    rig.settle();

    let most = MOST.load(Ordering::SeqCst) - before;
    let budget = WORKLET_MEMORY_BYTES / 100 * (100 - SHARE_LEFT_TO_THE_ALLOCATOR);
    assert!(
        most <= budget,
        "at most {} MiB held: every slot and those in flight with the largest effect ({} MiB \
         each), a full pool twice over and every instrument; the worklet has {} MiB",
        mebibytes(most),
        mebibytes(effect_bytes),
        mebibytes(WORKLET_MEMORY_BYTES),
    );
    assert!(most > budget / 2, "the measure reached {} MiB only", mebibytes(most));
}

#[test]
fn an_engine_keeps_no_room_for_samples_before_one_arrives() {
    let _alone = ONE_AT_A_TIME.lock().expect("no test panicked holding it");
    let before = held();
    let engine = Engine::new(&Limits::FULL);
    let created = held() - before;
    drop(engine);
    assert!(created < 8 * MEBIBYTE, "a new engine holds {} MiB", mebibytes(created));
}
