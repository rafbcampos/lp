export interface Size {
  readonly width: number;
  readonly height: number;
}

export interface Fit {
  readonly scale: number;
  readonly x: number;
  readonly y: number;
}

export const STAGE_DESIGN: Size = { width: 640, height: 320 };

export function fitInside(box: Size, design: Size): Fit {
  if (box.width <= 0 || box.height <= 0) return { scale: 0, x: 0, y: 0 };
  const scale = Math.min(box.width / design.width, box.height / design.height);
  return {
    scale,
    x: (box.width - design.width * scale) / 2,
    y: (box.height - design.height * scale) / 2,
  };
}
