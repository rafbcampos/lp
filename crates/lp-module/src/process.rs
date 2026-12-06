use crate::{Descriptor, MAX_SUB_BLOCK, SampleInit};

/// A stereo buffer of 1 to [`MAX_SUB_BLOCK`](crate::MAX_SUB_BLOCK) frames.
/// Both sides have the same length.
#[derive(Debug)]
pub struct Stereo<'a> {
    /// Left channel.
    pub l: &'a mut [f32],
    /// Right channel.
    pub r: &'a mut [f32],
}

impl Stereo<'_> {
    /// The buffer in pieces of at most [`MAX_SUB_BLOCK`] frames. Frames only
    /// one side has are left out.
    pub fn sub_blocks(&mut self) -> impl Iterator<Item = Stereo<'_>> {
        let frames = self.l.len().min(self.r.len());
        let sides = self.l.chunks_mut(MAX_SUB_BLOCK).zip(self.r.chunks_mut(MAX_SUB_BLOCK));
        sides.zip((0..frames).step_by(MAX_SUB_BLOCK)).filter_map(move |((l, r), start)| {
            let piece = MAX_SUB_BLOCK.min(frames - start);
            Some(Stereo { l: l.get_mut(..piece)?, r: r.get_mut(..piece)? })
        })
    }
}

/// What the engine tells a module about the sub-block being rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    /// Frames in this sub-block.
    pub frames: usize,
    /// Tempo in hundredths of a beat per minute.
    pub tempo_cbpm: u32,
    /// Absolute tick at the first frame of this sub-block.
    pub tick: u64,
    /// Whether the transport is running.
    pub playing: bool,
}

/// Parameter values resolved by the engine (base, locks and modulation
/// applied, smoothed), indexed in the order of [`Descriptor::params`].
///
/// Modules interpolate between `start` and `end` if they need per-frame
/// values. They never smooth or cache parameters themselves.
#[derive(Debug, Clone, Copy)]
pub struct ParamBlock<'a> {
    /// Normalised values at the first frame of the sub-block.
    pub start: &'a [f32],
    /// Normalised values at the last frame of the sub-block.
    pub end: &'a [f32],
}

impl<'a> ParamBlock<'a> {
    /// The values for the pieces [`Stereo::sub_blocks`] gives: the change
    /// happens in the first piece and the others hold the end values.
    pub fn sub_blocks(self) -> impl Iterator<Item = ParamBlock<'a>> {
        let held = ParamBlock { start: self.end, end: self.end };
        core::iter::once(self).chain(core::iter::repeat(held))
    }
}

/// A note starting on a voice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteOn {
    /// MIDI note number; fractional values are detuned notes.
    pub pitch: f32,
    /// 0..=1.
    pub velocity: f32,
    /// 0..=1.
    pub accent: f32,
    /// The voice was already sounding and should move to the new pitch
    /// without restarting.
    pub legato: bool,
    /// Different for every note that starts; everything random about the
    /// note follows from it.
    pub seed: u32,
}

/// What a module reports after rendering, so the engine can skip it while it
/// has nothing to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Producing sound.
    Active,
    /// Input has stopped; the output decays to silence within this many frames.
    Tail(u32),
    /// Output is exactly zero and stays zero until the next note or input.
    Silent,
}

/// What a module is given when one of its instances is built.
#[derive(Debug, Clone)]
pub struct Init {
    /// Frames per second the instance will run at.
    pub sample_rate: f32,
    /// The sample a source flagged [`Flags::SAMPLED`](crate::Flags::SAMPLED)
    /// plays; `None` while it has none, and for every other module.
    pub sample: Option<SampleInit>,
}

impl Init {
    /// What a module without a sample is built with at `sample_rate`.
    #[must_use]
    pub const fn at(sample_rate: f32) -> Self {
        Self { sample_rate, sample: None }
    }
}

/// A synth engine or the sampler: turns notes into audio, one voice at a time.
pub trait Source {
    /// Identity, parameters and pages of this source.
    const DESCRIPTOR: &'static Descriptor;

    /// State shared by all voices of one instrument, such as tables.
    type Shared;

    /// State of one voice: plain data, no heap.
    type Voice: Default;

    /// Builds the shared state. Runs off the audio path and may allocate.
    fn build(init: &Init) -> Self::Shared;

    /// Runs once per sub-block before any voice renders.
    fn update(shared: &mut Self::Shared, ctx: &Block, params: &ParamBlock);

    /// Starts a note on `voice`.
    fn note_on(voice: &mut Self::Voice, shared: &Self::Shared, note: &NoteOn, params: &ParamBlock);

    /// Releases the note on `voice`.
    fn note_off(voice: &mut Self::Voice);

    /// Adds nothing to `out`: overwrites it with this voice's audio for the
    /// sub-block.
    fn render(
        voice: &mut Self::Voice,
        shared: &Self::Shared,
        ctx: &Block,
        params: &ParamBlock,
        out: &mut Stereo,
    ) -> Status;

    /// Whether this source has a stage after its voices, [`Source::post`].
    /// The frame of its sample that `voice` reads now, for a source that
    /// plays a sample, so a picture can show where each sounding voice is.
    /// `None`, the default, for a source that reads no sample or a voice
    /// that is silent.
    fn position(_voice: &Self::Voice) -> Option<u32> {
        None
    }

    /// Leave it `false`, the default, unless `post` is written: only then
    /// does the engine gather an instrument's voices into one sum.
    const POST: bool = false;

    /// The instrument's stage after its voices, for what the original
    /// instrument ran once on everything it played, such as a string
    /// machine's ensemble. Called only when [`Source::POST`] is `true`;
    /// the default does nothing.
    ///
    /// Runs once per sub-block, after [`Source::update`] and after every
    /// voice of the instrument has rendered, on the sum of those voices in
    /// `io`, which it processes in place. That sum comes after the shell:
    /// each voice has already passed its own filter and amplitude
    /// envelope, which are per voice. State that must outlive a voice,
    /// such as delay lines, belongs in `shared`, built in
    /// [`Source::build`].
    ///
    /// `params` are those of the newest voice in the sum, with its step's
    /// locks and its modulation slots, as that voice rendered them. Once
    /// no voice is left, they stay as the last voice had them while the
    /// tail rings.
    ///
    /// When no voice is sounding `io` is silent, and the engine goes on
    /// calling this as long as it reports that it has something left: it
    /// returns [`Status::Tail`] (or [`Status::Active`]) while it still
    /// rings, and [`Status::Silent`] once its output is exactly zero and
    /// stays zero until a voice sounds again. So a tail, such as the echo
    /// left in delay lines, is not cut off when the last voice ends, also
    /// for a source that is self-enveloped.
    ///
    /// An instrument has one post stage, so its output goes to one place:
    /// the track, and on a kit the row, of the first voice it gathers,
    /// until it reports `Silent`. A voice of the same instrument that
    /// sounds somewhere else meanwhile reaches its own place without it.
    fn post(
        _shared: &mut Self::Shared,
        _ctx: &Block,
        _params: &ParamBlock,
        _io: &mut Stereo,
    ) -> Status {
        Status::Silent
    }
}

/// An audio effect in an insert slot.
pub trait Effect: Sized {
    /// Identity, parameters and pages of this effect.
    const DESCRIPTOR: &'static Descriptor;

    /// Builds an instance. Runs off the audio path and may allocate.
    fn build(init: &Init) -> Self;

    /// Clears all state without allocating.
    fn reset(&mut self);

    /// Processes `io` in place. `sidechain` is the other signal a dynamics
    /// effect listens to, when one is routed.
    fn process(
        &mut self,
        ctx: &Block,
        params: &ParamBlock,
        io: &mut Stereo,
        sidechain: Option<(&[f32], &[f32])>,
    ) -> Status;

    /// A reading for the effect's picture, as of the last frame it
    /// processed: for a compressor, the gain reduction it applied there,
    /// in decibels, positive when it turns the sound down. The engine puts
    /// the reading of the effect whose page is open into telemetry, so
    /// the picture can show what the effect did rather than estimate it.
    /// `None`, the default, for an effect with nothing to show.
    fn meter(&self) -> Option<f32> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_cover_every_frame_both_sides_have_once() {
        let mut l: [f32; 40] = [0.0; 40];
        let mut r: [f32; 37] = [0.0; 37];
        let mut lengths = [0; 3];
        let mut io = Stereo { l: &mut l, r: &mut r };
        for (piece, length) in io.sub_blocks().zip(&mut lengths) {
            assert_eq!(piece.l.len(), piece.r.len());
            *length = piece.l.len();
            piece.l.iter_mut().chain(piece.r).for_each(|x| *x += 1.0);
        }
        assert_eq!(lengths, [16, 16, 5]);
        assert_eq!(l.map(|x| x > 0.0), core::array::from_fn(|frame| frame < 37));
        assert!(r.iter().all(|x| x.to_bits() == 1.0_f32.to_bits()));
    }

    #[test]
    fn a_change_of_parameters_happens_once() {
        let params = ParamBlock { start: &[0.0], end: &[1.0] };
        let starts = params.sub_blocks().take(3).map(|piece| piece.start == [0.0]);
        assert!(starts.eq([true, false, false]));
    }
}
