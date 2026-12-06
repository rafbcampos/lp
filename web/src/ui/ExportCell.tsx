import { Show, createMemo, useContext } from 'solid-js';
import { Icon } from './icons.tsx';
import { exportProgress } from './state/export-words.ts';
import { SessionContext } from './state/session.ts';

export function ExportCell() {
  const session = useContext(SessionContext);
  const progress = createMemo(() => exportProgress(session.mirror.exporting()));
  return (
    <Show when={progress()}>
      {(shown) => (
        <div class="cell export-cell" data-hue="ochre" data-testid="export-progress">
          <span
            class="export-words"
            role="progressbar"
            aria-label="Exporting a WAV file"
            aria-valuemin="0"
            aria-valuemax="100"
            aria-valuenow={Math.round(shown().share * 100)}
            aria-valuetext={shown().words}
          >
            <span class="label">WAV</span>
            <span class="export-value">{shown().words}</span>
          </span>
          <button
            type="button"
            class="cell icon-cell"
            data-testid="cancel-export"
            aria-label="Cancel the export"
            onClick={() => {
              session.dispatch({ type: 'cancel_export' });
            }}
          >
            <Icon name="close" />
          </button>
          <span class="export-line" aria-hidden="true">
            <span
              class="export-fill"
              style={{ transform: `scaleX(${shown().share.toFixed(3)})` }}
            />
          </span>
        </div>
      )}
    </Show>
  );
}
