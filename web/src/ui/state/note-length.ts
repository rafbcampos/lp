export const QUARTER_STEP = 0.25;
const WHOLE_STEP = 1;
const EDGE = 1e-6;

function nearest(length: number, unit: number, shortest: number): number {
  return Math.max(shortest, Math.round(length / unit) * unit);
}

export class LengthDrag {
  private exact: number;

  constructor(from: number) {
    this.exact = from;
  }

  move(travelledSteps: number, fine: boolean): number {
    this.exact += travelledSteps;
    return fine
      ? nearest(this.exact, QUARTER_STEP, QUARTER_STEP)
      : nearest(this.exact, WHOLE_STEP, WHOLE_STEP);
  }
}

function nextQuarter(length: number, direction: 1 | -1): number {
  const quarters = length / QUARTER_STEP;
  const next = direction > 0 ? Math.floor(quarters + EDGE) + 1 : Math.ceil(quarters - EDGE) - 1;
  return Math.max(QUARTER_STEP, next * QUARTER_STEP);
}

const LENGTH_KEYS: ReadonlyMap<string, 1 | -1> = new Map<string, 1 | -1>([
  ['BracketRight', 1],
  ['BracketLeft', -1],
]);

export function lengthKey(event: Pick<KeyboardEvent, 'code'>): 1 | -1 | null {
  return LENGTH_KEYS.get(event.code) ?? null;
}

export function steppedLength(length: number, direction: 1 | -1, fine: boolean): number {
  if (fine) return nextQuarter(length, direction);
  if (direction > 0) return Math.floor(length + EDGE) + WHOLE_STEP;
  if (length <= WHOLE_STEP + EDGE) return nextQuarter(length, direction);
  return Math.max(WHOLE_STEP, Math.ceil(length - EDGE) - WHOLE_STEP);
}
