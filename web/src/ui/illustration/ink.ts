import type { Levels, Pen } from './illustration.ts';
import { markDrawn } from './marks.ts';

const TAU = Math.PI * 2;
const MARK = 4;
const SOUNDING = 0.002;
const FULL_SCOPE = 0.24;

export const MARKER_PATHS: readonly string[] = [
  'M8 3.5a4.5 4.5 0 1 1 0 9a4.5 4.5 0 1 1 0 -9z',
  'M8 2.5L13.5 8L8 13.5L2.5 8z',
  'M8 3L13.2 12.5L2.8 12.5z',
  'M3.8 3.8H12.2V12.2H3.8z',
  'M8 2.5V13.5M2.5 8H13.5',
  'M2.8 3.5L13.2 3.5L8 13z',
  'M5.2 3H10.8L13.6 8L10.8 13H5.2L2.4 8z',
  'M3.5 3.5L12.5 12.5M12.5 3.5L3.5 12.5',
];

export function markerPath(index: number): string {
  return MARKER_PATHS[index % MARKER_PATHS.length] ?? '';
}

export function drawMarker(
  ctx: Pen,
  index: number,
  x: number,
  y: number,
): void {
  markDrawn(ctx, index, x, y);
  ctx.beginPath();
  switch (index % MARKER_PATHS.length) {
    case 0:
      ctx.arc(x, y, MARK, 0, TAU);
      break;
    case 1:
      ctx.moveTo(x, y - MARK - 1);
      ctx.lineTo(x + MARK + 1, y);
      ctx.lineTo(x, y + MARK + 1);
      ctx.lineTo(x - MARK - 1, y);
      ctx.closePath();
      break;
    case 2:
      ctx.moveTo(x, y - MARK);
      ctx.lineTo(x + MARK + 1, y + MARK);
      ctx.lineTo(x - MARK - 1, y + MARK);
      ctx.closePath();
      break;
    case 3:
      ctx.rect(x - MARK, y - MARK, MARK * 2, MARK * 2);
      break;
    case 4:
      ctx.moveTo(x, y - MARK - 1);
      ctx.lineTo(x, y + MARK + 1);
      ctx.moveTo(x - MARK - 1, y);
      ctx.lineTo(x + MARK + 1, y);
      break;
    case 5:
      ctx.moveTo(x - MARK - 1, y - MARK);
      ctx.lineTo(x + MARK + 1, y - MARK);
      ctx.lineTo(x, y + MARK);
      ctx.closePath();
      break;
    case 6:
      ctx.moveTo(x - 3, y - MARK);
      ctx.lineTo(x + 3, y - MARK);
      ctx.lineTo(x + MARK + 2, y);
      ctx.lineTo(x + 3, y + MARK);
      ctx.lineTo(x - 3, y + MARK);
      ctx.lineTo(x - MARK - 2, y);
      ctx.closePath();
      break;
    default:
      ctx.moveTo(x - MARK, y - MARK);
      ctx.lineTo(x + MARK, y + MARK);
      ctx.moveTo(x + MARK, y - MARK);
      ctx.lineTo(x - MARK, y + MARK);
  }
  ctx.stroke();
}

export function isSounding(telemetry: Levels): boolean {
  return telemetry.track > SOUNDING;
}

export function scopeAt(telemetry: Levels, share: number): number {
  const { scope, scopeStart } = telemetry;
  const last = scope.length - 1;
  const reach = scope.length / 2;
  const at = Math.min(last, scopeStart + share * reach);
  const before = Math.floor(at);
  const here = scope[before] ?? 0;
  const next = scope[Math.min(last, before + 1)] ?? here;
  const value = here + (next - here) * (at - before);
  return Math.tanh(value / FULL_SCOPE);
}

export function pinned(share: number): number {
  return Math.sqrt(Math.max(0, Math.sin(Math.PI * share)));
}
