import { expect, it } from 'vitest';
import type { ControlHints } from '../../src/generated/protocol.ts';
import { barsWords, patternWords } from '../../src/ui/state/pattern-words.ts';

const hints: ControlHints = {
  turn: '',
  tempo: '',
  follow: '',
  bar: '{count} bar',
  bars: '{count} bars',
  pattern: '{name} · {length} · {meter}',
};

it('names a pattern with its length and meter in the words of the content', () => {
  const meter = { numerator: 4, denominator: 4, grouping: [1, 1, 1, 1] };
  expect(patternWords(hints, { name: 'A', bars: 4, meter })).toBe('A · 4 bars · 4/4');
  const twelveEight = { numerator: 12, denominator: 8, grouping: [3, 3, 3, 3] };
  expect(patternWords(hints, { name: 'B', bars: 1, meter: twelveEight })).toBe('B · 1 bar · 12/8');
});

it('says one bar and many bars apart', () => {
  expect(barsWords(hints, 1)).toBe('1 bar');
  expect(barsWords(hints, 8)).toBe('8 bars');
});
