import { describe, expect, it } from 'vitest';
import { HeldNotes } from '../../src/ui/state/held.ts';

const note = { track: 1, row: 0, pitch: 60 };

describe('held notes', () => {
  it('sound once however many sources hold them, and end with the last', () => {
    const held = new HeldNotes();
    expect(held.press('pointer:1', note)).toBe(true);
    expect(held.press('key:KeyA', note)).toBe(false);
    expect(held.release('pointer:1')).toBeNull();
    expect(held.release('key:KeyA')).toEqual(note);
  });

  it('give each source one note, the one it started', () => {
    const held = new HeldNotes();
    held.press('pointer:1', note);
    expect(held.press('pointer:1', { ...note, pitch: 62 })).toBe(false);
    expect(held.release('pointer:1')).toEqual(note);
    expect(held.release('pointer:1')).toBeNull();
  });

  it('tell apart tracks, rows and pitches', () => {
    const held = new HeldNotes();
    held.press('a', note);
    expect(held.press('b', { ...note, track: 2 })).toBe(true);
    expect(held.press('c', { ...note, row: 1 })).toBe(true);
    expect(held.notes()).toHaveLength(3);
  });
});

it('names the sources of one kind, so others can stay held', () => {
  const held = new HeldNotes();
  held.press('key:KeyA', { track: 0, row: 0, pitch: 60 });
  held.press('midi:k1:64', { track: 0, row: 0, pitch: 64 });
  held.press('pointer:3', { track: 0, row: 0, pitch: 67 });
  expect(held.sourcesOf(['key:', 'pointer:'])).toEqual(['key:KeyA', 'pointer:3']);
});
