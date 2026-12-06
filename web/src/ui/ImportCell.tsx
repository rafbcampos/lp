import { Show, useContext } from 'solid-js';
import { Icon } from './icons.tsx';
import { SessionContext } from './state/session.ts';

export function ImportCell() {
  const session = useContext(SessionContext);
  return (
    <Show when={session.importing()}>
      {(shown) => (
        <div class="cell export-cell import-cell" data-hue="sage" data-testid="import-progress" title={shown().named}>
          <span
            class="export-words"
            role="progressbar"
            aria-valuemin="0"
            aria-valuemax="100"
            aria-valuenow={Math.round(shown().share * 100)}
            aria-valuetext={shown().named}
          >
            <span class="export-value">{shown().named}</span>
          </span>
          <Show when={shown().cancellable}>
            <button
              type="button"
              class="cell icon-cell"
              data-testid="cancel-import"
              aria-label={session.mirror.catalog()?.sample_words.progress.cancel}
              onClick={() => {
                session.cancelImport();
              }}
            >
              <Icon name="close" />
            </button>
          </Show>
          <span class="export-line" aria-hidden="true">
            <span class="export-fill" style={{ transform: `scaleX(${shown().share.toFixed(3)})` }} />
          </span>
        </div>
      )}
    </Show>
  );
}
