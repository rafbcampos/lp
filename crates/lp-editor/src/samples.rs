use std::sync::Arc;

use lp_analysis::{Audio, ImportError, detect_onsets, encode_wav, equal_slices, grid_slices, hash};
use lp_model::{
    InstrumentId, OnsetMark, Project, SampleId, SampleMeta, SampleMode, SampleUse, SliceBy,
    StepDiv, limits,
};

use crate::edit::{Edit, full};
use crate::protocol::{CutWays, GridStep, Limit, Reason, RoomPlace, SampleProblem};

pub(crate) const BLOB_PREFIX: &str = "blobs/";
pub(crate) const SAMPLER: &str = "lp.sampler";
pub(crate) const RESAMPLED: &str = "Resampled";
const DEFAULT_ROOT: u8 = 60;
pub(crate) const USUAL_SENSITIVITY: f32 = 0.5;
const USUAL_CUT: SliceBy = SliceBy::Onsets { sensitivity: USUAL_SENSITIVITY };
const USUAL_TENTHS: u8 = 5;
pub(crate) const PADS_IN_A_BANK: usize = 16;
const LEAST_FRAMES_TO_CUT: u32 = 24_000;
const LEAST_HITS_TO_CUT: usize = 3;

pub(crate) fn blob_key(hash: &str) -> String {
    format!("{BLOB_PREFIX}{hash}")
}

pub struct Analysed {
    pub meta: SampleMeta,
    pub wav: Vec<u8>,
}

fn problem(error: ImportError) -> SampleProblem {
    match error {
        ImportError::Unreadable => SampleProblem::NotAudio,
        ImportError::TooLong => SampleProblem::TooLong,
        ImportError::UnsupportedRate => SampleProblem::UnusualRate,
        ImportError::TooManyChannels => SampleProblem::TooManyChannels,
        ImportError::Empty => SampleProblem::Silent,
        ImportError::FileTooLarge => SampleProblem::FileTooLarge,
        ImportError::OutOfMemory => SampleProblem::OutOfMemory,
    }
}

fn named(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem).trim();
    let stem = if stem.is_empty() { "Sample" } else { stem };
    stem.chars().take(limits::SAMPLE_NAME_CHARS).collect()
}

fn described(name: &str, audio: &Audio) -> Result<Analysed, SampleProblem> {
    let frames = u32::try_from(audio.frame_count()).map_err(|_| SampleProblem::TooLong)?;
    let channels = u8::try_from(audio.channels().count()).map_err(|_| SampleProblem::NotAudio)?;
    let spans = usize::try_from(frames.div_ceil(limits::PEAK_SPAN_FRAMES)).unwrap_or(usize::MAX);
    let peaks = lp_analysis::peaks(audio, spans)
        .pairs()
        .iter()
        .flat_map(|peak| [peak.low, peak.high])
        .collect();
    let mut onsets: Vec<OnsetMark> = detect_onsets(audio)
        .candidates()
        .iter()
        .map(|onset| OnsetMark { frame: onset.frame, strength: onset.strength.clamp(0.0, 1.0) })
        .collect();
    if onsets.len() > limits::ONSETS {
        onsets.sort_by(|a, b| b.strength.total_cmp(&a.strength));
        onsets.truncate(limits::ONSETS);
        onsets.sort_by_key(|onset| onset.frame);
    }
    Ok(Analysed {
        meta: SampleMeta {
            name: named(name),
            hash: hash(audio),
            frames,
            channels,
            peaks,
            onsets,
            crossings: lp_analysis::crossings(audio),
        },
        wav: encode_wav(audio),
    })
}

pub const MAX_FILE_BYTES: usize = lp_analysis::MAX_FILE_BYTES;

#[must_use]
pub fn stored_matches(bytes: &[u8], hash: &str, frames: u32, channels: u8) -> bool {
    lp_analysis::decode_wav(bytes).is_ok_and(|audio| {
        lp_analysis::hash(&audio) == hash
            && u32::try_from(audio.frame_count()).is_ok_and(|count| count == frames)
            && audio.channels().count() == usize::from(channels)
    })
}

pub fn analyse(name: &str, bytes: &[u8]) -> Result<Analysed, SampleProblem> {
    described(name, &lp_analysis::import(bytes).map_err(problem)?)
}

pub(crate) fn checked(meta: SampleMeta) -> Result<SampleMeta, Reason> {
    if lp_model::is_sample(&meta) {
        Ok(meta)
    } else {
        Err(Reason::SampleRefused { problem: SampleProblem::NotAudio })
    }
}

pub(crate) fn carried(
    project: &Project,
    files: &std::collections::BTreeMap<String, Vec<u8>>,
) -> Result<Vec<(String, Vec<u8>)>, Reason> {
    project
        .samples
        .iter()
        .map(|(_, meta)| {
            let wav = files.get(&meta.hash).ok_or(Reason::InvalidFile)?;
            let audio = lp_analysis::decode_wav(wav).map_err(|_| Reason::InvalidFile)?;
            let matches = hash(&audio) == meta.hash
                && u32::try_from(audio.frame_count()).is_ok_and(|frames| frames == meta.frames)
                && audio.channels().count() == usize::from(meta.channels);
            if matches { Ok((meta.hash.clone(), wav.clone())) } else { Err(Reason::InvalidFile) }
        })
        .collect()
}

pub(crate) fn recorded(name: &str, stereo: Vec<f32>) -> Result<Analysed, Reason> {
    let audio =
        Audio::new(lp_analysis::Channels::Stereo, stereo).map_err(|_| Reason::InvalidFile)?;
    described(name, &audio).map_err(|problem| Reason::SampleRefused { problem })
}

pub(crate) fn most_resampled_values() -> usize {
    usize::try_from(limits::SAMPLE_FRAMES).unwrap_or(usize::MAX) * 2
}

pub(crate) fn no_room(place: RoomPlace, sample: u64, held: u64, most: u64) -> Reason {
    let narrow = |bytes: u64| u32::try_from(bytes).unwrap_or(u32::MAX);
    Reason::SampleNoRoom {
        place,
        sample_bytes: narrow(sample),
        held_bytes: narrow(held),
        most_bytes: narrow(most),
    }
}

pub(crate) fn refused(
    because: Option<lp_engine::reply::RefusedBecause>,
    project: Option<&Project>,
    sample: lp_engine::command::SampleId,
) -> Reason {
    use lp_engine::reply::RefusedBecause;
    match because {
        Some(RefusedBecause::PoolFull | RefusedBecause::OutOfMemory) => {
            let held = project.map_or(0, |project| project.samples.pcm_bytes());
            let size = project
                .and_then(|project| project.samples.get(SampleId(sample.0)))
                .map_or(0, SampleMeta::pcm_bytes);
            no_room(RoomPlace::Engine, size, held, limits::SAMPLE_POOL_BYTES)
        }
        Some(RefusedBecause::TooLong) => full(Limit::SampleLength),
        Some(RefusedBecause::NoSuchSlot) => full(Limit::Samples),
        Some(RefusedBecause::Incomplete) | None => Reason::StorageFailed,
    }
}

pub(crate) fn fits(project: &Project, meta: &SampleMeta) -> Edit {
    if project.samples.find(&meta.hash).is_some() {
        return Ok(());
    }
    if project.samples.count() >= limits::SAMPLES {
        return Err(full(Limit::Samples));
    }
    let held = project.samples.pcm_bytes();
    if held + meta.pcm_bytes() > limits::SAMPLE_POOL_BYTES {
        return Err(no_room(RoomPlace::Song, meta.pcm_bytes(), held, limits::SAMPLE_POOL_BYTES));
    }
    Ok(())
}

pub(crate) fn add(project: &mut Project, meta: SampleMeta) -> Result<SampleId, Reason> {
    fits(project, &meta)?;
    project.samples.insert(meta).ok_or(full(Limit::Samples))
}

fn sampler_mut(
    project: &mut Project,
    id: InstrumentId,
) -> Result<&mut lp_model::Instrument, Reason> {
    let instrument = project.instruments.get_mut(id.index()).ok_or(Reason::UnknownInstrument)?;
    if instrument.source.module != SAMPLER {
        return Err(Reason::NotASampler);
    }
    Ok(Arc::make_mut(instrument))
}

pub(crate) fn sampler(project: &Project, id: InstrumentId) -> Result<&SampleUse, Reason> {
    let instrument = project.instrument(id).ok_or(Reason::UnknownInstrument)?;
    if instrument.source.module != SAMPLER {
        return Err(Reason::NotASampler);
    }
    instrument.sample.as_ref().ok_or(Reason::UnknownSample)
}

pub(crate) fn let_go(project: &mut Project, id: InstrumentId) -> Edit {
    let Some(replaced) = sampler_mut(project, id)?.sample.take().map(|used| used.sample) else {
        return Ok(());
    };
    let still_played = project
        .instruments
        .iter()
        .any(|instrument| instrument.sample.as_ref().is_some_and(|used| used.sample == replaced));
    if !still_played {
        project.samples.remove(replaced);
    }
    Ok(())
}

const PART_COUNTS: [u8; 5] = [2, 4, 8, 16, 32];
const USUAL_PARTS: u8 = 8;
const GRID_STEPS: [StepDiv; 3] = [StepDiv::Eighth, StepDiv::Sixteenth, StepDiv::ThirtySecond];

pub(crate) fn ways(used: &SampleUse, named: impl Fn(StepDiv) -> Option<String>) -> CutWays {
    let root = match used.mode {
        SampleMode::Pitched { root } => root,
        SampleMode::Sliced => DEFAULT_ROOT,
    };
    let kept = |default: SliceBy| match (used.cut, default) {
        (Some(cut @ SliceBy::Onsets { .. }), SliceBy::Onsets { .. })
        | (Some(cut @ SliceBy::Equal { .. }), SliceBy::Equal { .. })
        | (Some(cut @ SliceBy::Grid { .. }), SliceBy::Grid { .. }) => cut,
        _ => default,
    };
    CutWays {
        whole: SampleMode::Pitched { root },
        hits: kept(USUAL_CUT),
        equal: kept(SliceBy::Equal { parts: USUAL_PARTS }),
        grid: kept(SliceBy::Grid { step: StepDiv::Sixteenth }),
        part_counts: PART_COUNTS.to_vec(),
        grid_steps: GRID_STEPS
            .into_iter()
            .filter_map(|step| Some(GridStep { step, name: named(step)? }))
            .collect(),
    }
}

fn one_bank_of_hits(meta: &SampleMeta) -> (SliceBy, Vec<u32>) {
    let cut_at = |tenths: u8| {
        let by = SliceBy::Onsets { sensitivity: f32::from(tenths) / 10.0 };
        (by, slices_by(meta, by, lp_model::limits::TEMPO_MIN).unwrap_or_default())
    };
    let usual = cut_at(USUAL_TENTHS);
    if usual.1.len() <= PADS_IN_A_BANK {
        return usual;
    }
    (0..USUAL_TENTHS)
        .rev()
        .map(cut_at)
        .find(|(_, hits)| hits.len() <= PADS_IN_A_BANK)
        .unwrap_or_else(|| cut_at(0))
}

pub(crate) fn arriving(meta: &SampleMeta, sample: SampleId) -> SampleUse {
    let (cut, hits) = one_bank_of_hits(meta);
    if meta.frames >= LEAST_FRAMES_TO_CUT && hits.len() >= LEAST_HITS_TO_CUT {
        SampleUse {
            sample,
            mode: SampleMode::Sliced,
            slices: hits,
            cut: Some(cut),
            reversed: Vec::new(),
        }
    } else {
        SampleUse {
            sample,
            mode: SampleMode::Pitched { root: DEFAULT_ROOT },
            slices: Vec::new(),
            cut: None,
            reversed: Vec::new(),
        }
    }
}

pub(crate) fn use_sample(project: &mut Project, id: InstrumentId, sample: SampleId) -> Edit {
    let meta = project.samples.get(sample).ok_or(Reason::UnknownSample)?;
    let fresh = arriving(meta, sample);
    let frames = meta.frames;
    let instrument = sampler_mut(project, id)?;
    let kept = instrument.sample.as_ref().filter(|used| used.sample == sample).cloned();
    let mut used = kept.unwrap_or(fresh);
    used.slices.retain(|frame| *frame < frames);
    instrument.sample = Some(used);
    Ok(())
}

pub(crate) fn set_mode(project: &mut Project, id: InstrumentId, mode: SampleMode) -> Edit {
    if let SampleMode::Pitched { root } = mode
        && root > limits::MIDI_MAX
    {
        return Err(Reason::OutOfRange);
    }
    let used = sampler(project, id)?;
    let uncut = mode == SampleMode::Sliced && used.mode != mode && used.slices.is_empty();
    if uncut {
        return slice(project, id, used.cut.unwrap_or(USUAL_CUT));
    }
    let used = sampler_mut(project, id)?.sample.as_mut().ok_or(Reason::UnknownSample)?;
    used.mode = mode;
    Ok(())
}

fn first_slices(frames: u32, mut slices: Vec<u32>) -> Vec<u32> {
    slices.retain(|frame| *frame < frames);
    slices.sort_unstable();
    slices.dedup();
    slices.truncate(limits::SLICES);
    slices
}

pub(crate) fn slices_by(
    meta: &SampleMeta,
    by: SliceBy,
    tempo_cbpm: u32,
) -> Result<Vec<u32>, Reason> {
    let slices = match by {
        SliceBy::Onsets { sensitivity } => {
            if !(0.0..=1.0).contains(&sensitivity) {
                return Err(Reason::OutOfRange);
            }
            let candidates = meta
                .onsets
                .iter()
                .map(|mark| lp_analysis::Onset {
                    frame: mark.frame,
                    peak: mark.frame,
                    strength: mark.strength,
                })
                .collect();
            lp_analysis::Onsets::new(candidates).slices(sensitivity, limits::SLICES)
        }
        SliceBy::Equal { parts } => {
            if parts == 0 || usize::from(parts) > limits::SLICES {
                return Err(Reason::OutOfRange);
            }
            equal_slices(meta.frames, parts)
        }
        SliceBy::Grid { step } => grid_slices(meta.frames, tempo_cbpm, step.ticks()),
    };
    Ok(first_slices(meta.frames, slices))
}

pub(crate) fn slice(project: &mut Project, id: InstrumentId, by: SliceBy) -> Edit {
    let used = sampler(project, id)?;
    let meta = project.samples.get(used.sample).ok_or(Reason::UnknownSample)?;
    let slices = slices_by(meta, by, project.tempo_cbpm)?;
    let used = sampler_mut(project, id)?.sample.as_mut().ok_or(Reason::UnknownSample)?;
    used.slices = slices;
    used.mode = SampleMode::Sliced;
    used.cut = Some(by);
    used.reversed.clear();
    Ok(())
}

fn edit_slices(
    project: &mut Project,
    id: InstrumentId,
    change: impl FnOnce(&mut Vec<u32>, u32, &dyn Fn(u32) -> u32) -> Edit,
) -> Edit {
    let used = sampler(project, id)?;
    let meta = project.samples.get(used.sample).ok_or(Reason::UnknownSample)?;
    let frames = meta.frames;
    let crossings = meta.crossings.clone();
    let used = sampler_mut(project, id)?.sample.as_mut().ok_or(Reason::UnknownSample)?;
    let before = used.slices.clone();
    change(&mut used.slices, frames, &|frame| nearest_crossing(&crossings, frame))?;
    used.reversed = followed(&before, &used.slices, &used.reversed);
    Ok(())
}

fn followed(before: &[u32], after: &[u32], reversed: &[u8]) -> Vec<u8> {
    let starts: Vec<u32> =
        reversed.iter().filter_map(|slice| before.get(usize::from(*slice)).copied()).collect();
    if before.len() == after.len() {
        return reversed.to_vec();
    }
    after
        .iter()
        .zip(0_u8..)
        .filter(|(frame, _)| starts.contains(frame))
        .map(|(_, slice)| slice)
        .collect()
}

pub(crate) fn reverse_slice(project: &mut Project, id: InstrumentId, slice: u8, on: bool) -> Edit {
    let used = sampler(project, id)?;
    if used.mode != SampleMode::Sliced || usize::from(slice) >= used.slices.len().max(1) {
        return Err(Reason::UnknownSlice);
    }
    let used = sampler_mut(project, id)?.sample.as_mut().ok_or(Reason::UnknownSample)?;
    match (used.reversed.binary_search(&slice), on) {
        (Err(place), true) => used.reversed.insert(place, slice),
        (Ok(place), false) => {
            used.reversed.remove(place);
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn nearest_crossing(crossings: &[u8], frame: u32) -> u32 {
    let span_frames = u32::try_from(lp_analysis::CROSSING_SPAN).unwrap_or(u32::MAX);
    let span = frame / span_frames;
    (span.saturating_sub(1)..=span.saturating_add(1))
        .filter_map(|near| {
            let offset = *crossings.get(usize::try_from(near).ok()?)?;
            (offset != lp_analysis::NO_CROSSING).then(|| near * span_frames + u32::from(offset))
        })
        .min_by_key(|crossing| crossing.abs_diff(frame))
        .unwrap_or(frame)
}

pub(crate) fn move_slice(
    project: &mut Project,
    id: InstrumentId,
    slice: u8,
    asked: u32,
    snap: bool,
) -> Edit {
    edit_slices(project, id, |slices, frames, snapped| {
        let at = usize::from(slice);
        let between = |frame: u32| {
            let after_previous = at
                .checked_sub(1)
                .and_then(|before| slices.get(before))
                .is_none_or(|before| *before < frame);
            let before_next = slices.get(at + 1).is_none_or(|next| frame < *next);
            after_previous && before_next && frame < frames
        };
        let frame = if snap && between(snapped(asked)) { snapped(asked) } else { asked };
        if at >= slices.len() || frame >= frames {
            return Err(if at >= slices.len() { Reason::UnknownSlice } else { Reason::OutOfRange });
        }
        if !between(frame) {
            return Err(Reason::OutOfRange);
        }
        if let Some(place) = slices.get_mut(at) {
            *place = frame;
        }
        Ok(())
    })
}

pub(crate) fn add_slice(project: &mut Project, id: InstrumentId, asked: u32, snap: bool) -> Edit {
    edit_slices(project, id, |slices, frames, snapped| {
        let frame = if snap && slices.binary_search(&snapped(asked)).is_err() {
            snapped(asked)
        } else {
            asked
        };
        if frame >= frames {
            return Err(Reason::OutOfRange);
        }
        if slices.len() >= limits::SLICES {
            return Err(full(Limit::Slices));
        }
        match slices.binary_search(&frame) {
            Ok(_) => Err(Reason::OutOfRange),
            Err(place) => {
                slices.insert(place, frame);
                Ok(())
            }
        }
    })
}

pub(crate) fn remove_slice(project: &mut Project, id: InstrumentId, slice: u8) -> Edit {
    edit_slices(project, id, |slices, _, _| {
        let at = usize::from(slice);
        if at >= slices.len() {
            return Err(Reason::UnknownSlice);
        }
        slices.remove(at);
        Ok(())
    })
}

pub(crate) fn remove_sample(project: &mut Project, sample: SampleId) -> Edit {
    project.samples.remove(sample).ok_or(Reason::UnknownSample)?;
    for instrument in &mut project.instruments {
        if instrument.sample.as_ref().is_some_and(|used| used.sample == sample) {
            Arc::make_mut(instrument).sample = None;
        }
    }
    Ok(())
}

const MOST_LAID_BARS: u64 = 8;
const PLAIN_WITHIN_PERCENT: u64 = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Laid {
    pub(crate) ticks: Vec<u32>,
    pub(crate) bars: u32,
    pub(crate) plain: bool,
}

pub(crate) fn laid_out(firsts: &[u32], frames: u32, tempo_cbpm: u32, bar_ticks: u32) -> Laid {
    let frames = u64::from(frames.max(1));
    let bar = u64::from(bar_ticks.max(1));
    let divisor = u64::from(lp_engine::TICK_RATE_DIVISOR);
    let loop_ticks = frames * u64::from(tempo_cbpm) / divisor;
    let plain = (1..=MOST_LAID_BARS).find(|bars| {
        let even = bars * bar;
        loop_ticks.abs_diff(even) * 100 <= even * PLAIN_WITHIN_PERCENT
    });
    let narrow = |ticks: u64| u32::try_from(ticks).unwrap_or(u32::MAX);
    let ticks = firsts
        .iter()
        .map(|first| {
            let first = u64::from(*first);
            narrow(match plain {
                Some(bars) => first * bars * bar / frames,
                None => first * u64::from(tempo_cbpm) / divisor,
            })
        })
        .collect();
    let bars = plain.unwrap_or_else(|| loop_ticks.div_ceil(bar).max(1));
    Laid { ticks, bars: narrow(bars), plain: plain.is_some() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: u32 = 3_840;
    const AT_120: u32 = 12_000;
    const TWO_BARS_AT_120: u32 = 192_000;

    #[test]
    fn a_loop_of_a_plain_number_of_bars_is_laid_over_those_bars_at_its_own_onsets() {
        let laid = laid_out(&[0, 24_000, 54_000, 96_000], TWO_BARS_AT_120, AT_120, BAR);
        assert_eq!(laid, Laid { ticks: vec![0, 960, 2_160, 3_840], bars: 2, plain: true });
    }

    #[test]
    fn a_loop_a_little_off_the_tempo_is_stretched_onto_its_bars() {
        let a_bit_slow = TWO_BARS_AT_120 + TWO_BARS_AT_120 / 25;
        let laid = laid_out(&[0, a_bit_slow / 2], a_bit_slow, AT_120, BAR);
        assert_eq!(laid, Laid { ticks: vec![0, 3_840], bars: 2, plain: true });
    }

    #[test]
    fn a_loop_that_does_not_fit_the_tempo_keeps_its_own_timing_at_the_song_tempo() {
        let odd = 130_000;
        let laid = laid_out(&[0, 65_000], odd, AT_120, BAR);
        assert!(!laid.plain);
        assert_eq!(laid.ticks, [0, 2_600], "65 000 frames at 120 beats a minute are 2 600 ticks");
        assert_eq!(laid.bars, 2, "rounded up to hold the whole loop");
    }
}
