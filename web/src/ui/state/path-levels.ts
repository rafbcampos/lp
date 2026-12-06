import type { ChainAddress, Telemetry } from '../../generated/protocol.ts';
import { BUSES, CHAIN_STAGES, CHAIN_STAGE_EQ, CHAIN_STAGE_IN } from '../../generated/records.ts';

export const TRACK_STAGES = 0;
export const FADER_STAGE = TRACK_STAGES + CHAIN_STAGES;
export const BUS_STAGES = FADER_STAGE + 1;
export const MASTER_STAGES = BUS_STAGES + BUSES * CHAIN_STAGES;
export const STAGES = MASTER_STAGES + CHAIN_STAGES;
export const NO_STAGE = -1;

export const QUIET_DROP_DB = 12;
export const WORTH_SAYING_DB = 3;
export const FULL_SCALE = 1;
export const SILENCE = 1e-4;

const METER_RANGE_DB = 54;
const FALL_MS = 140;
const HOLD_MS = 1500;
const RELEASE_MS = 400;
const RESTING = SILENCE / 100;

export type Mark = 'steady' | 'quiet' | 'silent' | 'hot';

export interface Reading {
  readonly mark: Mark;
  readonly change: number;
  readonly starved: boolean;
}

export const AT_REST_READING: Reading = { mark: 'steady', change: 0, starved: false };

export type StageLevels = Pick<
  Telemetry,
  'stages_track' | 'stage_fader' | 'stages_buses' | 'stages_master'
>;

export function chainStages(chain: ChainAddress): number {
  if (chain.type === 'track') return TRACK_STAGES;
  if (chain.type === 'bus') return BUS_STAGES + chain.bus * CHAIN_STAGES;
  return MASTER_STAGES;
}

export function stageIn(chain: ChainAddress): number {
  return chainStages(chain) + CHAIN_STAGE_IN;
}

export function stageAfterSlot(chain: ChainAddress, slot: number): number {
  return chainStages(chain) + CHAIN_STAGE_IN + 1 + slot;
}

export function stageAfterEq(chain: ChainAddress): number {
  return chainStages(chain) + CHAIN_STAGE_EQ;
}

export function inputOf(stage: number): number {
  if (stage === FADER_STAGE) return TRACK_STAGES + CHAIN_STAGE_EQ;
  if (stage < 0 || stage >= STAGES) return NO_STAGE;
  const within = (stage < FADER_STAGE ? stage : stage - BUS_STAGES) % CHAIN_STAGES;
  return within === CHAIN_STAGE_IN ? NO_STAGE : stage - 1;
}

export function meterShare(peak: number): number {
  if (peak <= 0) return 0;
  return Math.min(1, Math.max(0, 1 + (20 * Math.log10(peak)) / METER_RANGE_DB));
}

export function changeDb(input: number, output: number): number {
  if (input < SILENCE) return 0;
  if (output < SILENCE) return -Infinity;
  return 20 * Math.log10(output / input);
}

export function markOf(input: number, output: number): Mark {
  if (output >= FULL_SCALE) return 'hot';
  if (input < SILENCE) return 'steady';
  if (output < SILENCE) return 'silent';
  return changeDb(input, output) <= -QUIET_DROP_DB ? 'quiet' : 'steady';
}

export class PathLevels {
  readonly shown = new Float32Array(STAGES);
  readonly held = new Float32Array(STAGES);
  private readonly heard = new Float32Array(STAGES);
  private readonly age = new Float32Array(STAGES);

  hear(telemetry: StageLevels): void {
    this.heard.set(telemetry.stages_track, TRACK_STAGES);
    this.heard[FADER_STAGE] = telemetry.stage_fader;
    this.heard.set(telemetry.stages_buses, BUS_STAGES);
    this.heard.set(telemetry.stages_master, MASTER_STAGES);
  }

  advance(stepMs: number, live: boolean): void {
    const fall = 1 - Math.exp(-stepMs / FALL_MS);
    const release = Math.exp(-stepMs / RELEASE_MS);
    for (let stage = 0; stage < STAGES; stage++) {
      const level = live ? (this.heard[stage] ?? 0) : 0;
      const shown = this.shown[stage] ?? 0;
      const next = level >= shown ? level : shown + (level - shown) * fall;
      this.shown[stage] = next < RESTING ? 0 : next;
      const held = this.held[stage] ?? 0;
      if (level >= held) {
        this.held[stage] = level < RESTING ? 0 : level;
        this.age[stage] = 0;
        continue;
      }
      const age = (this.age[stage] ?? 0) + stepMs;
      this.age[stage] = age;
      if (age <= HOLD_MS) continue;
      const fallen = Math.max(level, held * release);
      this.held[stage] = fallen < RESTING ? 0 : fallen;
    }
  }

  input(stage: number): number {
    const from = inputOf(stage);
    return from === NO_STAGE ? 0 : (this.held[from] ?? 0);
  }

  mark(stage: number): Mark {
    const output = this.held[stage] ?? 0;
    if (inputOf(stage) === NO_STAGE) return output >= FULL_SCALE ? 'hot' : 'steady';
    return markOf(this.input(stage), output);
  }

  change(stage: number): number {
    return inputOf(stage) === NO_STAGE ? 0 : changeDb(this.input(stage), this.held[stage] ?? 0);
  }

  reading(stage: number, chainIn: number): Reading {
    const fed = (this.held[chainIn] ?? 0) >= SILENCE;
    const starved = fed && inputOf(stage) !== NO_STAGE && this.input(stage) < SILENCE;
    return { mark: this.mark(stage), change: this.change(stage), starved };
  }
}
