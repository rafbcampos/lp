import { describe, expect, it } from 'vitest';

import { SampleWave, type WaveState, emptyWave } from '../../src/ui/illustration/sample-wave.ts';
import { PeakLevels, whole } from '../../src/ui/sample-view.ts';
import { INKS, PICTURE_HEIGHT, PICTURE_WIDTH, Recorder, type Stroke, silence } from '../support/pictures.ts';

const FRAMES = 640 * 256;

function loudFrom(frame: number): WaveState {
  const peaks: number[] = [];
  for (let pair = 0; pair < FRAMES / 256; pair++) {
    const loud = pair * 256 >= frame;
    peaks.push(loud ? -100 : -5, loud ? 100 : 5);
  }
  return { ...emptyWave(), levels: new PeakLevels(peaks, FRAMES), window: whole(FRAMES) };
}

function strokes(state: WaveState): Stroke[] {
  const recorder = new Recorder();
  const wave = new SampleWave();
  wave.resize(PICTURE_WIDTH, PICTURE_HEIGHT);
  wave.setPalette(INKS);
  wave.draw(recorder, state, silence(), 0);
  return recorder.strokes;
}

function columnsIn(drawn: readonly Stroke[], ink: string): number[] {
  return drawn
    .filter((stroke) => stroke.ink === ink && stroke.width === 1)
    .flatMap((stroke) => stroke.points.filter((_, index) => index % 2 === 0).map((point) => point.x - 0.5));
}

function brackets(state: WaveState): (number | undefined)[] {
  return strokes(state)
    .filter((stroke) => stroke.width === 3 && stroke.points.length === 4)
    .map((stroke) => stroke.points[1]?.x);
}

function part(slice: number, first: number, end: number): WaveState['parts'][number] {
  return { slice, number: slice + 1, pitch: 36 + slice, first, end, reversed: false };
}

describe('the sample picture', () => {
  it('draws the playhead of each sounding voice of its own sound where the engine says it reads', () => {
    const heard = silence();
    heard.playheads.set([FRAMES / 4, FRAMES / 2]);
    heard.playheadsOf = 6;
    const recorder = new Recorder();
    const wave = new SampleWave();
    wave.resize(PICTURE_WIDTH, PICTURE_HEIGHT);
    wave.setPalette(INKS);
    wave.draw(recorder, { ...loudFrom(0), instrument: 6 }, heard, 0);
    const heads = recorder.strokes.filter((stroke) => stroke.ink === 'ink' && stroke.width === 2).map((stroke) => stroke.points[0]?.x);
    expect(heads).toEqual([160, 320]);
    const other = new Recorder();
    wave.draw(other, { ...loudFrom(0), instrument: 7 }, heard, 0);
    expect(other.strokes.filter((stroke) => stroke.ink === 'ink' && stroke.width === 2)).toEqual([]);
  });

  it('brackets where the whole sound starts and ends, or the chosen slice when it is sliced', () => {
    const trimmed = { ...loudFrom(0), source: { values: Float32Array.of(0.25, 0.75) } };
    expect(brackets(trimmed)).toEqual([160, 480]);
    const halves = [part(0, 0, FRAMES / 2), part(1, FRAMES / 2, FRAMES)];
    const sliced = { ...trimmed, sliced: true, slices: [0, FRAMES / 2], parts: halves };
    expect(brackets(sliced), 'no slice is chosen').toEqual([]);
    expect(brackets({ ...sliced, chosen: 1 })).toEqual([400, 560]);
  });

  it('underlines each slice in the ink of its pad, and a sounding slice boldly with its waveform in that ink', () => {
    const quarters = [0, 1, 2, 3].map((slice) => part(slice, (slice * FRAMES) / 4, ((slice + 1) * FRAMES) / 4));
    const state = { ...loudFrom(0), sliced: true, slices: quarters.map((one) => one.first), parts: quarters, lit: [2] };
    const drawn = strokes(state);
    const ribbons = drawn.filter((stroke) => stroke.width > 2 && stroke.points.length === 2 && stroke.points[0]?.y === stroke.points[1]?.y);
    expect(ribbons.map((ribbon) => ribbon.ink)).toEqual(['sage', 'ochre', 'terracotta', 'slate']);
    expect(ribbons.map((ribbon) => ribbon.width)).toEqual([3, 3, 6, 3]);
    const sounding = columnsIn(drawn, 'terracotta');
    expect(Math.min(...sounding)).toBe(320);
    expect(Math.max(...sounding)).toBe(479);
  });

  it('draws in the start and end ink exactly what plays, and the rest softly', () => {
    const state = { ...loudFrom(0), source: { values: Float32Array.of(0.25, 0.5) } };
    const drawn = strokes(state);
    const played = columnsIn(drawn, 'sage');
    expect(Math.min(...played)).toBe(160);
    expect(Math.max(...played)).toBe(319);
    expect(columnsIn(drawn, 'inkSoft')).toHaveLength(640 - 160);
  });

  it('trims every slice by the same share when the sample is sliced', () => {
    const state = { ...loudFrom(0), sliced: true, slices: [0, FRAMES / 2], source: { values: Float32Array.of(0, 0.5) } };
    const played = columnsIn(strokes(state), 'sage');
    expect(played).toHaveLength(320);
    expect(played).toContain(0);
    expect(played).toContain(320);
    expect(played).not.toContain(200);
  });

  it('is as tall as the recording is loud, column by column', () => {
    const drawn = strokes(loudFrom(FRAMES / 2));
    const columns = drawn.filter((stroke) => stroke.ink === 'sage').flatMap((stroke) => stroke.points);
    const heightAt = (x: number): number => {
      const ends = columns.filter((point) => point.x === x + 0.5).map((point) => point.y);
      return Math.max(...ends) - Math.min(...ends);
    };
    expect(heightAt(500)).toBeGreaterThan(10 * heightAt(100));
  });

  it('puts a marker where each slice starts, and the chosen one in its own ink', () => {
    const state = { ...loudFrom(0), sliced: true, slices: [0, FRAMES / 4, FRAMES / 2], chosen: 1 };
    const drawn = strokes(state);
    const markerX = (ink: string): number[] =>
      drawn.filter((stroke) => stroke.ink === ink && stroke.curves === 0).map((stroke) => stroke.points[0]?.x ?? -1);
    expect(markerX('ochre')).toEqual([0, 320]);
    expect(markerX('terracotta')).toEqual([160]);
  });

  it('follows the window when zoomed, so a slice start stays under its marker', () => {
    const state = { ...loudFrom(0), sliced: true, slices: [FRAMES / 2], window: { first: FRAMES / 4, frames: FRAMES / 2 } };
    const drawn = strokes(state);
    const marker = drawn.find((stroke) => stroke.ink === 'ochre' && stroke.curves === 0);
    expect(marker?.points[0]?.x).toBe(320);
  });
});
