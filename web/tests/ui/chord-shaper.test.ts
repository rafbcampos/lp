import { describe, expect, it } from 'vitest';
import type { ChordKind, ShapeTone } from '../../src/generated/protocol.ts';
import { kindMove, roved, toneHelp, toneMove, toneWord } from '../../src/ui/state/chord-shaper.ts';

const WORDS = {
  adding: 'adding {note} makes {chord}',
  removing: 'removing {note} makes {chord}',
  root_stays: '{note} is the root, so it stays.',
  added: 'added',
  outside_key: 'outside the key',
  notes: { word: 'Notes', about: 'Tap one to add it.' },
};

function tone(over: Partial<ShapeTone>): ShapeTone {
  return { pitch: 'as', name: 'B♭', sounds: false, role: null, added: false, in_key: false, makes: 'C7', ...over };
}

describe('what a tap on a tone would do', () => {
  it('names the chord a silent tone would make', () => {
    expect(toneMove(WORDS, tone({}))).toBe('adding B♭ makes C7');
  });

  it('names the chord left when a sounding tone is taken out', () => {
    expect(toneMove(WORDS, tone({ pitch: 'e', name: 'E', sounds: true, makes: 'C5' }))).toBe(
      'removing E makes C5',
    );
  });

  it('says the root stays when the Editor offers no chord for it', () => {
    expect(toneMove(WORDS, tone({ pitch: 'c', name: 'C', sounds: true, makes: null }))).toBe(
      'C is the root, so it stays.',
    );
  });
});

describe('what a tap on a kind would do', () => {
  it('names the kind and the chord it would make', () => {
    const minor: ChordKind = { quality: 'minor', name: 'Cm6/E', word: 'minor', about: 'Darker.', current: false };
    expect(kindMove({ becoming: '{kind} makes {chord}' }, minor)).toBe('minor makes Cm6/E');
  });
});

describe('the help for a tone', () => {
  it('opens with the move as a sentence, flags a note from outside the key, and ends on what the notes are', () => {
    expect(toneHelp(WORDS, tone({}))).toBe('Adding B♭ makes C7. Outside the key. Tap one to add it.');
  });

  it('says nothing about the key for a note inside it and does not double a full stop', () => {
    expect(toneHelp(WORDS, tone({ pitch: 'c', name: 'C', sounds: true, in_key: true, makes: null }))).toBe(
      'C is the root, so it stays. Tap one to add it.',
    );
  });
});

describe('the word under a tone', () => {
  it('is its place in the chord when it has one', () => {
    expect(toneWord(WORDS, tone({ sounds: true, role: 'seventh' }))).toBe('seventh');
  });

  it('is the word for an added note when the chord gives it no place', () => {
    expect(toneWord(WORDS, tone({ sounds: true, added: true }))).toBe('added');
  });

  it('is empty for a tone that does not sound', () => {
    expect(toneWord(WORDS, tone({}))).toBe('');
  });
});

describe('moving along a row by keyboard', () => {
  it('steps to the neighbour and stops at either end', () => {
    expect(roved('ArrowRight', 3, 12)).toBe(4);
    expect(roved('ArrowLeft', 3, 12)).toBe(2);
    expect(roved('ArrowRight', 11, 12)).toBe(11);
    expect(roved('ArrowLeft', 0, 12)).toBe(0);
  });

  it('jumps to the ends with Home and End', () => {
    expect(roved('Home', 5, 12)).toBe(0);
    expect(roved('End', 5, 12)).toBe(11);
  });

  it('leaves every other key alone', () => {
    expect(roved('Enter', 5, 12)).toBeNull();
    expect(roved('ArrowDown', 5, 12)).toBeNull();
  });
});
