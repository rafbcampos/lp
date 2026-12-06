import { describe, expect, it } from 'vitest';
import type {
  Condition,
  ModuleView,
  NoteView,
  ParamView,
  StepView,
  TrackGrid,
} from '../../src/generated/protocol.ts';
import {
  commandWords,
  conditionId,
  gateWords,
  levelWords,
  sameCondition,
  sometimesWords,
  spanName,
  stepPlace,
} from '../../src/ui/state/step-words.ts';

function grid(bars: number): TrackGrid {
  return {
    clip: 0,
    shared: false,
    step: 'sixteenth',
    step_ticks: 24,
    steps: bars * 16,
    steps_per_bar: 16,
    bar_starts: Array.from({ length: bars }, (_, bar) => bar * 16),
    group_starts: [],
    columns: Array.from({ length: bars * 16 }, (_, column) => column),
    takes_any_meter: false,
  };
}

function note(level: number, gate: number): NoteView {
  return { pitch: 60, velocity: 100, level, gate_ticks: 0, gate_steps: gate, offset_ticks: 0 };
}

function control(id: number, labels: string[]): ParamView {
  return {
    param: id,
    name: String(id),
    unit: 'none',
    min: 0,
    max: labels.length - 1,
    curve: 'linear',
    default: 0.5,
    steps: labels.length,
    labels,
    main: true,
    visual: 'level',
    help: { what: '', listen: '', when: '' },
  };
}

const span = { track: 0, row: 0, first: 4, last: 4 };

describe('where a step is, in words', () => {
  it('counts from one inside its bar and names the bar only when there are several', () => {
    expect(stepPlace(grid(1), 4)).toEqual({ bar: null, inBar: 5 });
    expect(stepPlace(grid(2), 20)).toEqual({ bar: 2, inBar: 5 });
    expect(spanName(grid(1), span)).toBe('step 5');
    expect(spanName(grid(2), { ...span, first: 20, last: 20 })).toBe('bar 2, step 5');
  });

  it('names a range by its first and last step', () => {
    expect(spanName(grid(1), { ...span, last: 7 })).toBe('steps 5 to 8');
    expect(spanName(grid(2), { ...span, first: 18, last: 21 })).toBe('bar 2, steps 3 to 6');
    expect(spanName(grid(2), { ...span, first: 12, last: 19 })).toBe(
      'bar 1 step 13 to bar 2 step 4',
    );
  });
});

describe('what a step holds, in words', () => {
  it('shows the loudest note as the velocity of the step', () => {
    expect(levelWords([note(0.4, 1), note(0.8, 1)])).toBe('80%');
    expect(levelWords([])).toBe('0%');
  });

  it('shows one length when the notes agree and the spread when they do not', () => {
    expect(gateWords([note(1, 1)])).toBe('1 step');
    expect(gateWords([note(1, 1.5), note(1, 1.5)])).toBe('1.5 steps');
    expect(gateWords([note(1, 0.5), note(1, 2)])).toBe('0.5 to 2 steps');
  });

  it('tells conditions apart by kind and by their count', () => {
    expect(conditionId({ type: 'nth', play: 1, of: 4 })).toBe('nth-1-4');
    expect(conditionId({ type: 'not_fill' })).toBe('not-fill');
    expect(sameCondition({ type: 'nth', play: 1, of: 4 }, { type: 'nth', play: 1, of: 4 })).toBe(true);
    expect(sameCondition({ type: 'nth', play: 1, of: 4 }, { type: 'nth', play: 2, of: 4 })).toBe(false);
    expect(sameCondition({ type: 'fill' }, { type: 'not_fill' })).toBe(false);
  });

  it('reads a command as the values of its controls, defaults included', () => {
    const arp: ModuleView = {
      id: 'lp.arp',
      name: 'Arp',
      kind: 'effect',
      teaches: '',
      help: null,
      one_shot: false,
      sidechain: false,
      cost: 'light',
      pages: [],
      params: [control(0, ['Up', 'Down', 'Random']), control(1, ['1/8', '1/16', '1/32'])],
    };
    expect(commandWords(arp, { kind: 'arp', params: [{ param: 0, value: 1 }] })).toBe(
      'Random, 1/16',
    );
  });
});

function stepWith(condition: Condition, probability: number, conditionText: string): StepView {
  return {
    row: 0,
    step: 0,
    notes: [note(1, 1)],
    instrument: null,
    probability,
    condition,
    condition_text: conditionText,
    params: [],
    locks: [],
    commands: [],
    strikes: 1,
  };
}

describe('a step that plays only sometimes', () => {
  it('is told apart from one that plays every time', () => {
    expect(sometimesWords(stepWith({ type: 'always' }, 100, 'Every loop'))).toBeNull();
    expect(sometimesWords(undefined)).toBeNull();
  });

  it('says its condition and its chance in words', () => {
    expect(sometimesWords(stepWith({ type: 'fill' }, 100, 'Only in a fill'))).toBe('Only in a fill');
    expect(sometimesWords(stepWith({ type: 'always' }, 40, 'Every loop'))).toBe('40% chance');
    expect(sometimesWords(stepWith({ type: 'nth', play: 1, of: 4 }, 50, '1 in 4 loops'))).toBe(
      '1 in 4 loops, 50% chance',
    );
  });
});
