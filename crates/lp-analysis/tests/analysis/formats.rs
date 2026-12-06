use std::path::Path;

use lp_analysis::{Audio, Channels, MAX_SLICES, detect_onsets, import};

const CLIP_FRAMES: usize = 36_000;
const ONE_MILLISECOND: usize = 48;
const TEN_MILLISECONDS: u32 = 480;
const HITS: [u32; 3] = [0, 12_000, 24_000];

fn fixture(path: &str) -> Audio {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(path);
    import(&std::fs::read(file).expect("a committed file")).expect("a readable file")
}

fn first_channel(audio: &Audio) -> Vec<f32> {
    audio.samples().iter().step_by(audio.channels().count()).copied().collect()
}

#[test]
fn lossless_files_hold_exactly_what_the_wav_holds() {
    let original = fixture("loops/kick_hat_snare.wav");
    for name in ["formats/kick_hat.flac", "formats/kick_hat.aiff"] {
        let audio = fixture(name);
        assert_eq!(audio.channels(), Channels::Mono, "{name}");
        assert_eq!(audio.samples(), &original.samples()[..CLIP_FRAMES], "{name}");
    }
}

#[test]
fn lossy_files_come_out_as_long_as_they_went_in_with_their_hits_in_place() {
    let original = fixture("loops/kick_hat_snare.wav");
    let cases =
        [("formats/kick_hat.mp3", Channels::Mono), ("formats/kick_hat.ogg", Channels::Stereo)];
    for (name, channels) in cases {
        let audio = fixture(name);
        assert_eq!(audio.channels(), channels, "{name}");
        assert!(audio.frame_count().abs_diff(CLIP_FRAMES) <= ONE_MILLISECOND, "{name}");

        let heard = first_channel(&audio);
        let error: f32 = heard.iter().zip(original.samples()).map(|(a, b)| (a - b).powi(2)).sum();
        let signal: f32 =
            original.samples()[..CLIP_FRAMES].iter().map(|sample| sample.powi(2)).sum();
        assert!(error < 0.15 * signal, "{name}: error {error} against {signal}");

        let slices = detect_onsets(&audio).slices(0.5, MAX_SLICES);
        assert_eq!(slices.len(), HITS.len(), "{name}: {slices:?}");
        for (slice, hit) in slices.iter().zip(HITS) {
            assert!(slice.abs_diff(hit) <= TEN_MILLISECONDS, "{name}: {slices:?}");
        }
    }
}
