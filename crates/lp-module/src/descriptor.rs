use crate::{Migration, NewerVersion, StoredValues};

/// Most parameters one module may declare.
pub const MAX_PARAMS: usize = 64;

/// Most parameters one module may flag as `main`.
pub const MAX_MAIN_PARAMS: usize = 4;

/// Stable id of a parameter within its module. Never renumbered or reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParamId(pub u16);

/// Whether a module makes sound or processes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A synth engine or the sampler.
    Source,
    /// An audio effect.
    Effect,
}

/// Behaviour a module declares so the engine, the editor and the UI can adapt
/// to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flags(u8);

impl Flags {
    /// No flags.
    pub const NONE: Self = Self(0);
    /// The source shapes its own loudness; the shell bypasses and hides its
    /// amplitude envelope.
    pub const SELF_ENVELOPED: Self = Self(1);
    /// Note-off must not cut the sound.
    pub const ONE_SHOT: Self = Self(1 << 1);
    /// The effect can listen to another track.
    pub const SIDECHAIN: Self = Self(1 << 2);
    /// The source carries its state from one note to the next, as a 303's
    /// accent and filter do. A mono voice of it is struck again in place:
    /// `note_on` receives the living voice with `legato` false, instead of a
    /// fresh voice starting beside the old one as it fades.
    pub const STRUCK_IN_PLACE: Self = Self(1 << 3);
    /// The source plays a sample given to it through
    /// [`Init::sample`](crate::Init::sample). Whether a note plays to its
    /// end then follows the sample's [`SampleMode`](crate::SampleMode).
    pub const SAMPLED: Self = Self(1 << 4);

    /// Both sets of flags together.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether every flag in `other` is set.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

/// How much processing one instance of a module needs at its costliest
/// setting, counted in voices of the plain synth so the class holds on any
/// machine. A source is counted with all its voices sounding. Every module
/// declares its class and `lp-cli module-check` measures it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cost {
    /// Fewer than [`Cost::MEDIUM_FROM`] plain voices.
    Light,
    /// From [`Cost::MEDIUM_FROM`] up to [`Cost::HEAVY_FROM`] plain voices.
    Medium,
    /// [`Cost::HEAVY_FROM`] plain voices or more.
    Heavy,
}

impl Cost {
    /// Plain voices at which a module stops being light.
    pub const MEDIUM_FROM: f64 = 0.4;
    /// Plain voices at which a module becomes heavy.
    pub const HEAVY_FROM: f64 = 0.85;

    /// The fewest and the most plain voices a module of this class costs.
    #[must_use]
    pub const fn voices(self) -> (f64, f64) {
        match self {
            Self::Light => (0.0, Self::MEDIUM_FROM),
            Self::Medium => (Self::MEDIUM_FROM, Self::HEAVY_FROM),
            Self::Heavy => (Self::HEAVY_FROM, f64::INFINITY),
        }
    }
}

/// The real-world unit a parameter is shown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// A bare number.
    None,
    /// Percent.
    Percent,
    /// Hertz.
    Hertz,
    /// Seconds.
    Seconds,
    /// Decibels.
    Decibels,
    /// Semitones.
    Semitones,
}

/// The span of a parameter in its real unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    /// Real value at normalised 0.
    pub min: f32,
    /// Real value at normalised 1.
    pub max: f32,
}

/// How the normalised value maps onto [`Range`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    /// `min + x × (max − min)`.
    Linear,
    /// `min × (max ÷ min)^x`; both ends of the range must be positive.
    Exponential,
}

/// Which of the shared visualisations draws a parameter on a deeper page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visual {
    /// An envelope shape.
    Envelope,
    /// A frequency response curve.
    Response,
    /// A waveform.
    Waveform,
    /// A modulation signal.
    Modulation,
    /// A level.
    Level,
}

/// A group of parameters shown together: one stage of the signal flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    /// Shown as the page title.
    pub name: &'static str,
}

/// One parameter of a module. Its value everywhere outside the module is a
/// normalised `f32` in 0..=1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Param {
    /// Stable id.
    pub id: ParamId,
    /// Shown as the control's label.
    pub name: &'static str,
    /// Unit of the real value.
    pub unit: Unit,
    /// Span of the real value.
    pub range: Range,
    /// Mapping from normalised to real.
    pub curve: Curve,
    /// Normalised default.
    pub default: f32,
    /// `Some(n)` for a stepped parameter with `n` positions; `None` for a
    /// continuous one.
    pub steps: Option<u16>,
    /// Plain-language name of each position of a stepped parameter, or empty
    /// when the position is shown as a number.
    pub labels: &'static [&'static str],
    /// Index into [`Descriptor::pages`].
    pub page: u8,
    /// One of the module's main knobs, shown on its first page.
    pub main: bool,
    /// Visualisation used on a deeper page.
    pub visual: Visual,
    /// Key of the help text in the module's `help.toml`.
    pub help: &'static str,
}

/// Everything the engine, the editor and the UI know about a module.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Descriptor {
    /// Stable string id the document refers to, such as `lp.va`.
    pub id: &'static str,
    /// Shown as the module's name.
    pub name: &'static str,
    /// Source or effect.
    pub kind: Kind,
    /// Bumped when a parameter's range, curve or meaning changes. The first
    /// version is 1.
    pub version: u16,
    /// One migration from each earlier version, oldest first.
    pub migrations: &'static [Migration],
    /// The synthesis or processing idea this module teaches.
    pub teaches: &'static str,
    /// Behaviour flags.
    pub flags: Flags,
    /// Output gain that brings this module to the common loudness, so
    /// switching modules does not jump in level.
    pub gain: f32,
    /// Processing one instance needs at its costliest setting.
    pub cost: Cost,
    /// Parameter pages in signal-flow order.
    pub pages: &'static [Page],
    /// Parameters, in the order [`ParamBlock`](crate::ParamBlock) carries them.
    pub params: &'static [Param],
}

/// A rule a [`Descriptor`] breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescriptorError {
    /// More than [`MAX_PARAMS`] parameters.
    TooManyParams,
    /// Two parameters share this id.
    DuplicateParamId(ParamId),
    /// This parameter's default is outside 0..=1.
    DefaultOutOfRange(ParamId),
    /// This parameter's range is empty, or not positive under an exponential
    /// curve.
    InvalidRange(ParamId),
    /// This stepped parameter has fewer than two positions.
    TooFewSteps(ParamId),
    /// This parameter labels a different number of positions than it has.
    WrongLabelCount(ParamId),
    /// This parameter names a page the module does not have.
    UnknownPage(ParamId),
    /// A module with four or more parameters must flag exactly four as main;
    /// a smaller module may flag at most all of them.
    WrongMainCount,
    /// The gain is not a positive finite number.
    InvalidGain,
    /// The migrations are not one from each earlier version, oldest first.
    WrongMigrations,
}

impl Descriptor {
    /// Checks the rules every module's descriptor must follow.
    ///
    /// # Errors
    ///
    /// Returns the first rule that is broken.
    pub fn check(&self) -> Result<(), DescriptorError> {
        if !(self.gain.is_finite() && self.gain > 0.0) {
            return Err(DescriptorError::InvalidGain);
        }
        let steps = self.migrations.iter().map(|migration| migration.from);
        if self.version == 0 || !steps.eq(1..self.version) {
            return Err(DescriptorError::WrongMigrations);
        }
        if self.params.len() > MAX_PARAMS {
            return Err(DescriptorError::TooManyParams);
        }
        for (index, param) in self.params.iter().enumerate() {
            if self.params.iter().skip(index + 1).any(|other| other.id == param.id) {
                return Err(DescriptorError::DuplicateParamId(param.id));
            }
            param.check(self.pages.len())?;
        }
        let main = self.params.iter().filter(|param| param.main).count();
        let expected_main = self.params.len().min(MAX_MAIN_PARAMS);
        let main_ok = if self.params.len() >= MAX_MAIN_PARAMS {
            main == expected_main
        } else {
            main <= expected_main
        };
        if !main_ok {
            return Err(DescriptorError::WrongMainCount);
        }
        Ok(())
    }
}

impl Descriptor {
    /// Rewrites values stored by version `from` of this module for the
    /// version compiled in, one version at a time. Values already current
    /// are left alone.
    ///
    /// # Errors
    ///
    /// Fails, leaving the values alone, if `from` is newer than this version.
    pub fn migrate(&self, from: u16, values: &mut dyn StoredValues) -> Result<(), NewerVersion> {
        if from > self.version {
            return Err(NewerVersion);
        }
        for migration in self.migrations.iter().filter(|migration| migration.from >= from) {
            (migration.apply)(values);
        }
        Ok(())
    }
}

impl Param {
    /// The real value at normalised `value` under a linear curve.
    #[must_use]
    pub fn linear_value(&self, value: f32) -> f32 {
        self.range.min + value * (self.range.max - self.range.min)
    }

    /// The position a stepped parameter takes at normalised `value`; 0 for a
    /// continuous one.
    #[must_use]
    pub fn position(&self, value: f32) -> u16 {
        let last = self.steps.map_or(0, |steps| steps.saturating_sub(1));
        let mut position = 0;
        while position < last
            && value.clamp(0.0, 1.0) * f32::from(last) >= f32::from(position) + 0.5
        {
            position += 1;
        }
        position
    }

    fn check(&self, pages: usize) -> Result<(), DescriptorError> {
        if !(0.0..=1.0).contains(&self.default) {
            return Err(DescriptorError::DefaultOutOfRange(self.id));
        }
        let Range { min, max } = self.range;
        let range_ok = min.is_finite()
            && max.is_finite()
            && min < max
            && (self.curve == Curve::Linear || min > 0.0);
        if !range_ok {
            return Err(DescriptorError::InvalidRange(self.id));
        }
        if self.steps.is_some_and(|steps| steps < 2) {
            return Err(DescriptorError::TooFewSteps(self.id));
        }
        let positions = self.steps.map_or(0, usize::from);
        if !(self.labels.is_empty() || self.labels.len() == positions) {
            return Err(DescriptorError::WrongLabelCount(self.id));
        }
        if usize::from(self.page) >= pages {
            return Err(DescriptorError::UnknownPage(self.id));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGES: &[Page] = &[Page { name: "Tone" }, Page { name: "Shape" }];

    const fn param(id: u16, main: bool) -> Param {
        Param {
            id: ParamId(id),
            name: "Cutoff",
            unit: Unit::Hertz,
            range: Range { min: 20.0, max: 20_000.0 },
            curve: Curve::Exponential,
            default: 0.5,
            steps: None,
            labels: &[],
            page: 0,
            main,
            visual: Visual::Response,
            help: "cutoff",
        }
    }

    const fn descriptor(params: &'static [Param]) -> Descriptor {
        Descriptor {
            id: "test.module",
            name: "Test",
            kind: Kind::Source,
            version: 1,
            migrations: &[],
            teaches: "testing",
            flags: Flags::NONE,
            gain: 1.0,
            cost: Cost::Light,
            pages: PAGES,
            params,
        }
    }

    #[test]
    fn a_module_without_parameters_is_valid() {
        assert_eq!(descriptor(&[]).check(), Ok(()));
    }

    #[test]
    fn a_small_module_may_flag_all_or_some_parameters_main() {
        const ALL: &[Param] = &[param(0, true), param(1, true)];
        const SOME: &[Param] = &[param(0, true), param(1, false)];
        assert_eq!(descriptor(ALL).check(), Ok(()));
        assert_eq!(descriptor(SOME).check(), Ok(()));
    }

    #[test]
    fn a_module_with_four_or_more_parameters_flags_exactly_four_main() {
        const FOUR: &[Param] =
            &[param(0, true), param(1, true), param(2, true), param(3, true), param(4, false)];
        const THREE: &[Param] =
            &[param(0, true), param(1, true), param(2, true), param(3, false), param(4, false)];
        const FIVE: &[Param] =
            &[param(0, true), param(1, true), param(2, true), param(3, true), param(4, true)];
        assert_eq!(descriptor(FOUR).check(), Ok(()));
        assert_eq!(descriptor(THREE).check(), Err(DescriptorError::WrongMainCount));
        assert_eq!(descriptor(FIVE).check(), Err(DescriptorError::WrongMainCount));
    }

    #[test]
    fn parameter_ids_are_unique() {
        const DUPLICATE: &[Param] = &[param(7, true), param(7, false)];
        assert_eq!(
            descriptor(DUPLICATE).check(),
            Err(DescriptorError::DuplicateParamId(ParamId(7)))
        );
    }

    #[test]
    fn a_default_outside_the_normalised_range_is_rejected() {
        const HIGH: &[Param] = &[Param { default: 1.5, ..param(0, true) }];
        const NAN: &[Param] = &[Param { default: f32::NAN, ..param(0, true) }];
        assert_eq!(descriptor(HIGH).check(), Err(DescriptorError::DefaultOutOfRange(ParamId(0))));
        assert_eq!(descriptor(NAN).check(), Err(DescriptorError::DefaultOutOfRange(ParamId(0))));
    }

    #[test]
    fn an_exponential_range_must_be_positive_and_every_range_non_empty() {
        const FROM_ZERO: &[Param] =
            &[Param { range: Range { min: 0.0, max: 10.0 }, ..param(0, true) }];
        const LINEAR_FROM_ZERO: &[Param] = &[Param {
            range: Range { min: 0.0, max: 10.0 },
            curve: Curve::Linear,
            ..param(0, true)
        }];
        const EMPTY: &[Param] = &[Param {
            range: Range { min: 3.0, max: 3.0 },
            curve: Curve::Linear,
            ..param(0, true)
        }];
        assert_eq!(descriptor(FROM_ZERO).check(), Err(DescriptorError::InvalidRange(ParamId(0))));
        assert_eq!(descriptor(LINEAR_FROM_ZERO).check(), Ok(()));
        assert_eq!(descriptor(EMPTY).check(), Err(DescriptorError::InvalidRange(ParamId(0))));
    }

    #[test]
    fn a_stepped_parameter_has_at_least_two_positions() {
        const ONE: &[Param] = &[Param { steps: Some(1), ..param(0, true) }];
        const TWO: &[Param] = &[Param { steps: Some(2), ..param(0, true) }];
        assert_eq!(descriptor(ONE).check(), Err(DescriptorError::TooFewSteps(ParamId(0))));
        assert_eq!(descriptor(TWO).check(), Ok(()));
    }

    #[test]
    fn labels_name_every_position_or_none() {
        const NAMED: &[Param] =
            &[Param { steps: Some(2), labels: &["Off", "On"], ..param(0, true) }];
        const PARTIAL: &[Param] = &[Param { steps: Some(3), labels: &["Off"], ..param(0, true) }];
        const CONTINUOUS: &[Param] = &[Param { labels: &["Off"], ..param(0, true) }];
        let wrong = Err(DescriptorError::WrongLabelCount(ParamId(0)));
        assert_eq!(descriptor(NAMED).check(), Ok(()));
        assert_eq!(descriptor(PARTIAL).check(), wrong);
        assert_eq!(descriptor(CONTINUOUS).check(), wrong);
    }

    #[test]
    fn a_normalised_value_maps_onto_the_real_range() {
        let linear = Param {
            range: Range { min: -10.0, max: 30.0 },
            curve: Curve::Linear,
            ..param(0, true)
        };
        assert!((linear.linear_value(0.25) - 0.0).abs() < 1.0e-6);
        let stepped = Param { steps: Some(3), ..param(0, true) };
        assert_eq!(
            [0.0, 0.24, 0.26, 0.5, 1.0, 9.0].map(|v| stepped.position(v)),
            [0, 0, 1, 1, 2, 2]
        );
    }

    #[test]
    fn a_parameter_must_sit_on_an_existing_page() {
        const LOST: &[Param] = &[Param { page: 2, ..param(0, true) }];
        assert_eq!(descriptor(LOST).check(), Err(DescriptorError::UnknownPage(ParamId(0))));
    }

    #[test]
    fn gain_must_be_positive_and_finite() {
        let zero = Descriptor { gain: 0.0, ..descriptor(&[]) };
        let infinite = Descriptor { gain: f32::INFINITY, ..descriptor(&[]) };
        assert_eq!(zero.check(), Err(DescriptorError::InvalidGain));
        assert_eq!(infinite.check(), Err(DescriptorError::InvalidGain));
    }

    #[test]
    fn flags_combine_and_query() {
        let both = Flags::SELF_ENVELOPED.with(Flags::ONE_SHOT);
        assert!(both.contains(Flags::SELF_ENVELOPED));
        assert!(both.contains(Flags::ONE_SHOT));
        assert!(!Flags::SELF_ENVELOPED.contains(Flags::ONE_SHOT));
        assert!(Flags::NONE.contains(Flags::NONE));
    }

    struct Values([Option<f32>; 3]);

    impl StoredValues for Values {
        fn get(&self, id: ParamId) -> Option<f32> {
            self.0.get(usize::from(id.0)).copied().flatten()
        }

        fn set(&mut self, id: ParamId, value: f32) {
            if let Some(place) = self.0.get_mut(usize::from(id.0)) {
                *place = Some(value);
            }
        }

        fn remove(&mut self, id: ParamId) {
            if let Some(place) = self.0.get_mut(usize::from(id.0)) {
                *place = None;
            }
        }
    }

    fn widen(values: &mut dyn StoredValues) {
        if let Some(value) = values.get(ParamId(0)) {
            values.set(ParamId(0), value * 0.5);
        }
    }

    fn move_first_to_second(values: &mut dyn StoredValues) {
        if let Some(value) = values.get(ParamId(0)) {
            values.remove(ParamId(0));
            values.set(ParamId(1), value + 0.25);
        }
    }

    const WIDEN: Migration = Migration { from: 1, apply: widen };
    const MOVE: Migration = Migration { from: 2, apply: move_first_to_second };

    fn at_version(version: u16, migrations: &'static [Migration]) -> Descriptor {
        Descriptor { version, migrations, ..descriptor(&[]) }
    }

    #[test]
    fn stored_values_take_every_step_from_their_version_to_this_one() {
        let third = at_version(3, &[WIDEN, MOVE]);
        for (from, expected) in [
            (1, [None, Some(0.65), Some(0.3)]),
            (2, [None, Some(1.05), Some(0.3)]),
            (3, [Some(0.8), None, Some(0.3)]),
        ] {
            let mut values = Values([Some(0.8), None, Some(0.3)]);
            assert_eq!(third.migrate(from, &mut values), Ok(()));
            assert_eq!(values.0, expected, "from version {from}");
        }
    }

    #[test]
    fn values_from_a_newer_version_are_left_alone() {
        let second = at_version(2, &[WIDEN]);
        let mut values = Values([Some(0.8), None, None]);
        assert_eq!(second.migrate(3, &mut values), Err(NewerVersion));
        assert_eq!(values.0, [Some(0.8), None, None]);
    }

    #[test]
    fn every_earlier_version_has_one_migration_in_order() {
        assert_eq!(at_version(1, &[]).check(), Ok(()));
        assert_eq!(at_version(3, &[WIDEN, MOVE]).check(), Ok(()));
        for wrong in [
            at_version(0, &[]).check(),
            at_version(2, &[]).check(),
            at_version(1, &[WIDEN]).check(),
            at_version(3, &[MOVE, WIDEN]).check(),
            at_version(3, &[WIDEN, WIDEN]).check(),
        ] {
            assert_eq!(wrong, Err(DescriptorError::WrongMigrations));
        }
    }
}
