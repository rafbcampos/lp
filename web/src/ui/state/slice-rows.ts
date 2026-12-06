import type { PitchView, SlicePart } from '../../generated/protocol.ts';

export interface SliceRow {
  readonly pitch: number;
  readonly view: PitchView;
  readonly part: SlicePart;
}

export function sliceRows(parts: readonly SlicePart[], pitches: readonly PitchView[], named: string): SliceRow[] {
  return parts.flatMap((part) => {
    const view = pitches[part.pitch];
    if (view === undefined) return [];
    const name = named.replace('{number}', String(part.number));
    return [{ pitch: part.pitch, view: { ...view, name, tonic: false, in_scale: true }, part }];
  });
}
