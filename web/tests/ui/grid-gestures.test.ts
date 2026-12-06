import { beforeEach, describe, expect, it } from 'vitest';
import { type Cell, GridGestures, type GridTarget } from '../../src/ui/state/grid-gestures.ts';

class FakeGrid implements GridTarget {
  readonly levels = new Map<string, number>();
  readonly log: string[] = [];
  private before: ReadonlyMap<string, number> = new Map();
  readonly holding: string[] = [];
  sticky = '';
  reached = '';
  knobTurned = false;

  isOn(cell: Cell): boolean {
    return this.levels.has(`${cell.row}/${cell.step}`);
  }
  level(cell: Cell): number {
    return this.levels.get(`${cell.row}/${cell.step}`) ?? 0;
  }
  put(cell: Cell, gesture: number): void {
    this.levels.set(`${cell.row}/${cell.step}`, 0.8);
    this.log.push(`put ${cell.row}/${cell.step} g${gesture}`);
  }
  clear(cell: Cell, gesture: number): void {
    this.levels.delete(`${cell.row}/${cell.step}`);
    this.log.push(`clear ${cell.row}/${cell.step} g${gesture}`);
  }
  setLevel(cell: Cell, level: number, gesture: number): void {
    this.levels.set(`${cell.row}/${cell.step}`, level);
    this.log.push(`level ${cell.row}/${cell.step} g${gesture}`);
  }
  finish(): void {
    this.log.push('finish');
  }
  cancel(gesture: number): void {
    this.levels.clear();
    for (const [name, level] of this.before) this.levels.set(name, level);
    this.log.push(`cancel g${gesture}`);
  }
  hold(cell: Cell, _gesture: number): void {
    this.before = new Map(this.levels);
    this.holding.push(`${cell.row}/${cell.step}`);
  }
  stick(cell: Cell): void {
    this.sticky = `${cell.row}/${cell.step}`;
  }
  unhold(): void {
    this.holding.pop();
  }
  extend(cell: Cell, to: Cell): void {
    this.reached = `${cell.row}/${cell.step} to ${to.step}`;
  }
  heldStepWasTurned(): boolean {
    return this.knobTurned;
  }
}

let grid: FakeGrid;
let gestures: GridGestures;
let timers: (() => void)[];
let nextGesture: number;

const at = (row: number, step: number) => ({
  cell: { row, step },
  x: step * 50 + 25,
  y: row * 44 + 22,
});

beforeEach(() => {
  grid = new FakeGrid();
  timers = [];
  nextGesture = 0;
  gestures = new GridGestures(grid, {
    gestureId: () => ++nextGesture,
    after: (_ms, run) => {
      timers.push(run);
      return () => {
        timers = timers.filter((timer) => timer !== run);
      };
    },
  });
});

const waitLong = (): void => {
  for (const run of timers.splice(0)) run();
};

describe('tapping', () => {
  it('turns a step on at once', () => {
    gestures.down(1, at(0, 3));
    expect(grid.log).toEqual(['put 0/3 g1']);
    gestures.up(1);
    expect(grid.level({ row: 0, step: 3 })).toBe(0.8);
  });

  it('turns a step off when the finger lifts', () => {
    grid.levels.set('0/3', 0.8);
    gestures.down(1, at(0, 3));
    expect(grid.log).toEqual([]);
    gestures.up(1);
    expect(grid.log).toContain('clear 0/3 g1');
  });

  it('changes nothing when the pointer is cancelled', () => {
    grid.levels.set('0/3', 0.8);
    gestures.down(1, at(0, 3));
    gestures.cancel(1);
    expect(grid.level({ row: 0, step: 3 })).toBe(0.8);
    expect(grid.holding).toEqual([]);
    expect(grid.log).not.toContain('cancel g1');
  });

  it('takes back the step a cancelled press had turned on', () => {
    gestures.down(1, at(0, 3));
    gestures.cancel(1);
    expect(grid.isOn({ row: 0, step: 3 })).toBe(false);
    expect(grid.log).toContain('cancel g1');
  });

  it('takes back every step a cancelled drag had painted, and only those', () => {
    grid.levels.set('1/1', 0.4);
    gestures.down(1, at(1, 0));
    gestures.move(1, at(1, 3));
    gestures.cancel(1);
    expect([...grid.levels.keys()]).toEqual(['1/1']);
  });

  it('gives a step back the velocity it had before a cancelled drag', () => {
    grid.levels.set('2/5', 0.6);
    const start = at(2, 5);
    gestures.down(1, start);
    gestures.move(1, { ...start, y: start.y - 30 });
    gestures.cancel(1);
    expect(grid.level({ row: 2, step: 5 })).toBe(0.6);
  });
});

describe('cancelling', () => {
  it('takes back every step a cancelled drag had erased', () => {
    grid.levels.set('1/0', 0.9);
    grid.levels.set('1/2', 0.7);
    gestures.down(1, at(1, 0));
    gestures.move(1, at(1, 3));
    gestures.cancel(1);
    expect(grid.level({ row: 1, step: 0 })).toBe(0.9);
    expect(grid.level({ row: 1, step: 2 })).toBe(0.7);
  });

  it('is not what happens when the grid goes away or loses the pointer', () => {
    grid.levels.set('0/3', 0.8);
    gestures.down(1, at(0, 3));
    gestures.leaveAll();
    gestures.down(2, at(1, 0));
    gestures.move(2, at(1, 2));
    gestures.leaveAll();
    expect([...grid.levels.keys()].toSorted()).toEqual(['0/3', '1/0', '1/1', '1/2']);
    expect(grid.log.some((line) => line.startsWith('cancel'))).toBe(false);
    expect(grid.holding).toEqual([]);
  });
});

describe('dragging sideways', () => {
  it('paints from an empty step and fills the steps the pointer skipped', () => {
    gestures.down(1, at(1, 0));
    gestures.move(1, at(1, 4));
    expect(grid.log).toEqual([
      'put 1/0 g1',
      'put 1/1 g1',
      'put 1/2 g1',
      'put 1/3 g1',
      'put 1/4 g1',
    ]);
  });

  it('erases from a filled step and leaves empty steps alone', () => {
    grid.levels.set('1/0', 0.9);
    grid.levels.set('1/2', 0.9);
    gestures.down(1, at(1, 0));
    gestures.move(1, at(1, 2));
    gestures.up(1);
    expect(grid.levels.size).toBe(0);
    expect(grid.log.filter((line) => line.startsWith('clear'))).toHaveLength(2);
  });

  it('keeps steps it paints over at their own velocity', () => {
    grid.levels.set('1/1', 0.4);
    gestures.down(1, at(1, 0));
    gestures.move(1, at(1, 2));
    expect(grid.level({ row: 1, step: 1 })).toBe(0.4);
  });

  it('crosses into other rows once it is painting', () => {
    gestures.down(1, at(1, 0));
    gestures.move(1, at(1, 1));
    gestures.move(1, at(2, 1));
    expect(grid.level({ row: 2, step: 1 })).toBe(0.8);
  });
});

describe('dragging vertically', () => {
  it('sets the velocity of the step where it began, in one gesture', () => {
    grid.levels.set('2/5', 0.6);
    const start = at(2, 5);
    gestures.down(1, start);
    gestures.move(1, { ...start, y: start.y - 20 });
    gestures.move(1, { ...start, y: start.y - 30 });
    gestures.up(1);
    expect(grid.level({ row: 2, step: 5 })).toBeCloseTo(0.6 + 30 / 128);
    expect(grid.log.every((line) => line === 'finish' || line.endsWith('g1'))).toBe(true);
  });

  it('never turns a step off and keeps to its axis', () => {
    grid.levels.set('2/5', 0.6);
    const start = at(2, 5);
    gestures.down(1, start);
    gestures.move(1, { ...start, y: start.y + 20 });
    gestures.move(1, { ...at(2, 9), y: start.y + 400 });
    expect(grid.level({ row: 2, step: 5 })).toBe(0);
    expect(grid.isOn({ row: 2, step: 5 })).toBe(true);
    expect(grid.level({ row: 2, step: 9 })).toBe(0);
  });
});

describe('several pointers', () => {
  it('paint at once, each as its own gesture', () => {
    gestures.down(1, at(0, 0));
    gestures.down(2, at(3, 8));
    gestures.move(1, at(0, 1));
    gestures.move(2, at(3, 9));
    gestures.up(1);
    gestures.move(2, at(3, 10));
    expect([...grid.levels.keys()].toSorted()).toEqual(['0/0', '0/1', '3/10', '3/8', '3/9']);
    expect(grid.log).toContain('put 3/10 g2');
  });
});

describe('holding', () => {
  it('holds the pressed step until the finger lifts', () => {
    gestures.down(1, at(0, 3));
    expect(grid.holding).toEqual(['0/3']);
    gestures.up(1);
    expect(grid.holding).toEqual([]);
  });

  it('stops holding once the pointer drags', () => {
    gestures.down(1, at(0, 3));
    gestures.move(1, at(0, 4));
    expect(grid.holding).toEqual([]);
  });

  it('makes a step sticky after a long press and keeps it on', () => {
    grid.levels.set('0/3', 0.8);
    gestures.down(1, at(0, 3));
    waitLong();
    gestures.up(1);
    expect(grid.sticky).toBe('0/3');
    expect(grid.level({ row: 0, step: 3 })).toBe(0.8);
  });

  it('keeps the step when a knob was turned meanwhile, however short the press', () => {
    grid.levels.set('0/3', 0.8);
    gestures.down(1, at(0, 3));
    grid.knobTurned = true;
    gestures.up(1);
    expect(grid.level({ row: 0, step: 3 })).toBe(0.8);
  });

  it('takes a range by dragging on after a long press, without painting or erasing', () => {
    grid.levels.set('0/3', 0.8);
    grid.levels.set('0/5', 0.8);
    gestures.down(1, at(0, 3));
    waitLong();
    gestures.move(1, at(0, 4));
    gestures.move(1, at(0, 6));
    gestures.up(1);
    expect(grid.reached).toBe('0/3 to 6');
    expect(grid.log.filter((line) => line !== 'finish')).toEqual([]);
    expect(grid.isOn({ row: 0, step: 5 })).toBe(true);
    expect(grid.isOn({ row: 0, step: 4 })).toBe(false);
  });

  it('does not become sticky by dragging', () => {
    gestures.down(1, at(0, 3));
    gestures.move(1, at(0, 6));
    waitLong();
    expect(grid.sticky).toBe('');
  });
});
