import { expect, it } from 'vitest';
import { FOLLOWING, type Follow, type FollowEvent, follow } from '../../src/ui/state/follow.ts';
import { type GridShape, gridPages, pageOf } from '../../src/ui/state/pages.ts';

const fourFour = (bars: number): GridShape => ({
  steps: bars * 16,
  bar_starts: Array.from({ length: bars }, (_, bar) => bar * 16),
  group_starts: Array.from({ length: bars * 4 }, (_, beat) => beat * 4),
});
const eightBars = gridPages(fourFour(8), 16);

function after(events: readonly FollowEvent[], from: Follow = FOLLOWING): Follow {
  return events.reduce(follow, from);
}

const played = (step: number, pages = eightBars): FollowEvent => ({ type: 'played', step, pages });
const turned = (first: number): FollowEvent => ({ type: 'turned', first });

it('turns to the page the playhead is on as it crosses each page boundary', () => {
  const firsts = [0, 15, 16, 31, 32, 47, 48, 127].map((step) => after([played(step)]).first);
  expect(firsts).toEqual([0, 0, 16, 16, 32, 32, 48, 112]);
});

it('stays the same state while the playhead moves inside the shown page', () => {
  const onSecond = after([played(16)]);
  expect(follow(onSecond, played(20))).toBe(onSecond);
});

it('wraps to the first page when the loop comes round', () => {
  expect(after([played(120), played(0)]).first).toBe(0);
});

it('pauses when the person turns a page, and holds it', () => {
  const turnedAway = after([played(3), turned(48)]);
  expect(turnedAway).toEqual({ following: false, pressing: false, first: 48 });
  expect(after([played(16), played(70)], turnedAway).first).toBe(48);
});

it('holds even the page the playhead is on, so a page the person chose never turns away under them', () => {
  const onPlaying = after([played(17), turned(16), played(40)]);
  expect(onPlaying).toEqual({ following: false, pressing: false, first: 16 });
});

it('never turns under a press on the steps, and the press pauses following', () => {
  const pressed = after([played(5), { type: 'pressed' }, played(20), played(40)]);
  expect(pressed.first).toBe(0);
  expect(pressed.following).toBe(false);
  expect(after([{ type: 'released' }, played(60)], pressed).first).toBe(0);
});

it('following turned on during a press waits for the release before it turns', () => {
  const held = after([{ type: 'pressed' }, { type: 'toggled' }, played(40)]);
  expect(held.first).toBe(0);
  expect(after([{ type: 'released' }, played(41)], held).first).toBe(32);
});

it('choosing a step pauses following', () => {
  expect(after([played(20), { type: 'kept' }, played(40)]).first).toBe(16);
});

it('the follow control pauses and resumes', () => {
  const off = after([{ type: 'toggled' }, played(40)]);
  expect(off).toEqual({ following: false, pressing: false, first: 0 });
  const on = after([{ type: 'toggled' }, played(41)], off);
  expect(on).toEqual({ following: true, pressing: false, first: 32 });
});

it('a held page stays held across a stop and a new start, until the person asks to follow', () => {
  const stoppedAway = after([turned(64), played(20)]);
  expect(after([played(0), played(1)], stoppedAway)).toEqual({ following: false, pressing: false, first: 64 });
  expect(after([{ type: 'toggled' }, played(1)], stoppedAway)).toEqual(FOLLOWING);
});

it('another pattern starts on its first page, following', () => {
  expect(after([turned(64), { type: 'patterned' }])).toEqual(FOLLOWING);
});

it('follows the pages of a pattern whose length changed', () => {
  const twoBars = gridPages(fourFour(2), 16);
  expect(after([played(100), played(20, twoBars)]).first).toBe(16);
  const pausedPastTheEnd = after([turned(96), played(5, twoBars)]);
  expect(pausedPastTheEnd.following).toBe(false);
  expect(pageOf(twoBars, pausedPastTheEnd.first)).toBe(0);
});

it('follows a twelve-eight bar paged by beat groups and a triplet grid', () => {
  const twelveEight = gridPages(
    { steps: 48, bar_starts: [0, 24], group_starts: [0, 6, 12, 18, 24, 30, 36, 42] },
    16,
  );
  expect(twelveEight.map((page) => page.first)).toEqual([0, 12, 24, 36]);
  expect([11, 12, 30, 47].map((step) => after([played(step, twelveEight)]).first)).toEqual([
    0, 12, 24, 36,
  ]);
  const tripletEighths = gridPages({ steps: 24, bar_starts: [0, 12], group_starts: [0, 3, 6, 9, 12, 15, 18, 21] }, 16);
  expect(after([played(13, tripletEighths)]).first).toBe(12);
});
