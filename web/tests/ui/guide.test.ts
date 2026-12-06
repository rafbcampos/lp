import { describe, expect, it } from 'vitest';
import type { GuideLevel, GuideRow, PitchClass } from '../../src/generated/protocol.ts';
import { guideAt, guideSpans, levelOf } from '../../src/ui/state/guide.ts';

const CLASSES: readonly PitchClass[] = ['c', 'cs', 'd', 'ds', 'e', 'f', 'fs', 'g', 'gs', 'a', 'as', 'b'];

function guide(root: PitchClass, tones: readonly PitchClass[]): GuideRow[] {
  return CLASSES.map((pitch) => {
    let level: GuideLevel = 'scale';
    if (pitch === root) level = 'root';
    else if (tones.includes(pitch)) level = 'tone';
    return { class: pitch, level, words: pitch };
  });
}

const C = guide('c', ['e', 'g']);
const A_MINOR = guide('a', ['c', 'e']);
const G = guide('g', ['b', 'd']);

describe('the guide', () => {
  it('takes each kept chord from where it starts to where the next begins', () => {
    const spans = guideSpans(
      [
        { start_tick: 0, end_tick: 1_920, guide: C },
        { start_tick: 1_920, end_tick: 3_840, guide: A_MINOR },
      ],
      null,
      3_840,
    );
    expect(levelOf(guideAt(spans, 0), 'c')).toBe('root');
    expect(levelOf(guideAt(spans, 1_919), 'a')).toBe('scale');
    expect(levelOf(guideAt(spans, 1_920), 'a')).toBe('root');
    expect(guideAt(spans, 3_840)).toBeNull();
  });

  it('shows an idea on trial over the chords kept, on every bar it fills', () => {
    const spans = guideSpans(
      [{ start_tick: 0, end_tick: 7_680, guide: C }],
      {
        chords: [
          { step: 16, name: 'G', pad: 4, guide: G },
          { step: 32, name: 'Am', pad: 5, guide: A_MINOR },
        ],
        bars: 3,
      },
      3_840,
    );
    expect(levelOf(guideAt(spans, 100), 'c')).toBe('root');
    expect(levelOf(guideAt(spans, 3_840), 'g')).toBe('root');
    expect(levelOf(guideAt(spans, 7_679), 'b')).toBe('tone');
    expect(levelOf(guideAt(spans, 7_680), 'a')).toBe('root');
    expect(levelOf(guideAt(spans, 11_519), 'e')).toBe('tone');
  });

  it('has nothing to say where no chord sounds', () => {
    expect(levelOf(null, 'c')).toBeNull();
  });
});
