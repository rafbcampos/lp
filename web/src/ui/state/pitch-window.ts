export interface PitchWindow {
  readonly top: number;
  readonly room: number;
  readonly rows: number;
}

export interface HiddenNotes {
  readonly above: number;
  readonly below: number;
  readonly nearestAbove: number | null;
  readonly nearestBelow: number | null;
}

export type Way = 'higher' | 'lower';

export function clampTop(top: number, shown: Pick<PitchWindow, 'room' | 'rows'>): number {
  return Math.max(0, Math.min(shown.rows - shown.room, Math.round(top)));
}

export function hiddenNotes(noteRows: readonly number[], shown: PitchWindow): HiddenNotes {
  const above = noteRows.filter((row) => row < shown.top);
  const below = noteRows.filter((row) => row >= shown.top + shown.room);
  return {
    above: above.length,
    below: below.length,
    nearestAbove: above.length === 0 ? null : Math.max(...above),
    nearestBelow: below.length === 0 ? null : Math.min(...below),
  };
}

export function towards(way: Way, shown: PitchWindow, hidden: HiddenNotes): number {
  const page = Math.max(1, shown.room - 1);
  if (way === 'higher') {
    return clampTop(hidden.nearestAbove === null ? shown.top - page : hidden.nearestAbove - shown.room + 2, shown);
  }
  return clampTop(hidden.nearestBelow === null ? shown.top + page : hidden.nearestBelow - 1, shown);
}

export function topAround(share: number, shown: Pick<PitchWindow, 'room' | 'rows'>): number {
  return clampTop(share * shown.rows - shown.room / 2, shown);
}

export function canGo(way: Way, shown: PitchWindow): boolean {
  return way === 'higher' ? shown.top > 0 : shown.top + shown.room < shown.rows;
}
