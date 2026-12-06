import { describe, expect, it } from 'vitest';
import { markText } from '../../src/ui/StageLevel.tsx';
import { AT_REST_READING, type Reading } from '../../src/ui/state/path-levels.ts';
import {
  type SlotSaid,
  costBars,
  costWords,
  fill,
  followLoad,
  isNearLimit,
  isWorthSharing,
  levelWords,
  loadWords,
  orderWords,
  slotWords,
  stageWords,
} from '../../src/ui/state/path-words.ts';
import { effectsWords as words } from '../support/effects-words.ts';

const LIMITS = { near: 0.6, shedsFrom: 0.8 };

function reading(mark: Reading['mark'], change: number, starved = false): Reading {
  return { mark, change, starved };
}

function slot(changes: Partial<SlotSaid>): SlotSaid {
  return {
    name: 'Reverb',
    teaches: 'space around a sound',
    chain: 'track',
    slot: 1,
    before: 'Delay',
    after: null,
    bypass: false,
    wet: 0.3,
    cost: 'medium',
    tracksWithIt: 1,
    reading: AT_REST_READING,
    ...changes,
  };
}

describe('the words of the signal path', () => {
  it('fill the blanks they know and leave the others standing', () => {
    expect(fill('{a} then {b}, {a} again, {c}', { a: 'one', b: 'two' })).toBe(
      'one then two, one again, {c}',
    );
  });

  it('say where an effect sits by its neighbours, or by what feeds the chain and the EQ after it', () => {
    expect(orderWords(words, { chain: 'track', slot: 1, before: 'Delay', after: 'Drive' })).toBe(
      'Second in the chain: it hears Delay and feeds Drive.',
    );
    expect(orderWords(words, { chain: 'track', slot: 0, before: null, after: null })).toBe(
      'First in the chain: it hears the instrument and feeds the EQ.',
    );
    expect(orderWords(words, { chain: 'bus', slot: 0, before: null, after: 'Delay' })).toBe(
      'First in the chain: it hears whatever is sent to this bus and feeds Delay.',
    );
    expect(orderWords(words, { chain: 'master', slot: 3, before: 'Drive', after: null })).toBe(
      'Fourth in the chain: it hears Drive and feeds the EQ.',
    );
  });

  it('say how far the level moved only when that is worth saying', () => {
    expect(levelWords(words, reading('steady', -2))).toBe('');
    expect(levelWords(words, reading('steady', -6.4))).toBe('It comes out 6 dB quieter.');
    expect(levelWords(words, reading('quiet', -23.6))).toBe('It comes out 24 dB quieter.');
    expect(levelWords(words, reading('steady', 9))).toBe('It comes out 9 dB louder.');
    expect(levelWords(words, reading('silent', -Infinity))).toBe(
      'Sound goes in and nothing comes out.',
    );
    expect(levelWords(words, reading('steady', 0, true))).toBe('No sound is reaching it.');
    expect(levelWords(words, reading('hot', 14))).toBe('It leaves above full scale.');
  });

  it('describe an effect by what it is, where it sits, what happened to the level and what it costs', () => {
    expect(slotWords(words, slot({}))).toBe(
      'Reverb: space around a sound. Second in the chain: it hears Delay and feeds the EQ. Medium on the processor.',
    );
    expect(slotWords(words, slot({ reading: reading('quiet', -20) }))).toContain(
      'It comes out 20 dB quieter. Medium',
    );
  });

  it('name the facts it knows beside a loss: switched off, or fully wet', () => {
    const off = slotWords(words, slot({ bypass: true, reading: reading('quiet', -20) }));
    expect(off).toContain('It is switched off.');
    expect(off).not.toContain('quieter');
    const wet = slotWords(words, slot({ wet: 1, reading: reading('silent', -Infinity) }));
    expect(wet).toContain('nothing comes out. It is fully wet.');
    expect(slotWords(words, slot({ wet: 1 }))).not.toContain('fully wet');
    expect(slotWords(words, slot({ wet: 0.5, reading: reading('quiet', -20) }))).not.toContain(
      'fully wet',
    );
    expect(
      slotWords(words, slot({ wet: 1, reading: reading('steady', 0, true) })),
    ).not.toContain('fully wet');
  });

  it('point at a send bus when a costly effect sits on several tracks', () => {
    expect(isWorthSharing('medium', 2)).toBe(true);
    expect(isWorthSharing('heavy', 1)).toBe(false);
    expect(isWorthSharing('light', 5)).toBe(false);
    const shared = slotWords(words, slot({ tracksWithIt: 3 }));
    expect(shared).toContain('Reverb sits on 3 tracks.');
    expect(shared).not.toContain('on the processor');
  });

  it('say a cost in a word and in one to three bars', () => {
    expect(costWords(words, 'heavy')).toBe('Heavy on the processor.');
    expect([costBars('light'), costBars('medium'), costBars('heavy')]).toEqual([1, 2, 3]);
  });

  it('add the reading to what a stage is', () => {
    expect(stageWords(words, 'Level and pan come last.', AT_REST_READING)).toBe(
      'Level and pan come last.',
    );
    expect(stageWords(words, 'Level and pan come last.', reading('quiet', -40))).toBe(
      'Level and pan come last. It comes out 40 dB quieter.',
    );
  });

  it('mark a stage with the drop in decibels, or the word for silence or heat', () => {
    expect(markText('quiet', -23.4, 'Silent', 'Hot')).toBe('−23 dB');
    expect(markText('silent', -Infinity, 'Silent', 'Hot')).toBe('Silent');
    expect(markText('hot', 3, 'Silent', 'Hot')).toBe('Hot');
    expect(markText('steady', -3, 'Silent', 'Hot')).toBe('');
  });
});

describe('the engine load', () => {
  it('is said as a share of time, with a warning before the engine starts dropping notes', () => {
    expect(loadWords(words, 0.234, LIMITS)).toBe('The engine needs 23% of its time.');
    expect(loadWords(words, 0.7, LIMITS)).toBe(
      'The engine needs 70% of its time. The engine is close to its limit.',
    );
    expect(isNearLimit(0.59, LIMITS)).toBe(false);
    expect(isNearLimit(0.6, LIMITS)).toBe(true);
    expect(LIMITS.near).toBeLessThan(LIMITS.shedsFrom);
  });

  it('says so when it was never measured', () => {
    expect(loadWords(words, null, LIMITS)).toBe('No clock to measure with.');
  });

  it('follows the measurement calmly: the first reading at once, later ones by and by', () => {
    expect(followLoad(0, 0.4, 16)).toBe(0.4);
    const soon = followLoad(0.4, 0.8, 16);
    expect(soon).toBeGreaterThan(0.4);
    expect(soon).toBeLessThan(0.45);
    let shown = 0.4;
    for (let frame = 0; frame < 400; frame++) shown = followLoad(shown, 0.8, 16);
    expect(shown).toBeCloseTo(0.8, 2);
  });
});
