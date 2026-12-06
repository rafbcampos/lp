// Generated from the Rust core by `lp-cli generate`. Do not edit.

export type Action = { "type": "start" } | { "type": "engine_ready" } | { "type": "save" } | { "type": "tick", now_ms: number, } | { "type": "new_song" } | { "type": "open_song", song: SongId, } | { "type": "close_song" } | { "type": "delete_song", song: SongId, } | { "type": "rename_song", song: SongId, name: string, } | { "type": "preview_song", song: SongId, } | { "type": "stop_preview" } | { "type": "export_song", song: SongId, } | { "type": "import_song" } | { "type": "play" } | { "type": "stop" } | { "type": "set_tempo", cbpm: number, gesture_id?: GestureId, } | { "type": "tap_tempo", at_ms: number, } | { "type": "set_scale_lock", on: boolean, } | { "type": "shift_octave", by: number, } | { "type": "shift_pad_bank", by: number, } | { "type": "set_key", key: Key, } | { "type": "set_param", address: ParamAddress, value: number, gesture_id?: GestureId, } | { "type": "put_step", track: TrackId, row: RowId, step: number, velocity?: number, gesture_id?: GestureId, } | { "type": "clear_step", track: TrackId, row: RowId, step: number, gesture_id?: GestureId, } | { "type": "put_note", track: TrackId, step: number, pitch: number, velocity?: number, gesture_id?: GestureId, } | { "type": "remove_note", track: TrackId, step: number, pitch: number, gesture_id?: GestureId, } | { "type": "set_step_velocity", track: TrackId, row: RowId, step: number, pitch: number | null, velocity: number, gesture_id?: GestureId, } | { "type": "resize_note", track: TrackId, row: RowId, step: number, pitch: number | null, length_steps: number, gesture_id?: GestureId, } | { "type": "write_lock", track: TrackId, row: RowId, step: number, target: ParamTarget, param: ParamId, value: number, mode: LockMode, gesture_id?: GestureId, } | { "type": "clear_lock", track: TrackId, row: RowId, step: number, target: ParamTarget, param: ParamId, } | { "type": "set_engine", instrument: InstrumentId, module: string, } | { "type": "apply_preset", instrument: InstrumentId, preset: PresetId, } | { "type": "add_track", role: TrackRole, } | { "type": "remove_track", track: TrackId, } | { "type": "set_track_mute", track: TrackId, mute: boolean, } | { "type": "set_track_solo", track: TrackId, solo: boolean, } | { "type": "select_pattern", pattern: PatternId, } | { "type": "new_pattern", meter: Meter, bars: number, } | { "type": "duplicate_pattern", pattern: PatternId, } | { "type": "make_unique", pattern: PatternId, track: TrackId, } | { "type": "set_swing", pattern: PatternId, percent: number, gesture_id?: GestureId, } | { "type": "apply_pattern_template", template: TemplateId, track: TrackId, } | { "type": "put_chord", step: number, root: PitchClass, quality: ChordQuality, bass: PitchClass | null, } | { "type": "remove_chord", step: number, } | { "type": "move_chord", step: number, to: number, } | { "type": "set_chord_part", track: TrackId, part: ChordPart, } | { "type": "write_chord_notes", track: TrackId, chords: ChordNotes, } | { "type": "add_song_row", pattern: PatternId, at: number, } | { "type": "duplicate_song_row", row: number, } | { "type": "remove_song_row", row: number, } | { "type": "shift_song_repeats", row: number, by: number, } | { "type": "toggle_song_mute", row: number, track: TrackId, } | { "type": "select_song_row", row: number | null, } | { "type": "play_song", row: number, } | { "type": "audition", action: Action, } | { "type": "stop_audition" } | { "type": "midi_controller", controller: number, value: number, at_ms: number, } | { "type": "set_record_arm", armed: boolean, } | { "type": "set_quantise", amount: number, } | { "type": "set_output_latency", frames: number, } | { "type": "focus_track", track: TrackId, } | { "type": "focus_insert", insert: InsertAt | null, } | { "type": "set_theme", theme: Theme, } | { "type": "cancel_gesture", gesture_id: GestureId, } | { "type": "undo" } | { "type": "redo" } | { "type": "add_insert", chain: ChainAddress, module: string, } | { "type": "remove_insert", chain: ChainAddress, slot: number, } | { "type": "move_insert", chain: ChainAddress, from: number, to: number, } | { "type": "set_insert_bypass", chain: ChainAddress, slot: number, bypass: boolean, } | { "type": "set_insert_wet", chain: ChainAddress, slot: number, wet: number, gesture_id?: GestureId, } | { "type": "set_insert_sidechain", chain: ChainAddress, slot: number, source: TrackId | null, } | { "type": "apply_insert_preset", chain: ChainAddress, slot: number, preset: PresetId, } | { "type": "export_audio", song: SongId, } | { "type": "cancel_export" } | { "type": "set_mod_slot", instrument: InstrumentId, slot: number, kind: ModKind | null, } | { "type": "set_mod_target", instrument: InstrumentId, slot: number, target: ModTarget, } | { "type": "set_fill", held: boolean, } | { "type": "set_step_param", track: TrackId, row: RowId, step: number, to?: number, param: ParamId, value: number, gesture_id?: GestureId, } | { "type": "set_step_condition", track: TrackId, row: RowId, step: number, to?: number, condition: Condition, } | { "type": "set_step_instrument", track: TrackId, step: number, to?: number, instrument: InstrumentId | null, } | { "type": "set_step_command", track: TrackId, row: RowId, step: number, to?: number, kind: CommandKind, param: ParamId, value: number, gesture_id?: GestureId, } | { "type": "clear_step_command", track: TrackId, row: RowId, step: number, to?: number, kind: CommandKind, } | { "type": "write_locks", track: TrackId, row: RowId, step: number, to: number, target: ParamTarget, param: ParamId, from_value?: number, to_value: number, mode: LockMode, gesture_id?: GestureId, } | { "type": "clear_locks", track: TrackId, row: RowId, step: number, to: number, target: ParamTarget, param: ParamId, } | { "type": "shape_lock", track: TrackId, row: RowId, step: number, target: ParamTarget, param: ParamId, ramp: boolean, random: number, gesture_id?: GestureId, } | { "type": "by_agent", turn: TurnId, action: Action, } | { "type": "approve", request: RequestId, } | { "type": "decline", request: RequestId, } | { "type": "agent_gone" } | { "type": "show", view: View, } | { "type": "more_offers", place: OfferPlace, } | { "type": "take_offer", place: OfferPlace, offer: OfferId, } | { "type": "import_sample", instrument: InstrumentId, } | { "type": "use_sample", instrument: InstrumentId, sample: SampleId, } | { "type": "set_sample_mode", instrument: InstrumentId, mode: SampleMode, } | { "type": "slice_sample", instrument: InstrumentId, by: SliceBy, gesture_id?: GestureId, } | { "type": "move_slice", instrument: InstrumentId, slice: number, frame: number, snap: boolean, gesture_id?: GestureId, } | { "type": "add_slice", instrument: InstrumentId, frame: number, snap: boolean, } | { "type": "remove_slice", instrument: InstrumentId, slice: number, } | { "type": "reverse_slice", instrument: InstrumentId, slice: number, reversed: boolean, } | { "type": "slice_to_pattern", track: TrackId, } | { "type": "remove_sample", sample: SampleId, } | { "type": "start_resampling", source: ResampleSource, } | { "type": "stop_resampling" } | { "type": "add_kit", kit: string, } | { "type": "forget_sample", hash: string, } | { "type": "toggle_chord_tone", step: number, pitch: PitchClass, } | { "type": "set_chord_bass", step: number, bass: PitchClass | null, } | { "type": "use_kit", track: TrackId, kit: string, } | { "type": "set_chord_quality", step: number, quality: ChordQuality, } | { "type": "remove_kit_row", track: TrackId, row: RowId, };

export type ActionContract = { kind: ActionKind, contract: Contract, agent: Policy, description: string, };

export type ActionKind = "start" | "engine_ready" | "save" | "tick" | "new_song" | "open_song" | "close_song" | "delete_song" | "rename_song" | "preview_song" | "stop_preview" | "export_song" | "import_song" | "play" | "stop" | "set_tempo" | "tap_tempo" | "set_scale_lock" | "shift_octave" | "shift_pad_bank" | "set_key" | "set_param" | "put_step" | "clear_step" | "put_note" | "remove_note" | "set_step_velocity" | "resize_note" | "write_lock" | "clear_lock" | "set_engine" | "apply_preset" | "add_track" | "remove_track" | "set_track_mute" | "set_track_solo" | "select_pattern" | "new_pattern" | "duplicate_pattern" | "make_unique" | "set_swing" | "apply_pattern_template" | "put_chord" | "remove_chord" | "move_chord" | "set_chord_part" | "write_chord_notes" | "add_song_row" | "duplicate_song_row" | "remove_song_row" | "shift_song_repeats" | "toggle_song_mute" | "select_song_row" | "play_song" | "audition" | "stop_audition" | "midi_controller" | "set_record_arm" | "set_quantise" | "set_output_latency" | "focus_track" | "focus_insert" | "set_theme" | "cancel_gesture" | "undo" | "redo" | "add_insert" | "remove_insert" | "move_insert" | "set_insert_bypass" | "set_insert_wet" | "set_insert_sidechain" | "apply_insert_preset" | "export_audio" | "cancel_export" | "set_mod_slot" | "set_mod_target" | "set_fill" | "set_step_param" | "set_step_condition" | "set_step_instrument" | "set_step_command" | "clear_step_command" | "write_locks" | "clear_locks" | "shape_lock" | "by_agent" | "approve" | "decline" | "agent_gone" | "show" | "more_offers" | "take_offer" | "import_sample" | "use_sample" | "set_sample_mode" | "slice_sample" | "move_slice" | "add_slice" | "remove_slice" | "reverse_slice" | "slice_to_pattern" | "remove_sample" | "start_resampling" | "stop_resampling" | "add_kit" | "forget_sample" | "toggle_chord_tone" | "set_chord_bass" | "use_kit" | "set_chord_quality" | "remove_kit_row";

export type AgentHelp = { allows: string, asks: string, failed: string, };

export type Answer = "approved" | "declined" | "dropped";

export type AppMessage = { "type": "acted", call: CallId, turn: TurnId, events: Array<Event>, } | { "type": "state", call: CallId, events: Array<Event>, } | { "type": "news", events: Array<Event>, } | { "type": "unreadable" };

export type Approval = { "type": "idle" } | { "type": "pending", request: RequestId, turn: TurnId, action: Action, description: string, subject: string | null, } | { "type": "answered", request: RequestId, turn: TurnId, answer: Answer, };

export type BankSample = { hash: string, name: string, frames: number, channels: number, bytes: number, songs: Array<BankUse>, open: SampleId | null, instruments: number, };

export type BankUse = { song: SongId, name: string, };

export type BankWords = { title: string, held: string, held_unknown: string, song: string, seconds: string, megabytes: string, in_songs: string, in_no_song: string, delete: string, remove: string, remove_confirm: string, forget_confirm: string, confirm: string, keep: string, kits: string, take_kit: string, use_kit: string, use_kit_note: string, hear_kit: string, kit: string, tap_kit: string, kit_in_use: string, };

export type BoardWords = { guide: string, write: string, write_all: string, split: string, remove: string, };

export type BridgeMessage = { "type": "act", call: CallId, actions: Array<Action>, } | { "type": "read_state", call: CallId, };

export type BridgeTexts = { instructions: string, pairing: string, tools: Array<ToolText>, };

export type Budget = { bank_bytes: number, bank_room: number | null, song_bytes: number, song_most_bytes: number, song_samples: number, song_most_samples: number, sample_most_frames: number, };

export type BusView = { bus: number, inserts: Array<FxView>, eq: Array<ParamValue>, };

export type CallId = number;

export type Catalog = { modules: Array<ModuleView>, shell: ModuleView, mix: ModuleView, eq: ModuleView, lfo: ModuleView, envelope: ModuleView, step: ModuleView, commands: Array<CommandOption>, conditions: Array<ConditionOption>, step_help: StepHelp, presets: Array<PresetView>, kits: Array<KitView>, purposes: Array<PurposeView>, drum_loops: Array<LoopGroup>, scales: Array<ScaleView>, meters: Array<Meter>, insert_slots: number, load_near: number, load_sheds_from: number, slot_help: SlotHelp, control_hints: ControlHints, tempo_min_cbpm: number, tempo_max_cbpm: number, agent: AgentHelp, offer_words: OfferWords, loop_words: LoopWords, sample_words: SampleWords, roles: Array<RoleView>, chord_words: ChordWords, screen_words: ScreenWords, };

export type ChainAddress = { "type": "track", track: TrackId, } | { "type": "bus", bus: number, } | { "type": "master" };

export type Chip = { name: string, detail: string, why: string, current: boolean, action: Action, };

export type ChordBass = { bass: PitchClass, note: string, name: string, word: string, current: boolean, };

export type ChordColour = "plain" | "seventh" | "ninth" | "sus2" | "sus4" | "third_in_bass" | "fifth_in_bass";

export type ChordColourWords = { seventh: ChordWord, ninth: ChordWord, sus2: ChordWord, sus4: ChordWord, third_in_bass: ChordWord, fifth_in_bass: ChordWord, };

export type ChordFunction = "home" | "away" | "tense";

export type ChordFunctionWords = { home: ChordWord, away: ChordWord, tense: ChordWord, };

export type ChordKind = { quality: ChordQuality, name: string, word: string, about: string, current: boolean, };

export type ChordLaneWords = { open: string, numeral: string, };

export type ChordNotes = { "type": "one", step: number, } | { "type": "all" } | { "type": "offer", offer: OfferId, };

export type ChordOpening = { step: number, start_tick: number, end_tick: number, alternatives: Array<Chip>, };

export type ChordPart = { rhythm: ChordRhythm, spread: ChordSpread, low: number, high: number, };

export type ChordPartWords = { tab: string, register: ChordWord, spread: ChordWord, close: string, open: string, lower: string, higher: string, };

export type ChordQuality = "major" | "minor" | "diminished" | "augmented" | "sus2" | "sus4" | "major7" | "minor7" | "dominant7" | "half_diminished7" | "diminished7" | "major9" | "minor9" | "dominant9";

export type ChordRhythm = "held";

export type ChordSpread = "close" | "open";

export type ChordView = { step: number, steps: number, start_tick: number, end_tick: number, name: string, root: PitchClass, quality: ChordQuality, bass: PitchClass | null, numeral: string, tones: Array<PitchClass>, guide: Array<GuideRow>, motion: TermView | null, cadence: TermView | null, out: Array<OutNote>, alternatives: Array<Chip>, shape: Array<ShapeTone>, inversions: Array<ChordBass>, said: string, pitches: Array<number>, kinds: Array<ChordKind>, };

export type ChordWord = { word: string, about: string, };

export type ChordWords = { guide: GuideWords, board: BoardWords, part: ChordPartWords, functions: ChordFunctionWords, borrowed: ChordWord, colours: ChordColourWords, lane: ChordLaneWords, shaper: ShaperWords, };

export type ClipId = number;

export type ClipView = { clip: ClipId, steps: Array<StepView>, };

export type CommandKind = "glide" | "bend" | "vibrato" | "retrig" | "arp";

export type CommandOption = { kind: CommandKind, module: ModuleView, };

export type CommandView = { kind: CommandKind, params: Array<ParamValue>, };

export type Condition = { "type": "always" } | { "type": "nth", play: number, of: number, } | { "type": "first" } | { "type": "not_first" } | { "type": "fill" } | { "type": "not_fill" };

export type ConditionOption = { condition: Condition, text: string, };

export type Contract = { reach: Reach, effect: Effect, reversal: Reversal, };

export type ControlHints = { turn: string, tempo: string, follow: string, bar: string, bars: string, pattern: string, };

export type CutWays = { whole: SampleMode, hits: SliceBy, equal: SliceBy, grid: SliceBy, part_counts: Array<number>, grid_steps: Array<GridStep>, };

export type Effect = "nothing_stored" | "song" | "library" | "leaves_app" | "settings";

export type EffectsWords = { named: string, places: Array<string>, order: string, from_track: string, from_bus: string, from_master: string, to_eq: string, reorder: string, bypassed: string, quieter: string, louder: string, silent: string, starved: string, fully_wet: string, hot: string, mark_silent: string, mark_hot: string, source: string, eq: string, fader: string, send: string, row_send: string, bus_out: string, master_in: string, limiter: string, light: string, medium: string, heavy: string, cost: string, shared: string, load: string, load_about: string, load_near: string, load_unmeasured: string, };

export type Event = { "type": "catalog" } & Catalog | { "type": "profile" } & Profile | { "type": "song_list" } & SongList | { "type": "song_opened", song: SongId, } | { "type": "song_closed" } | { "type": "project_meta" } & ProjectMeta | { "type": "pitches" } & Pitches | { "type": "play_surface" } & PlaySurface | { "type": "harmony" } & Harmony | { "type": "song" } & Song | { "type": "pattern_meta" } & PatternMeta | { "type": "clip" } & ClipView | { "type": "instrument" } & InstrumentView | { "type": "track_mix" } & TrackMix | { "type": "bus" } & BusView | { "type": "master" } & MasterView | { "type": "transport" } & Transport | { "type": "rejected" } & Rejected | { "type": "export", status: ExportStatus, } | { "type": "approval", approval: Approval, } | { "type": "show", view: View, } | { "type": "offers" } & Offers | { "type": "sample_meta" } & SampleList | { "type": "sample_bank" } & SampleBank;

export type ExportStatus = { "type": "idle" } | { "type": "rendering", song: SongId, percent: number, ringing: boolean, };

export type Fill = "released" | "held";

export type FxView = { module: string, available: boolean, bypass: boolean, wet: number, sidechain: TrackId | null, preset: PresetId | null, params: Array<ParamValue>, };

export type GestureId = number;

export type GridStep = { step: StepDiv, name: string, };

export type GuideLevel = "root" | "tone" | "scale" | "outside";

export type GuideMemberWords = { root: string, second: string, third: string, fourth: string, fifth: string, sixth: string, seventh: string, ninth: string, };

export type GuideRow = { class: PitchClass, level: GuideLevel, words: string, };

export type GuideWords = { root: string, member: string, bass: string, scale: string, members: GuideMemberWords, };

export type Harmony = { pattern: PatternId, chords: Array<ChordView>, openings: Array<ChordOpening>, notes: Array<NoteRoleView>, palette: Palette, };

export type HelpText = { what: string, listen: string, when: string, };

export type HereWords = { overview: string, kit_editor: string, pitch_editor: string, chords_track: string, chord_board: string, section: string, ideas: string, synth: string, sampler: string, effects: string, };

export type HitChange = "added" | "added_for_fills" | "removed";

export type InsertAt = { chain: ChainAddress, slot: number, };

export type InstrumentId = number;

export type InstrumentView = { instrument: InstrumentId, name: string, preset: PresetId | null, named_after: PresetId | null, module: string, available: boolean, source: Array<ParamValue>, shell: Array<ParamValue>, slots: Array<SlotView | null>, sample: SampleUseView | null, };

export type Key = { tonic: PitchClass, scale: ScaleId, };

export type KitRowView = { name: string, instrument: InstrumentId, pitch: number, mix: Array<ParamValue>, choke_group: number | null, };

export type KitSound = { name: string, purpose: Purpose, };

export type KitView = { kit: string, name: string, about: string, rows: Array<KitSound>, };

export type Limit = "songs" | "tracks" | "instruments" | "clips" | "patterns" | "song_rows" | "notes" | "locks" | "commands" | "inserts" | "file_size" | "samples" | "sample_memory" | "sample_length" | "slices";

export type Line = "bass" | "lead";

export type Lock = { target: ParamTarget, param: ParamId, value: number, mode: LockMode, ramp: boolean, random: number, };

export type LockMode = "absolute" | "relative";

export type LockView = { lock: Lock, shown: number, name: string, owner: string, module: string, };

export type LoopGroup = { genre: string, loops: Array<LoopView>, };

export type LoopMenuWords = { genres: string, all: string, };

export type LoopStep = { step: number, velocity: number, };

export type LoopView = { template: TemplateId, name: string, kind: string, why: string, meter: Meter, meter_words: string | null, steps: number, lanes: Array<Array<LoopStep>>, };

export type LoopWords = { elsewhere: string, replaces: string, replaced: string, };

export type MasterView = { inserts: Array<FxView>, eq: Array<ParamValue>, };

export type Meter = { numerator: number, denominator: number, grouping: Array<number>, };

export type MidiKey = { note: number, row: RowId, pitch: number, };

export type ModKind = "lfo" | "envelope";

export type ModTarget = { "type": "source", param: ParamId, } | { "type": "shell", param: ParamId, } | { "type": "slot", slot: number, param: ParamId, };

export type ModuleCost = "light" | "medium" | "heavy";

export type ModuleKind = "source" | "effect";

export type ModuleView = { id: string, name: string, kind: ModuleKind, teaches: string, help: HelpText | null, one_shot: boolean, sidechain: boolean, cost: ModuleCost, pages: Array<PageView>, params: Array<ParamView>, };

export type NoteRange = { low: number, high: number, };

export type NoteRoleView = { track: TrackId, step: number, pitch: number, kind: RoleKind, name: string, text: string, };

export type NoteView = { pitch: number, velocity: number, level: number, gate_ticks: number, gate_steps: number, offset_ticks: number, };

export type OfferChord = { step: number, name: string, pad: number | null, guide: Array<GuideRow>, };

export type OfferHit = { row: RowId, step: number, velocity: number, change: HitChange, };

export type OfferId = number;

export type OfferLane = { place: OfferPlace, offers: Array<OfferView>, crowded: boolean, };

export type OfferNote = { step: number, pitch: number, velocity: number, gate_ticks: number, };

export type OfferPlace = { "type": "chords" } | { "type": "scale" } | { "type": "bass", track: TrackId, } | { "type": "melody", track: TrackId, } | { "type": "drums", track: TrackId, };

export type OfferView = { offer: OfferId, technique: string, plain: string, spice: Spice, reason: string, summary: string, writes: OfferWrites, action: Action, };

export type OfferWords = { spice: SpiceWords, open: PlaceWords, titles: PlaceWords, waiting: PlaceWords, more: string, keep: string, taken: string, fills: string, crowded: string, };

export type OfferWrites = { "type": "chords", chords: Array<OfferChord>, bars: number, } | { "type": "notes", track: TrackId, notes: Array<OfferNote>, } | { "type": "key", key: Key, name: string, } | { "type": "hits", track: TrackId, hits: Array<OfferHit>, };

export type Offers = { pattern: PatternId, lanes: Array<OfferLane>, };

export type OutNote = { track: TrackId, step: number, pitch: number, };

export type PadBank = { number: number, banks: number, first: number, last: number, can_back: boolean, can_forward: boolean, };

export type PadView = { row: RowId, slice: number | null, pitch: number, velocity: number, name: string, in_scale: boolean, tonic: boolean, };

export type PageOwner = "module" | "shell";

export type PageView = { name: string, owner: PageOwner, params: Array<ParamId>, part: number, parts: number, };

export type Palette = { track: TrackId | null, pads: Array<PalettePad>, };

export type PaletteChord = { name: string, colour: ChordColour, root: PitchClass, quality: ChordQuality, bass: PitchClass | null, numeral: string, pitches: Array<number>, };

export type PalettePad = { chord: PaletteChord, function: ChordFunction, borrowed: boolean, colours: Array<PaletteChord>, };

export type ParamAddress = { "type": "instrument_source", instrument: InstrumentId, param: ParamId, } | { "type": "instrument_shell", instrument: InstrumentId, param: ParamId, } | { "type": "track_mix", track: TrackId, param: ParamId, } | { "type": "track_eq", track: TrackId, param: ParamId, } | { "type": "track_insert", track: TrackId, slot: number, param: ParamId, } | { "type": "kit_row_mix", track: TrackId, row: RowId, param: ParamId, } | { "type": "bus_eq", bus: number, param: ParamId, } | { "type": "bus_insert", bus: number, slot: number, param: ParamId, } | { "type": "master_eq", param: ParamId, } | { "type": "master_insert", slot: number, param: ParamId, } | { "type": "instrument_slot", instrument: InstrumentId, slot: number, param: ParamId, };

export type ParamCurve = "linear" | "exponential";

export type ParamId = number;

export type ParamTarget = { "type": "source" } | { "type": "shell" } | { "type": "mod_slot", slot: number, } | { "type": "insert", slot: number, } | { "type": "track_mix" } | { "type": "track_eq" } | { "type": "bus_insert", bus: number, slot: number, } | { "type": "master_insert", slot: number, };

export type ParamUnit = "none" | "percent" | "hertz" | "seconds" | "decibels" | "semitones";

export type ParamValue = { param: ParamId, value: number, };

export type ParamView = { param: ParamId, name: string, unit: ParamUnit, min: number, max: number, curve: ParamCurve, default: number, steps: number | null, labels: Array<string>, main: boolean, visual: ParamVisual, help: HelpText, };

export type ParamVisual = "envelope" | "response" | "waveform" | "modulation" | "level";

export type PatternId = number;

export type PatternMeta = { pattern: PatternId, name: string, meter: Meter, bars: number, bar_ticks: number, length_ticks: number, swing: Swing, swing_max_ticks: number, swing_percent: number, grids: Array<TrackGrid>, };

export type PitchClass = "c" | "cs" | "d" | "ds" | "e" | "f" | "fs" | "g" | "gs" | "a" | "as" | "b";

export type PitchClassView = { class: PitchClass, name: string, };

export type PitchView = { name: string, class: PitchClass, in_scale: boolean, tonic: boolean, offered: boolean, };

export type PitchWindowWords = { higher: string, lower: string, higher_about: string, lower_about: string, notes_above: string, notes_below: string, range: string, range_about: string, shown: string, };

export type Pitches = { pitches: Array<PitchView>, classes: Array<PitchClassView>, };

export type PlaceWords = { chords: string, scale: string, bass: string, melody: string, drums: string, };

export type PlaySurface = { track: TrackId | null, kind: SurfaceKind, bank: PadBank | null, pads: Array<PadView>, velocity: number, scale_lock: boolean, octave: number, can_shift_down: boolean, can_shift_up: boolean, midi: Array<MidiKey>, };

export type Policy = "refuse" | "apply" | "ask";

export type PresetId = string;

export type PresetView = { preset: PresetId, name: string, module: string, purpose: Purpose | null, about: string, };

export type Preview = { "type": "song", song: SongId, };

export type Profile = { theme: Theme, };

export type ProgressWords = { reading: string, fetching: string, analysing: string, storing: string, uploading: string, cancel: string, };

export type ProjectMeta = { song: SongId, name: string, tempo_cbpm: number, key: Key, key_name: string, current_pattern: PatternId, patterns: Array<PatternId>, length_seconds: number, can_undo: boolean, can_redo: boolean, };

export type Purpose = "bass" | "keys" | "pad" | "lead" | "pluck" | "texture" | "kick" | "snare" | "clap" | "closed_hat" | "open_hat" | "percussion";

export type PurposeView = { purpose: Purpose, name: string, };

export type Reach = "anyone" | "host_only";

export type Reason = { "type": "not_ready" } | { "type": "no_song_open" } | { "type": "song_open" } | { "type": "unknown_song" } | { "type": "song_damaged", song: SongId, } | { "type": "song_too_new", song: SongId, } | { "type": "song_unavailable", song: SongId, } | { "type": "module_too_new", song: SongId | null, module: string, } | { "type": "storage_unavailable" } | { "type": "unknown_track" } | { "type": "unknown_row" } | { "type": "unknown_step" } | { "type": "unknown_note" } | { "type": "unknown_lock" } | { "type": "unknown_command" } | { "type": "unknown_pattern" } | { "type": "unknown_instrument" } | { "type": "unknown_insert" } | { "type": "unknown_slot" } | { "type": "unknown_bus" } | { "type": "unknown_param" } | { "type": "unknown_module" } | { "type": "unknown_preset" } | { "type": "unknown_template" } | { "type": "unknown_chord" } | { "type": "unknown_song_row" } | { "type": "cannot_audition" } | { "type": "wrong_track_kind" } | { "type": "out_of_range" } | { "type": "limit_reached", limit: Limit, } | { "type": "gesture_cancelled" } | { "type": "gesture_entangled" } | { "type": "nothing_to_undo" } | { "type": "nothing_to_redo" } | { "type": "invalid_file" } | { "type": "storage_failed" } | { "type": "invalid_document" } | { "type": "unreadable" } | { "type": "no_sidechain" } | { "type": "exporting" } | { "type": "not_exporting" } | { "type": "agent_may_not" } | { "type": "approval_pending" } | { "type": "unknown_request" } | { "type": "unknown_page" } | { "type": "unknown_offer" } | { "type": "steps_in_the_way" } | { "type": "unknown_sample" } | { "type": "unknown_slice" } | { "type": "not_a_sampler" } | { "type": "not_resampling" } | { "type": "already_resampling" } | { "type": "unknown_kit" } | { "type": "sample_refused", problem: SampleProblem, } | { "type": "sample_in_use" } | { "type": "sample_no_room", place: RoomPlace, sample_bytes: number, held_bytes: number, most_bytes: number, } | { "type": "chord_keeps_its_root", root: string, } | { "type": "kit_keeps_a_row" };

export type RefusedWords = { not_audio: string, too_long: string, too_many_channels: string, unusual_rate: string, silent: string, file_too_large: string, out_of_memory: string, decoder_failed: string, cancelled: string, storage_full: string, kit_unavailable: string, in_use: string, damaged: string, no_room_song: string, no_room_bank: string, no_room_storage: string, no_room_engine: string, };

export type Rejected = { reason: Reason, gesture_id: GestureId | null, turn: TurnId | null, };

export type RequestId = number;

export type ResampleSource = { "type": "master" } | { "type": "track", track: TrackId, };

export type Reversal = "undo" | "action" | "none";

export type RoleKind = "chord_tone" | "passing" | "neighbour" | "leap" | "resolution" | "colour" | "outside";

export type RoleView = { role: TrackRole, name: string, about: string, };

export type RoomPlace = "song" | "bank" | "storage" | "engine";

export type RowId = number;

export type SaidOfAdded = { flat_ninth: string, second: string, ninth: string, minor_third: string, sharp_ninth: string, major_third: string, fourth: string, flat_fifth: string, sharp_fourth: string, fifth: string, sharp_fifth: string, flat_sixth: string, sixth: string, flat_seventh: string, major_seventh: string, };

export type SaidOfBelow = { third: string, fifth: string, seventh: string, tone: string, outside: string, };

export type SaidOfQuality = { major: string, minor: string, diminished: string, augmented: string, sus2: string, sus4: string, major7: string, minor7: string, dominant7: string, half_diminished7: string, diminished7: string, major9: string, minor9: string, dominant9: string, };

export type SaidOfRemoved = { third: string, fifth: string, other: string, };

export type SaidOfWhole = { shape: string, and: string, bare: string, base: SaidOfQuality, added: SaidOfAdded, removed: SaidOfRemoved, };

export type SampleBank = { samples: Array<BankSample>, budget: Budget, };

export type SampleId = number;

export type SampleList = { samples: Array<SampleView>, resampling: ResampleSource | null, };

export type SampleMode = { "type": "pitched", root: number, } | { "type": "sliced" };

export type SampleProblem = "not_audio" | "too_long" | "too_many_channels" | "unusual_rate" | "silent" | "file_too_large" | "out_of_memory" | "decoder_failed" | "cancelled" | "storage_full" | "kit_unavailable";

export type SampleUseView = { sample: SampleId, mode: SampleMode, slices: Array<number>, cut: SliceBy | null, parts: Array<SlicePart>, ways: CutWays, };

export type SampleView = { sample: SampleId, name: string, frames: number, channels: number, peaks: Array<number>, };

export type SampleWords = { screen: SamplerWords, bank: BankWords, progress: ProgressWords, refused: RefusedWords, };

export type SamplerWords = { menu: string, none: string, import: string, import_note: string, welcome_title: string, welcome_note: string, welcome_import: string, welcome_kits: string, whole: string, whole_help: string, slices: string, slices_help: string, by_hits: string, by_hits_help: string, by_equal: string, by_equal_help: string, by_grid: string, by_grid_help: string, sensitivity: string, sensitivity_help: string, parts: string, grid_step: string, eighth: string, sixteenth: string, thirty_second: string, arrived_sliced: string, arrived_whole: string, slice_count: string, reverse: string, reverse_help: string, zoom_slice: string, zoom_whole: string, zoom_help: string, pad_bank: string, pads_back: string, pads_forward: string, slice_name: string, to_pattern: string, to_pattern_note: string, picture: string, picture_help: string, resample: string, resample_note: string, resample_stop: string, bank: string, };

export type ScaleId = "major" | "natural_minor" | "dorian" | "phrygian" | "lydian" | "mixolydian" | "harmonic_minor" | "minor_pentatonic" | "major_pentatonic" | "chromatic";

export type ScaleView = { scale: ScaleId, name: string, about: string, };

export type ScreenWords = { track_menu: TrackMenuWords, here: HereWords, loop_menu: LoopMenuWords, pitch_window: PitchWindowWords, effects: EffectsWords, };

export type ShapeTone = { pitch: PitchClass, name: string, sounds: boolean, role: string | null, added: boolean, in_key: boolean, makes: string | null, };

export type ShaperBelowWords = { root: string, second: string, fourth: string, sixth: string, seventh: string, ninth: string, other: string, };

export type ShaperKindWords = { major: ChordWord, minor: ChordWord, };

export type ShaperSaidWords = { quality: SaidOfQuality, added: SaidOfAdded, removed: SaidOfRemoved, below: SaidOfBelow, whole: SaidOfWhole, };

export type ShaperWords = { notes: ChordWord, lowest: ChordWord, adding: string, removing: string, root_stays: string, added: string, outside_key: string, hear: string, back: ChordWord, instead: ChordWord, kind: ChordWord, becoming: string, kinds: ShaperKindWords, below: ShaperBelowWords, said: ShaperSaidWords, };

export type SliceBy = { "type": "onsets", sensitivity: number, } | { "type": "equal", parts: number, } | { "type": "grid", step: StepDiv, };

export type SlicePart = { slice: number, number: number, pitch: number, first: number, end: number, reversed: boolean, };

export type SlotHelp = { wet: HelpText, bypass: HelpText, sidechain: HelpText, };

export type SlotView = { kind: ModKind, name: string, target: TargetView | null, params: Array<ParamValue>, targets: Array<TargetView>, };

export type Song = { rows: Array<SongRowView>, selected: number | null, can_add: boolean, };

export type SongEntry = { song: SongId, name: string, length_seconds: number, status: SongStatus, };

export type SongId = number;

export type SongList = { songs: Array<SongEntry>, };

export type SongRowView = { row: number, pattern: PatternId, name: string, bars: number, repeats: number, length_ticks: number, total_bars: number, muted: Array<TrackId>, can_repeat_less: boolean, can_repeat_more: boolean, can_remove: boolean, };

export type SongStatus = "ready" | "damaged" | "newer" | "newer_module" | "unavailable";

export type Spice = "safe" | "warm" | "bold" | "surprising";

export type SpiceWords = { safe: string, warm: string, bold: string, surprising: string, };

export type StepDiv = "eighth" | "eighth_triplet" | "sixteenth" | "sixteenth_triplet" | "thirty_second";

export type StepHelp = { condition: HelpText, gate: HelpText, instrument: HelpText, ramp: HelpText, random: HelpText, };

export type StepView = { row: RowId, step: number, notes: Array<NoteView>, instrument: InstrumentId | null, probability: number, condition: Condition, condition_text: string, params: Array<ParamValue>, locks: Array<LockView>, commands: Array<CommandView>, strikes: number, };

export type SurfaceKind = "keys" | "kit_pads" | "slice_pads";

export type Swing = { interval: StepDiv, delay_ticks: number, };

export type SynthPage = { "type": "main" } | { "type": "named", name: string, part?: number, } | { "type": "slot", slot: number, };

export type TargetView = { target: ModTarget, name: string, owner: string, };

export type TemplateId = string;

export type TermView = { name: string, text: string, };

export type Theme = "system" | "light" | "dark";

export type Tool = "status" | "describe_actions" | "read_state" | "act" | "show";

export type ToolText = { tool: Tool, description: string, };

export type TrackGrid = { clip: ClipId | null, shared: boolean, step: StepDiv, step_ticks: number, steps: number, steps_per_bar: number, bar_starts: Array<number>, group_starts: Array<number>, columns: Array<number>, takes_any_meter: boolean, };

export type TrackId = number;

export type TrackKindView = { "type": "empty" } | { "type": "melodic", instrument: InstrumentId, line: Line | null, } | { "type": "kit", rows: Array<KitRowView>, kits: Array<string>, } | { "type": "chords", instrument: InstrumentId, part: ChordPart, };

export type TrackMenuWords = { remove: string, removes: string, make_unique: string, shared: string, remove_row: string, removes_row: string, last_row: string, };

export type TrackMix = { track: TrackId, name: string, kind: TrackKindView, role: TrackRole | null, range: NoteRange | null, mix: Array<ParamValue>, eq: Array<ParamValue>, inserts: Array<FxView>, mute: boolean, solo: boolean, };

export type TrackRole = "drums" | "bass" | "chords" | "lead";

export type Transport = { playing: boolean, song: boolean, audition: Action | null, armed: boolean, quantise: number, focus: TrackId | null, preview: Preview | null, fill: Fill, };

export type TurnId = number;

export type View = { "type": "home" } | { "type": "overview" } | { "type": "kit_editor", track: TrackId, } | { "type": "pitch_editor", track: TrackId, } | { "type": "chord", step: number, } | { "type": "section", row: number, } | { "type": "synth", track: TrackId, row: RowId, page: SynthPage, } | { "type": "effects", track: TrackId, } | { "type": "effect", chain: ChainAddress, slot: number, } | { "type": "eq", chain: ChainAddress, };

export type Telemetry = { frame: number, peak_left: number, peak_right: number, active_voices: number, tempo_cbpm: number, tick: number, row_start: number, pattern: number, queued: number, playing: number, track_peaks: Array<number>, mod_slots: Array<number>, mod_instrument: number, load: number, song_row: number, meter: number, metered: number, playheads: Array<number>, playhead_instrument: number, stages_track: Array<number>, stage_fader: number, stages_buses: Array<number>, stages_master: Array<number>, };
