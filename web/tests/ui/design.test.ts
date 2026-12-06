import { describe, expect, it } from 'vitest';
import { STAGE_DESIGN, fitInside } from '../../src/ui/illustration/design.ts';

describe('a picture drawn in design coordinates', () => {
  it('is scaled as a whole to fill a box of its own shape', () => {
    expect(fitInside({ width: 1280, height: 640 }, STAGE_DESIGN)).toEqual({ scale: 2, x: 0, y: 0 });
  });

  it('keeps its shape in a box that is too wide, centred between equal margins', () => {
    const fit = fitInside({ width: 800, height: 160 }, STAGE_DESIGN);
    expect(fit.scale).toBe(0.5);
    expect(fit.y).toBe(0);
    expect(fit.x).toBe((800 - 320) / 2);
  });

  it('keeps its shape in a box that is too tall, centred between equal margins', () => {
    const fit = fitInside({ width: 320, height: 400 }, STAGE_DESIGN);
    expect(fit.scale).toBe(0.5);
    expect(fit.x).toBe(0);
    expect(fit.y).toBe((400 - 160) / 2);
  });

  it('draws nothing in a box with no room', () => {
    expect(fitInside({ width: 0, height: 300 }, STAGE_DESIGN).scale).toBe(0);
  });
});
