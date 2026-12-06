use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::time::Instant;

use lp_engine::command::Command;
use lp_engine::log::{CommandLog, QUANTUM};
use lp_engine::{Engine, Limits};

use crate::Error;
use crate::golden::LOG_EXTENSION;

#[path = "../../lp-engine/tests/stress_project/mod.rs"]
mod project;

const SECOND: usize = 48_000;
const TIMED_SECONDS: usize = 5;
const NO_EFFECTS: [&str; 4] = [""; 4];

struct Case {
    file: &'static str,
    what: &'static str,
    commands: Vec<Command>,
}

fn cases() -> [Case; 4] {
    [
        Case {
            file: "stress-space",
            what: "the stress project, reverb and delay in every slot",
            commands: project::commands(project::SPACE),
        },
        Case {
            file: "stress-mixed",
            what: "the stress project, mixed effects",
            commands: project::commands(project::MIXED),
        },
        Case {
            file: "stress-dry",
            what: "the stress project, no effects",
            commands: project::commands(NO_EFFECTS),
        },
        Case { file: "stress-empty", what: "an engine with no song", commands: Vec::new() },
    ]
}

fn log_of(commands: &[Command]) -> CommandLog {
    let frames = project::SETTLED_FRAMES + TIMED_SECONDS * SECOND;
    let mut log = CommandLog::new(u64::try_from(frames).unwrap_or(u64::MAX));
    log.at(0, commands);
    log
}

fn shares_of_real_time(log: &CommandLog) -> Vec<f64> {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    for entry in log.entries() {
        control.push(&entry.records);
    }
    let (mut left, mut right) = ([0.0_f32; QUANTUM], [0.0_f32; QUANTUM]);
    let mut replies = [0_u8; 4096];
    let mut render = |frames: usize| {
        for _ in 0..frames / QUANTUM {
            audio.process(&mut left, &mut right);
            control.drain(&mut replies);
        }
    };
    render(project::SETTLED_FRAMES);
    (0..TIMED_SECONDS)
        .map(|_| {
            let start = Instant::now();
            render(SECOND);
            start.elapsed().as_secs_f64()
        })
        .collect()
}

pub fn measure(out_dir: &Path) -> Result<String, Error> {
    fs::create_dir_all(out_dir)?;
    let mut report = String::new();
    for case in cases() {
        let log = log_of(&case.commands);
        let path = out_dir.join(case.file).with_extension(LOG_EXTENSION);
        fs::write(&path, log.encode())?;
        if cfg!(debug_assertions) {
            writeln!(report, "{}: CPU is only measured in release builds", case.what)?;
            continue;
        }
        let each_second = shares_of_real_time(&log);
        let mut sorted = each_second.clone();
        sorted.sort_by(f64::total_cmp);
        let median = sorted.get(sorted.len() / 2).copied().unwrap_or(f64::NAN);
        write!(report, "{}: {:.1}% of real time; second by second", case.what, median * 100.0)?;
        for share in each_second {
            write!(report, " {:.1}", share * 100.0)?;
        }
        writeln!(report, "; {}", path.display())?;
    }
    Ok(report)
}
