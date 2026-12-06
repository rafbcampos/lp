import { createContext, createSignal, flush, untrack } from 'solid-js';
import type {
  Action,
  Event as CoreEvent,
  InsertAt,
  InstrumentView,
  ModuleView,
  ParamAddress,
  ParamTarget,
  ParamValue,
  Reason,
  StepView,
  TrackMix,
  Transport,
  View,
} from '../../generated/protocol.ts';
import type { LinkState } from '../../host/agent-link.ts';
import { Host, type UploadProgress } from '../../host/host.ts';
import type { ImportProgress } from '../../host/links.ts';
import { openWebMidi } from '../../host/midi-device.ts';
import { MidiPort, type MidiState } from '../../host/midi.ts';
import type { TrackNote } from '../../host/records.ts';
import { FrameLoop } from '../loop.ts';
import { type Blocked, afterEvent } from './availability.ts';
import { EffectsPlace } from './chain.ts';
import { Explanations } from './explanations.ts';
import { HeldNotes } from './held.ts';
import { Mirror } from './mirror.ts';
import { type Arrival, type ImportStatus, arrivalAfter, importStatus } from './import-status.ts';
import { noticeFor } from './notices.ts';
import { type PointedSynth, Pointing, standOf } from './pointing.ts';
import { Selection, type StepSpan, isRange } from './selection.ts';
import { Shelf, type ShelfPlace } from './shelf.ts';
import { PitchReveal } from './reveal.ts';
import { type ShelfContent, shelfContent } from './shelf-content.ts';
import { type LockPlace, lockTarget, overlaid } from './step-locks.ts';
import { type Chip, Strip, chipOn } from './strip.ts';
import { Suggestions } from './suggestions.ts';

export interface LiveNote extends TrackNote {
  readonly velocity: number;
}

export type EngineState = 'off' | 'starting' | 'running' | 'failed';
export type Screen = 'sequencer' | 'synth' | 'effects';
export type GridView = 'overview' | 'track';
export type DockMode = 'sound' | 'play' | 'voicing';

const HANDS = ['key:', 'pointer:', 'row:', 'pitch:'];
const NOTICE_MS = 5_000;
const SAID_MS = 12_000;
const PULSE_MS = 1_200;

function noteName(note: TrackNote): string {
  return `${note.track}/${note.row}/${note.pitch}`;
}

export class Session {
  readonly host = new Host();
  readonly mirror = new Mirror();
  readonly loop = new FrameLoop();
  readonly strip = new Strip();
  readonly selection = new Selection(
    (track) => this.mirror.grid(track)?.steps ?? 0,
    () => {
      this.strip.close();
    },
  );
  readonly shelf = new Shelf();
  readonly reveal = new PitchReveal();
  readonly explanations = new Explanations();
  readonly effects = new EffectsPlace(this.mirror);
  readonly suggestions = new Suggestions((action) => {
    this.ensureSound();
    this.dispatch(action);
  });
  private readonly midiPort = new MidiPort(
    {
      pressed: (holder, note) => {
        this.press(holder, note);
      },
      released: (holder) => {
        this.release(holder);
      },
      turned: (controller, value, atMs) => {
        if (this.mirror.song() === null) return;
        this.dispatch({ type: 'midi_controller', controller, value, at_ms: atMs });
      },
      devicesChanged: () => {
        this.showMidi();
      },
    },
    {
      open: openWebMidi,
      nextFrame: (run) => {
        requestAnimationFrame(run);
      },
    },
  );
  private readonly held = new HeldNotes<LiveNote>();
  private readonly engineState = createSignal<EngineState>('off');
  private readonly voicesState = createSignal(0);
  private readonly peakState = createSignal(0);
  private readonly loadState = createSignal(0);
  private readonly importingState = createSignal<ImportProgress | null>(null);
  private readonly uploadingState = createSignal<UploadProgress | null>(null);
  private readonly soundingState = createSignal<ReadonlySet<string>>(new Set<string>());
  private readonly midiStateSignal = createSignal<MidiState>('off');
  private readonly midiDevicesSignal = createSignal<readonly string[]>([]);
  private readonly screenState = createSignal<Screen>('sequencer');
  private readonly viewState = createSignal<GridView>('overview');
  private readonly dockState = createSignal<DockMode>('sound');
  private viewedFrom = 0;
  private readonly rowState = createSignal(0);
  private readonly unavailableState = createSignal<Blocked | null>(null);
  private readonly railState = createSignal(true);
  private readonly noticeState = createSignal('');
  private readonly saidInPlace = new Set<Reason['type']>();
  private readonly saidState = createSignal('');
  private readonly pulseState = createSignal<number | null>(null);
  private readonly agentState = createSignal<LinkState>('off');
  private readonly agentTurnState = createSignal(0);
  private readonly pointedSynthState = createSignal<PointedSynth | null>(null);
  private readonly pointing = new Pointing(
    (view) => {
      this.stand(view);
    },
    (run) => {
      setTimeout(run);
    },
  );
  private readonly controlHeld = (): void => {
    this.pointing.held();
  };
  private readonly controlReleased = (): void => {
    this.pointing.released();
  };
  private noticeTimer: ReturnType<typeof setTimeout> | undefined;
  private saidTimer: ReturnType<typeof setTimeout> | undefined;
  private pulseTimer: ReturnType<typeof setTimeout> | undefined;
  private arrival: Arrival = 'none';
  private readonly arrivalsState = createSignal(0);
  private greeting: { readonly words: string; readonly pad: number | null } | null = null;
  private saidStill = false;
  private shownPattern: number | null = null;
  private shelfOpener: HTMLElement | null = null;
  private byKey = false;
  private fillHeld = false;
  private gesture = 0;

  connect(): () => void {
    const unsubscribe = [
      this.host.onUnavailable((reason) => {
        this.unavailableState[1](reason);
        flush();
      }),
      this.host.onEvent((event) => {
        this.unavailableState[1]((now) => afterEvent(now, event));
        this.followPattern(event);
        this.mirror.receive(event);
        if (event.type === 'song_opened') this.enterSong();
        if (event.type === 'song_closed') this.leaveSong();
        if (event.type === 'song') this.shelf.followSection(event.selected);
        if (event.type === 'harmony' || event.type === 'song') this.suggestions.answered();
        if (event.type === 'play_surface') this.midiPort.setSurface(event);
        this.selection.keepWithin(({ track, row, step, pitch }) => {
          const key = { track, row, step };
          if (this.mirror.isOnNow(key)) return true;
          return pitch !== undefined && this.mirror.isOnNow({ ...key, pitch });
        });
        if (event.type === 'transport') this.hearTransport(event);
        if (event.type === 'show') this.pointing.show(event.view);
        this.effects.settle();
        this.explanations.dropGone();
        flush();
      }),
      this.host.audio.onTelemetry((telemetry) => {
        this.loop.hear(telemetry);
        this.voicesState[1](telemetry.active_voices);
        this.peakState[1](Math.max(telemetry.peak_left, telemetry.peak_right));
        this.loadState[1](telemetry.load);
      }),
      this.host.audio.onScope((samples) => {
        this.loop.hearScope(samples);
      }),
      this.mirror.onRejected((rejected) => {
        this.arrival = 'none';
        if (rejected.gesture_id === null) this.suggestions.refused(rejected.reason);
        const catalog = untrack(() => this.mirror.catalog());
        const words =
          catalog === null
            ? null
            : {
                samples: catalog.sample_words,
                rootStays: catalog.chord_words.shaper.root_stays,
                lastRow: catalog.screen_words.track_menu.last_row,
              };
        const notice = this.saidInPlace.has(rejected.reason.type) ? null : noticeFor(rejected.reason, words);
        if (notice !== null) this.notify(notice);
      }),
      this.host.onImport((progress) => {
        this.importingState[1](progress);
        const before = this.arrival;
        this.arrival = arrivalAfter(before, progress);
        if (this.arrival !== 'stored') this.greeting = null;
        if (this.arrival === 'stored' && before !== 'stored') this.arrivalsState[1]((count) => count + 1);
        flush();
      }),
      this.host.onUpload((progress) => {
        this.uploadingState[1](progress);
        if (progress.sentFrames >= progress.frames) this.greetAgain();
        flush();
      }),
      this.host.onDamagedSample(() => {
        const words = untrack(() => this.mirror.catalog())?.sample_words;
        if (words !== undefined) this.notify(words.refused.damaged);
      }),
      this.host.audio.onFailure(() => {
        this.engineFailed('Sound stopped. Tap anywhere to start it again');
      }),
      this.host.onAgent({
        changed: (state) => {
          this.agentState[1](state);
          this.watchHeldControls(state === 'connected');
          flush();
        },
        turned: () => {
          this.agentTurnState[1]((turns) => turns + 1);
          flush();
        },
      }),
      this.loop.start(),
    ];
    this.dispatch({ type: 'start' });
    return () => {
      for (const stop of unsubscribe) stop();
    };
  }

  dispatch(action: Action): void {
    this.host.dispatch(action);
  }

  agent(): LinkState {
    return this.agentState[0]();
  }

  agentOffered(): boolean {
    return this.host.agentOffered;
  }

  agentTurns(): number {
    return this.agentTurnState[0]();
  }

  connectAgent(code: string): boolean {
    this.ensureSound();
    return this.host.agent.connect(code);
  }

  disconnectAgent(): void {
    this.host.agent.disconnect();
  }

  answerAgent(approved: boolean): void {
    const asked = this.mirror.request();
    if (asked === null) return;
    this.dispatch({ type: approved ? 'approve' : 'decline', request: asked.request });
  }

  pointedSynth(): PointedSynth | null {
    return this.pointedSynthState[0]();
  }

  followedSynthPoint(): void {
    this.pointedSynthState[1](null);
  }

  gestureId(): number {
    this.gesture += 1;
    return this.gesture;
  }

  engine(): EngineState {
    return this.engineState[0]();
  }

  voices(): number {
    return this.voicesState[0]();
  }

  peak(): number {
    return this.peakState[0]();
  }

  importing(): ImportStatus | null {
    const words = this.mirror.catalog()?.sample_words.progress;
    if (words === undefined) return null;
    return importStatus(this.importingState[0](), this.uploadingState[0](), words);
  }

  cancelImport(): void {
    this.host.cancelImport();
  }

  load(): number {
    return this.loadState[0]();
  }

  screen(): Screen {
    return this.screenState[0]();
  }

  showScreen(screen: Screen): void {
    if (!this.selection.isSticky()) this.selection.clear();
    this.screenState[1](screen);
  }

  showEffects(): void {
    this.effects.close();
    this.showScreen('effects');
  }

  view(): GridView {
    return this.viewState[0]();
  }

  showView(view: GridView): void {
    this.selection.clear();
    this.viewState[1](view);
  }

  pageTick(): number {
    return this.viewedFrom;
  }

  showPageFrom(tick: number): void {
    this.viewedFrom = tick;
  }

  dock(): DockMode {
    return this.dockState[0]();
  }

  showDock(mode: DockMode): void {
    this.dockState[1](mode);
  }

  railShown(): boolean {
    return this.railState[0]();
  }

  showRail(shown: boolean): void {
    this.railState[1](shown);
  }

  shelfContent(): ShelfContent | null {
    return shelfContent(this.shelf.place(), this.mirror);
  }

  closeShelf(): boolean {
    this.suggestions.close();
    this.deselectSection();
    const closed = this.shelf.close();
    flush();
    this.explanations.dropGone();
    return closed;
  }

  openShelf(place: ShelfPlace, opener: HTMLElement): void {
    this.suggestions.close();
    this.shelfOpener = opener;
    this.deselectSection();
    this.shelf.toggle(place);
  }

  selectSection(row: number, opener: HTMLElement): void {
    this.suggestions.stop();
    if (this.shelf.isOpenOn('section') && this.mirror.selectedSection()?.row === row) {
      this.closeShelf();
      return;
    }
    this.shelfOpener = opener;
    this.selection.clear();
    this.dispatch({ type: 'select_song_row', row });
  }

  opener(): HTMLElement | null {
    return this.shelfOpener;
  }

  usedKeyboard(byKey: boolean): void {
    this.byKey = byKey;
  }

  isByKeyboard(): boolean {
    return this.byKey;
  }

  playSong(row: number): void {
    this.ensureSound();
    this.dispatch({ type: 'play_song', row });
  }

  unavailable(): Blocked | null {
    return this.unavailableState[0]();
  }

  said(): string {
    return this.saidState[0]();
  }

  arrivals(): number {
    return this.arrivalsState[0]();
  }

  takeArrival(): boolean {
    const arrived = this.arrival === 'stored';
    if (arrived) this.arrival = 'none';
    return arrived;
  }

  pulsedPad(): number | null {
    return this.pulseState[0]();
  }

  pulsePad(slice: number): void {
    clearTimeout(this.pulseTimer);
    this.pulseState[1](slice);
    this.pulseTimer = setTimeout(() => {
      this.pulseState[1](null);
    }, PULSE_MS);
  }

  greet(words: string, pad: number | null): void {
    this.greeting = { words, pad };
    this.say(words);
    if (pad !== null) this.pulsePad(pad);
  }

  private greetAgain(): void {
    const greeting = this.greeting;
    if (greeting === null) return;
    this.greeting = null;
    this.say(greeting.words);
    if (greeting.pad !== null) this.pulsePad(greeting.pad);
  }

  holdsSaid(): boolean {
    return this.saidStill;
  }

  pointerMoved(): void {
    this.saidStill = false;
  }

  say(text: string): void {
    this.explanations.clear();
    this.saidStill = true;
    clearTimeout(this.saidTimer);
    this.saidState[1](text);
    this.saidTimer = setTimeout(() => {
      this.saidState[1]('');
    }, SAID_MS);
  }

  notice(): string {
    return this.noticeState[0]();
  }

  sayInPlace(refusal: Reason['type']): () => void {
    this.saidInPlace.add(refusal);
    return () => {
      this.saidInPlace.delete(refusal);
    };
  }

  row(): number {
    const kind = this.focusedTrack()?.kind;
    if (kind?.type !== 'kit') return 0;
    return Math.min(this.rowState[0](), kind.rows.length - 1);
  }

  setRow(row: number): void {
    if (this.selection.peek()?.row !== row) this.selection.clear();
    this.rowState[1](row);
  }

  focusedTrack(): TrackMix | undefined {
    const focus = this.mirror.transport().focus;
    return focus === null ? undefined : this.mirror.track(focus);
  }

  trackInstrument(): InstrumentView | undefined {
    const kind = this.focusedTrack()?.kind;
    if (kind?.type === 'melodic' || kind?.type === 'chords') return this.mirror.instrument(kind.instrument);
    const row = kind?.type === 'kit' ? kind.rows[this.row()] : undefined;
    return row === undefined ? undefined : this.mirror.instrument(row.instrument);
  }

  stepSound(): InstrumentView | undefined {
    const own = this.selectedStep()?.instrument ?? null;
    return own === null ? undefined : this.mirror.instrument(own);
  }

  focusedInstrument(): InstrumentView | undefined {
    return this.stepSound() ?? this.trackInstrument();
  }

  focusedModule(): ModuleView | undefined {
    const module = this.focusedInstrument()?.module;
    return this.mirror.catalog()?.modules.find((known) => known.id === module);
  }

  selectedStep(): StepView | undefined {
    const selected = this.selection.current();
    if (selected === null || selected.track !== this.mirror.transport().focus) return undefined;
    return this.mirror.step(selected.track, selected.row, selected.step);
  }

  lockPlace(address: ParamAddress): LockPlace | null {
    const anchor = this.selection.current();
    const span = this.selection.span();
    if (anchor === null || span === null || span.track !== this.mirror.transport().focus) {
      return null;
    }
    const sound = { track: span.track, instrument: this.focusedInstrument()?.instrument ?? null };
    const target = lockTarget(address, sound);
    return target === null ? null : { anchor, span, target, way: this.strip.way() };
  }

  clearLocks(span: StepSpan, target: ParamTarget, param: number): void {
    const { track, row, first, last } = span;
    this.dispatch({ type: 'clear_locks', track, row, step: first, to: last, target, param });
  }

  openChip(): Chip | null {
    if (this.screen() !== 'sequencer' || !this.selection.stays()) return null;
    const span = this.selection.span();
    return chipOn(this.strip.opened(), this.selectedStep(), span !== null && isRange(span));
  }

  escape(): void {
    if (this.suggestions.stop() || this.closeShelf()) return;
    const drawerShown = this.openChip() !== null;
    this.strip.close();
    if (!drawerShown) this.selection.clear();
  }

  picturedSource(): readonly ParamValue[] {
    return overlaid(this.focusedInstrument()?.source ?? [], this.selectedStep(), { type: 'source' });
  }

  holdFill(held: boolean): void {
    if (this.fillHeld === held) return;
    this.fillHeld = held;
    if (held) this.ensureSound();
    this.dispatch({ type: 'set_fill', held });
  }

  showInsert(insert: InsertAt | null): void {
    this.dispatch({ type: 'focus_insert', insert });
  }

  focus(track: number): void {
    if (this.mirror.transport().focus === track) return;
    this.selection.clear();
    this.rowState[1](0);
    this.dispatch({ type: 'focus_track', track });
  }

  ensureSound(): void {
    if (this.host.audio.running) {
      this.host.audio.wake();
      return;
    }
    if (this.engine() === 'starting') return;
    this.engineState[1]('starting');
    void this.startEngine();
  }

  restartFailedSound(): void {
    if (this.engine() === 'failed') this.ensureSound();
  }

  newSong(): void {
    this.ensureSound();
    this.dispatch({ type: 'new_song' });
  }

  togglePlay(): void {
    this.ensureSound();
    this.dispatch({ type: this.mirror.transport().playing ? 'stop' : 'play' });
  }

  midiState(): MidiState {
    return this.midiStateSignal[0]();
  }

  midiDevices(): readonly string[] {
    return this.midiDevicesSignal[0]();
  }

  startMidi(): void {
    const starting = this.midiPort.start();
    this.showMidi();
    void this.showMidiAfter(starting);
  }

  private async showMidiAfter(starting: Promise<void>): Promise<void> {
    await starting;
    this.showMidi();
  }

  private showMidi(): void {
    this.midiStateSignal[1](this.midiPort.state);
    this.midiDevicesSignal[1](this.midiPort.devices());
    flush();
  }

  press(source: string, note: LiveNote): void {
    if (!this.held.press(source, note)) return;
    this.host.audio.noteOn(note, note.velocity);
    this.ensureSound();
    this.showSounding();
  }

  release(source: string): void {
    const note = this.held.release(source);
    if (note === null) return;
    this.host.audio.noteOff(note);
    this.showSounding();
  }

  releaseHands(): void {
    for (const source of this.held.sourcesOf(HANDS)) this.release(source);
  }

  releaseAll(): void {
    for (const source of this.held.sources()) this.release(source);
  }

  isSounding(note: TrackNote): boolean {
    return this.soundingState[0]().has(noteName(note));
  }

  private showSounding(): void {
    this.soundingState[1](new Set(this.held.notes().map(noteName)));
    flush();
  }

  private async startEngine(): Promise<void> {
    try {
      await this.host.audio.start();
      this.engineState[1]('running');
      for (const note of this.held.notes()) this.host.audio.noteOn(note, note.velocity);
    } catch {
      this.engineFailed('Sound could not start. Try again');
    }
  }

  private engineFailed(notice: string): void {
    this.engineState[1]('failed');
    this.voicesState[1](0);
    this.peakState[1](0);
    this.loadState[1](0);
    this.notify(notice);
    flush();
  }

  private watchHeldControls(watching: boolean): void {
    document.removeEventListener('gotpointercapture', this.controlHeld);
    document.removeEventListener('lostpointercapture', this.controlReleased);
    if (!watching) return;
    document.addEventListener('gotpointercapture', this.controlHeld);
    document.addEventListener('lostpointercapture', this.controlReleased);
  }

  private stand(view: View): void {
    const stand = standOf(view);
    if (stand === null || this.mirror.song() === null) return;
    this.selection.clear();
    this.screenState[1](stand.screen);
    if (stand.grid !== undefined) this.viewState[1](stand.grid);
    if (stand.chord !== undefined) this.shelf.open({ type: 'chord', step: stand.chord });
    if (stand.effect === null) this.effects.close();
    else if (stand.effect !== undefined) this.effects.open(stand.effect);
    if (stand.synth !== undefined) {
      this.rowState[1](stand.synth.row);
      this.pointedSynthState[1](stand.synth.place);
    }
    flush();
  }

  private deselectSection(): void {
    if (this.mirror.selectedSection() === null) return;
    this.dispatch({ type: 'select_song_row', row: null });
  }

  private leaveSong(): void {
    this.suggestions.reset();
    this.shelf.reset();
    this.explanations.clear();
  }

  private followPattern(event: CoreEvent): void {
    if (event.type !== 'project_meta') return;
    const left = this.shownPattern !== null && this.shownPattern !== event.current_pattern;
    this.shownPattern = event.current_pattern;
    if (!left) return;
    this.selection.clear();
    if (this.shelf.isOpenOn('chord')) this.closeShelf();
  }

  private hearTransport(transport: Transport): void {
    if (transport.focus !== null) this.loop.setFocus(transport.focus);
    this.suggestions.heard(transport.audition);
  }

  private enterSong(): void {
    this.releaseAll();
    this.selection.clear();
    this.strip.reset();
    this.leaveSong();
    this.screenState[1]('sequencer');
    this.effects.close();
    this.viewState[1]('overview');
    this.dockState[1]('sound');
    this.rowState[1](0);
  }

  private notify(text: string): void {
    clearTimeout(this.noticeTimer);
    this.noticeState[1](text);
    this.noticeTimer = setTimeout(() => {
      this.noticeState[1]('');
    }, NOTICE_MS);
  }
}

export const SessionContext = createContext<Session>();
