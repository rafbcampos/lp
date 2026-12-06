import type { ChordKind, ShapeTone, ShaperWords } from '../../generated/protocol.ts';

export type ToneWords = Pick<ShaperWords, 'adding' | 'removing' | 'root_stays' | 'added' | 'outside_key' | 'notes'>;

function filled(template: string, values: Readonly<Record<string, string>>): string {
  return template.replaceAll(/\{(\w+)\}/g, (whole, key: string) => values[key] ?? whole);
}

export function sentence(text: string): string {
  const opened = text.charAt(0).toUpperCase() + text.slice(1);
  return /[.!?]$/.test(opened) ? opened : `${opened}.`;
}

export function toneMove(words: ToneWords, tone: ShapeTone): string {
  if (tone.makes === null) return filled(words.root_stays, { note: tone.name });
  return filled(tone.sounds ? words.removing : words.adding, { note: tone.name, chord: tone.makes });
}

export function kindMove(words: Pick<ShaperWords, 'becoming'>, kind: ChordKind): string {
  return filled(words.becoming, { kind: kind.word, chord: kind.name });
}

export function toneHelp(words: ToneWords, tone: ShapeTone): string {
  const outside = tone.in_key ? [] : [sentence(words.outside_key)];
  return [sentence(toneMove(words, tone)), ...outside, words.notes.about].join(' ');
}

export function toneWord(words: ToneWords, tone: ShapeTone): string {
  if (!tone.sounds) return '';
  return tone.role ?? (tone.added ? words.added : '');
}

export function roved(key: string, from: number, count: number): number | null {
  if (key === 'ArrowRight') return Math.min(from + 1, count - 1);
  if (key === 'ArrowLeft') return Math.max(from - 1, 0);
  if (key === 'Home') return 0;
  if (key === 'End') return count - 1;
  return null;
}
