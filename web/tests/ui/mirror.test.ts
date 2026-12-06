import { flush } from 'solid-js';
import { beforeEach, describe, expect, it } from 'vitest';
import type { FxView, Meter, NoteView, OfferPlace, OfferView, Palette, PatternMeta, SongRowView, StepView, TrackGrid } from '../../src/generated/protocol.ts';
import { shelfContent } from '../../src/ui/state/shelf-content.ts';
import { Mirror, OFF, PLACED } from '../../src/ui/state/mirror.ts';

const palette: Palette = { track: null, pads: [] };
const meter: Meter = { numerator: 4, denominator: 4, grouping: [1, 1, 1, 1] };

function grid(clip: number | null): TrackGrid {
  return {
    clip,
    shared: false,
    step: 'sixteenth',
    step_ticks: 240,
    steps: 16,
    steps_per_bar: 16,
    bar_starts: [0],
    group_starts: [0, 4, 8, 12],
    columns: Array.from({ length: 16 }, (_, column) => column),
    takes_any_meter: false,
  };
}

function pattern(id: number, clip: number | null): PatternMeta {
  return {
    pattern: id,
    name: 'A',
    meter,
    bars: 1,
    bar_ticks: 3_840,
    length_ticks: 3_840,
    swing: { interval: 'sixteenth', delay_ticks: 0 },
    swing_percent: 0,
    swing_max_ticks: 120,
    grids: [grid(clip)],
  };
}

function note(pitch: number, velocity: number): NoteView {
  return { pitch, velocity, level: velocity / 127, gate_ticks: 240, gate_steps: 1, offset_ticks: 0 };
}

function hit(step: number, velocity: number, row = 0): StepView {
  return {
    row,
    step,
    notes: [note(36, velocity)],
    instrument: null,
    probability: 100,
    condition: { type: 'always' },
    condition_text: '',
    params: [],
    locks: [],
    commands: [],
    strikes: 1,
  };
}

const songRow: SongRowView = {
  row: 0,
  pattern: 0,
  name: 'A',
  bars: 1,
  repeats: 1,
  length_ticks: 3_840,
  total_bars: 1,
  muted: [],
  can_repeat_less: false,
  can_repeat_more: true,
  can_remove: false,
};

let mirror: Mirror;

beforeEach(() => {
  mirror = new Mirror();
  mirror.receive({ type: 'song_opened', song: 1 });
  mirror.receive({
    type: 'project_meta',
    song: 1,
    name: 'Song',
    tempo_cbpm: 12_000,
    key: { tonic: 'c', scale: 'major' },
    key_name: 'C major',
    current_pattern: 0,
    patterns: [0],
    length_seconds: 2,
    can_undo: false,
    can_redo: false,
  });
  mirror.receive({ type: 'clip', clip: 7, steps: [hit(0, 100), hit(4, 60)] });
  mirror.receive({ type: 'pattern_meta', ...pattern(0, 7) });
  flush();
});

describe('the mirror of the document', () => {
  it('finds steps through the current pattern', () => {
    expect(mirror.step(0, 0, 4)?.notes[0]?.velocity).toBe(60);
    expect(mirror.step(0, 0, 5)).toBeUndefined();
    expect(mirror.step(3, 0, 0)).toBeUndefined();
  });

  it('keeps the identity of steps an event did not change', () => {
    const untouched = mirror.step(0, 0, 0);
    mirror.receive({ type: 'clip', clip: 7, steps: [hit(0, 100), hit(4, 90)] });
    flush();
    expect(mirror.step(0, 0, 0)).toBe(untouched);
    expect(mirror.step(0, 0, 4)?.notes[0]?.velocity).toBe(90);
  });

  it('drops steps that left the clip', () => {
    mirror.receive({ type: 'clip', clip: 7, steps: [] });
    flush();
    expect(mirror.step(0, 0, 0)).toBeUndefined();
  });

  it('keeps no chords or sections of a song that closed', () => {
    mirror.receive({ type: 'harmony', pattern: 0, chords: [], openings: [], notes: [], palette });
    mirror.receive({
      type: 'song',
      rows: [songRow],
      selected: null,
      can_add: true,
    });
    flush();
    expect(mirror.songRows()).toHaveLength(1);
    mirror.receive({ type: 'song_closed' });
    flush();
    expect(mirror.harmony()).toBeNull();
    expect(mirror.songRows()).toEqual([]);
  });

  it('holds back the chords of a pattern that is no longer the current one', () => {
    mirror.receive({ type: 'harmony', pattern: 0, chords: [], openings: [], notes: [], palette });
    flush();
    expect(mirror.harmony()?.pattern).toBe(0);
    const meta = mirror.meta();
    if (meta === null) throw new Error('the song has no meta');
    mirror.receive({ ...meta, type: 'project_meta', current_pattern: 1, patterns: [0, 1] });
    flush();
    expect(mirror.harmony()).toBeNull();
    mirror.receive({ type: 'harmony', pattern: 1, chords: [], openings: [], notes: [], palette });
    flush();
    expect(mirror.harmony()?.pattern).toBe(1);
  });

  it('carries a song that has no sections', () => {
    mirror.receive({ type: 'song', rows: [], selected: null, can_add: true });
    flush();
    expect(mirror.songRows()).toEqual([]);
    expect(shelfContent({ type: 'section' }, mirror)).toBeNull();
  });

  it('puts on the shelf only what the song has now', () => {
    expect(shelfContent(null, mirror)).toBeNull();
    expect(shelfContent({ type: 'chord', step: 0 }, mirror)).toBeNull();
    mirror.receive({ type: 'song', rows: [songRow], selected: null, can_add: true });
    mirror.receive({ type: 'harmony', pattern: 0, chords: [], openings: [], notes: [], palette });
    flush();
    expect(shelfContent({ type: 'section' }, mirror)).toBeNull();
    mirror.receive({ type: 'song', rows: [songRow], selected: 0, can_add: true });
    flush();
    expect(shelfContent({ type: 'section' }, mirror)).toEqual({ type: 'section', row: songRow });
    expect(shelfContent({ type: 'chord', step: 16 }, mirror)).toEqual({ type: 'chord', step: 16 });
  });

  it('holds the offers of the current pattern, place by place, and puts them on the shelf', () => {
    const offer: OfferView = {
      offer: 3,
      technique: 'Ghost notes',
      plain: 'Quiet hits.',
      spice: 'safe',
      reason: 'Your Snare lands on beat 2 & 4.',
      summary: 'Snare',
      writes: { type: 'hits', track: 0, hits: [{ row: 1, step: 3, velocity: 32, change: 'added' }] },
      action: { type: 'take_offer', place: { type: 'drums', track: 0 }, offer: 3 },
    };
    const drums: OfferPlace = { type: 'drums', track: 0 };
    mirror.receive({
      type: 'offers',
      pattern: 0,
      lanes: [
        { place: { type: 'chords' }, offers: [], crowded: false },
        { place: drums, offers: [offer], crowded: false },
      ],
    });
    flush();
    expect(mirror.offersAt(drums)).toEqual([offer]);
    expect(mirror.laneAt(drums)?.crowded).toBe(false);
    expect(mirror.laneAt({ type: 'melody', track: 0 })).toBeNull();
    expect(mirror.offersAt({ type: 'chords' })).toEqual([]);
    expect(mirror.offersAt({ type: 'drums', track: 1 })).toBeNull();
    expect(mirror.offersAt({ type: 'bass', track: 0 })).toBeNull();
    expect(shelfContent({ type: 'offers', place: drums }, mirror)).toEqual({ type: 'offers', place: drums });
    expect(shelfContent({ type: 'offers', place: { type: 'melody', track: 0 } }, mirror)).toBeNull();
    const meta = mirror.meta();
    if (meta === null) throw new Error('the song has no meta');
    mirror.receive({ ...meta, type: 'project_meta', current_pattern: 1, patterns: [0, 1] });
    flush();
    expect(mirror.offersAt(drums)).toBeNull();
    mirror.receive({ type: 'song_closed' });
    flush();
    expect(mirror.offers()).toBeNull();
  });

  it('forgets the song when it closes', () => {
    mirror.receive({ type: 'song_closed' });
    flush();
    expect(mirror.song()).toBeNull();
    expect(mirror.pattern()).toBeUndefined();
    expect(mirror.step(0, 0, 0)).toBeUndefined();
  });
});

describe('steps drawn ahead of the editor', () => {
  const key = { track: 0, row: 0, step: 9 };

  it('show at once and hand over when the editor agrees', () => {
    mirror.ahead.set(key, PLACED, 1);
    flush();
    expect(mirror.isOn(key)).toBe(true);
    mirror.receive({ type: 'clip', clip: 7, steps: [hit(9, 100)] });
    mirror.receive({ type: 'clip', clip: 7, steps: [] });
    flush();
    expect(mirror.isOn(key)).toBe(false);
  });

  it('survive events that are still behind', () => {
    mirror.ahead.set(key, PLACED, 1);
    mirror.receive({ type: 'clip', clip: 7, steps: [hit(0, 100)] });
    flush();
    expect(mirror.isOn(key)).toBe(true);
  });

  it('snap back when the gesture is rejected', () => {
    mirror.ahead.set(key, PLACED, 5);
    mirror.receive({ type: 'rejected', reason: { type: 'limit_reached', limit: 'notes' }, gesture_id: 5, turn: null });
    flush();
    expect(mirror.isOn(key)).toBe(false);
  });

  it('stay when it is the agent that was refused, and the person is not told', () => {
    const told: string[] = [];
    const forget = mirror.onRejected((rejected) => told.push(rejected.reason.type));
    mirror.ahead.set(key, PLACED, 5);
    mirror.receive({ type: 'rejected', reason: { type: 'unknown_song' }, gesture_id: 5, turn: 2 });
    flush();
    forget();
    expect(mirror.isOn(key)).toBe(true);
    expect(told).toEqual([]);
  });

  it('read one pitch of a chord', () => {
    const chord = hit(2, 70);
    chord.notes.push(note(40, 55));
    mirror.receive({ type: 'clip', clip: 7, steps: [chord] });
    flush();
    expect(mirror.level({ track: 0, row: 0, step: 2, pitch: 40 })).toBeCloseTo(55 / 127);
    expect(mirror.isOn({ track: 0, row: 0, step: 2, pitch: 41 })).toBe(false);
  });
});

it('draws a note at the length being dragged until the editor agrees', () => {
  const key = { track: 0, row: 0, step: 0, pitch: 36 };
  mirror.lengthsAhead.set(key, 2.9, 3);
  flush();
  expect(mirror.length(0, 0, 36)).toBe(2.9);
  mirror.receive({ type: 'rejected', reason: { type: 'out_of_range' }, gesture_id: 3, turn: null });
  flush();
  expect(mirror.length(0, 0, 36)).toBe(1);
});

function moved(velocity: number): void {
  mirror.receive({ type: 'clip', clip: 7, steps: [hit(0, velocity), hit(4, 60)] });
  flush();
}

describe('a dragged value', () => {
  const key = { track: 0, row: 0, step: 0 };
  const loud = { on: true, level: 0.62 };

  it('stays where the pointer put it until the drag ends, then is the nearest the editor has', () => {
    mirror.ahead.set(key, loud, 2);
    moved(79);
    expect(mirror.level(key)).toBe(0.62);
    mirror.ahead.release(2);
    flush();
    expect(mirror.level(key)).toBeCloseTo(79 / 127);
  });

  it('keeps its place after the drag while events are still behind', () => {
    mirror.ahead.set(key, loud, 2);
    mirror.ahead.release(2);
    moved(100);
    expect(mirror.level(key)).toBe(0.62);
    moved(79);
    expect(mirror.level(key)).toBeCloseTo(79 / 127);
  });

  it('is off only when the step was cleared', () => {
    mirror.ahead.set(key, { on: true, level: 0 }, 2);
    flush();
    expect(mirror.isOn(key)).toBe(true);
    mirror.ahead.set(key, OFF, 2);
    flush();
    expect(mirror.isOn(key)).toBe(false);
  });
});

it('remembers only recent rejections', () => {
  const reject = (gesture: number): void => {
    mirror.receive({ type: 'rejected', reason: { type: 'unknown_step' }, gesture_id: gesture, turn: null });
  };
  for (let gesture = 1; gesture <= 1_000; gesture++) reject(gesture);
  expect(mirror.wasRejected(1_000)).toBe(true);
  expect(mirror.wasRejected(1)).toBe(false);
});

describe('the buses, the master and the export', () => {
  const reverb: FxView = {
    module: 'lp.reverb',
    available: true,
    bypass: false,
    wet: 1,
    sidechain: 0,
    preset: 'reverb/init',
    params: [{ param: 0, value: 0.5 }],
  };

  it('are kept as the Editor sends them', () => {
    mirror.receive({ type: 'bus', bus: 1, inserts: [reverb], eq: [] });
    mirror.receive({ type: 'bus', bus: 0, inserts: [], eq: [{ param: 1, value: 0.2 }] });
    mirror.receive({ type: 'master', inserts: [reverb], eq: [] });
    flush();
    expect(mirror.buses().map((bus) => bus.bus)).toEqual([0, 1]);
    expect(mirror.bus(1)?.inserts[0]).toEqual(reverb);
    expect(mirror.bus(0)?.eq).toEqual([{ param: 1, value: 0.2 }]);
    expect(mirror.master()?.inserts[0]?.sidechain).toBe(0);
  });

  it('do not outlive the song, except for an export in progress', () => {
    mirror.receive({ type: 'bus', bus: 0, inserts: [reverb], eq: [] });
    mirror.receive({ type: 'master', inserts: [reverb], eq: [] });
    mirror.receive({
      type: 'export',
      status: { type: 'rendering', song: 1, percent: 3, ringing: false },
    });
    mirror.receive({ type: 'song_closed' });
    flush();
    expect(mirror.buses()).toEqual([]);
    expect(mirror.master()).toBeNull();
    expect(mirror.exporting()).toEqual({ type: 'rendering', song: 1, percent: 3, ringing: false });
  });
});

describe('what the agent asks the person', () => {
  it('waits in the mirror until it is answered, also when the song is closed', () => {
    expect(mirror.request()).toBeNull();
    mirror.receive({
      type: 'approval',
      approval: {
        type: 'pending',
        request: 4,
        turn: 2,
        action: { type: 'delete_song', song: 3 },
        description: 'Deletes a song.',
        subject: 'Night drive',
      },
    });
    mirror.receive({ type: 'song_closed' });
    flush();
    expect(mirror.request()).toEqual({
      request: 4,
      action: { type: 'delete_song', song: 3 },
      description: 'Deletes a song.',
      subject: 'Night drive',
    });
    mirror.receive({
      type: 'approval',
      approval: { type: 'answered', request: 4, turn: 2, answer: 'dropped' },
    });
    flush();
    expect(mirror.request()).toBeNull();
  });
});
