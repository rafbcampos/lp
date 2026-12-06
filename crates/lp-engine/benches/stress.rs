use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use lp_engine::{Audio, Control, Engine, Limits};

#[path = "../tests/stress_project/mod.rs"]
mod stress_project;

const QUANTUM: usize = 128;
const SECOND: usize = 48_000;

struct Host {
    control: Control,
    audio: Audio,
    left: [f32; QUANTUM],
    right: [f32; QUANTUM],
}

impl Host {
    fn render(&mut self, frames: usize) {
        for _ in 0..frames / QUANTUM {
            self.audio.process(&mut self.left, &mut self.right);
            self.control.drain(&mut [0; 4096]);
        }
    }

    fn settled(effects: [&str; 4]) -> Self {
        let (control, audio) = Engine::new(&Limits::FULL);
        let mut host = Self { control, audio, left: [0.0; QUANTUM], right: [0.0; QUANTUM] };
        let mut records = Vec::new();
        for command in stress_project::commands(effects) {
            command.encode(&mut records);
        }
        host.control.push(&records);
        host.render(stress_project::SETTLED_FRAMES);
        host
    }
}

fn stress(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("stress project");
    group.sample_size(20);
    for (name, effects) in [
        ("one second", stress_project::SPACE),
        ("one second, mixed effects", stress_project::MIXED),
    ] {
        group.bench_function(name, |bencher| {
            bencher.iter_batched(
                || Host::settled(effects),
                |mut host| {
                    host.render(SECOND);
                    host
                },
                BatchSize::PerIteration,
            );
        });
    }
    group.finish();
}

criterion_group!(benches, stress);
criterion_main!(benches);
