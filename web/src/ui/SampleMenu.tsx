import { Show, createMemo, useContext } from 'solid-js';

import type { Action, InstrumentView } from '../generated/protocol.ts';
import { Icon } from './icons.tsx';
import { Menu } from './Menu.tsx';
import { SessionContext } from './state/session.ts';

export function SampleMenu(props: { instrument: InstrumentView }) {
  const session = useContext(SessionContext);
  const words = createMemo(() => session.mirror.catalog()?.sample_words.screen);
  const used = (): InstrumentView['sample'] => props.instrument.sample;
  const name = createMemo(() => {
    const sample = used()?.sample;
    return session.mirror.samples().samples.find((one) => one.sample === sample)?.name;
  });
  const resampling = (): boolean => session.mirror.samples().resampling !== null;
  const instrument = (): number => props.instrument.instrument;
  return (
    <Show when={words()}>
      {(shown) => (
        <Menu
          testid="sample"
          label={shown().menu}
          value={name() ?? shown().none}
          class="cell sample-face"
          face={
            <>
              <span class="engine-name" title={name() ?? shown().none}>
                {name() ?? shown().none}
              </span>
              <Icon name="down" />
            </>
          }
        >
          {(close) => {
            const act = (action: Action): void => {
              close();
              session.dispatch(action);
            };
            return (
              <div class="engine-list" role="group" aria-label={shown().menu}>
                <button
                  type="button"
                  class="menu-item engine"
                  data-testid="sample-import"
                  onClick={() => {
                    act({ type: 'import_sample', instrument: instrument() });
                  }}
                >
                  <span class="menu-name">{shown().import}</span>
                  <span class="prose">{shown().import_note}</span>
                </button>
                <button
                  type="button"
                  class="menu-item engine"
                  data-testid="sample-resample"
                  onClick={() => {
                    act(resampling() ? { type: 'stop_resampling' } : { type: 'start_resampling', source: { type: 'master' } });
                  }}
                >
                  <span class="menu-name">{resampling() ? shown().resample_stop : shown().resample}</span>
                  <span class="prose">{shown().resample_note}</span>
                </button>
              </div>
            );
          }}
        </Menu>
      )}
    </Show>
  );
}
