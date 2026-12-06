import { onSettled, useContext } from 'solid-js';
import { SessionContext } from './state/session.ts';

const RANGE_DB = 54;
const STEP = 0.004;

export function levelShare(peak: number): number {
  if (peak <= 0) return 0;
  return Math.min(1, Math.max(0, 1 + (20 * Math.log10(peak)) / RANGE_DB));
}

export function Level() {
  const session = useContext(SessionContext);
  let left: HTMLSpanElement | null = null;
  let right: HTMLSpanElement | null = null;
  onSettled(() => {
    let shownLeft = -1;
    let shownRight = -1;
    return session.loop.watch((levels) => {
      const nextLeft = levelShare(levels.peakLeft);
      const nextRight = levelShare(levels.peakRight);
      if (Math.abs(nextLeft - shownLeft) >= STEP) {
        shownLeft = nextLeft;
        left?.style.setProperty('transform', `scaleX(${nextLeft.toFixed(3)})`);
      }
      if (Math.abs(nextRight - shownRight) >= STEP) {
        shownRight = nextRight;
        right?.style.setProperty('transform', `scaleX(${nextRight.toFixed(3)})`);
      }
    });
  });
  return (
    <div
      class="cell level"
      data-testid="engine-status"
      data-running={session.engine() === 'running' ? 'true' : 'false'}
      data-load={session.load().toFixed(3)}
      title={`Voices sounding and output level. Engine load ${Math.round(session.load() * 100)}%`}
    >
      <span class="level-voices" data-testid="voices">
        {session.voices()}
      </span>
      <span
        class="level-meters"
        data-testid="peak"
        data-peak={String(session.peak())}
        data-hue="sage"
      >
        <span class="meter">
          <span
            class="meter-fill"
            ref={(element) => {
              left = element;
            }}
          />
        </span>
        <span class="meter">
          <span
            class="meter-fill"
            ref={(element) => {
              right = element;
            }}
          />
        </span>
      </span>
    </div>
  );
}
