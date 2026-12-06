import { describe, expect, it } from 'vitest';
import { LengthDrag, steppedLength } from '../../src/ui/state/note-length.ts';

describe('dragging a note end', () => {
  it('snaps to whole steps of the grid', () => {
    const drag = new LengthDrag(1);
    expect(drag.move(0.3, false)).toBe(1);
    expect(drag.move(0.4, false)).toBe(2);
    expect(drag.move(1.6, false)).toBe(3);
  });

  it('never makes a note shorter than one step without the fine modifier', () => {
    const drag = new LengthDrag(2);
    expect(drag.move(-5, false)).toBe(1);
  });

  it('follows the pointer to the quarter step while fine', () => {
    const drag = new LengthDrag(1);
    expect(drag.move(0.3, true)).toBe(1.25);
    expect(drag.move(-1.2, true)).toBe(0.25);
  });

  it('keeps where the pointer is when fine is pressed or let go mid-drag', () => {
    const drag = new LengthDrag(1);
    expect(drag.move(1.1, true)).toBe(2);
    expect(drag.move(0.2, false)).toBe(2);
    expect(drag.move(0.2, true)).toBe(2.5);
    expect(drag.move(0.2, false)).toBe(3);
  });
});

describe('stepping a note length', () => {
  it('goes by whole steps', () => {
    expect(steppedLength(1, 1, false)).toBe(2);
    expect(steppedLength(3, -1, false)).toBe(2);
  });

  it('goes to the next whole step from between steps', () => {
    expect(steppedLength(1.5, 1, false)).toBe(2);
    expect(steppedLength(1.5, -1, false)).toBe(1);
    expect(steppedLength(0.25, 1, false)).toBe(1);
  });

  it('goes by quarter steps when fine', () => {
    expect(steppedLength(1, 1, true)).toBe(1.25);
    expect(steppedLength(1.3, -1, true)).toBe(1.25);
    expect(steppedLength(0.25, -1, true)).toBe(0.25);
  });

  it('goes by quarter steps below one step, where no whole step is left', () => {
    expect(steppedLength(1, -1, false)).toBe(0.75);
    expect(steppedLength(0.25, -1, false)).toBe(0.25);
  });
});
