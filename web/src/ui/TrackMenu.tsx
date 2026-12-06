import { Show, useContext } from 'solid-js';
import { Icon } from './icons.tsx';
import { Menu } from './Menu.tsx';
import { SessionContext } from './state/session.ts';

export function TrackMenu(props: { shared: boolean }) {
  const session = useContext(SessionContext);
  const words = () => session.mirror.catalog()?.screen_words.track_menu;
  const kitRows = () => {
    const kind = session.focusedTrack()?.kind;
    return kind?.type === 'kit' ? kind.rows : [];
  };
  const focusedRow = () => kitRows()[session.row()];
  const lastRow = () => kitRows().length <= 1;
  return (
    <Menu
      testid="track-menu"
      label="Track"
      value={props.shared ? 'shared with another pattern' : undefined}
      class="cell icon-cell track-menu"
      face={
        <>
          <Icon name="more" />
          <Show when={props.shared}>
            <span class="lamp" data-hue="ochre" data-lit="true" />
          </Show>
        </>
      }
    >
      {(close) => (
        <div class="track-choices">
          <Show when={props.shared}>
            <div class="track-choice">
              <button
                type="button"
                class="cell track-act"
                data-testid="make-unique"
                data-hue="ochre"
                aria-describedby="make-unique-note"
                onClick={() => {
                  const pattern = session.mirror.meta()?.current_pattern;
                  const track = session.focusedTrack()?.track;
                  close();
                  if (pattern === undefined || track === undefined) return;
                  session.dispatch({ type: 'make_unique', pattern, track });
                }}
              >
                {words()?.make_unique}
              </button>
              <p class="prose" id="make-unique-note">
                {words()?.shared}
              </p>
            </div>
          </Show>
          <div class="track-choice">
            <button
              type="button"
              class="cell track-act"
              data-testid="remove-track"
              data-hue="terracotta"
              aria-describedby="remove-track-note"
              onClick={() => {
                const track = session.focusedTrack()?.track;
                close();
                if (track === undefined) return;
                session.showView('overview');
                session.dispatch({ type: 'remove_track', track });
              }}
            >
              {words()?.remove}
            </button>
            <p class="prose" id="remove-track-note" data-testid="remove-track-note">
              {words()?.removes}
            </p>
          </div>
          <Show when={focusedRow()}>
            {(row) => (
              <div class="track-choice">
                <button
                  type="button"
                  class="cell track-act"
                  data-testid="remove-row"
                  data-hue="terracotta"
                  aria-describedby="remove-row-note"
                  disabled={lastRow()}
                  onClick={() => {
                    const track = session.focusedTrack()?.track;
                    const at = session.row();
                    close();
                    if (track === undefined) return;
                    session.dispatch({ type: 'remove_kit_row', track, row: at });
                    session.setRow(Math.min(at, kitRows().length - 2));
                  }}
                >
                  {words()?.remove_row.replaceAll('{row}', row().name)}
                </button>
                <p class="prose" id="remove-row-note" data-testid="remove-row-note">
                  {lastRow() ? words()?.last_row : words()?.removes_row}
                </p>
              </div>
            )}
          </Show>
        </div>
      )}
    </Menu>
  );
}
