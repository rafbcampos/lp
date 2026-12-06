const LINES = 13;
const POINTS = 110;
export const CONTOUR_WIDTH = 320;
export const CONTOUR_HEIGHT = 120;

function wave(seed: number, harmonic: number): number {
  const mixed = Math.sin(seed * 12.9898 + harmonic * 78.233) * 43_758.5453;
  return mixed - Math.floor(mixed);
}

export function contourLines(seed: number): string[] {
  const peaks = [0, 1, 2, 3].map((index) => ({
    at: 0.14 + 0.24 * index + 0.12 * (wave(seed, index) - 0.5),
    tall: 0.3 + 0.7 * wave(seed, index + 10),
    wide: 0.07 + 0.09 * wave(seed, index + 20),
  }));
  return Array.from({ length: LINES }, (_, line) => {
    const depth = line / (LINES - 1);
    const base = CONTOUR_HEIGHT * (0.5 + 0.44 * depth);
    const points = Array.from({ length: POINTS + 1 }, (_point, index) => {
      const x = index / POINTS;
      const rise = peaks.reduce((sum, peak) => {
        const away = (x - peak.at - (depth - 0.5) * 0.06) / peak.wide;
        return sum + peak.tall * Math.exp(-away * away);
      }, 0);
      const ripple = Math.sin(x * 22 + line * 0.8 + seed) * 1.2;
      const y = base - rise * CONTOUR_HEIGHT * 0.42 * (1 - depth * 0.82) + ripple;
      return `${(x * CONTOUR_WIDTH).toFixed(1)} ${y.toFixed(1)}`;
    });
    return `M${points.join('L')}`;
  });
}
