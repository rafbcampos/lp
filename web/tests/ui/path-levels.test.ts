import { describe, expect, it } from 'vitest';
import { BUSES, CHAIN_STAGES } from '../../src/generated/records.ts';
import {
  BUS_STAGES,
  FADER_STAGE,
  MASTER_STAGES,
  NO_STAGE,
  PathLevels,
  QUIET_DROP_DB,
  STAGES,
  type StageLevels,
  TRACK_STAGES,
  changeDb,
  inputOf,
  markOf,
  meterShare,
  stageAfterEq,
  stageAfterSlot,
  stageIn,
} from '../../src/ui/state/path-levels.ts';

const FRAME_MS = 16;

function telemetry(track: readonly number[], fader = 0): StageLevels {
  return {
    stages_track: Array.from({ length: CHAIN_STAGES }, (_, stage) => track[stage] ?? 0),
    stage_fader: fader,
    stages_buses: Array.from({ length: BUSES * CHAIN_STAGES }, () => 0),
    stages_master: Array.from({ length: CHAIN_STAGES }, () => 0),
  };
}

function after(path: PathLevels, milliseconds: number, live = true): void {
  for (let passed = 0; passed < milliseconds; passed += FRAME_MS) path.advance(FRAME_MS, live);
}

describe('where each stage of the path keeps its level', () => {
  it('gives every chain an entry, a stage after each socket and one after its EQ', () => {
    expect(stageIn({ type: 'track', track: 3 })).toBe(TRACK_STAGES);
    expect(stageAfterSlot({ type: 'track', track: 3 }, 0)).toBe(TRACK_STAGES + 1);
    expect(stageAfterEq({ type: 'track', track: 3 })).toBe(FADER_STAGE - 1);
    expect(stageIn({ type: 'bus', bus: 1 })).toBe(BUS_STAGES + CHAIN_STAGES);
    expect(stageAfterEq({ type: 'master' })).toBe(STAGES - 1);
    expect(stageIn({ type: 'master' })).toBe(MASTER_STAGES);
  });

  it('knows what feeds each stage: the one before it, and nothing we meter feeds a chain', () => {
    expect(inputOf(stageAfterSlot({ type: 'track', track: 0 }, 2))).toBe(TRACK_STAGES + 2);
    expect(inputOf(FADER_STAGE)).toBe(FADER_STAGE - 1);
    expect(inputOf(stageIn({ type: 'bus', bus: 0 }))).toBe(NO_STAGE);
    expect(inputOf(stageIn({ type: 'bus', bus: 1 }))).toBe(NO_STAGE);
    expect(inputOf(stageIn({ type: 'master' }))).toBe(NO_STAGE);
    expect(inputOf(stageAfterSlot({ type: 'master' }, 0))).toBe(MASTER_STAGES);
    expect(inputOf(STAGES)).toBe(NO_STAGE);
  });
});

describe('what a stage did to the level', () => {
  it('marks a stage quiet only from the drop that is worth a mark', () => {
    const justUnder = 10 ** (-(QUIET_DROP_DB - 1) / 20);
    const justOver = 10 ** (-(QUIET_DROP_DB + 1) / 20);
    expect(markOf(0.5, 0.5)).toBe('steady');
    expect(markOf(0.5, 0.5 * justUnder)).toBe('steady');
    expect(markOf(0.5, 0.5 * justOver)).toBe('quiet');
    expect(changeDb(0.5, 0.05)).toBeCloseTo(-20);
  });

  it('marks silence only where sound went in, and heat wherever full scale is passed', () => {
    expect(markOf(0.5, 0)).toBe('silent');
    expect(markOf(0, 0)).toBe('steady');
    expect(changeDb(0, 0)).toBe(0);
    expect(changeDb(0.5, 0)).toBe(-Infinity);
    expect(markOf(0.2, 1.2)).toBe('hot');
    expect(markOf(0, 1)).toBe('hot');
  });

  it('fills a meter by decibels: empty at silence, full at full scale, never beyond', () => {
    expect(meterShare(0)).toBe(0);
    expect(meterShare(1)).toBe(1);
    expect(meterShare(4)).toBe(1);
    expect(meterShare(10 ** (-27 / 20))).toBeCloseTo(0.5);
    expect(meterShare(1e-6)).toBe(0);
  });
});

describe('the levels of the path as telemetry arrives', () => {
  it('shows a level at once and marks the stage where it falls', () => {
    const path = new PathLevels();
    path.hear(telemetry([0.5, 0.5, 0.01, 0.01, 0.01, 0.01], 0.01));
    path.advance(FRAME_MS, true);
    expect(path.shown[TRACK_STAGES]).toBeCloseTo(0.5);
    expect(path.mark(TRACK_STAGES + 1)).toBe('steady');
    expect(path.mark(TRACK_STAGES + 2)).toBe('quiet');
    expect(path.change(TRACK_STAGES + 2)).toBeCloseTo(-34, 0);
    expect(path.mark(TRACK_STAGES + 3)).toBe('steady');
    expect(path.mark(FADER_STAGE)).toBe('steady');
  });

  it('keeps its mark between the hits of a beat instead of flickering', () => {
    const path = new PathLevels();
    path.hear(telemetry([0.5, 0.02]));
    path.advance(FRAME_MS, true);
    path.hear(telemetry([0, 0]));
    after(path, 400);
    expect(path.shown[TRACK_STAGES]).toBeLessThan(0.1);
    expect(path.mark(TRACK_STAGES + 1)).toBe('quiet');
    expect(path.change(TRACK_STAGES + 1)).toBeCloseTo(-28, 0);
  });

  it('says a stage is starved only while its chain is fed and nothing reaches it', () => {
    const path = new PathLevels();
    path.hear(telemetry([0.5, 0, 0]));
    path.advance(FRAME_MS, true);
    expect(path.reading(TRACK_STAGES + 1, TRACK_STAGES)).toEqual({
      mark: 'silent',
      change: -Infinity,
      starved: false,
    });
    expect(path.reading(TRACK_STAGES + 2, TRACK_STAGES).starved).toBe(true);
    expect(path.reading(TRACK_STAGES, TRACK_STAGES).starved).toBe(false);
    const idle = new PathLevels();
    idle.advance(FRAME_MS, true);
    expect(idle.reading(TRACK_STAGES + 2, TRACK_STAGES).starved).toBe(false);
  });

  it('comes to exact rest when the sound ends or the engine stops reporting', () => {
    const ended = new PathLevels();
    ended.hear(telemetry([0.9, 0.9], 0.9));
    ended.advance(FRAME_MS, true);
    ended.hear(telemetry([]));
    after(ended, 8000);
    expect([...ended.shown].every((level) => level === 0)).toBe(true);
    expect([...ended.held].every((level) => level === 0)).toBe(true);
    expect(ended.mark(TRACK_STAGES + 1)).toBe('steady');

    const stopped = new PathLevels();
    stopped.hear(telemetry([0.9, 0.9], 0.9));
    stopped.advance(FRAME_MS, true);
    after(stopped, 8000, false);
    expect([...stopped.shown].every((level) => level === 0)).toBe(true);
  });

  it('reads the fader, the buses and the master from their own fields', () => {
    const path = new PathLevels();
    const buses = Array.from({ length: BUSES * CHAIN_STAGES }, (_, stage) => (stage + 1) / 100);
    const master = Array.from({ length: CHAIN_STAGES }, (_, stage) => (stage + 1) / 10);
    path.hear({ ...telemetry([0.3], 0.7), stages_buses: buses, stages_master: master });
    path.advance(FRAME_MS, true);
    expect(path.shown[FADER_STAGE]).toBeCloseTo(0.7);
    expect(path.shown[BUS_STAGES]).toBeCloseTo(0.01);
    expect(path.shown[BUS_STAGES + CHAIN_STAGES]).toBeCloseTo((CHAIN_STAGES + 1) / 100);
    expect(path.shown[MASTER_STAGES]).toBeCloseTo(0.1);
    expect(path.shown[STAGES - 1]).toBeCloseTo(CHAIN_STAGES / 10);
  });
});
