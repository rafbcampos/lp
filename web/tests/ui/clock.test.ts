import { expect, it } from 'vitest';
import type { Telemetry } from '../../src/generated/protocol.ts';
import { Clock } from '../../src/ui/state/clock.ts';

const base: Telemetry = {
  frame: 48_000,
  peak_left: 0,
  peak_right: 0,
  active_voices: 0,
  tempo_cbpm: 12_000,
  tick: 1_000,
  row_start: 1_000,
  pattern: 2,
  queued: 65_535,
  playing: 1,
  track_peaks: [],
  mod_slots: [],
  mod_instrument: 65_535,
  load: 0,
  song_row: 65_535,
  meter: 0,
  metered: 0,
  playheads: [],
  playhead_instrument: 0,
  stages_track: [],
  stage_fader: 0,
  stages_buses: [],
  stages_master: [],
};

it('extrapolates the position between telemetry records', () => {
  const clock = new Clock();
  clock.hear(base, 500);
  expect(clock.position(500, 0, 3_840)).toBeCloseTo(0);
  expect(clock.position(750, 0, 3_840)).toBeCloseTo(480);
  expect(clock.position(500 + 2_000, 0, 3_840)).toBeCloseTo(0);
});

it('shows what is heard, not what is being rendered', () => {
  const clock = new Clock();
  clock.hear({ ...base, tick: 1_960 }, 500);
  expect(clock.position(500, 0.1, 3_840)).toBeCloseTo(960 - 192);
});

it('does not jump when records arrive late', () => {
  const clock = new Clock();
  clock.hear(base, 500);
  const before = clock.position(540, 0, 3_840) ?? 0;
  clock.hear({ ...base, frame: 48_000 + 1_600, tick: 1_064 }, 540);
  const after = clock.position(540, 0, 3_840) ?? 0;
  expect(Math.abs(after - before)).toBeLessThan(4);
});

it('has no position while stopped and names the playing pattern while running', () => {
  const clock = new Clock();
  expect(clock.position(0, 0, 3_840)).toBeNull();
  clock.hear(base, 500);
  expect(clock.pattern).toBe(2);
  clock.hear({ ...base, playing: 0 }, 520);
  expect(clock.position(520, 0, 3_840)).toBeNull();
});

it('names the song row that is heard and its share already played', () => {
  const clock = new Clock();
  expect(clock.songRow()).toBeNull();
  clock.hear({ ...base, song_row: 1, tick: 2_920 }, 500);
  expect(clock.songRow()).toBe(1);
  expect(clock.position(500, 0, 7_680)).toBeCloseTo(1_920);
  clock.hear(base, 520);
  expect(clock.songRow()).toBeNull();
  clock.hear({ ...base, song_row: 1, playing: 0 }, 540);
  expect(clock.songRow()).toBeNull();
});
