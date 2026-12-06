import type { Hue, Levels } from './illustration.ts';
import { type FlowArrow, FlowPath, type FlowPoint, type Stream } from './flow.ts';

const SHELF_TOP = 10;
const MOST_SHELF = 14;
const SHELF_GAP = 5;
const MASTER_SPREAD = 64;
const SEND_GAP = 12;
const TAP_BACK = 8;
const RISER_FIRST = 6;
const RISER_GAP = 5;
const SEND_REACH = 40;
const SIDE_GAP = 4;
const AROUND = 7;
const WIRE = 1;
const SIGNAL = 1.5;
const OTHERS = 0.75;
const KEYED = 0.9;

const RIGHT: FlowPoint = { x: 1, y: 0 };
const DOWN: FlowPoint = { x: 0, y: 1 };

export interface FlowStage {
  readonly left: number;
  readonly right: number;
  readonly top: number;
  readonly bottom: number;
  readonly stage: number;
  readonly bypassed: boolean;
}

export interface FlowLane {
  readonly left: number;
  readonly right: number;
  readonly middle: number;
  readonly top: number;
  readonly hue: Hue;
  readonly stages: readonly FlowStage[];
}

export interface FlowTrack {
  readonly track: number;
  readonly hue: Hue;
  readonly x: number;
  readonly focused: boolean;
}

export interface FlowKey {
  readonly source: number;
  readonly hue: Hue;
  readonly x: number;
  readonly y: number;
}

export interface FlowMaster {
  readonly x: number;
  readonly top: number;
  readonly bottom: number;
  readonly hue: Hue;
  readonly stages: readonly FlowStage[];
}

export type SendTap = 'after-fader' | 'at-source';

export interface FlowGeometry {
  readonly tracks: readonly FlowTrack[];
  readonly lane: FlowLane;
  readonly buses: readonly FlowLane[];
  readonly master: FlowMaster;
  readonly keys: readonly FlowKey[];
  readonly tap: SendTap;
  readonly faderStage: number;
  readonly liveSend: (bus: number) => number;
}

export interface Flow {
  readonly streams: Stream[];
  readonly arrows: FlowArrow[];
}

type Carries = (levels: Levels) => number;

function stageLevel(stage: number): Carries {
  return (levels) => levels.stages[stage] ?? 0;
}

function trackLevel(track: number): Carries {
  return (levels) => levels.tracks[track] ?? 0;
}

function around(count: number, index: number, reach: number): number {
  if (count <= 1) return 0;
  const gap = Math.min(SHELF_GAP, reach / (count - 1));
  return (index - (count - 1) / 2) * gap;
}

export function flowStreams(flow: FlowGeometry): Flow {
  const { tracks, lane, buses, master } = flow;
  const streams: Stream[] = [];
  const arrows: FlowArrow[] = [];
  const wire = (corners: readonly FlowPoint[], dashed = false): void => {
    streams.push({
      path: new FlowPath(corners),
      ink: 'hair',
      alpha: 1,
      width: WIRE,
      dashed,
      phase: 0,
      carries: null,
    });
  };
  const signal = (
    corners: readonly FlowPoint[],
    ink: Hue,
    carries: Carries,
    look: Partial<Pick<Stream, 'alpha' | 'width' | 'dashed'>> = {},
  ): void => {
    streams.push({
      path: new FlowPath(corners),
      ink,
      alpha: 1,
      width: SIGNAL,
      dashed: false,
      phase: streams.length * 1.7,
      carries,
      ...look,
    });
  };
  const run = (corners: readonly FlowPoint[], ink: Hue, carries: Carries): void => {
    wire(corners);
    signal(corners, ink, carries);
  };
  const arrow = (at: FlowPoint, along: FlowPoint): void => {
    arrows.push({ x: at.x, y: at.y, alongX: along.x, alongY: along.y });
  };

  const between = (stages: readonly FlowStage[], middle: number, hue: Hue): void => {
    stages.forEach((stage, index) => {
      const next = stages[index + 1];
      if (stage.bypassed) {
        const from = stage.left - SIDE_GAP;
        const to = stage.right + SIDE_GAP;
        run(
          [
            { x: from, y: middle },
            { x: from, y: stage.top - AROUND },
            { x: to, y: stage.top - AROUND },
            { x: to, y: middle },
          ],
          hue,
          stageLevel(stage.stage),
        );
      }
      if (next === undefined) return;
      run(
        [
          { x: stage.right, y: middle },
          { x: next.left, y: middle },
        ],
        hue,
        stageLevel(stage.stage),
      );
      arrow({ x: (stage.right + next.left) / 2, y: middle }, RIGHT);
    });
  };

  const mouth = master.stages[0];
  const mouthY = mouth === undefined ? master.top : mouth.top;
  const source = lane.stages[0];
  const tail = lane.stages.at(-1);
  const focused = tracks.find((track) => track.focused);
  const shelfGap = Math.min(SHELF_GAP, MOST_SHELF / Math.max(1, tracks.length));

  buses.forEach((bus, index) => {
    const entry = bus.stages[0];
    const exit = bus.stages.at(-1);
    if (focused !== undefined && entry !== undefined && source !== undefined) {
      const sent: Carries = (levels) =>
        (levels.stages[flow.faderStage] ?? 0) * flow.liveSend(index);
      const gap = bus.top - SIDE_GAP;
      const path: FlowPoint[] =
        flow.tap === 'after-fader'
          ? [
              { x: lane.right - TAP_BACK - index * SEND_GAP, y: lane.middle },
              { x: lane.right - TAP_BACK - index * SEND_GAP, y: gap },
              { x: entry.left + SEND_GAP, y: gap },
              { x: entry.left + SEND_GAP, y: bus.middle },
              { x: entry.left + SEND_REACH, y: bus.middle },
            ]
          : [
              { x: source.left + SEND_GAP, y: source.bottom },
              { x: source.left + SEND_GAP, y: gap },
              { x: entry.left + SEND_GAP, y: gap },
              { x: entry.left + SEND_GAP, y: bus.middle },
              { x: entry.left + SEND_REACH, y: bus.middle },
            ];
      wire(path, true);
      if (flow.tap === 'after-fader') signal(path, focused.hue, sent);
      arrow({ x: entry.left + SEND_GAP, y: (gap + entry.top) / 2 }, DOWN);
    }
    between(bus.stages, bus.middle, bus.hue);
    if (exit === undefined) return;
    const rises = lane.right + RISER_FIRST + index * RISER_GAP;
    const joins = master.x + MASTER_SPREAD / 2 + RISER_FIRST + index * RISER_GAP;
    const joinY = mouthY - SHELF_TOP - index * RISER_GAP;
    run(
      [
        { x: exit.right, y: bus.middle },
        { x: rises, y: bus.middle },
        { x: rises, y: joinY },
        { x: joins, y: joinY },
        { x: joins, y: mouthY },
      ],
      bus.hue,
      stageLevel(exit.stage),
    );
    arrow({ x: (exit.right + rises) / 2, y: bus.middle }, RIGHT);
  });

  tracks.forEach((track, index) => {
    const offset = around(tracks.length, index, MASTER_SPREAD);
    const shelf = SHELF_TOP + (tracks.length - 1 - index) * shelfGap;
    if (!track.focused || source === undefined || tail === undefined) {
      signal(
        [
          { x: track.x, y: 0 },
          { x: track.x, y: shelf },
          { x: master.x + offset, y: shelf },
          { x: master.x + offset, y: mouthY },
        ],
        track.hue,
        trackLevel(track.track),
        { alpha: OTHERS },
      );
      return;
    }
    const into = (source.left + source.right) / 2;
    run(
      [
        { x: track.x, y: 0 },
        { x: track.x, y: shelf },
        { x: into, y: shelf },
        { x: into, y: source.top },
      ],
      track.hue,
      stageLevel(source.stage),
    );
    arrow({ x: into, y: (shelf + source.top) / 2 }, DOWN);
    between(lane.stages, lane.middle, track.hue);
    const rises = lane.right + RISER_FIRST + buses.length * RISER_GAP;
    const joinY = mouthY - SHELF_TOP - buses.length * RISER_GAP;
    run(
      [
        { x: tail.right, y: lane.middle },
        { x: rises, y: lane.middle },
        { x: rises, y: joinY },
        { x: master.x + offset, y: joinY },
        { x: master.x + offset, y: mouthY },
      ],
      track.hue,
      stageLevel(flow.faderStage),
    );
  });

  if (mouth !== undefined) arrow({ x: master.x, y: mouthY - SHELF_TOP / 2 }, DOWN);
  master.stages.forEach((stage, index) => {
    const next = master.stages[index + 1];
    const bottom = next === undefined ? master.bottom : next.top;
    if (stage.bypassed) {
      const beside = stage.left - AROUND;
      run(
        [
          { x: master.x, y: stage.top - SIDE_GAP / 2 },
          { x: beside, y: stage.top - SIDE_GAP / 2 },
          { x: beside, y: stage.bottom + SIDE_GAP / 2 },
          { x: master.x, y: stage.bottom + SIDE_GAP / 2 },
        ],
        master.hue,
        stageLevel(stage.stage),
      );
    }
    run(
      [
        { x: master.x, y: stage.bottom },
        { x: master.x, y: bottom },
      ],
      master.hue,
      stageLevel(stage.stage),
    );
    arrow({ x: master.x, y: (stage.bottom + bottom) / 2 }, DOWN);
  });

  for (const key of flow.keys) {
    const heard = tracks.find((track) => track.track === key.source);
    if (heard === undefined) continue;
    signal(
      [
        { x: heard.x + 8, y: 0 },
        { x: heard.x + 8, y: 30 },
        { x: key.x, y: Math.max(34, key.y - 14) },
        { x: key.x, y: key.y },
      ],
      key.hue,
      trackLevel(key.source),
      { dashed: true, alpha: KEYED },
    );
  }
  return { streams, arrows };
}
