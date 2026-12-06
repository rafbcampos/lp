import { effectsWords } from '../support/effects-words.ts';
import { describe, expect, it } from 'vitest';
import { sampleWords } from '../support/sample-words.ts';
import type {
  Catalog,
  Lock,
  LockView,
  ModuleView,
  ParamTarget,
  ParamView,
  StepView,
} from '../../src/generated/protocol.ts';
import {
  knobStep,
  lockAction,
  lockIdentity,
  type LockPlace,
  MARK_PLACES,
  lockMarks,
  lockOn,
  lockTarget,
  lockWords,
  overlaid,
  relockAction,
} from '../../src/ui/state/step-locks.ts';

function param(id: number, main: boolean, name = String(id)): ParamView {
  return {
    param: id,
    name,
    unit: 'percent',
    min: 0,
    max: 100,
    curve: 'linear',
    default: 0.5,
    steps: null,
    labels: [],
    main,
    visual: 'level',
    help: { what: '', listen: '', when: '' },
  };
}

function module(id: string, params: ParamView[], pages: ModuleView['pages'] = []): ModuleView {
  return { id, name: id, kind: 'source', teaches: '', help: null, one_shot: false, sidechain: false, cost: 'heavy', pages, params };
}

const drum = module(
  'lp.drum',
  [param(0, true), param(1, true), param(2, true), param(3, true), param(4, false), param(5, false)],
  [
    { name: 'Body', owner: 'module', params: [4, 5], part: 0, parts: 1 },
    { name: 'Amp', owner: 'shell', params: [1, 2], part: 0, parts: 1 },
  ],
);
const shell = module('lp.shell', [param(0, false), param(1, false), param(2, false)]);
const mix = module('lp.mix', [param(0, true), param(1, true), param(2, false), param(3, false)]);
const eq = module('lp.eq', [
  param(0, false),
  param(1, true),
  param(2, false),
  param(3, false),
  param(4, true),
  param(5, false),
]);
const help = { what: '', listen: '', when: '' };
const places = { chords: '', scale: '', bass: '', melody: '', drums: '' };
const word = { word: '', about: '' };
const catalog: Catalog = {
  modules: [drum],
  shell,
  mix,
  eq,
  lfo: module('lp.lfo', [param(0, true), param(1, true)]),
  envelope: module('lp.envelope', [param(0, true)]),
  step: module('lp.step', []),
  commands: [],
  conditions: [],
  step_help: { condition: help, gate: help, instrument: help, ramp: help, random: help },
  presets: [],
  kits: [],
  purposes: [],
  drum_loops: [],
  scales: [],
  meters: [],
  insert_slots: 4,
  load_near: 0.6,
  load_sheds_from: 0.8,
  slot_help: { wet: help, bypass: help, sidechain: help },
  control_hints: { turn: '', tempo: '', follow: '', bar: '', bars: '', pattern: '' },
  tempo_min_cbpm: 4_000,
  tempo_max_cbpm: 30_000,
  agent: { allows: '', asks: '', failed: '' },
  offer_words: {
    spice: { safe: '', warm: '', bold: '', surprising: '' },
    open: places,
    titles: places,
    waiting: places,
    more: '',
    keep: '',
    taken: '',
    fills: '',
    crowded: '',
  },
  loop_words: { elsewhere: '', replaces: '', replaced: '' },
  sample_words: sampleWords(),
  roles: [],
  chord_words: {
    guide: {
      root: '',
      member: '',
      bass: '',
      scale: '',
      members: {
        root: '',
        second: '',
        third: '',
        fourth: '',
        fifth: '',
        sixth: '',
        seventh: '',
        ninth: '',
      },
    },
    board: { guide: '', write: '', write_all: '', split: '', remove: '' },
    part: { tab: '', register: word, spread: word, close: '', open: '', lower: '', higher: '' },
    functions: { home: word, away: word, tense: word },
    borrowed: word,
    colours: {
      seventh: word,
      ninth: word,
      sus2: word,
      sus4: word,
      third_in_bass: word,
      fifth_in_bass: word,
    },
    lane: { open: '', numeral: '' },
    shaper: {
      notes: word,
      lowest: word,
      adding: '',
      removing: '',
      root_stays: '',
      added: '',
      outside_key: '',
      hear: '',
      back: word,
      instead: word,
      kind: word,
      becoming: '',
      kinds: { major: word, minor: word },
      below: { root: '', second: '', fourth: '', sixth: '', seventh: '', ninth: '', other: '' },
      said: {
        quality: {
          major: '',
          minor: '',
          diminished: '',
          augmented: '',
          sus2: '',
          sus4: '',
          major7: '',
          minor7: '',
          dominant7: '',
          half_diminished7: '',
          diminished7: '',
          major9: '',
          minor9: '',
          dominant9: '',
        },
        added: {
          flat_ninth: '',
          second: '',
          ninth: '',
          minor_third: '',
          sharp_ninth: '',
          major_third: '',
          fourth: '',
          flat_fifth: '',
          sharp_fourth: '',
          fifth: '',
          sharp_fifth: '',
          flat_sixth: '',
          sixth: '',
          flat_seventh: '',
          major_seventh: '',
        },
        removed: { third: '', fifth: '', other: '' },
        below: { third: '', fifth: '', seventh: '', tone: '', outside: '' },
        whole: {
          shape: '',
          and: '',
          bare: '',
          base: {
            major: '',
            minor: '',
            diminished: '',
            augmented: '',
            sus2: '',
            sus4: '',
            major7: '',
            minor7: '',
            dominant7: '',
            half_diminished7: '',
            diminished7: '',
            major9: '',
            minor9: '',
            dominant9: '',
          },
          added: {
            flat_ninth: '',
            second: '',
            ninth: '',
            minor_third: '',
            sharp_ninth: '',
            major_third: '',
            fourth: '',
            flat_fifth: '',
            sharp_fourth: '',
            fifth: '',
            sharp_fifth: '',
            flat_sixth: '',
            sixth: '',
            flat_seventh: '',
            major_seventh: '',
          },
          removed: { third: '', fifth: '', other: '' },
        },
      },
    },
  },
  screen_words: {
    track_menu: { remove: '', removes: '', make_unique: '', shared: '', remove_row: '', removes_row: '', last_row: '' },
    here: {
      overview: '',
      kit_editor: '',
      pitch_editor: '',
      chords_track: '',
      chord_board: '',
      section: '',
      ideas: '',
      synth: '',
      sampler: '',
      effects: '',
    },
    loop_menu: { genres: '', all: '' },
    pitch_window: {
      higher: '',
      lower: '',
      higher_about: '',
      lower_about: '',
      notes_above: '',
      notes_below: '',
      range: '',
      range_about: '',
      shown: '',
    },
    effects: effectsWords,
  },
};

function lock(target: ParamTarget, id: number, value = 0.5, mode: Lock['mode'] = 'absolute'): Lock {
  return { target, param: id, value, mode, ramp: false, random: 0 };
}

function view(held: Lock, described: string): LockView {
  return { lock: held, shown: held.value, name: 'Tone', owner: 'Drum', module: described };
}

function step(locks: LockView[]): StepView {
  return {
    row: 0,
    step: 0,
    notes: [],
    instrument: null,
    probability: 100,
    condition: { type: 'always' },
    condition_text: '',
    params: [],
    locks,
    commands: [],
    strikes: 1,
  };
}

const sound = { track: 2, instrument: 7 };
const all = (): boolean => true;
const middle = (at: number): boolean => at >= 6 && at <= 8;
const source: ParamTarget = { type: 'source' };

describe('which lock a knob writes while a step is selected', () => {
  it('locks the sound, its shell and its modulation only for the instrument the step plays', () => {
    expect(lockTarget({ type: 'instrument_source', instrument: 7, param: 1 }, sound)).toEqual({
      type: 'source',
    });
    expect(lockTarget({ type: 'instrument_shell', instrument: 7, param: 1 }, sound)).toEqual({
      type: 'shell',
    });
    expect(lockTarget({ type: 'instrument_slot', instrument: 7, slot: 2, param: 1 }, sound)).toEqual({
      type: 'mod_slot',
      slot: 2,
    });
    expect(lockTarget({ type: 'instrument_source', instrument: 8, param: 1 }, sound)).toBeNull();
  });

  it('locks the inserts, mix and eq of the step’s own track, and any bus or master insert', () => {
    expect(lockTarget({ type: 'track_insert', track: 2, slot: 1, param: 0 }, sound)).toEqual({
      type: 'insert',
      slot: 1,
    });
    expect(lockTarget({ type: 'track_mix', track: 2, param: 0 }, sound)).toEqual({
      type: 'track_mix',
    });
    expect(lockTarget({ type: 'track_eq', track: 2, param: 0 }, sound)).toEqual({ type: 'track_eq' });
    expect(lockTarget({ type: 'track_insert', track: 3, slot: 1, param: 0 }, sound)).toBeNull();
    expect(lockTarget({ type: 'bus_insert', bus: 1, slot: 0, param: 0 }, sound)).toEqual({
      type: 'bus_insert',
      bus: 1,
      slot: 0,
    });
    expect(lockTarget({ type: 'master_insert', slot: 3, param: 0 }, sound)).toEqual({
      type: 'master_insert',
      slot: 3,
    });
  });

  it('leaves parameters that cannot be locked to change their base value', () => {
    expect(lockTarget({ type: 'kit_row_mix', track: 2, row: 0, param: 0 }, sound)).toBeNull();
    expect(lockTarget({ type: 'bus_eq', bus: 0, param: 0 }, sound)).toBeNull();
    expect(lockTarget({ type: 'master_eq', param: 0 }, sound)).toBeNull();
  });
});

describe('the value a locked knob shows', () => {
  const locked = step([
    view(lock({ type: 'source' }, 1, 0.9), 'lp.drum'),
    view(lock({ type: 'insert', slot: 0 }, 1, 0.1), 'lp.drive'),
    { ...view(lock({ type: 'source' }, 2, -0.2, 'relative'), 'lp.drum'), shown: 0.3 },
  ]);

  it('finds a lock by its target and parameter together', () => {
    expect(lockOn(locked, { type: 'insert', slot: 0 }, 1)?.lock.value).toBe(0.1);
    expect(lockOn(locked, { type: 'insert', slot: 1 }, 1)).toBeUndefined();
    expect(lockOn(undefined, { type: 'source' }, 1)).toBeUndefined();
  });

  it('pictures the sound with the locks of the selected step laid over it', () => {
    const base = [
      { param: 0, value: 0.3 },
      { param: 1, value: 0.4 },
      { param: 2, value: 0.5 },
    ];
    expect(overlaid(base, locked, { type: 'source' })).toEqual([
      { param: 0, value: 0.3 },
      { param: 1, value: 0.9 },
      { param: 2, value: 0.3 },
    ]);
    expect(overlaid(base, undefined, { type: 'source' })).toBe(base);
  });

  it('stands for the last step of a ramp and the first step otherwise, among the steps that exist', () => {
    const place = {
      anchor: { track: 0, row: 0, step: 7 },
      span: { track: 0, row: 0, first: 4, last: 9 },
      target: source,
    };
    expect(knobStep({ ...place, way: 'ramp' }, all)).toBe(9);
    expect(knobStep({ ...place, way: 'same' }, all)).toBe(4);
    expect(knobStep({ ...place, way: 'ramp' }, middle)).toBe(8);
    expect(knobStep({ ...place, way: 'same' }, middle)).toBe(6);
    expect(knobStep({ ...place, way: 'same' }, () => false)).toBe(7);
  });

  it('says a lock in real units as it is heard, with how it moves and how far it may stray', () => {
    const tone = param(1, true);
    const absolute = view(lock({ type: 'source' }, 1, 0.35), 'lp.drum');
    const moved = { ...view(lock({ type: 'source' }, 1, 0.2, 'relative'), 'lp.drum'), shown: 0.7 };
    expect(lockWords(tone, absolute)).toBe('35.0%');
    expect(lockWords(tone, moved)).toBe('moved to 70.0%');
    expect(
      lockWords(tone, { ...absolute, lock: { ...absolute.lock, ramp: true, random: 0.1 } }),
    ).toBe('35.0%, give or take 10%, glides on');
  });
});

describe('the action that changes a lock already held', () => {
  const place: LockPlace = {
    anchor: { track: 0, row: 2, step: 7 },
    span: { track: 0, row: 2, first: 7, last: 7 },
    target: source,
    way: 'same',
  };

  it('keeps a moved lock moved, sending the turned value for the Editor to measure', () => {
    expect(relockAction(place, 'relative', 4, 0.6, 3)).toEqual({
      type: 'write_locks',
      track: 0,
      row: 2,
      step: 7,
      to: 7,
      target: source,
      param: 4,
      to_value: 0.6,
      mode: 'relative',
      gesture_id: 3,
    });
  });

  it('writes a fixed lock as the turned value, and a range the way the strip says', () => {
    expect(relockAction(place, 'absolute', 4, 0.6, 3)).toEqual(lockAction(place, 4, 0.6, 3));
    const range = { ...place, span: { ...place.span, last: 9 } };
    expect(relockAction(range, 'relative', 4, 0.6, 3)).toEqual(lockAction(range, 4, 0.6, 3));
  });
});

describe('the mark a lock leaves on its step', () => {
  it('gives a main knob the colour and shape it has on its page', () => {
    expect(lockIdentity(catalog, view(lock({ type: 'source' }, 2), 'lp.drum'))).toEqual({
      hue: 'terracotta',
      marker: 2,
    });
  });

  it('gives a deeper knob the colour and shape it has on the page that holds it', () => {
    expect(lockIdentity(catalog, view(lock({ type: 'source' }, 5), 'lp.drum'))).toEqual({
      hue: 'ochre',
      marker: 5,
    });
    expect(lockIdentity(catalog, view(lock({ type: 'shell' }, 2), 'lp.shell'))).toEqual({
      hue: 'ochre',
      marker: 5,
    });
  });

  it('marks a mix knob by its place and an eq knob by its band', () => {
    expect(lockIdentity(catalog, view(lock({ type: 'track_mix' }, 1), 'lp.mix'))).toEqual({
      hue: 'ochre',
      marker: 1,
    });
    expect(lockIdentity(catalog, view(lock({ type: 'track_eq' }, 5), 'lp.eq'))).toEqual({
      hue: 'ochre',
      marker: 1,
    });
  });

  const five = [
    view(lock({ type: 'track_mix' }, 0), 'lp.mix'),
    view(lock({ type: 'source' }, 0), 'lp.drum'),
    view(lock({ type: 'source' }, 2), 'lp.drum'),
    view(lock({ type: 'track_eq' }, 1), 'lp.eq'),
    view(lock({ type: 'shell' }, 1), 'lp.shell'),
  ];

  it('keeps each main knob in its own corner and puts other locks in the free places', () => {
    const { marks, more } = lockMarks(catalog, step(five));
    expect(marks.map(({ id, place }) => `${id}@${place}`)).toEqual([
      'source-0@0',
      'source-2@2',
      'track_mix-0@1',
      'track_eq-1@3',
      'shell-1@4',
    ]);
    expect(more).toBe(0);
  });

  it('marks every lock while the tile has a place for each', () => {
    const six = [...five, view(lock({ type: 'insert', slot: 0 }, 0), 'lp.drum')];
    const { marks, more } = lockMarks(catalog, step(six));
    expect(marks).toHaveLength(MARK_PLACES);
    expect(new Set(marks.map(({ place }) => place)).size).toBe(MARK_PLACES);
    expect(more).toBe(0);
  });

  it('gives the last place to the count of the locks it cannot mark', () => {
    const eight = [
      ...five,
      view(lock({ type: 'insert', slot: 0 }, 0), 'lp.drum'),
      view(lock({ type: 'insert', slot: 1 }, 0), 'lp.drum'),
      view(lock({ type: 'source' }, 3), 'lp.drum'),
    ];
    const { marks, more } = lockMarks(catalog, step(eight));
    expect(marks).toHaveLength(MARK_PLACES - 1);
    expect(marks.map(({ place }) => place)).not.toContain(MARK_PLACES - 1);
    expect(marks.slice(0, 3).map(({ id, place }) => `${id}@${place}`)).toEqual([
      'source-0@0',
      'source-2@2',
      'source-3@3',
    ]);
    expect(more).toBe(3);
  });

  it('leaves a step without locks unmarked', () => {
    expect(lockMarks(catalog, step([]))).toEqual({ marks: [], more: 0 });
    expect(lockMarks(catalog, undefined)).toEqual({ marks: [], more: 0 });
  });
});
