import { onSettled, useContext } from 'solid-js';
import { levelShare } from './Level.tsx';
import { SessionContext } from './state/session.ts';

const STEP = 0.004;

export function OutMeter() {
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
      class="out-meter"
      data-testid="out-meter"
      data-hue="sage"
      ref={(element) => {
        session.explanations.explain(
          element,
          () => session.mirror.catalog()?.screen_words.effects.limiter ?? null,
        );
      }}
    >
      <span class="out-limit">Limiter</span>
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
    </div>
  );
}
