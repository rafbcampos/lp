import { createSignal, onSettled, useContext } from 'solid-js';
import { followLoad, isNearLimit, loadPercent, loadWords } from './state/path-words.ts';
import { SessionContext } from './state/session.ts';

export function EngineLoad() {
  const session = useContext(SessionContext);
  const [percent, setPercent] = createSignal(0);
  const [measured, setMeasured] = createSignal(false);
  let fill: HTMLSpanElement | null = null;
  let shown = 0;
  const limits = () => {
    const catalog = session.mirror.catalog();
    return { near: catalog?.load_near ?? 1, shedsFrom: catalog?.load_sheds_from ?? 1 };
  };
  onSettled(() => {
    let last = 0;
    let drawn = -1;
    return session.loop.watch((_, time) => {
      const step = last === 0 ? 0 : time - last;
      last = time;
      shown = followLoad(shown, session.load(), step);
      const next = loadPercent(shown);
      if (next === drawn) return;
      drawn = next;
      fill?.style.setProperty('transform', `scaleX(${Math.min(1, shown).toFixed(2)})`);
      setPercent(next);
      setMeasured(shown > 0);
    });
  });
  return (
    <div
      class="cell engine-load"
      data-testid="engine-load"
      data-hue="sage"
      data-load={percent()}
      data-near={isNearLimit(percent() / 100, limits()) ? 'true' : 'false'}
      data-measured={measured() ? 'true' : 'false'}
      tabindex={0}
      ref={(element) => {
        session.explanations.explain(element, () => {
          const words = session.mirror.catalog()?.screen_words.effects;
          return words === undefined ? null : loadWords(words, measured() ? percent() / 100 : null, limits());
        });
      }}
    >
      <span class="label">{session.mirror.catalog()?.screen_words.effects.load}</span>
      <span class="meter load-meter" aria-hidden="true">
        <span
          class="meter-fill"
          ref={(element) => {
            fill = element;
          }}
        />
        <span class="load-limit" style={{ left: `${limits().shedsFrom * 100}%` }} />
      </span>
      <span class="value load-value">{measured() ? `${percent()}%` : '–'}</span>
    </div>
  );
}
