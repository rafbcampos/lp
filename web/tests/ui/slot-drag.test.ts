import { describe, expect, it } from 'vitest';
import { SlotDrag } from '../../src/ui/state/slot-drag.ts';

const CENTRES = [50, 150, 250];

describe('dragging an effect along its chain', () => {
  it('is a tap until it has really moved', () => {
    const drag = new SlotDrag(0, CENTRES, 10);
    drag.to(15);
    expect(drag.moved()).toBe(false);
    drag.to(30);
    expect(drag.moved()).toBe(true);
    drag.to(10);
    expect(drag.moved()).toBe(true);
  });

  it('lands in the slot it is nearest to', () => {
    const drag = new SlotDrag(0, CENTRES, 50);
    drag.to(90);
    expect(drag.target()).toBe(0);
    drag.to(120);
    expect(drag.target()).toBe(1);
    drag.to(900);
    expect(drag.target()).toBe(2);
  });

  it('is measured from where it was picked up', () => {
    const drag = new SlotDrag(1, CENTRES, 180);
    drag.to(140);
    expect(drag.target()).toBe(1);
    drag.to(120);
    expect(drag.target()).toBe(0);
  });

  it('makes room by moving the ones it passes', () => {
    const drag = new SlotDrag(0, CENTRES, 50);
    drag.to(250);
    expect([0, 1, 2].map((slot) => drag.shiftOf(slot))).toEqual([200, -100, -100]);
    drag.to(150);
    expect([0, 1, 2].map((slot) => drag.shiftOf(slot))).toEqual([100, -100, 0]);
  });

  it('makes room the other way when it goes back along the chain', () => {
    const drag = new SlotDrag(2, CENTRES, 250);
    drag.to(60);
    expect([0, 1, 2].map((slot) => drag.shiftOf(slot))).toEqual([100, 100, -190]);
  });

  it('rests in its new slot once dropped', () => {
    const drag = new SlotDrag(2, CENTRES, 250);
    drag.to(60);
    expect([0, 1, 2].map((slot) => drag.restOf(slot))).toEqual([100, 100, -200]);
  });
});
