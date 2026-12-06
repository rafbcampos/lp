import type { PadView, PlaySurface } from '../../generated/protocol.ts';

export interface PlayedNote extends PadView {
  readonly track: number;
}

export function playedNotes({ track, pads }: PlaySurface): PlayedNote[] {
  return track === null ? [] : pads.map((pad) => ({ ...pad, track }));
}
