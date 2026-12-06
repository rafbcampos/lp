import { createSignal } from 'solid-js';
import type {
  Action,
  Approval,
  BusView,
  Catalog,
  ClipView,
  Event as CoreEvent,
  ExportStatus,
  Harmony,
  InstrumentView,
  MasterView,
  OfferLane,
  OfferPlace,
  OfferView,
  Offers,
  PatternMeta,
  SampleBank,
  SampleList,
  PitchClassView,
  PitchView,
  PlaySurface,
  ProjectMeta,
  Rejected,
  Song,
  SongEntry,
  SongRowView,
  StepView,
  Theme,
  TrackGrid,
  TrackMix,
  Transport,
} from '../../generated/protocol.ts';
import { type Agreement, type StepKey, StepsAhead } from './steps-ahead.ts';
import { Table } from './table.ts';

export function samePlace(a: OfferPlace, b: OfferPlace): boolean {
  if (a.type === 'chords' || a.type === 'scale') return a.type === b.type;
  return a.type === b.type && 'track' in b && a.track === b.track;
}

export interface AgentRequest {
  readonly request: number;
  readonly action: Action;
  readonly description: string;
  readonly subject: string | null;
}

function pendingOf(approval: Approval): AgentRequest | null {
  if (approval.type !== 'pending') return null;
  const { request, action, description, subject } = approval;
  return { request, action, description, subject };
}

export interface StepLook {
  readonly on: boolean;
  readonly level: number | null;
}

export const OFF: StepLook = { on: false, level: 0 };
export const PLACED: StepLook = { on: true, level: null };

const PLACED_LEVEL = 0.8;
const NEAR_LEVEL = 0.009;
const NEAR_LENGTH = 0.126;
const REMEMBERED_REJECTIONS = 64;
const SILENT: PlaySurface = {
  track: null,
  kind: 'keys',
  bank: null,
  pads: [],
  velocity: 1,
  scale_lock: true,
  octave: 0,
  can_shift_down: false,
  can_shift_up: false,
  midi: [],
};
const NO_SONG: Song = { rows: [], selected: null, can_add: false };
const IDLE: Transport = {
  playing: false,
  song: false,
  audition: null,
  armed: false,
  quantise: 100,
  focus: null,
  preview: null,
  fill: 'released',
};

function cellName(clip: number, row: number, step: number): string {
  return `${clip}/${row}/${step}`;
}

function lookOf(step: StepView | undefined, pitch: number | undefined): StepLook {
  let level = 0;
  let on = false;
  for (const note of step?.notes ?? []) {
    if (pitch !== undefined && note.pitch !== pitch) continue;
    on = true;
    level = Math.max(level, note.level);
  }
  return on ? { on, level } : OFF;
}

function compareLooks(ahead: StepLook, settled: StepLook): Agreement {
  if (ahead.on !== settled.on) return 'apart';
  if (!ahead.on || ahead.level === null) return 'same';
  const distance = Math.abs(ahead.level - (settled.level ?? 0));
  if (distance === 0) return 'same';
  return distance < NEAR_LEVEL ? 'near' : 'apart';
}

function compareLengths(ahead: number, settled: number): Agreement {
  const distance = Math.abs(ahead - settled);
  if (distance === 0) return 'same';
  return distance < NEAR_LENGTH ? 'near' : 'apart';
}

export class Mirror {
  private readonly catalogState = createSignal<Catalog | null>(null);
  private readonly themeState = createSignal<Theme>('system');
  private readonly songsState = createSignal<readonly SongEntry[] | null>(null);
  private readonly songState = createSignal<number | null>(null);
  private readonly metaState = createSignal<ProjectMeta | null>(null);
  private readonly pitchesState = createSignal<readonly PitchView[]>([]);
  private readonly transportState = createSignal<Transport>(IDLE);
  private readonly patternState = createSignal<number | null>(null);
  private readonly tracksState = createSignal<readonly TrackMix[]>([]);
  private readonly patterns = new Table<number, PatternMeta>();
  private readonly instruments = new Table<number, InstrumentView>();
  private readonly instrumentsState = createSignal<readonly InstrumentView[]>([]);
  private readonly tracks = new Table<number, TrackMix>();
  private readonly cells = new Table<string, StepView>();
  private readonly prints = new Map<number, Map<string, string>>();
  private readonly rejections = new Set<(rejected: Rejected) => void>();
  private readonly surfaceState = createSignal<PlaySurface>(SILENT);
  private readonly classesState = createSignal<readonly PitchClassView[]>([]);
  private readonly harmonyState = createSignal<Harmony | null>(null);
  private readonly offersState = createSignal<Offers | null>(null);
  private readonly songRowsState = createSignal<Song>(NO_SONG);
  private readonly busesState = createSignal<readonly BusView[]>([]);
  private readonly masterState = createSignal<MasterView | null>(null);
  private readonly exportState = createSignal<ExportStatus>({ type: 'idle' });
  private readonly requestState = createSignal<AgentRequest | null>(null);
  private readonly samplesState = createSignal<SampleList>({ samples: [], resampling: null });
  private readonly bankState = createSignal<SampleBank | null>(null);
  private readonly busTable = new Table<number, BusView>();
  private rejectedGestures: readonly number[] = [];
  private currentPattern: number | null = null;
  private trackList: readonly TrackMix[] = [];
  private busList: readonly BusView[] = [];

  readonly ahead = new StepsAhead((key) => this.settledLook(key), compareLooks);
  readonly lengthsAhead = new StepsAhead((key) => this.settledLength(key), compareLengths);

  request(): AgentRequest | null {
    return this.requestState[0]();
  }

  bank(): SampleBank | null {
    return this.bankState[0]();
  }

  samples(): SampleList {
    return this.samplesState[0]();
  }

  catalog(): Catalog | null {
    return this.catalogState[0]();
  }

  theme(): Theme {
    return this.themeState[0]();
  }

  songs(): readonly SongEntry[] | null {
    return this.songsState[0]();
  }

  song(): number | null {
    return this.songState[0]();
  }

  meta(): ProjectMeta | null {
    return this.metaState[0]();
  }

  pitches(): readonly PitchView[] {
    return this.pitchesState[0]();
  }

  pitchClasses(): readonly PitchClassView[] {
    return this.classesState[0]();
  }

  harmony(): Harmony | null {
    const harmony = this.harmonyState[0]();
    return harmony !== null && harmony.pattern === this.patternState[0]() ? harmony : null;
  }

  offers(): Offers | null {
    const offers = this.offersState[0]();
    return offers !== null && offers.pattern === this.patternState[0]() ? offers : null;
  }

  offersAt(place: OfferPlace): readonly OfferView[] | null {
    return this.laneAt(place)?.offers ?? null;
  }

  laneAt(place: OfferPlace): OfferLane | null {
    return this.offers()?.lanes.find((known) => samePlace(known.place, place)) ?? null;
  }

  songRows(): Song['rows'] {
    return this.songRowsState[0]().rows;
  }

  selectedSection(): SongRowView | null {
    const { rows, selected } = this.songRowsState[0]();
    return rows.find((row) => row.row === selected) ?? null;
  }

  canAddSection(): boolean {
    return this.songRowsState[0]().can_add;
  }

  playSurface(): PlaySurface {
    return this.surfaceState[0]();
  }

  transport(): Transport {
    return this.transportState[0]();
  }

  patternById(id: number): PatternMeta | undefined {
    return this.patterns.get(id);
  }

  pattern(): PatternMeta | undefined {
    const id = this.patternState[0]();
    return id === null ? undefined : this.patterns.get(id);
  }

  instrument(id: number): InstrumentView | undefined {
    return this.instruments.get(id);
  }

  instrumentList(): readonly InstrumentView[] {
    return this.instrumentsState[0]();
  }

  track(id: number): TrackMix | undefined {
    return this.tracks.get(id);
  }

  usedTracks(): readonly TrackMix[] {
    return this.tracksState[0]();
  }

  bus(id: number): BusView | undefined {
    return this.busTable.get(id);
  }

  buses(): readonly BusView[] {
    return this.busesState[0]();
  }

  master(): MasterView | null {
    return this.masterState[0]();
  }

  exporting(): ExportStatus {
    return this.exportState[0]();
  }

  grid(track: number): TrackGrid | undefined {
    return this.pattern()?.grids[track];
  }

  step(track: number, row: number, step: number): StepView | undefined {
    const clip = this.grid(track)?.clip ?? null;
    return clip === null ? undefined : this.cells.get(cellName(clip, row, step));
  }

  isOn(key: StepKey): boolean {
    return this.look(key).on;
  }

  level(key: StepKey): number {
    return this.look(key).level ?? PLACED_LEVEL;
  }

  isOnNow(key: StepKey): boolean {
    return this.lookNow(key).on;
  }

  levelNow(key: StepKey): number {
    return this.lookNow(key).level ?? PLACED_LEVEL;
  }

  stepNow(track: number, row: number, step: number): StepView | undefined {
    const pattern = this.currentPattern;
    const clip =
      pattern === null ? null : (this.patterns.peek(pattern)?.grids[track]?.clip ?? null);
    return clip === null ? undefined : this.cells.peek(cellName(clip, row, step));
  }

  wasRejected(gesture: number): boolean {
    return this.rejectedGestures.includes(gesture);
  }

  onRejected(listener: (rejected: Rejected) => void): () => void {
    this.rejections.add(listener);
    return () => {
      this.rejections.delete(listener);
    };
  }

  receive(event: CoreEvent): void {
    switch (event.type) {
      case 'catalog':
        this.catalogState[1](event);
        return;
      case 'profile':
        this.themeState[1](event.theme);
        return;
      case 'song_list':
        this.songsState[1](event.songs);
        return;
      case 'song_opened':
        this.forget();
        this.songState[1](event.song);
        return;
      case 'song_closed':
        this.forget();
        this.songState[1](null);
        return;
      case 'project_meta':
        this.currentPattern = event.current_pattern;
        this.patternState[1](event.current_pattern);
        this.metaState[1](event);
        this.agree();
        return;
      case 'pitches':
        this.pitchesState[1](event.pitches);
        this.classesState[1](event.classes);
        return;
      case 'harmony':
        this.harmonyState[1](event);
        return;
      case 'offers':
        this.offersState[1](event);
        return;
      case 'song':
        this.songRowsState[1](event);
        return;
      case 'play_surface':
        this.surfaceState[1](event);
        return;
      case 'pattern_meta':
        this.patterns.set(event.pattern, event);
        this.agree();
        return;
      case 'clip':
        this.receiveClip(event);
        this.agree();
        return;
      case 'instrument':
        this.instruments.set(event.instrument, event);
        this.instrumentsState[1]((known) =>
          [...known.filter((other) => other.instrument !== event.instrument), event].toSorted(
            (a, b) => a.instrument - b.instrument,
          ),
        );
        return;
      case 'track_mix':
        this.receiveTrack(event);
        return;
      case 'transport':
        this.transportState[1](event);
        return;
      case 'rejected':
        if (event.turn !== null) return;
        if (event.gesture_id !== null) this.reject(event.gesture_id);
        for (const listener of this.rejections) listener(event);
        return;
      case 'bus':
        this.receiveBus(event);
        return;
      case 'master':
        this.masterState[1](event);
        return;
      case 'export':
        this.exportState[1](event.status);
        return;
      case 'sample_meta':
        this.samplesState[1](event);
        return;
      case 'sample_bank':
        this.bankState[1](event);
        return;
      case 'approval':
        this.requestState[1](pendingOf(event.approval));
        return;
      case 'show':
    }
  }

  length(track: number, step: number, pitch: number): number {
    const note = this.step(track, 0, step)?.notes.find((known) => known.pitch === pitch);
    return this.lengthsAhead.get({ track, row: 0, step, pitch }) ?? note?.gate_steps ?? 0;
  }

  private look(key: StepKey): StepLook {
    return this.ahead.get(key) ?? lookOf(this.step(key.track, key.row, key.step), key.pitch);
  }

  private lookNow(key: StepKey): StepLook {
    return this.ahead.peek(key) ?? this.settledLook(key);
  }

  private agree(): void {
    this.ahead.agree();
    this.lengthsAhead.agree();
  }

  private reject(gesture: number): void {
    this.rejectedGestures = [...this.rejectedGestures, gesture].slice(-REMEMBERED_REJECTIONS);
    this.ahead.reject(gesture);
    this.lengthsAhead.reject(gesture);
  }

  private settledLength(key: StepKey): number {
    const step = this.stepNow(key.track, key.row, key.step);
    return step?.notes.find((note) => note.pitch === key.pitch)?.gate_steps ?? 0;
  }

  private settledLook(key: StepKey): StepLook {
    return lookOf(this.stepNow(key.track, key.row, key.step), key.pitch);
  }

  private receiveTrack(track: TrackMix): void {
    this.tracks.set(track.track, track);
    const others = this.trackList.filter((known) => known.track !== track.track);
    const used = track.kind.type === 'empty' ? others : [...others, track];
    this.trackList = used.toSorted((a, b) => a.track - b.track);
    this.tracksState[1](this.trackList);
  }

  private receiveBus(bus: BusView): void {
    this.busTable.set(bus.bus, bus);
    this.busList = [...this.busList.filter((known) => known.bus !== bus.bus), bus].toSorted(
      (a, b) => a.bus - b.bus,
    );
    this.busesState[1](this.busList);
  }

  private receiveClip(view: ClipView): void {
    const before = this.prints.get(view.clip) ?? new Map<string, string>();
    const after = new Map<string, string>();
    for (const step of view.steps) {
      const name = cellName(view.clip, step.row, step.step);
      const print = JSON.stringify(step);
      after.set(name, print);
      if (before.get(name) !== print) this.cells.set(name, step);
    }
    for (const name of before.keys()) {
      if (!after.has(name)) this.cells.delete(name);
    }
    this.prints.set(view.clip, after);
  }

  private forget(): void {
    this.currentPattern = null;
    this.trackList = [];
    this.busList = [];
    this.busesState[1]([]);
    this.masterState[1](null);
    this.busTable.clear();
    this.prints.clear();
    this.ahead.clear();
    this.lengthsAhead.clear();
    this.patternState[1](null);
    this.metaState[1](null);
    this.tracksState[1]([]);
    this.harmonyState[1](null);
    this.offersState[1](null);
    this.songRowsState[1](NO_SONG);
    this.patterns.clear();
    this.instruments.clear();
    this.instrumentsState[1]([]);
    this.tracks.clear();
    this.cells.clear();
  }
}
