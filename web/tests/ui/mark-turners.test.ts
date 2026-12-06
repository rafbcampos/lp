import { describe, expect, it } from 'vitest';
import { MarkTurners } from '../../src/ui/state/mark-turners.ts';

function gripLog(log: string[], name: string): (turner: string) => () => void {
  return (turner) => {
    log.push(`${name} takes ${turner}`);
    return () => {
      log.push(`${name} drops ${turner}`);
    };
  };
}

describe('a mark and the knob that turns it', () => {
  it('meet whichever arrives first', () => {
    const log: string[] = [];
    const early = new MarkTurners<string>();
    early.turn(3, 'cutoff');
    early.grip(3, gripLog(log, 'mark'));
    const late = new MarkTurners<string>();
    late.grip(3, gripLog(log, 'other'));
    late.turn(3, 'cutoff');
    expect(log).toEqual(['mark takes cutoff', 'other takes cutoff']);
  });

  it('meet only on the same parameter', () => {
    const log: string[] = [];
    const turners = new MarkTurners<string>();
    turners.turn(1, 'shape');
    turners.grip(2, gripLog(log, 'mark'));
    expect(log).toEqual([]);
  });

  it('part when the knob leaves, and the mark meets the knob that comes next', () => {
    const log: string[] = [];
    const turners = new MarkTurners<string>();
    const leave = turners.turn(0, 'old');
    turners.grip(0, gripLog(log, 'mark'));
    leave();
    turners.turn(0, 'new');
    expect(log).toEqual(['mark takes old', 'mark drops old', 'mark takes new']);
  });

  it('a knob replaced before it left does not take its successor with it', () => {
    const log: string[] = [];
    const turners = new MarkTurners<string>();
    const leaveOld = turners.turn(0, 'old');
    turners.grip(0, gripLog(log, 'mark'));
    turners.turn(0, 'new');
    leaveOld();
    expect(log).toEqual(['mark takes old', 'mark drops old', 'mark takes new']);
  });

  it('a mark that leaves lets go of its knob', () => {
    const log: string[] = [];
    const turners = new MarkTurners<string>();
    turners.turn(0, 'shape');
    const leave = turners.grip(0, gripLog(log, 'mark'));
    leave();
    expect(log).toEqual(['mark takes shape', 'mark drops shape']);
  });
});
