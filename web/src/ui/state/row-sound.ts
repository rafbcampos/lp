import type { InstrumentView, SampleView } from '../../generated/protocol.ts';

export function rowSound(
  row: string,
  instrument: InstrumentView | undefined,
  samples: readonly SampleView[],
): string | null {
  if (instrument === undefined) return null;
  const played = instrument.sample?.sample;
  const recording = played === undefined ? undefined : samples.find((sample) => sample.sample === played);
  const sound = recording?.name ?? instrument.name;
  return sound.toLowerCase() === row.toLowerCase() ? null : sound;
}

export function rowsBelow(scroller: { scrollHeight: number; scrollTop: number; clientHeight: number }): boolean {
  return scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight > 1;
}
