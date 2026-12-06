use lp_dsp::adsr::AdsrRates;
use lp_dsp::math;
use lp_module::{Block, Flags, Init, MAX_PARAMS, ParamBlock, ParamId, Status, Stereo};

use crate::bank::Bank;
use crate::frames::Pair;
use crate::ids::ModuleNumber;
use crate::ids::{RowId, TrackId};
use crate::modulation::{Aim, MOD_SLOTS, ModKind, ModSlot, ModTarget};
use crate::params::{
    ATTACK, CUTOFF, DECAY, DRIVE, FILTER_MODE, GLIDE, KEY_TRACK, LEVEL, RELEASE, RESONANCE, SHELL,
    SUSTAIN, VELOCITY, VOICE_MODE, real_value,
};
use crate::registry::Shared;

pub(crate) const SAMPLE_RATE: f32 = 48_000.0;

const SHELL_PARAMS: usize = 13;

pub(crate) type ShellValues = [f32; SHELL_PARAMS];

#[derive(Debug, Clone, Copy)]
pub(crate) struct ShellSettings {
    pub(crate) filter_mode: u16,
    pub(crate) cutoff: f32,
    pub(crate) resonance: f32,
    pub(crate) key_track: f32,
    pub(crate) drive: f32,
    pub(crate) rates: AdsrRates,
    pub(crate) velocity: f32,
    pub(crate) glide: f32,
    pub(crate) voice_mode: u16,
    pub(crate) level: f32,
}

impl ShellSettings {
    pub(crate) fn new(values: &ShellValues) -> Self {
        let real = |id: ParamId| {
            let index = usize::from(id.0);
            match (SHELL.params.get(index), values.get(index)) {
                (Some(param), Some(value)) => real_value(param, *value),
                _ => 0.0,
            }
        };
        let position = |id: ParamId| {
            let index = usize::from(id.0);
            match (SHELL.params.get(index), values.get(index)) {
                (Some(param), Some(value)) => param.position(*value),
                _ => 0,
            }
        };
        Self {
            filter_mode: position(FILTER_MODE),
            cutoff: real(CUTOFF),
            resonance: real(RESONANCE) / 100.0,
            key_track: real(KEY_TRACK) / 100.0,
            drive: real(DRIVE) / 100.0,
            rates: AdsrRates::new(
                real(ATTACK),
                real(DECAY),
                real(SUSTAIN) / 100.0,
                real(RELEASE),
                SAMPLE_RATE,
            ),
            velocity: real(VELOCITY) / 100.0,
            glide: real(GLIDE),
            voice_mode: position(VOICE_MODE),
            level: math::db_to_gain(real(LEVEL)),
        }
    }
}

impl ShellSettings {
    pub(crate) fn moved(&self, from: &ShellValues, to: &ShellValues) -> Self {
        let moved = |ids: &[ParamId]| {
            ids.iter().any(|id| {
                let index = usize::from(id.0);
                from.get(index).map(|value| value.to_bits())
                    != to.get(index).map(|value| value.to_bits())
            })
        };
        if moved(&[FILTER_MODE, ATTACK, DECAY, SUSTAIN, RELEASE, VOICE_MODE]) {
            return Self::new(to);
        }
        let real = |id: ParamId| {
            let index = usize::from(id.0);
            match (SHELL.params.get(index), to.get(index)) {
                (Some(param), Some(value)) => real_value(param, *value),
                _ => 0.0,
            }
        };
        let mut settings = *self;
        if moved(&[CUTOFF]) {
            settings.cutoff = real(CUTOFF);
        }
        if moved(&[RESONANCE, KEY_TRACK, DRIVE, VELOCITY, GLIDE]) {
            settings.resonance = real(RESONANCE) / 100.0;
            settings.key_track = real(KEY_TRACK) / 100.0;
            settings.drive = real(DRIVE) / 100.0;
            settings.velocity = real(VELOCITY) / 100.0;
            settings.glide = real(GLIDE);
        }
        if moved(&[LEVEL]) {
            settings.level = math::db_to_gain(real(LEVEL));
        }
        settings
    }
}

pub(crate) type Place = (TrackId, RowId);

pub(crate) struct PostStage {
    sum: Pair,
    gathered: bool,
    ringing: bool,
    place: Option<Place>,
    newest: Option<u64>,
    start: [f32; MAX_PARAMS],
    end: [f32; MAX_PARAMS],
    len: usize,
}

impl PostStage {
    fn new(params: &ParamBlock) -> Self {
        let mut stage = Self {
            sum: Pair::SILENT,
            gathered: false,
            ringing: false,
            place: None,
            newest: None,
            start: [0.0; MAX_PARAMS],
            end: [0.0; MAX_PARAMS],
            len: 0,
        };
        stage.hear(params);
        stage
    }

    fn hear(&mut self, params: &ParamBlock) {
        self.len = params.start.len().min(params.end.len()).min(MAX_PARAMS);
        for (to, from) in [(&mut self.start, params.start), (&mut self.end, params.end)] {
            to.iter_mut().zip(from).for_each(|(to, from)| *to = *from);
        }
    }

    fn gather(&mut self, place: Place, voice: &Pair, started: u64, params: &ParamBlock) -> bool {
        if *self.place.get_or_insert(place) != place {
            return false;
        }
        self.sum.add(voice);
        self.gathered = true;
        if self.newest.is_none_or(|newest| started >= newest) {
            self.newest = Some(started);
            self.hear(params);
        }
        true
    }

    fn params(&self) -> ParamBlock<'_> {
        ParamBlock {
            start: self.start.get(..self.len).unwrap_or(&[]),
            end: self.end.get(..self.len).unwrap_or(&[]),
        }
    }
}

pub(crate) struct Instrument {
    pub(crate) shared: Shared,
    post: Option<PostStage>,
    pub(crate) source: Bank,
    shell: Bank,
    pub(crate) slots: [ModSlot; MOD_SLOTS],
    pub(crate) settings: ShellSettings,
    pub(crate) gain: f32,
    pub(crate) self_enveloped: bool,
    pub(crate) one_shot: bool,
    flags: Flags,
}

fn values_of(shell: &Bank) -> ShellValues {
    core::array::from_fn(|index| shell.value(index))
}

impl Instrument {
    pub(crate) fn build(module: ModuleNumber) -> Option<Self> {
        let shared = Shared::build(module, &Init::at(SAMPLE_RATE))?;
        let descriptor = shared.descriptor();
        let shell = Bank::new(&SHELL);
        let source = Bank::new(descriptor);
        let post = shared.has_post().then(|| PostStage::new(&source.block()));
        Some(Self {
            source,
            settings: ShellSettings::new(&values_of(&shell)),
            shell,
            slots: core::array::from_fn(|_| ModSlot::new()),
            gain: descriptor.gain,
            self_enveloped: descriptor.flags.contains(Flags::SELF_ENVELOPED),
            one_shot: descriptor.flags.contains(Flags::ONE_SHOT),
            flags: descriptor.flags,
            post,
            shared,
        })
    }

    pub(crate) fn sampled(&self) -> bool {
        self.flags.contains(Flags::SAMPLED)
    }

    pub(crate) fn struck_in_place(&self) -> bool {
        self.flags.contains(Flags::STRUCK_IN_PLACE)
    }

    pub(crate) fn plays_each_note_from_its_start(&self) -> bool {
        self.sampled() && self.one_shot
    }

    pub(crate) fn advance(&mut self, ctx: &Block, idle: bool) {
        let before = self.shell_values().map(f32::to_bits);
        self.source.advance(idle);
        self.shell.advance(idle);
        let values = self.shell_values();
        if before != values.map(f32::to_bits) {
            self.settings = ShellSettings::new(&values);
        }
        for slot in &mut self.slots {
            slot.advance(idle);
        }
        self.shared.update(ctx, &self.source.block());
    }

    pub(crate) fn has_post(&self) -> bool {
        self.post.is_some()
    }

    pub(crate) fn gather(
        &mut self,
        place: Place,
        voice: &Pair,
        started: u64,
        params: &ParamBlock,
    ) -> bool {
        self.post.as_mut().is_some_and(|post| post.gather(place, voice, started, params))
    }

    pub(crate) fn rings(&self) -> bool {
        self.post.as_ref().is_some_and(|post| post.ringing)
    }

    pub(crate) fn run_post(&mut self, ctx: &Block) -> Option<(Place, Pair)> {
        let post = self.post.as_mut()?;
        if !post.gathered && !post.ringing {
            post.place = None;
            return None;
        }
        let mut out = core::mem::replace(&mut post.sum, Pair::SILENT);
        post.gathered = false;
        post.newest = None;
        let status = self.shared.post(
            ctx,
            &post.params(),
            &mut Stereo { l: &mut out.left, r: &mut out.right },
        );
        post.ringing = status != Status::Silent;
        let place = post.place;
        if !post.ringing {
            post.place = None;
        }
        Some((place?, out))
    }

    pub(crate) fn shell_values(&self) -> ShellValues {
        values_of(&self.shell)
    }

    pub(crate) fn shell_bank(&mut self) -> &mut Bank {
        &mut self.shell
    }

    pub(crate) fn shell_index(&self, id: ParamId) -> Option<usize> {
        self.shell.index(id)
    }

    pub(crate) fn set_slot(&mut self, number: usize, kind: ModKind, target: ModTarget) {
        if let Some(slot) = self.slots.get_mut(number) {
            slot.set(kind, target);
        }
        for aiming in 0..self.slots.len() {
            let target = self.slots.get(aiming).and_then(ModSlot::target);
            let aim = target.and_then(|target| self.aim(aiming, target));
            if let Some(slot) = self.slots.get_mut(aiming) {
                slot.aim = aim;
            }
        }
    }

    fn movable(&self, slot: usize, index: usize) -> bool {
        self.slots.get(slot).is_some_and(|slot| slot.can_be_moved(index))
    }

    fn aim(&self, number: usize, target: ModTarget) -> Option<Aim> {
        let continuous = |bank: &Bank, descriptor: &'static lp_module::Descriptor, id: ParamId| {
            let index = bank.index(id)?;
            descriptor.params.get(index).filter(|param| param.steps.is_none()).map(|_| index)
        };
        match target {
            ModTarget::Source(id) => {
                continuous(&self.source, self.shared.descriptor(), id).map(Aim::Source)
            }
            ModTarget::Shell(id) => continuous(&self.shell, &SHELL, id).map(Aim::Shell),
            ModTarget::Slot(slot, id) => {
                let aimed = slot.index();
                let index = self.slots.get(aimed).filter(|_| aimed != number)?.index(id)?;
                self.movable(aimed, index).then_some(Aim::Slot(aimed, index))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Place = (TrackId(0), RowId(0));
    const ELSEWHERE: Place = (TrackId(1), RowId(0));

    fn values(value: f32) -> [f32; 4] {
        [value; 4]
    }

    #[test]
    fn a_post_stage_hears_the_newest_voice_it_gathers_and_keeps_it_through_its_tail() {
        let base = values(0.0);
        let mut stage = PostStage::new(&ParamBlock { start: &base, end: &base });
        let (older, newer) = (values(0.25), values(0.75));
        assert!(stage.gather(HERE, &Pair::SILENT, 9, &ParamBlock { start: &newer, end: &newer }));
        assert!(stage.gather(HERE, &Pair::SILENT, 4, &ParamBlock { start: &older, end: &older }));
        assert_eq!(stage.params().end, newer);
        stage.newest = None;
        assert_eq!(stage.params().end, newer, "nothing gathered: the last voice's values stay");
    }

    #[test]
    fn a_post_stage_gathers_only_from_the_place_it_first_heard() {
        let base = values(0.0);
        let mut stage = PostStage::new(&ParamBlock { start: &base, end: &base });
        let mut voice = Pair::SILENT;
        voice.left[0] = 0.5;
        let params = ParamBlock { start: &base, end: &base };
        assert!(stage.gather(HERE, &voice, 1, &params));
        assert!(!stage.gather(ELSEWHERE, &voice, 2, &params));
        assert!(stage.gather(HERE, &voice, 3, &params));
        assert_eq!(stage.sum.left[0].to_bits(), 1.0_f32.to_bits());
    }
}
