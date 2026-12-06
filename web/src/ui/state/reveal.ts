import { createSignal } from 'solid-js';
import type { OfferView } from '../../generated/protocol.ts';

export interface Line {
  readonly track: number;
  readonly top: number;
}

export function lineTop(offer: OfferView): Line | null {
  if (offer.writes.type !== 'notes' || offer.writes.notes.length === 0) return null;
  const top = Math.max(...offer.writes.notes.map((note) => note.pitch));
  return { track: offer.writes.track, top };
}

export class PitchReveal {
  private readonly state = createSignal<Line | null>(null, { equals: false });

  show(line: Line): void {
    this.state[1]({ ...line });
  }

  wanted(track: number): Line | null {
    const line = this.state[0]();
    return line !== null && line.track === track ? line : null;
  }
}
