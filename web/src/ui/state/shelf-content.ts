import type { OfferPlace, SongRowView } from '../../generated/protocol.ts';
import type { Mirror } from './mirror.ts';
import type { ShelfPlace } from './shelf.ts';

export type ShelfContent =
  | { readonly type: 'chord'; readonly step: number | null }
  | { readonly type: 'section'; readonly row: SongRowView }
  | { readonly type: 'offers'; readonly place: OfferPlace };

export function shelfContent(
  place: ShelfPlace | null,
  mirror: Pick<Mirror, 'harmony' | 'selectedSection' | 'offersAt'>,
): ShelfContent | null {
  if (place === null) return null;
  if (place.type === 'chord') {
    return mirror.harmony() === null ? null : { type: 'chord', step: place.step };
  }
  if (place.type === 'offers') return mirror.offersAt(place.place) === null ? null : place;
  const row = mirror.selectedSection();
  return row === null ? null : { type: 'section', row };
}
