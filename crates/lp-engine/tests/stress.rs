mod stress_project;

use lp_engine::Limits;
use lp_engine::log::CommandLog;
use lp_engine::reply::{self, Reply};

#[test]
fn the_stress_project_sounds_every_voice_and_stays_finite() {
    for effects in [stress_project::SPACE, stress_project::MIXED] {
        sounds_every_voice_and_stays_finite(effects);
    }
}

fn sounds_every_voice_and_stays_finite(effects: [&str; 4]) {
    let settled = stress_project::SETTLED_FRAMES;
    let frames = settled + 48_000;
    let mut log = CommandLog::new(u64::try_from(frames).expect("a short log"));
    log.at(0, &stress_project::commands(effects));
    let rendered = log.replay(&Limits::FULL);
    let voices: Vec<u32> = reply::decode(&rendered.replies)
        .filter_map(|reply| match reply {
            Reply::Telemetry(telemetry) => {
                let frame = usize::try_from({ telemetry.frame }).expect("a short log");
                (frame > settled).then_some(telemetry.active_voices)
            }
            Reply::NoteStamp(_)
            | Reply::Scope(_)
            | Reply::SongEnded(_)
            | Reply::ParamStamp(_)
            | Reply::RecordChunk(_)
            | Reply::RecordStopped(_)
            | Reply::SampleRefused(_)
            | Reply::Lost(_) => None,
        })
        .collect();
    assert_eq!(voices.len(), 30);
    assert!(voices.iter().all(|voices| *voices == 64), "{voices:?}");
    assert!(rendered.left.iter().all(|sample| sample.is_finite() && sample.abs() <= 1.0));
    let loudest = rendered.left[settled..].iter().fold(0.0_f32, |peak, x| peak.max(x.abs()));
    assert!(loudest > 0.1, "{loudest}");
}
