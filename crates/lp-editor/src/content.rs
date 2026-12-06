use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use lp_engine::params::{
    ATTACK, ENVELOPE, EQ, EQ_BAND_PARAMS, EQ_BANDS, LFO, MIX, MIX_LEVEL, MIX_PAN, SHELL, STEP,
};
use lp_engine::{module, modules};
use lp_model::{
    Bus, ChordPart, Eq, Fx, Instrument, InstrumentId, Key, KitRow, Line, Master, Meta, Meter,
    ModKind, ModSlot, ModTarget, ModelError, ModuleRef, ParamId, Pattern, PatternId, Project,
    SampleId, SampleMeta, SampleMode, SampleUse, ScaleId, SongRow, StepDiv, Swing, Track,
    TrackKind, TrackRole, limits, validate,
};
use lp_module::{Cost, Curve, Descriptor, Flags, Kind, MODULE_HELP, Param, Unit, Visual};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::contract::{LINK_ALLOWS, LINK_ASKS, LINK_FAILED};
use crate::diff::{Params, values};
use crate::edit::full;
use crate::kits::{self, KitRowText, KitWords, KitsFile, Played, SampledKit, Sound, Voice};
use crate::library::{self, LoopText, PatternTemplate, TheoryText};
use crate::modulation::{self, Slots};
use crate::protocol::{
    AgentHelp, Catalog, ChordWords, CommandOption, ControlHints, HelpText, KitSound, KitView,
    Limit, LoopGroup, LoopStep, LoopView, LoopWords, ModuleCost, ModuleKind, ModuleView, NoteRange,
    OfferWords, PageOwner, PageView, ParamCurve, ParamUnit, ParamView, ParamVisual, PresetId,
    PresetView, Purpose, PurposeView, Reason, RoleView, SampleWords, ScaleView, ScreenWords,
    SlotHelp, StepHelp, TemplateId,
};
use crate::roles::Role;
use crate::slots::{free_instrument, put_instrument};
use crate::steps::{self, StepText};

include!(concat!(env!("OUT_DIR"), "/factory.rs"));
include!(concat!(env!("OUT_DIR"), "/techniques.rs"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TechniqueWords {
    pub(crate) name: &'static str,
    pub(crate) plain: &'static str,
}

pub(crate) const KIT_PITCH: u8 = 36;
const ONE_SHOT_PRESET: &str = "sampler/one-shot";

fn one_shot(row: &KitRowText) -> RowFile {
    RowFile {
        name: row.name.clone(),
        preset: PresetId(ONE_SHOT_PRESET.to_owned()),
        mix: MixFile { level_db: row.level_db, pan: row.pan, sends: [0.0; limits::BUSES] },
        choke_group: row.choke_group,
    }
}

fn kits_rows(kind: &TrackKind) -> Vec<InstrumentId> {
    match kind {
        TrackKind::Kit { rows } => rows.iter().map(|row| row.instrument).collect(),
        TrackKind::Empty | TrackKind::Melodic { .. } | TrackKind::Chords { .. } => Vec::new(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentError {
    pub source: String,
    pub problem: String,
}

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.source, self.problem)
    }
}

impl std::error::Error for ContentError {}

const SLOT: &str = "lp.slot";
const NEAR_SHARE_OF_HIGH_LOAD: f32 = 0.75;
const INIT: &str = "Init";

fn fully_wet() -> f32 {
    1.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PresetFile {
    name: String,
    module: String,
    version: u16,
    purpose: Option<Purpose>,
    #[serde(default)]
    about: String,
    #[serde(default = "fully_wet")]
    wet: f32,
    #[serde(default)]
    source: BTreeMap<String, f32>,
    #[serde(default)]
    shell: BTreeMap<String, f32>,
    slots: Option<Vec<SlotFile>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SlotFile {
    kind: ModKind,
    target: TargetFile,
    #[serde(default)]
    params: BTreeMap<String, f32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum TargetFile {
    Source(String),
    Shell(String),
    Slot(u8, String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScaleFile {
    name: String,
    about: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct MixFile {
    level_db: f32,
    pan: f32,
    sends: [f32; limits::BUSES],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct BandFile {
    band: usize,
    frequency: Option<f32>,
    gain_db: Option<f32>,
    width: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct FxFile {
    preset: PresetId,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChainFile {
    inserts: Vec<FxFile>,
    eq: Vec<BandFile>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct OutputFile {
    buses: [ChainFile; limits::BUSES],
    master: ChainFile,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RowFile {
    name: String,
    preset: PresetId,
    mix: MixFile,
    choke_group: Option<u8>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct KitFile {
    name: String,
    mix: MixFile,
    #[serde(default)]
    chain: ChainFile,
    rows: Vec<RowFile>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct LineFile {
    name: String,
    preset: PresetId,
    mix: MixFile,
    #[serde(default)]
    chain: ChainFile,
    low: u8,
    high: u8,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChordsFile {
    name: String,
    preset: PresetId,
    mix: MixFile,
    #[serde(default)]
    chain: ChainFile,
    part: ChordPart,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct DefaultsFile {
    song_name: String,
    tempo_cbpm: u32,
    key: Key,
    bass: LineFile,
    chords: ChordsFile,
    lead: LineFile,
    kit: KitFile,
    mix: OutputFile,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RoleWords {
    name: String,
    about: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct TracksFile {
    drums: RoleWords,
    bass: RoleWords,
    chords: RoleWords,
    lead: RoleWords,
}

impl TracksFile {
    fn words(&self, role: TrackRole) -> &RoleWords {
        match role {
            TrackRole::Drums => &self.drums,
            TrackRole::Bass => &self.bass,
            TrackRole::Chords => &self.chords,
            TrackRole::Lead => &self.lead,
        }
    }
}

const ROLES: [TrackRole; 4] =
    [TrackRole::Drums, TrackRole::Bass, TrackRole::Chords, TrackRole::Lead];

#[derive(Debug, Clone)]
pub(crate) struct Preset {
    pub(crate) id: PresetId,
    pub(crate) name: String,
    pub(crate) role: Option<Role>,
    purpose: Option<Purpose>,
    about: String,
    pub(crate) module: ModuleRef,
    pub(crate) wet: f32,
    shell: Option<Params>,
    slots: Slots,
}

impl Preset {
    pub(crate) fn instrument(&self) -> Option<Instrument> {
        let shell = self.shell.clone()?;
        let slots = self.slots.clone();
        Some(Instrument {
            name: self.name.clone(),
            source: self.module.clone(),
            shell,
            slots,
            sample: None,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FactoryKitRow {
    pub name: String,
    pub preset: PresetId,
    pub level_db: f32,
    pub pan: f32,
}

#[derive(Debug)]
pub struct Content {
    presets: Vec<Preset>,
    defaults: Option<DefaultsFile>,
    templates: Vec<PatternTemplate>,
    theory: TheoryText,
    loops: LoopText,
    steps: StepText,
    controls: ControlHints,
    purposes: BTreeMap<Purpose, String>,
    offer_words: OfferWords,
    sample_words: SampleWords,
    tracks: TracksFile,
    chord_words: ChordWords,
    screen_words: ScreenWords,
    scales: BTreeMap<ScaleId, (String, String)>,
    help: BTreeMap<String, BTreeMap<String, HelpText>>,
    new_song: Project,
    kits: Vec<SampledKit>,
    synthesised_kit: Option<KitWords>,
    errors: Vec<ContentError>,
}

#[derive(Debug)]
pub(crate) enum Problem {
    Full(Limit),
    NoPreset(PresetId),
    Unusable(String),
}

impl Problem {
    pub(crate) fn reason(self) -> Reason {
        match self {
            Self::Full(limit) => full(limit),
            Self::NoPreset(_) => Reason::UnknownPreset,
            Self::Unusable(_) => Reason::InvalidDocument,
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full(limit) => write!(f, "too many {limit:?}"),
            Self::NoPreset(preset) => write!(f, "no instrument preset {}", preset.0),
            Self::Unusable(what) => f.write_str(what),
        }
    }
}

impl From<String> for Problem {
    fn from(what: String) -> Self {
        Self::Unusable(what)
    }
}

impl From<&str> for Problem {
    fn from(what: &str) -> Self {
        Self::Unusable(what.to_owned())
    }
}

impl From<ModelError> for Problem {
    fn from(error: ModelError) -> Self {
        Self::Unusable(error.to_string())
    }
}

impl Content {
    #[must_use]
    pub fn load() -> Self {
        let mut content = Self {
            presets: Vec::new(),
            defaults: None,
            templates: Vec::new(),
            theory: TheoryText::default(),
            loops: LoopText::default(),
            steps: StepText::default(),
            controls: ControlHints::default(),
            purposes: BTreeMap::new(),
            offer_words: OfferWords::default(),
            sample_words: SampleWords::default(),
            tracks: TracksFile::default(),
            chord_words: ChordWords::default(),
            screen_words: ScreenWords::default(),
            scales: BTreeMap::new(),
            help: BTreeMap::new(),
            new_song: empty_project(),
            kits: Vec::new(),
            synthesised_kit: None,
            errors: Vec::new(),
        };
        content.load_help();
        content.load_presets();
        content.load_scales();
        content.load_library();
        content.load_defaults();
        content.check_help();
        content
    }

    #[must_use]
    pub fn errors(&self) -> &[ContentError] {
        &self.errors
    }

    fn fail(&mut self, source: &str, problem: impl fmt::Display) {
        self.errors.push(ContentError { source: source.to_owned(), problem: problem.to_string() });
    }

    fn load_help(&mut self) {
        for (module, text) in HELP {
            match toml::from_str(text) {
                Ok(help) => {
                    self.help.insert(format!("lp.{module}"), help);
                }
                Err(error) => self.fail(module, error),
            }
        }
    }

    fn load_presets(&mut self) {
        for (id, text) in PRESETS {
            match preset(id, text) {
                Ok(preset) => self.presets.push(preset),
                Err(problem) => self.fail(id, problem),
            }
        }
    }

    fn load_scales(&mut self) {
        match toml::from_str::<BTreeMap<ScaleId, ScaleFile>>(SCALES) {
            Ok(scales) => {
                self.scales = scales
                    .into_iter()
                    .map(|(scale, file)| (scale, (file.name, file.about)))
                    .collect();
            }
            Err(error) => self.fail("scales", error),
        }
        for scale in ScaleId::ALL {
            if !self.scales.contains_key(&scale) {
                self.fail("scales", format!("no text for {scale:?}"));
            }
        }
    }

    fn load_defaults(&mut self) {
        let source = "defaults";
        let loaded = parse::<DefaultsFile>(DEFAULTS).and_then(|defaults| {
            let mut project = self.blank_from(&defaults)?;
            self.add_kit(&mut project, &defaults.kit)?;
            let mut trial = project.clone();
            self.add_line(&mut trial, &defaults.bass, Line::Bass)?;
            self.add_chords(&mut trial, &defaults.chords)?;
            self.add_line(&mut trial, &defaults.lead, Line::Lead)?;
            validate(&trial)?;
            self.parts_fit_their_roles(&defaults)?;
            Ok((defaults, project))
        });
        match loaded {
            Ok((defaults, project)) => {
                self.new_song = project;
                self.defaults = Some(defaults);
            }
            Err(problem) => self.fail(source, problem),
        }
    }

    fn load_library(&mut self) {
        match TheoryText::parse(THEORY) {
            Ok(theory) => self.theory = theory,
            Err(problem) => self.fail("theory", problem),
        }
        match toml::from_str::<LoopText>(LOOPS) {
            Ok(loops) if loops.is_complete() => self.loops = loops,
            Ok(_) => self.fail("loops", "a kind of loop, a grid or a meter has no words"),
            Err(error) => self.fail("loops", error),
        }
        match toml::from_str::<StepText>(STEPS) {
            Ok(steps) if steps.is_complete() => self.steps = steps,
            Ok(_) => self.fail("steps", "a line of step text is empty"),
            Err(error) => self.fail("steps", error),
        }
        match toml::from_str::<OfferWords>(OFFERS) {
            Ok(words) => self.offer_words = words,
            Err(error) => self.fail("offers", error),
        }
        match toml::from_str::<SampleWords>(SAMPLES) {
            Ok(words) => self.sample_words = words,
            Err(error) => self.fail("samples", error),
        }
        match toml::from_str::<TracksFile>(TRACKS) {
            Ok(tracks) => self.tracks = tracks,
            Err(error) => self.fail("tracks", error),
        }
        if ROLES.iter().any(|role| {
            let words = self.tracks.words(*role);
            words.name.is_empty() || words.about.is_empty()
        }) {
            self.fail("tracks", "a role has no name or no line of help");
        }
        match toml::from_str::<ChordWords>(CHORDS) {
            Ok(words) => self.chord_words = words,
            Err(error) => self.fail("chords", error),
        }
        match toml::from_str::<ScreenWords>(SCREENS) {
            Ok(words) if words.is_complete() => self.screen_words = words,
            Ok(_) => self.fail("screens", "a line of screen text is empty"),
            Err(error) => self.fail("screens", error),
        }
        match toml::from_str::<ControlHints>(CONTROLS) {
            Ok(controls) if controls.is_complete() => self.controls = controls,
            Ok(_) => self.fail("controls", "a hint for a control is empty"),
            Err(error) => self.fail("controls", error),
        }
        match toml::from_str::<BTreeMap<Purpose, String>>(PURPOSES) {
            Ok(purposes) => self.purposes = purposes,
            Err(error) => self.fail("purposes", error),
        }
        for purpose in Purpose::IN_ORDER_OF_LOOKING {
            if self.purposes.get(&purpose).is_none_or(String::is_empty) {
                self.fail("purposes", format!("no name for {purpose:?}"));
            }
        }
        for (id, text) in KITS {
            match kits::parse(id, text, KIT_LICENCES) {
                Ok(kit) => self.kits.push(kit),
                Err(problem) => self.fail(id, problem),
            }
        }
        self.load_kit_words();
        for (id, text) in PATTERNS {
            match library::bank(text) {
                Ok(templates) => self.templates.extend(templates),
                Err(problem) => self.fail(id, problem),
            }
        }
        if let Err(problem) = library::check_unique(self.templates.iter().map(|known| &known.id)) {
            self.fail("library", problem);
        }
    }

    fn check_help(&mut self) {
        for descriptor in modules() {
            let text = self.help_text(descriptor.id, MODULE_HELP);
            if [text.what, text.listen, text.when].iter().any(String::is_empty) {
                self.fail(descriptor.id, "no help for the module itself");
            }
        }
        let commands = steps::COMMAND_KINDS.map(steps::descriptor);
        let built_in = [&SHELL, &MIX, &EQ, &LFO, &ENVELOPE, &STEP].into_iter().chain(commands);
        for descriptor in modules().iter().copied().chain(built_in) {
            for param in descriptor.params {
                let text = self.help_text(descriptor.id, param.help);
                if [text.what, text.listen, text.when].iter().any(String::is_empty) {
                    self.fail(descriptor.id, format!("no help for {}", param.help));
                }
            }
        }
    }

    fn help_text(&self, module: &str, key: &str) -> HelpText {
        self.help.get(module).and_then(|help| help.get(key)).cloned().unwrap_or_default()
    }

    pub(crate) fn new_song(&self) -> Project {
        self.new_song.clone()
    }

    pub(crate) fn song_name(&self) -> &str {
        self.defaults.as_ref().map_or("", |defaults| &defaults.song_name)
    }

    pub(crate) fn scale_name(&self, scale: ScaleId) -> &str {
        self.scales.get(&scale).map_or("", |(name, _)| name)
    }

    pub(crate) fn preset(&self, id: &PresetId) -> Option<&Preset> {
        self.presets.iter().find(|preset| preset.id == *id)
    }

    pub(crate) fn preset_of(&self, instrument: &Instrument) -> Option<PresetId> {
        let descriptor = module(&instrument.source.module)?;
        self.presets
            .iter()
            .filter(|preset| preset.name == instrument.name)
            .filter(|preset| preset.module.module == instrument.source.module)
            .find(|preset| {
                preset.shell.as_ref().is_some_and(|shell| {
                    same_values(descriptor, &preset.module.params, &instrument.source.params)
                        && same_values(&SHELL, shell, &instrument.shell)
                        && same_slots(&preset.slots, &instrument.slots)
                })
            })
            .map(|preset| preset.id.clone())
    }

    fn load_kit_words(&mut self) {
        match toml::from_str::<KitsFile>(KIT_WORDS) {
            Ok(KitsFile { synthesised }) => {
                let worded = ![&synthesised.kit, &synthesised.name, &synthesised.about]
                    .into_iter()
                    .any(String::is_empty);
                if !worded || self.kit(&synthesised.kit).is_some() {
                    self.fail("kits", "the synthesised kit needs words and an id of its own");
                }
                self.synthesised_kit = Some(synthesised);
            }
            Err(error) => self.fail("kits", error),
        }
    }

    fn named_preset(&self, instrument: &Instrument) -> Option<&Preset> {
        self.presets
            .iter()
            .filter(|preset| preset.shell.is_some())
            .filter(|preset| preset.module.module == instrument.source.module)
            .find(|preset| preset.name == instrument.name)
    }

    pub(crate) fn grid_step_name(&self, step: StepDiv) -> Option<String> {
        let words = &self.sample_words.screen;
        match step {
            StepDiv::Eighth => Some(words.eighth.clone()),
            StepDiv::ThirtySecond => Some(words.thirty_second.clone()),
            StepDiv::Sixteenth => Some(words.sixteenth.clone()),
            StepDiv::EighthTriplet | StepDiv::SixteenthTriplet => None,
        }
    }

    pub(crate) fn purpose_of(&self, instrument: &Instrument) -> Option<Purpose> {
        self.named_preset(instrument).and_then(|preset| preset.purpose)
    }

    pub(crate) fn named_after(&self, instrument: &Instrument) -> Option<PresetId> {
        self.named_preset(instrument).map(|preset| preset.id.clone())
    }

    pub(crate) fn first_sound(&self, module: &str) -> Option<&Preset> {
        self.presets.iter().find(|preset| {
            preset.shell.is_some() && preset.module.module == module && preset.name == INIT
        })
    }

    pub(crate) fn effect(&self, module: &str) -> Option<&Preset> {
        self.presets.iter().find(|preset| {
            preset.shell.is_none() && preset.module.module == module && preset.name == INIT
        })
    }

    pub(crate) fn preset_of_effect(&self, fx: &Fx) -> Option<PresetId> {
        let descriptor = module(&fx.module.module)?;
        self.presets
            .iter()
            .filter(|preset| preset.shell.is_none() && preset.module.module == fx.module.module)
            .find(|preset| same_values(descriptor, &preset.module.params, &fx.module.params))
            .map(|preset| preset.id.clone())
    }

    pub(crate) fn template(&self, id: &TemplateId) -> Option<&PatternTemplate> {
        self.templates.iter().find(|template| template.id == *id)
    }

    pub(crate) fn grid_word(&self, grid: StepDiv) -> String {
        self.loops.grid(grid).to_owned()
    }

    #[cfg(test)]
    pub(crate) fn templates(&self) -> &[PatternTemplate] {
        &self.templates
    }

    pub(crate) fn theory(&self) -> &TheoryText {
        &self.theory
    }

    pub(crate) fn steps(&self) -> &StepText {
        &self.steps
    }

    pub(crate) fn preset_named(&self, instrument: &Instrument) -> Option<&Preset> {
        let named = || self.presets.iter().filter(|preset| preset.name == instrument.name);
        let agreed = || {
            let first = named().next()?;
            named().all(|preset| preset.role == first.role).then_some(first)
        };
        named().find(|preset| preset.module.module == instrument.source.module).or_else(agreed)
    }

    #[must_use]
    pub fn factory_kit(&self) -> Vec<FactoryKitRow> {
        let rows = self.defaults.iter().flat_map(|defaults| &defaults.kit.rows);
        rows.map(|row| FactoryKitRow {
            name: row.name.clone(),
            preset: row.preset.clone(),
            level_db: row.mix.level_db,
            pan: row.mix.pan,
        })
        .collect()
    }

    pub(crate) fn kit(&self, id: &str) -> Option<&SampledKit> {
        self.kits.iter().find(|kit| kit.id == id)
    }

    fn synthesised_voices(&self) -> Vec<Voice<'_>> {
        let rows = self.defaults.iter().flat_map(|defaults| &defaults.kit.rows);
        rows.filter_map(|row| {
            let preset = self.preset(&row.preset)?;
            Some(Voice {
                name: &row.name,
                role: preset.role.unwrap_or(Role::Percussion),
                played: Played::Module(&preset.module.module),
            })
        })
        .collect()
    }

    pub(crate) fn kits_in_use(&self, project: &Project, track: lp_model::TrackId) -> Vec<String> {
        let synthesised =
            self.synthesised_kit.iter().map(|words| (&words.kit, self.synthesised_voices()));
        let recorded = self.kits.iter().map(|kit| (&kit.id, kit.voices()));
        synthesised
            .chain(recorded)
            .filter(|(_, voices)| kits::is_in_use(self, project, track, voices))
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub(crate) fn is_synthesised_kit(&self, id: &str) -> bool {
        self.synthesised_kit.as_ref().is_some_and(|words| words.kit == id)
    }

    pub(crate) fn role_of_kit_sound(&self, name: &str) -> Option<Role> {
        let named = || self.kits.iter().flat_map(|kit| &kit.rows).filter(|row| row.name == name);
        let role = named().next()?.purpose.drum_role();
        named().all(|row| row.purpose.drum_role() == role).then_some(role).flatten()
    }

    fn sound(
        &self,
        row: &RowFile,
        role: Option<Role>,
        recording: Option<SampleMeta>,
    ) -> Result<Sound, Problem> {
        let preset = self.preset(&row.preset);
        let instrument = preset
            .and_then(Preset::instrument)
            .ok_or_else(|| Problem::NoPreset(row.preset.clone()))?;
        let role = role.or_else(|| preset.and_then(|preset| preset.role));
        Ok(Sound {
            name: row.name.clone(),
            role: role.unwrap_or(Role::Percussion),
            instrument,
            recording,
            level: normalise(&MIX, MIX_LEVEL.0, row.mix.level_db)?,
            pan: normalise(&MIX, MIX_PAN.0, row.mix.pan)?,
            sends: row.mix.sends,
            choke_group: row.choke_group,
        })
    }

    pub(crate) fn synthesised_sounds(&self) -> Result<Vec<Sound>, Problem> {
        let defaults = self.defaults.as_ref().ok_or("no defaults")?;
        defaults.kit.rows.iter().map(|row| self.sound(row, None, None)).collect()
    }

    pub(crate) fn recorded_sounds(
        &self,
        kit: &SampledKit,
        recordings: &[SampleMeta],
    ) -> Result<Vec<Sound>, Problem> {
        if recordings.len() != kit.rows.len() {
            return Err("a kit with a sound that has no recording".into());
        }
        kit.rows
            .iter()
            .zip(recordings)
            .map(|(row, recording)| {
                self.sound(&one_shot(row), row.purpose.drum_role(), Some(recording.clone()))
            })
            .collect()
    }

    fn kit_views(&self) -> Vec<KitView> {
        let rows = self.defaults.iter().flat_map(|defaults| &defaults.kit.rows);
        let sounds = rows.map(|row| KitSound {
            name: row.name.clone(),
            purpose: self
                .preset(&row.preset)
                .and_then(|preset| preset.purpose)
                .unwrap_or(Purpose::Percussion),
        });
        let synthesised = self.synthesised_kit.as_ref().map(|words| KitView {
            kit: words.kit.clone(),
            name: words.name.clone(),
            about: words.about.clone(),
            rows: sounds.collect(),
        });
        synthesised.into_iter().chain(self.kits.iter().map(SampledKit::view)).collect()
    }

    pub(crate) fn add_sampled_kit(
        &self,
        project: &mut Project,
        kit: &SampledKit,
        samples: &[SampleId],
    ) -> Result<usize, Problem> {
        let defaults = self.defaults.as_ref().ok_or("no defaults")?;
        let rows = kit.rows.iter().map(one_shot).collect();
        let file = KitFile {
            name: kit.name.clone(),
            mix: defaults.kit.mix.clone(),
            chain: ChainFile::default(),
            rows,
        };
        let index = self.add_kit(project, &file)?;
        let rows = project.tracks.get(index).map_or_else(Vec::new, |track| kits_rows(&track.kind));
        for (instrument, sample) in rows.into_iter().zip(samples) {
            let instrument = project
                .instruments
                .get_mut(instrument.index())
                .ok_or("a row without an instrument")?;
            Arc::make_mut(instrument).sample = Some(SampleUse {
                sample: *sample,
                mode: SampleMode::Sliced,
                slices: Vec::new(),
                cut: None,
                reversed: Vec::new(),
            });
        }
        Ok(index)
    }

    pub(crate) fn add_part(
        &self,
        project: &mut Project,
        role: TrackRole,
    ) -> Result<usize, Problem> {
        let defaults = self.defaults.as_ref().ok_or("no defaults")?;
        match role {
            TrackRole::Drums => self.add_kit(project, &defaults.kit),
            TrackRole::Bass => self.add_line(project, &defaults.bass, Line::Bass),
            TrackRole::Chords => self.add_chords(project, &defaults.chords),
            TrackRole::Lead => self.add_line(project, &defaults.lead, Line::Lead),
        }
    }

    pub(crate) fn chord_words(&self) -> &ChordWords {
        &self.chord_words
    }

    pub(crate) fn line_of(&self, instrument: &Instrument) -> Option<Line> {
        match self.preset_named(instrument)?.purpose? {
            Purpose::Bass => Some(Line::Bass),
            Purpose::Lead => Some(Line::Lead),
            _ => None,
        }
    }

    pub(crate) fn range_of(&self, role: TrackRole) -> Option<NoteRange> {
        let defaults = self.defaults.as_ref()?;
        match role {
            TrackRole::Bass => Some(NoteRange { low: defaults.bass.low, high: defaults.bass.high }),
            TrackRole::Lead => Some(NoteRange { low: defaults.lead.low, high: defaults.lead.high }),
            TrackRole::Chords => {
                let part = defaults.chords.part;
                Some(NoteRange { low: part.low, high: part.high })
            }
            TrackRole::Drums => None,
        }
    }

    pub(crate) fn chord_part(&self) -> Option<ChordPart> {
        self.defaults.as_ref().map(|defaults| defaults.chords.part)
    }

    fn parts_fit_their_roles(&self, defaults: &DefaultsFile) -> Result<(), Problem> {
        let purpose = |preset: &PresetId| self.preset(preset).and_then(|preset| preset.purpose);
        let fits = [
            (&defaults.bass.preset, matches!(purpose(&defaults.bass.preset), Some(Purpose::Bass))),
            (
                &defaults.chords.preset,
                matches!(purpose(&defaults.chords.preset), Some(Purpose::Keys | Purpose::Pad)),
            ),
            (&defaults.lead.preset, matches!(purpose(&defaults.lead.preset), Some(Purpose::Lead))),
        ];
        match fits.into_iter().find(|(_, fits)| !fits) {
            Some((preset, _)) => {
                Err(Problem::Unusable(format!("{} is not for the part it starts", preset.0)))
            }
            None => Ok(()),
        }
    }

    fn add_instrument(
        &self,
        project: &mut Project,
        preset: &PresetId,
    ) -> Result<InstrumentId, Problem> {
        let instrument = self
            .preset(preset)
            .and_then(Preset::instrument)
            .ok_or_else(|| Problem::NoPreset(preset.clone()))?;
        let id = free_instrument(project).ok_or(Problem::Full(Limit::Instruments))?;
        put_instrument(project, id, instrument);
        Ok(id)
    }

    fn add_kit(&self, project: &mut Project, kit: &KitFile) -> Result<usize, Problem> {
        let index = self.claim_track(project, &kit.name, &kit.mix, &kit.chain)?;
        let mut rows: Vec<KitRow> = Vec::new();
        for row in &kit.rows {
            let instrument = self.add_instrument(project, &row.preset)?;
            rows.push(KitRow {
                name: row.name.clone(),
                instrument,
                level: normalise(&MIX, MIX_LEVEL.0, row.mix.level_db)?,
                pan: normalise(&MIX, MIX_PAN.0, row.mix.pan)?,
                sends: row.mix.sends,
                choke_group: row.choke_group,
            });
            set_kind(project, index, TrackKind::Kit { rows: rows.clone() });
        }
        Ok(index)
    }

    fn add_line(
        &self,
        project: &mut Project,
        file: &LineFile,
        line: Line,
    ) -> Result<usize, Problem> {
        let index = self.claim_track(project, &file.name, &file.mix, &file.chain)?;
        let instrument = self.add_instrument(project, &file.preset)?;
        set_kind(project, index, TrackKind::Melodic { instrument, line: Some(line) });
        Ok(index)
    }

    fn add_chords(&self, project: &mut Project, file: &ChordsFile) -> Result<usize, Problem> {
        let index = self.claim_track(project, &file.name, &file.mix, &file.chain)?;
        let instrument = self.add_instrument(project, &file.preset)?;
        set_kind(project, index, TrackKind::Chords { instrument, part: file.part });
        Ok(index)
    }

    fn blank_from(&self, defaults: &DefaultsFile) -> Result<Project, Problem> {
        let mut project = empty_project();
        project.tempo_cbpm = defaults.tempo_cbpm;
        project.key = defaults.key;
        self.apply_output(&mut project, &defaults.mix)?;
        Ok(project)
    }

    fn inserts(&self, files: &[FxFile]) -> Result<Vec<Fx>, Problem> {
        files
            .iter()
            .map(|file| {
                let preset = self
                    .preset(&file.preset)
                    .filter(|preset| preset.shell.is_none())
                    .ok_or_else(|| Problem::NoPreset(file.preset.clone()))?;
                Ok(Fx {
                    module: preset.module.clone(),
                    bypass: false,
                    wet: preset.wet,
                    sidechain: None,
                })
            })
            .collect()
    }

    fn apply_output(&self, project: &mut Project, file: &OutputFile) -> Result<(), Problem> {
        for (index, chain) in file.buses.iter().enumerate() {
            let inserts = self.inserts(&chain.inserts)?;
            if let Some(bus) = project.buses.get_mut(index) {
                *bus = Bus { inserts, eq: eq(&chain.eq)? };
            }
        }
        let inserts = self.inserts(&file.master.inserts)?;
        project.master = Master { inserts, eq: eq(&file.master.eq)? };
        Ok(())
    }

    fn claim_track(
        &self,
        project: &mut Project,
        name: &str,
        mix: &MixFile,
        chain: &ChainFile,
    ) -> Result<usize, Problem> {
        let level = normalise(&MIX, MIX_LEVEL.0, mix.level_db)?;
        let pan = normalise(&MIX, MIX_PAN.0, mix.pan)?;
        let (inserts, eq) = (self.inserts(&chain.inserts)?, eq(&chain.eq)?);
        let (index, track) = project
            .tracks
            .iter_mut()
            .enumerate()
            .find(|(_, track)| track.kind == TrackKind::Empty)
            .ok_or(Problem::Full(Limit::Tracks))?;
        let name = name.to_owned();
        *track = Track { name, inserts, eq, pan, sends: mix.sends, ..Track::empty(level) };
        Ok(index)
    }

    pub(crate) fn catalog(&self) -> Catalog {
        Catalog {
            modules: modules().iter().map(|module| self.module_view(module)).collect(),
            shell: self.module_view(&SHELL),
            mix: self.module_view(&MIX),
            eq: self.module_view(&EQ),
            lfo: self.module_view(&LFO),
            envelope: self.module_view(&ENVELOPE),
            step: self.module_view(&STEP),
            commands: steps::COMMAND_KINDS
                .into_iter()
                .map(|kind| CommandOption {
                    kind,
                    module: self.module_view(steps::descriptor(kind)),
                })
                .collect(),
            conditions: self.steps.conditions(),
            step_help: StepHelp {
                condition: self.steps.help.condition.clone(),
                gate: self.steps.help.gate.clone(),
                instrument: self.steps.help.instrument.clone(),
                ramp: self.steps.help.ramp.clone(),
                random: self.steps.help.random.clone(),
            },
            presets: self
                .presets
                .iter()
                .map(|preset| PresetView {
                    preset: preset.id.clone(),
                    name: preset.name.clone(),
                    module: preset.module.module.clone(),
                    purpose: preset.purpose,
                    about: preset.about.clone(),
                })
                .collect(),
            kits: self.kit_views(),
            purposes: Purpose::IN_ORDER_OF_LOOKING
                .into_iter()
                .map(|purpose| PurposeView {
                    purpose,
                    name: self.purposes.get(&purpose).cloned().unwrap_or_default(),
                })
                .collect(),
            drum_loops: self.drum_loops(),
            scales: self
                .scales
                .iter()
                .map(|(scale, (name, about))| ScaleView {
                    scale: *scale,
                    name: name.clone(),
                    about: about.clone(),
                })
                .collect(),
            meters: lp_theory::meter::presets(),
            insert_slots: limits::INSERTS,
            load_near: lp_engine::HIGH_LOAD * NEAR_SHARE_OF_HIGH_LOAD,
            load_sheds_from: lp_engine::HIGH_LOAD,
            slot_help: SlotHelp {
                wet: self.help_text(SLOT, "wet"),
                bypass: self.help_text(SLOT, "bypass"),
                sidechain: self.help_text(SLOT, "sidechain"),
            },
            control_hints: self.controls.clone(),
            tempo_min_cbpm: limits::TEMPO_MIN,
            tempo_max_cbpm: limits::TEMPO_MAX,
            agent: AgentHelp {
                allows: LINK_ALLOWS.to_owned(),
                asks: LINK_ASKS.to_owned(),
                failed: LINK_FAILED.to_owned(),
            },
            offer_words: self.offer_words.clone(),
            loop_words: LoopWords {
                elsewhere: self.loops.elsewhere().to_owned(),
                replaces: self.loops.replaces().to_owned(),
                replaced: self.loops.replaced().to_owned(),
            },
            sample_words: self.sample_words.clone(),
            roles: ROLES
                .iter()
                .map(|role| {
                    let words = self.tracks.words(*role);
                    RoleView { role: *role, name: words.name.clone(), about: words.about.clone() }
                })
                .collect(),
            chord_words: self.chord_words.clone(),
            screen_words: self.screen_words.clone(),
        }
    }

    fn drum_loops(&self) -> Vec<LoopGroup> {
        let mut groups: Vec<LoopGroup> = Vec::new();
        for template in &self.templates {
            let view = LoopView {
                template: template.id.clone(),
                name: template.name.clone(),
                kind: self.loops.kind(template.kind).to_owned(),
                why: template.why.clone(),
                meter: template.meter.clone(),
                meter_words: (template.meter != Meter::four_four())
                    .then(|| self.loops.meter(&template.meter).to_owned()),
                steps: template.steps,
                lanes: template
                    .lanes
                    .iter()
                    .map(|lane| {
                        lane.hits
                            .iter()
                            .map(|hit| LoopStep { step: hit.step, velocity: hit.velocity })
                            .collect()
                    })
                    .collect(),
            };
            match groups.iter_mut().find(|group| group.genre == template.genre) {
                Some(group) => group.loops.push(view),
                None => groups.push(LoopGroup { genre: template.genre.clone(), loops: vec![view] }),
            }
        }
        groups
    }

    fn module_view(&self, module: &'static Descriptor) -> ModuleView {
        let mut pages = page_views(module, PageOwner::Module);
        pages.extend(shell_pages(module));
        ModuleView {
            id: module.id.to_owned(),
            name: module.name.to_owned(),
            kind: match module.kind {
                Kind::Source => ModuleKind::Source,
                Kind::Effect => ModuleKind::Effect,
            },
            teaches: module.teaches.to_owned(),
            help: self.help.get(module.id).and_then(|help| help.get(MODULE_HELP)).cloned(),
            one_shot: module.flags.contains(Flags::ONE_SHOT),
            sidechain: module.flags.contains(Flags::SIDECHAIN),
            cost: match module.cost {
                Cost::Light => ModuleCost::Light,
                Cost::Medium => ModuleCost::Medium,
                Cost::Heavy => ModuleCost::Heavy,
            },
            pages,
            params: module
                .params
                .iter()
                .map(|param| ParamView {
                    param: param.id.into(),
                    name: param.name.to_owned(),
                    unit: match param.unit {
                        Unit::None => ParamUnit::None,
                        Unit::Percent => ParamUnit::Percent,
                        Unit::Hertz => ParamUnit::Hertz,
                        Unit::Seconds => ParamUnit::Seconds,
                        Unit::Decibels => ParamUnit::Decibels,
                        Unit::Semitones => ParamUnit::Semitones,
                    },
                    min: param.range.min,
                    max: param.range.max,
                    curve: match param.curve {
                        Curve::Linear => ParamCurve::Linear,
                        Curve::Exponential => ParamCurve::Exponential,
                    },
                    default: param.default,
                    steps: param.steps,
                    labels: param.labels.iter().map(|label| (*label).to_owned()).collect(),
                    main: param.main,
                    visual: match param.visual {
                        Visual::Envelope => ParamVisual::Envelope,
                        Visual::Response => ParamVisual::Response,
                        Visual::Waveform => ParamVisual::Waveform,
                        Visual::Modulation => ParamVisual::Modulation,
                        Visual::Level => ParamVisual::Level,
                    },
                    help: self.help_text(module.id, param.help),
                })
                .collect(),
        }
    }
}

fn same_slots(one: &Slots, other: &Slots) -> bool {
    one.iter().zip(other).all(|pair| match pair {
        (None, None) => true,
        (Some(one), Some(other)) => {
            (one.kind, one.target) == (other.kind, other.target)
                && same_values(modulation::descriptor(one.kind), &one.params, &other.params)
        }
        _ => false,
    })
}

fn same_values(descriptor: &'static Descriptor, one: &Params, other: &Params) -> bool {
    values(descriptor, one).eq(values(descriptor, other))
}

const CONTROLS_PER_PAGE: usize = 4;

struct Stage {
    name: &'static str,
    params: Vec<ParamId>,
}

fn stages(module: &Descriptor, owner: PageOwner) -> Vec<Stage> {
    let on_first_page = |param: &Param| owner == PageOwner::Module && param.main;
    module
        .pages
        .iter()
        .enumerate()
        .map(|(index, page)| Stage {
            name: page.name,
            params: module
                .params
                .iter()
                .filter(|param| usize::from(param.page) == index && !on_first_page(param))
                .map(|param| param.id.into())
                .collect(),
        })
        .collect()
}

fn pages_of_four(stages: Vec<Stage>, owner: PageOwner) -> Vec<PageView> {
    stages
        .into_iter()
        .flat_map(|stage| {
            let count = stage.params.len();
            let parts = count.div_ceil(CONTROLS_PER_PAGE);
            (0..parts).map(move |part| {
                let from = (part * count).div_ceil(parts);
                let to = ((part + 1) * count).div_ceil(parts);
                PageView {
                    name: stage.name.to_owned(),
                    owner,
                    params: stage.params.get(from..to).unwrap_or_default().to_vec(),
                    part: u8::try_from(part).unwrap_or(u8::MAX),
                    parts: u8::try_from(parts).unwrap_or(u8::MAX),
                }
            })
        })
        .collect()
}

fn page_views(module: &'static Descriptor, owner: PageOwner) -> Vec<PageView> {
    pages_of_four(stages(module, owner), owner)
}

pub(crate) fn has_page(id: &str, name: &str, part: u8) -> bool {
    module(id).is_some_and(|found| {
        let mut pages = page_views(found, PageOwner::Module);
        pages.extend(shell_pages(found));
        pages.iter().any(|page| page.name == name && page.part == part)
    })
}

fn shell_pages(module: &Descriptor) -> Vec<PageView> {
    if module.kind != Kind::Source {
        return Vec::new();
    }
    let shapes_its_own_loudness = module.flags.contains(Flags::SELF_ENVELOPED);
    let mut shell = stages(&SHELL, PageOwner::Shell);
    shell.retain(|stage| !(shapes_its_own_loudness && stage.params.contains(&ATTACK.into())));
    pages_of_four(shell, PageOwner::Shell)
}

fn parse<T: DeserializeOwned>(text: &str) -> Result<T, Problem> {
    serde_json::from_str(text).map_err(|error| error.to_string().into())
}

fn resolve(descriptor: &Descriptor, values: &BTreeMap<String, f32>) -> Result<Params, Problem> {
    values
        .iter()
        .map(|(key, value)| {
            let mut named = descriptor.params.iter().filter(|param| param.help == key);
            match (named.next(), named.next()) {
                (Some(param), None) if (0.0..=1.0).contains(value) => Ok((param.id.into(), *value)),
                (Some(_), None) => Err(format!("{key} out of range").into()),
                (Some(_), Some(_)) => Err(format!("{key} names several parameters").into()),
                (None, _) => Err(format!("{} has no parameter {key}", descriptor.id).into()),
            }
        })
        .collect()
}

fn module_ref(id: &str, kind: Kind, values: &BTreeMap<String, f32>) -> Result<ModuleRef, Problem> {
    let descriptor = module(id)
        .filter(|module| module.kind == kind)
        .ok_or_else(|| format!("no {kind:?} module {id}"))?;
    Ok(ModuleRef {
        module: id.to_owned(),
        version: descriptor.version,
        params: resolve(descriptor, values)?,
    })
}

fn preset(id: &str, text: &str) -> Result<Preset, Problem> {
    let file: PresetFile = parse(text)?;
    let kind = module(&file.module).map_or(Kind::Source, |module| module.kind);
    let source = module_ref(&file.module, kind, &file.source)?;
    if source.version != file.version {
        return Err(format!("written for version {} of {}", file.version, file.module).into());
    }
    let shell = match kind {
        Kind::Source => Some(resolve(&SHELL, &file.shell)?),
        Kind::Effect if file.shell.is_empty() => None,
        Kind::Effect => return Err("an effect has no shell".into()),
    };
    match (kind, file.purpose) {
        (Kind::Source, None) => return Err("an engine preset says what it is for".into()),
        (Kind::Effect, Some(_)) => return Err("an effect preset has no purpose".into()),
        _ => {}
    }
    if !(0.0..=1.0).contains(&file.wet) || (kind == Kind::Source && file.wet < 1.0) {
        return Err("wet is a share, and only an effect has one".into());
    }
    let slots = match (kind, &file.slots) {
        (Kind::Source, Some(files)) => slots(module(&file.module), files)?,
        (Kind::Source, None) => modulation::defaults(module(&file.module)),
        (Kind::Effect, None) => modulation::OPEN_SOCKETS,
        (Kind::Effect, Some(_)) => return Err("an effect has no modulation slots".into()),
    };
    Ok(Preset {
        id: PresetId(id.to_owned()),
        name: file.name,
        role: file.purpose.and_then(Purpose::drum_role),
        purpose: file.purpose,
        about: file.about,
        module: source,
        wet: file.wet,
        shell,
        slots,
    })
}

fn slots(source: Option<&'static Descriptor>, files: &[SlotFile]) -> Result<Slots, Problem> {
    if files.len() > limits::MOD_SLOTS {
        return Err("too many modulation slots".into());
    }
    let kinds: Vec<ModKind> = files.iter().map(|file| file.kind).collect();
    let param = |descriptor: Option<&'static Descriptor>, key: &str| {
        let found = descriptor.and_then(|descriptor| {
            descriptor.params.iter().find(|param| param.help == key && param.steps.is_none())
        });
        found
            .map(|param| ParamId::from(param.id))
            .ok_or_else(|| format!("nothing to move at {key}"))
    };
    let mut slots = modulation::OPEN_SOCKETS;
    for ((index, file), slot) in files.iter().enumerate().zip(&mut slots) {
        let target = match &file.target {
            TargetFile::Source(key) => ModTarget::Source { param: param(source, key)? },
            TargetFile::Shell(key) => ModTarget::Shell { param: param(Some(&SHELL), key)? },
            TargetFile::Slot(aimed, key) => {
                let kind = kinds.get(usize::from(*aimed)).filter(|_| usize::from(*aimed) != index);
                let descriptor = kind.map(|kind| modulation::descriptor(*kind));
                ModTarget::Slot { slot: *aimed, param: param(descriptor, key)? }
            }
        };
        let params = resolve(modulation::descriptor(file.kind), &file.params)?;
        *slot = Some(ModSlot { kind: file.kind, target, params });
    }
    Ok(slots)
}

fn normalise(descriptor: &Descriptor, param: u16, real: f32) -> Result<f32, Problem> {
    let param = descriptor
        .params
        .iter()
        .find(|candidate| candidate.id.0 == param)
        .ok_or_else(|| format!("{} has no parameter {param}", descriptor.id))?;
    let value = (real - param.range.min) / (param.range.max - param.range.min);
    if (0.0..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err(format!("{real} out of range for {}", param.name).into())
    }
}

fn eq(bands: &[BandFile]) -> Result<Eq, Problem> {
    let mut params = Params::new();
    for file in bands {
        if file.band >= EQ_BANDS {
            return Err(format!("no EQ band {}", file.band).into());
        }
        let first = u16::try_from(file.band * EQ_BAND_PARAMS).map_err(|e| e.to_string())?;
        let gain = file.gain_db.map(|gain| normalise(&EQ, first + 1, gain)).transpose()?;
        for (offset, value) in [file.frequency, gain, file.width].into_iter().enumerate() {
            if let (Some(value), Ok(offset)) = (value, u16::try_from(offset)) {
                params.insert(ParamId(first + offset), value);
            }
        }
    }
    Ok(Eq { params })
}

fn set_kind(project: &mut Project, index: usize, kind: TrackKind) {
    if let Some(track) = project.tracks.get_mut(index) {
        track.kind = kind;
    }
}

pub(crate) fn default_level() -> f32 {
    MIX.params.iter().find(|param| param.id == MIX_LEVEL).map_or(0.0, |param| param.default)
}

fn empty_pattern() -> Pattern {
    Pattern {
        name: "A".to_owned(),
        meter: Meter::four_four(),
        bars: 1,
        swing: Swing::straight(),
        key: None,
        chords: Vec::new(),
        clips: [None; limits::TRACKS],
    }
}

fn empty_project() -> Project {
    Project {
        meta: Meta { name: String::new() },
        tempo_cbpm: 12_000,
        key: Key { tonic: lp_model::PitchClass::C, scale: ScaleId::Major },
        seed: 0,
        tracks: std::array::from_fn(|_| Track::empty(default_level())),
        instruments: Vec::new(),
        clips: Vec::new(),
        patterns: vec![Arc::new(empty_pattern())],
        song: vec![SongRow {
            pattern: PatternId(0),
            repeats: 1,
            muted_tracks: 0,
            transpose: 0,
            fill: false,
        }],
        buses: std::array::from_fn(|_| Bus::default()),
        master: Master::default(),
        samples: lp_model::Samples::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_content_file_loads_and_every_parameter_key_resolves() {
        let content = Content::load();
        let problems: Vec<String> = content.errors().iter().map(ToString::to_string).collect();
        assert!(problems.is_empty(), "{problems:#?}");
        assert!(!PATTERNS.is_empty() && !PRESETS.is_empty());
    }

    #[test]
    fn a_new_song_has_a_kit_ready_to_play_and_a_mix_to_play_it_through() {
        let content = Content::load();
        let song = content.new_song();
        assert_eq!(validate(&song), Ok(()));
        let used: Vec<&Track> =
            song.tracks.iter().filter(|track| track.kind != TrackKind::Empty).collect();
        let [kit] = used.as_slice() else { panic!("one track, not {}", used.len()) };
        let TrackKind::Kit { rows } = &kit.kind else { panic!("a kit") };
        assert!(rows.len() >= 4);
        let synthesised = |row: &KitRow| {
            song.instrument(row.instrument).is_some_and(|sound| sound.source.module == "lp.drum")
        };
        assert!(rows.iter().all(synthesised));
        assert!(song.buses.iter().all(|bus| !bus.inserts.is_empty()), "both sends have an effect");
        assert!(song.clips.is_empty() && song.patterns[0].chords.is_empty());
    }

    #[test]
    fn a_new_song_is_made_of_factory_presets_at_the_versions_this_build_plays() {
        let content = Content::load();
        let song = content.new_song();
        for instrument in &song.instruments {
            assert!(content.preset_of(instrument).is_some(), "{}", instrument.name);
        }
        let buses = song.buses.iter().flat_map(|bus| &bus.inserts);
        let effects: Vec<&Fx> = buses.chain(&song.master.inserts).collect();
        for fx in &effects {
            assert!(content.preset_of_effect(fx).is_some(), "{}", fx.module.module);
        }
        let on_buses: Vec<&str> = song
            .buses
            .iter()
            .flat_map(|bus| &bus.inserts)
            .map(|fx| fx.module.module.as_str())
            .collect();
        assert_eq!(on_buses, ["lp.reverb", "lp.delay"]);
        let sources = song.instruments.iter().map(|instrument| &instrument.source);
        for used in sources.chain(effects.iter().map(|fx| &fx.module)) {
            let current = module(&used.module).map(|descriptor| descriptor.version);
            assert_eq!(Some(used.version), current, "{}", used.module);
        }
    }

    #[test]
    fn every_help_text_belongs_to_a_control() {
        let content = Content::load();
        let commands = steps::COMMAND_KINDS.map(steps::descriptor);
        let built_in = [&SHELL, &MIX, &EQ, &LFO, &ENVELOPE, &STEP].into_iter().chain(commands);
        let descriptors: Vec<&Descriptor> = modules().iter().copied().chain(built_in).collect();
        for (owner, entries) in &content.help {
            let keys: Vec<&str> = match descriptors.iter().find(|known| known.id == owner) {
                Some(descriptor) if modules().contains(descriptor) => {
                    descriptor.params.iter().map(|param| param.help).chain([MODULE_HELP]).collect()
                }
                Some(descriptor) => descriptor.params.iter().map(|param| param.help).collect(),
                None if owner == SLOT => vec!["wet", "bypass", "sidechain"],
                None => panic!("help for {owner}, which is not a module"),
            };
            for key in entries.keys() {
                assert!(keys.contains(&key.as_str()), "{owner} has help for {key}, which it lacks");
            }
        }
    }

    const RAIL_CHARACTERS: usize = 380;

    #[test]
    fn every_engine_and_effect_says_what_it_is_in_the_catalog() {
        let catalog = Content::load().catalog();
        assert_eq!(catalog.modules.len(), modules().len());
        for module in &catalog.modules {
            let help = module.help.as_ref().unwrap_or_else(|| panic!("{} has no help", module.id));
            for text in [&help.what, &help.listen, &help.when] {
                assert!(!text.trim().is_empty(), "{} has incomplete help", module.id);
            }
        }
        for built_in in [&catalog.shell, &catalog.mix, &catalog.eq, &catalog.lfo, &catalog.envelope]
        {
            assert_eq!(built_in.help, None, "{}", built_in.id);
        }
    }

    #[test]
    fn every_text_the_rail_shows_fits_its_three_lines() {
        let catalog = Content::load().catalog();
        let built_in = [&catalog.shell, &catalog.mix, &catalog.eq, &catalog.lfo, &catalog.envelope];
        let mut texts: Vec<(String, &HelpText)> = Vec::new();
        for module in catalog.modules.iter().chain(built_in) {
            if let Some(help) = &module.help {
                texts.push((module.id.clone(), help));
            }
            for param in &module.params {
                texts.push((format!("{} {}", module.id, param.name), &param.help));
            }
        }
        for (owner, help) in texts {
            let shown = help.what.chars().count() + 1 + help.listen.chars().count();
            assert!(shown <= RAIL_CHARACTERS, "{owner}: {shown} characters in the rail");
        }
    }

    #[test]
    fn the_controls_of_an_effect_slot_have_help() {
        let help = Content::load().catalog().slot_help;
        for text in [help.wet, help.bypass, help.sidechain] {
            assert!(![text.what, text.listen, text.when].iter().any(String::is_empty));
        }
    }

    #[test]
    fn the_most_an_effect_in_the_path_can_say_about_itself_fits_the_rail() {
        let catalog = Content::load().catalog();
        let words = &catalog.screen_words.effects;
        let effects: Vec<&ModuleView> =
            catalog.modules.iter().filter(|module| module.kind == ModuleKind::Effect).collect();
        let longest = |texts: &mut dyn Iterator<Item = &String>| {
            texts.max_by_key(|text| text.chars().count()).cloned().unwrap_or_default()
        };
        let name = longest(&mut effects.iter().map(|module| &module.name));
        let place = longest(&mut words.places.iter());
        let before =
            longest(&mut [&words.from_track, &words.from_bus, &words.from_master].into_iter());
        for module in &effects {
            let said = [
                words.named.replace("{name}", &module.name).replace("{teaches}", &module.teaches),
                words
                    .order
                    .replace("{place}", &place)
                    .replace("{before}", &before)
                    .replace("{after}", &name),
                words.quieter.replace("{db}", "60"),
                words.fully_wet.clone(),
                words.shared.replace("{name}", &module.name).replace("{count}", "16"),
            ]
            .join(" ");
            let shown = said.chars().count();
            assert!(!said.contains('{'), "a blank was left unfilled: {said}");
            assert!(shown <= RAIL_CHARACTERS, "{}: {shown} characters in the rail", module.id);
        }
        let load = words.load_about.replace("{percent}", "100");
        assert!(load.chars().count() + 1 + words.load_near.chars().count() <= RAIL_CHARACTERS);
    }

    #[test]
    fn every_module_says_what_it_costs_and_the_effects_are_not_all_alike() {
        let catalog = Content::load().catalog();
        for module in &catalog.modules {
            let declared = lp_engine::module(&module.id).expect("compiled in").cost;
            let shown = match module.cost {
                ModuleCost::Light => Cost::Light,
                ModuleCost::Medium => Cost::Medium,
                ModuleCost::Heavy => Cost::Heavy,
            };
            assert_eq!(shown, declared, "{}", module.id);
        }
        let costs = |cost| {
            catalog
                .modules
                .iter()
                .any(|module| module.kind == ModuleKind::Effect && module.cost == cost)
        };
        assert!(costs(ModuleCost::Light) && costs(ModuleCost::Medium) && costs(ModuleCost::Heavy));
        assert!(
            catalog.load_near < catalog.load_sheds_from,
            "the warning comes before the shedding"
        );
    }

    #[test]
    fn every_control_that_turns_says_how_to_turn_it() {
        let hints = Content::load().catalog().control_hints;
        assert!(hints.is_complete(), "{hints:?}");
    }

    #[test]
    fn every_module_has_a_preset_named_init() {
        let content = Content::load();
        for module in modules() {
            assert!(
                content
                    .presets
                    .iter()
                    .any(|preset| preset.name == "Init" && preset.module.module == module.id),
                "{}",
                module.id
            );
        }
    }

    #[test]
    fn a_preset_with_a_key_the_module_does_not_have_is_refused() {
        let values = BTreeMap::from([("no_such_key".to_owned(), 0.5)]);
        assert!(resolve(&SHELL, &values).is_err());
        let values = BTreeMap::from([("cutoff".to_owned(), 1.5)]);
        assert!(resolve(&SHELL, &values).is_err());
        let values = BTreeMap::from([("eq_gain".to_owned(), 0.5)]);
        assert!(resolve(&EQ, &values).is_err(), "several bands share this key");
    }

    #[test]
    fn every_engine_preset_says_what_it_is_for_and_no_effect_preset_does() {
        let catalog = Content::load().catalog();
        for preset in &catalog.presets {
            let engine = module(&preset.module).is_some_and(|module| module.kind == Kind::Source);
            assert_eq!(preset.purpose.is_some(), engine, "{}", preset.preset.0);
        }
    }

    #[test]
    fn the_catalog_names_every_purpose_in_the_order_a_beginner_looks() {
        let purposes = Content::load().catalog().purposes;
        let order: Vec<Purpose> = purposes.iter().map(|view| view.purpose).collect();
        assert_eq!(order, Purpose::IN_ORDER_OF_LOOKING);
        assert!(purposes.iter().all(|view| !view.name.is_empty()));
    }

    #[test]
    fn an_engine_preset_without_a_purpose_or_an_effect_preset_with_one_is_refused() {
        let engine = |purpose: &str| {
            format!(r#"{{"name": "Init", "module": "lp.va", "version": 2{purpose}, "slots": []}}"#)
        };
        assert!(preset("va/a", &engine(r#", "purpose": "bass""#)).is_ok());
        assert!(preset("va/b", &engine("")).is_err());
        let effect = |purpose: &str| {
            format!(r#"{{"name": "Init", "module": "lp.delay", "version": 2{purpose}}}"#)
        };
        assert!(preset("delay/a", &effect("")).is_ok());
        assert!(preset("delay/b", &effect(r#", "purpose": "pad""#)).is_err());
    }

    #[test]
    fn a_drum_preset_plays_the_kit_role_its_purpose_names() {
        let content = Content::load();
        let role = |id: &str| content.preset(&PresetId(id.to_owned())).and_then(|known| known.role);
        assert_eq!(role("drum/punchy-kick"), Some(Role::Kick));
        assert_eq!(role("drum/closed-hat"), Some(Role::ClosedHat));
        assert_eq!(role("drum/shaker"), Some(Role::Percussion));
        assert_eq!(role("va/init"), None);
    }

    #[test]
    fn mix_levels_are_authored_in_decibels() {
        let unity = normalise(&MIX, MIX_LEVEL.0, 0.0).expect("in range");
        assert!((unity - default_level()).abs() < 1.0e-6);
        assert!(normalise(&MIX, MIX_LEVEL.0, 7.0).is_err());
    }
}
