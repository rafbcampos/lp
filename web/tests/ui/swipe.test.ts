import { expect, it } from 'vitest';
import { Swipe } from '../../src/ui/state/swipe.ts';

it('turns once per press, in the direction of the drag', () => {
  const swipe = new Swipe(40);
  swipe.press(1, 100);
  expect(swipe.drag(1, 70)).toBe(0);
  expect(swipe.drag(1, 60)).toBe(1);
  expect(swipe.drag(1, 0)).toBe(0);
  swipe.press(1, 100);
  expect(swipe.drag(1, 140)).toBe(-1);
});

it('ends with the press', () => {
  const swipe = new Swipe(40);
  swipe.press(1, 100);
  swipe.release(1);
  expect(swipe.drag(1, 0)).toBe(0);
});

it('follows only the pointer that pressed', () => {
  const swipe = new Swipe(40);
  swipe.press(1, 100);
  swipe.release(2);
  expect(swipe.drag(2, 0)).toBe(0);
  expect(swipe.drag(1, 0)).toBe(1);
});
