import { describe, expect, it } from 'vitest';
import { MOD_SLOTS, NO_PLAYHEAD, PLAYHEADS, SCOPE_FRAMES, TRACKS } from '../../src/generated/records.ts';
import { FlowPath, type Stream } from '../../src/ui/illustration/flow.ts';
import {
  type FlowGeometry,
  type FlowStage,
  type SendTap,
  flowStreams,
} from '../../src/ui/illustration/flow-streams.ts';
import { type Levels, NO_VOICE } from '../../src/ui/illustration/illustration.ts';
import {
  BUS_STAGES,
  FADER_STAGE,
  MASTER_STAGES,
  STAGES,
  TRACK_STAGES,
} from '../../src/ui/state/path-levels.ts';

const SOURCE = TRACK_STAGES;
const AFTER_FIRST = TRACK_STAGES + 1;
const AFTER_EQ = FADER_STAGE - 1;
const BUS_IN = BUS_STAGES;
const MASTER_IN = MASTER_STAGES;

function heard(stages: Readonly<Record<number, number>>, track = 0, level = 0): Levels {
  const tracks = new Float32Array(TRACKS);
  tracks[track] = level;
  const levels = new Float32Array(STAGES);
  for (const [stage, peak] of Object.entries(stages)) levels[Number(stage)] = peak;
  return {
    peakLeft: 0,
    peakRight: 0,
    peak: 0,
    voices: 0,
    track: 0,
    key: 0,
    tracks,
    slots: new Float32Array(MOD_SLOTS),
    slotsOf: NO_VOICE,
    scope: new Float32Array(SCOPE_FRAMES),
    scopeStart: 0,
    meter: null,
    playheads: new Uint32Array(PLAYHEADS).fill(NO_PLAYHEAD),
    playheadsOf: NO_VOICE,
    stages: levels,
  };
}

function tile(left: number, right: number, top: number, stage: number, bypassed = false): FlowStage {
  return { left, right, top, bottom: top + 100, stage, bypassed };
}

function geometry(send: number, tap: SendTap = 'after-fader', bypassed = false): FlowGeometry {
  return {
    tracks: [
      { track: 0, hue: 'sage', x: 100, focused: true },
      { track: 1, hue: 'ochre', x: 300, focused: false },
    ],
    lane: {
      left: 20,
      right: 800,
      middle: 100,
      top: 50,
      hue: 'sage',
      stages: [
        tile(20, 120, 50, SOURCE),
        tile(130, 230, 50, AFTER_FIRST, bypassed),
        tile(240, 340, 50, AFTER_EQ),
        tile(350, 780, 50, FADER_STAGE),
      ],
    },
    buses: [
      {
        left: 20,
        right: 800,
        middle: 250,
        top: 200,
        hue: 'terracotta',
        stages: [tile(20, 120, 200, BUS_IN), tile(130, 230, 200, BUS_IN + 1)],
      },
    ],
    master: {
      x: 900,
      top: 30,
      bottom: 400,
      hue: 'sage',
      stages: [tile(850, 950, 40, MASTER_IN), tile(850, 950, 160, MASTER_IN + 1)],
    },
    keys: [{ source: 1, hue: 'ochre', x: 400, y: 50 }],
    tap,
    faderStage: FADER_STAGE,
    liveSend: () => send,
  };
}

function signals(flow: FlowGeometry): Stream[] {
  return flowStreams(flow).streams.filter((stream) => stream.carries !== null);
}

function carried(stream: Stream | undefined, levels: Levels): number {
  return stream?.carries?.(levels) ?? Number.NaN;
}

function within(stream: Stream, fromX: number, toX: number, y: number): boolean {
  const xs = [...stream.path.x];
  return (
    [...stream.path.y].every((at) => at === y) &&
    Math.min(...xs) === fromX &&
    Math.max(...xs) === toX
  );
}

function around(bypassed: boolean): Stream[] {
  return signals(geometry(0, 'after-fader', bypassed)).filter(
    (stream) =>
      Math.min(...stream.path.y) < 50 &&
      Math.max(...stream.path.x) < 240 &&
      Math.min(...stream.path.x) > 120,
  );
}

function toBus(send: number): Stream | undefined {
  return signals(geometry(send)).find(
    (stream) => stream.ink === 'sage' && Math.max(...stream.path.y) === 250,
  );
}

describe('the streams of the signal-flow picture', () => {
  it('follow the corners from end to end', () => {
    const path = new FlowPath([
      { x: 0, y: 0 },
      { x: 100, y: 0 },
      { x: 100, y: 50 },
    ]);
    expect([path.x[0], path.y[0]]).toEqual([0, 0]);
    expect([path.x[path.count - 1], path.y[path.count - 1]]).toEqual([100, 50]);
    expect(Math.max(...path.x)).toBeLessThanOrEqual(100);
    expect(path.length).toBeGreaterThan(140);
    expect(path.length).toBeLessThan(150);
  });

  it('carry between two stages the level that left the first of them', () => {
    const streams = signals(geometry(0));
    const levels = heard({ [SOURCE]: 0.5, [AFTER_FIRST]: 0.01, [AFTER_EQ]: 0.02 });
    const afterSource = streams.find((stream) => within(stream, 120, 130, 100));
    const afterFirst = streams.find((stream) => within(stream, 230, 240, 100));
    const afterEq = streams.find((stream) => within(stream, 340, 350, 100));
    expect(carried(afterSource, levels)).toBeCloseTo(0.5);
    expect(carried(afterFirst, levels)).toBeCloseTo(0.01);
    expect(carried(afterEq, levels)).toBeCloseTo(0.02);
  });

  it('carry nothing where a stage puts nothing out, so the colour ends there', () => {
    const streams = signals(geometry(0));
    const afterFirst = streams.find((stream) => within(stream, 230, 240, 100));
    expect(carried(afterFirst, heard({ [SOURCE]: 0.5 }))).toBe(0);
  });

  it('pass around a bypassed stage with the level that reached it', () => {
    expect(around(false)).toHaveLength(0);
    const [arc] = around(true);
    expect(carried(arc, heard({ [AFTER_FIRST]: 0.25 }))).toBeCloseTo(0.25);
  });

  it('send to a bus what the fader passes, as far as the send is open', () => {
    const levels = heard({ [FADER_STAGE]: 0.5 });
    expect(carried(toBus(0), levels)).toBe(0);
    expect(carried(toBus(0.5), levels)).toBeCloseTo(0.25);
    expect((toBus(0.5)?.path.x[0] ?? 0) > 780).toBe(true);
  });

  it('draw the send of one kit sound from the instrument and claim no level for it', () => {
    const flow = flowStreams(geometry(0.5, 'at-source'));
    const sent = flow.streams.filter(
      (stream) => stream.dashed && Math.max(...stream.path.y) === 250,
    );
    expect(sent).toHaveLength(1);
    expect(sent[0]?.carries).toBeNull();
    expect(sent[0]?.path.y[0]).toBe(150);
    expect(sent[0]?.path.x[0]).toBeLessThan(120);
  });

  it('bring a bus to the master with the level its last stage puts out', () => {
    const out = signals(geometry(0)).find(
      (stream) => stream.ink === 'terracotta' && stream.path.y[stream.path.count - 1] === 40,
    );
    expect(carried(out, heard({ [BUS_IN + 1]: 0.125, [BUS_IN]: 0.9 }))).toBeCloseTo(0.125);
  });

  it('move an unfocused track with its own sound only, all the way to the master', () => {
    const other = signals(geometry(0)).filter((stream) => stream.ink === 'ochre' && !stream.dashed);
    expect(other).toHaveLength(1);
    expect(carried(other[0], heard({}, 1, 0.5))).toBeCloseTo(0.5);
    expect(carried(other[0], heard({ [SOURCE]: 0.9 }, 0, 0.9))).toBe(0);
    expect(other[0]?.path.y[(other[0]?.path.count ?? 0) - 1]).toBe(40);
  });

  it('run down the master from stage to stage and out', () => {
    const streams = signals(geometry(0));
    const down = streams.filter((stream) => [...stream.path.x].every((x) => x === 900));
    const levels = heard({ [MASTER_IN]: 0.5, [MASTER_IN + 1]: 0.25 });
    expect(down.map((stream) => carried(stream, levels))).toEqual([0.5, 0.25]);
    expect(down.at(-1)?.path.y[(down.at(-1)?.path.count ?? 0) - 1]).toBe(400);
  });

  it('point the way: right along a row, down the master', () => {
    const { arrows } = flowStreams(geometry(0));
    const alongRow = arrows.filter((arrow) => arrow.y === 100);
    expect(alongRow.map((arrow) => arrow.x)).toEqual([125, 235, 345]);
    expect(alongRow.every((arrow) => arrow.alongX === 1 && arrow.alongY === 0)).toBe(true);
    const downMaster = arrows.filter((arrow) => arrow.x === 900);
    expect(downMaster.length).toBeGreaterThanOrEqual(2);
    expect(downMaster.every((arrow) => arrow.alongX === 0 && arrow.alongY === 1)).toBe(true);
  });
});
