import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { isSounding, scopeAt } from '../../web/src/ui/illustration/ink.ts';

const BANK = 0;
const POSITION = 1;
const ROW = 2;
const STEPS = 3;

const BANKS = 4;
const WAVES = 8;
const LAST_WAVE = 6.9999;
const LAST_BANK = 3;
const STEP_SHARPNESS = 16;
const POINTS = 240;

export function steppedPlace(value: number, steps: number): number {
  const whole = Math.floor(value);
  const part = value - whole;
  const sharpened = Math.min(0.5, Math.max(-0.5, (part - 0.5) * STEP_SHARPNESS)) + 0.5;
  return whole + part + steps * (sharpened - part);
}

export class WavetableGraphic extends Drawing {
  protected override paint(
    ctx: Pen,
    values: Float32Array,
    telemetry: Levels,
  ): void {
    const { width, height } = this;
    const steps = values[STEPS] ?? 0;
    const bank = steppedPlace((values[BANK] ?? 0) * LAST_BANK, steps);
    const position = steppedPlace((values[POSITION] ?? 0) * LAST_WAVE, steps);
    const row = steppedPlace((values[ROW] ?? 0) * LAST_WAVE, steps);

    this.scope(ctx, telemetry);
    this.banks(ctx, bank);

    const size = Math.min(width * 0.5, height * 0.58);
    const left = (width - size) / 2;
    const top = height * 0.36;
    const gap = size / (WAVES - 1);
    this.pen(ctx, 'hair', 1, 1);
    for (let y = 0; y < WAVES; y++) {
      for (let x = 0; x < WAVES; x++) this.dot(ctx, left + x * gap, top + y * gap, 1.5);
    }
    const cursorX = left + position * gap;
    const cursorY = top + row * gap;
    this.pen(ctx, 'ochre', 1, 1.5);
    this.line(ctx, left, cursorY, left + size, cursorY);
    this.pen(ctx, 'terracotta', 1, 1.5);
    this.line(ctx, cursorX, top, cursorX, top + size);
    this.pen(ctx, 'slate', 1, 2);
    this.dot(ctx, cursorX, cursorY, 4 + steps * 3);
    this.mark(ctx, 1, 'ochre', cursorX, top + size + 14);
    this.mark(ctx, 2, 'terracotta', left - 16, cursorY);
    this.mark(ctx, 3, 'slate', cursorX + 14, cursorY - 14);
  }

  private scope(ctx: Pen, telemetry: Levels): void {
    const { width, height } = this;
    const left = width * 0.08;
    const span = width * 0.84;
    const middle = height * 0.14;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, middle, left + span, middle);
    if (!isSounding(telemetry)) return;
    this.pen(ctx, 'ink', 0.8, 1.5);
    ctx.beginPath();
    for (let point = 0; point <= POINTS; point++) {
      const share = point / POINTS;
      const y = middle - scopeAt(telemetry, share) * height * 0.09;
      if (point === 0) ctx.moveTo(left + share * span, y);
      else ctx.lineTo(left + share * span, y);
    }
    ctx.stroke();
  }

  private banks(ctx: Pen, bank: number): void {
    const { width, height } = this;
    const tab = width * 0.08;
    const left = (width - tab * BANKS * 1.4) / 2;
    const y = height * 0.28;
    for (let index = 0; index < BANKS; index++) {
      const near = Math.max(0, 1 - Math.abs(bank - index));
      this.pen(ctx, near > 0 ? 'sage' : 'hair', 0.3 + near * 0.7, 1 + near * 2);
      const x = left + index * tab * 1.4;
      this.line(ctx, x, y, x + tab, y);
    }
    this.mark(ctx, 0, 'sage', left + bank * tab * 1.4 + tab / 2, y - 12);
  }
}
