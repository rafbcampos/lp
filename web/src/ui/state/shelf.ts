import { createSignal } from 'solid-js';
import type { OfferPlace } from '../../generated/protocol.ts';

export type ShelfPlace =
  | { readonly type: 'chord'; readonly step: number | null }
  | { readonly type: 'section' }
  | { readonly type: 'offers'; readonly place: OfferPlace };

export function placeName(place: OfferPlace): string {
  return place.type === 'chords' || place.type === 'scale'
    ? place.type
    : `${place.type}/${place.track}`;
}

function nameOf(place: ShelfPlace | null): string {
  if (place === null) return '';
  if (place.type === 'chord') return `chord/${place.step ?? 'next'}`;
  if (place.type === 'offers') return `offers/${placeName(place.place)}`;
  return 'section';
}

function samePlace(a: ShelfPlace | null, b: ShelfPlace | null): boolean {
  return nameOf(a) === nameOf(b);
}

export class Shelf {
  private readonly state = createSignal<ShelfPlace | null>(null, { equals: samePlace });
  private now: ShelfPlace | null = null;
  private section: number | null = null;

  place(): ShelfPlace | null {
    return this.state[0]();
  }

  shows(place: ShelfPlace): boolean {
    return samePlace(this.place(), place);
  }

  isOpenOn(type: ShelfPlace['type']): boolean {
    return this.now?.type === type;
  }

  open(place: ShelfPlace): void {
    this.put(place);
  }

  toggle(place: ShelfPlace): void {
    this.put(samePlace(this.now, place) ? null : place);
  }

  close(): boolean {
    if (this.now === null) return false;
    this.put(null);
    return true;
  }

  followSection(row: number | null): void {
    const before = this.section;
    this.section = row;
    if (row === null) {
      if (this.isOpenOn('section')) this.put(null);
      return;
    }
    if (row !== before) this.put({ type: 'section' });
  }

  reset(): void {
    this.section = null;
    this.put(null);
  }

  private put(place: ShelfPlace | null): void {
    this.now = place;
    this.state[1](place);
  }
}
