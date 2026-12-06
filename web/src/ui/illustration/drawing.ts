import {
  emptyPalette,
  type Hue,
  type Levels,
  type ModuleGraphic,
  type ModuleParams,
  type Palette,
  type Pen,
} from './illustration.ts';
import { drawMarker } from './ink.ts';

const MAX_STEP_MS = 100;

export abstract class Drawing implements ModuleGraphic {
  protected readonly palette: Palette = emptyPalette();
  protected width = 0;
  protected height = 0;
  protected step = 0;
  private last = 0;

  resize(width: number, height: number): void {
    this.width = width;
    this.height = height;
  }

  setPalette(palette: Palette): void {
    Object.assign(this.palette, palette);
  }

  draw(ctx: Pen, params: ModuleParams, telemetry: Levels, time: number): void {
    this.step = this.last === 0 ? 0 : Math.min(MAX_STEP_MS, time - this.last);
    this.last = time;
    ctx.clearRect(0, 0, this.width, this.height);
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    this.paint(ctx, params.values, telemetry);
    ctx.globalAlpha = 1;
  }

  protected abstract paint(
    ctx: Pen,
    values: Float32Array,
    telemetry: Levels,
  ): void;

  protected pen(
    ctx: Pen,
    ink: keyof Palette,
    alpha: number,
    width: number,
  ): void {
    ctx.strokeStyle = this.palette[ink];
    ctx.globalAlpha = alpha;
    ctx.lineWidth = width;
  }

  protected line(
    ctx: Pen,
    fromX: number,
    fromY: number,
    toX: number,
    toY: number,
  ): void {
    ctx.beginPath();
    ctx.moveTo(fromX, fromY);
    ctx.lineTo(toX, toY);
    ctx.stroke();
  }

  protected mark(
    ctx: Pen,
    marker: number,
    hue: Hue,
    x: number,
    y: number,
  ): void {
    this.pen(ctx, hue, 1, 1.5);
    drawMarker(
      ctx,
      marker,
      Math.min(this.width - 8, Math.max(8, x)),
      Math.min(this.height - 8, Math.max(8, y)),
    );
  }

  protected dot(ctx: Pen, x: number, y: number, radius: number): void {
    ctx.beginPath();
    ctx.arc(x, y, radius, 0, Math.PI * 2);
    ctx.stroke();
  }
}
