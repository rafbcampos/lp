import { expect, it } from 'vitest';
import { type PitchWindow, canGo, hiddenNotes, topAround, towards } from '../../src/ui/state/pitch-window.ts';

const shown: PitchWindow = { top: 20, room: 8, rows: 75 };

it('counts the notes above and below the rows in view and finds the nearest on each side', () => {
  expect(hiddenNotes([3, 18, 18, 20, 27, 28, 40], shown)).toEqual({
    above: 3,
    below: 2,
    nearestAbove: 18,
    nearestBelow: 28,
  });
  expect(hiddenNotes([20, 27], shown)).toEqual({ above: 0, below: 0, nearestAbove: null, nearestBelow: null });
});

it('goes to the nearest hidden note and shows what lies beyond it, keeping one row on the side it came from', () => {
  const hidden = hiddenNotes([3, 18, 28, 40], shown);
  expect(towards('higher', shown, hidden)).toBe(12);
  expect(towards('lower', shown, hidden)).toBe(27);
});

it('turns a page that keeps one row in common when no note is hidden that way', () => {
  const none = hiddenNotes([], shown);
  expect(towards('higher', shown, none)).toBe(13);
  expect(towards('lower', shown, none)).toBe(27);
});

it('stops at the highest and the lowest row', () => {
  const none = hiddenNotes([], shown);
  expect(towards('higher', { ...shown, top: 2 }, none)).toBe(0);
  expect(towards('lower', { ...shown, top: 65 }, none)).toBe(67);
  expect(towards('higher', { ...shown, top: 5 }, hiddenNotes([0], { ...shown, top: 5 }))).toBe(0);
  expect(canGo('higher', { ...shown, top: 0 })).toBe(false);
  expect(canGo('lower', { ...shown, top: 67 })).toBe(false);
  expect(canGo('lower', shown)).toBe(true);
});

it('centres the rows in view on the place pointed at along the strip', () => {
  expect(topAround(0.5, shown)).toBe(34);
  expect(topAround(0, shown)).toBe(0);
  expect(topAround(1, shown)).toBe(67);
});
