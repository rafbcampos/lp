import { For, Show, createMemo, onSettled, useContext } from 'solid-js';
import { Icon } from './icons.tsx';
import { Menu } from './Menu.tsx';
import { capture } from './pointer.ts';
import { type PresetGroup, presetGroups, shownOrder, stepFrom } from './state/preset-groups.ts';
import { SessionContext } from './state/session.ts';
import { Swipe } from './state/swipe.ts';

const SWIPE_PX = 40;

export interface PresetChooserProps {
  module: string | undefined;
  applied: string | null | undefined;
  namedAfter?: string | null | undefined;
  name: string | undefined;
  onApply: (preset: string) => void;
}

export function PresetChooser(props: PresetChooserProps) {
  const session = useContext(SessionContext);
  const groups = createMemo<readonly PresetGroup[]>(() => {
    const catalog = session.mirror.catalog();
    if (catalog === null) return [];
    const held = catalog.presets.filter((known) => known.module === props.module);
    return presetGroups(held, catalog.purposes);
  });
  const current = (): string | null | undefined => props.namedAfter ?? props.applied;
  const apply = (preset: string): void => {
    props.onApply(preset);
  };
  const move = (by: number): void => {
    const next = stepFrom(shownOrder(groups()), current(), by);
    if (next !== undefined) apply(next.preset);
  };
  const swipe = new Swipe(SWIPE_PX);
  const release = (event: PointerEvent): void => {
    swipe.release(event.pointerId);
  };
  onSettled(() => {
    window.addEventListener('pointerup', release);
    window.addEventListener('pointercancel', release);
    return () => {
      window.removeEventListener('pointerup', release);
      window.removeEventListener('pointercancel', release);
    };
  });
  return (
    <div class="preset-picker">
      <button
        type="button"
        class="cell icon-cell"
        data-testid="preset-previous"
        aria-label="Previous preset"
        onClick={() => {
          move(-1);
        }}
      >
        <Icon name="left" />
      </button>
      <div
        class="preset-swipe"
        onPointerDown={(event) => {
          swipe.press(event.pointerId, event.clientX);
        }}
        onPointerMove={(event) => {
          const turn = swipe.drag(event.pointerId, event.clientX);
          if (turn === 0) return;
          capture(event.currentTarget, event.pointerId);
          move(turn);
        }}
      >
        <Menu
          testid="presets"
          label="Preset"
          value={props.name}
          class="cell preset-name"
          face={<span class="card-name">{props.name}</span>}
        >
          {(close) => (
            <div class="preset-list">
              <For each={groups()} keyed={(group) => group.key}>
                {(group) => (
                  <section
                    class="preset-group"
                    data-headed={group().heading === null ? undefined : true}
                    aria-label={group().heading ?? undefined}
                  >
                    <Show when={group().heading}>
                      {(heading) => <div class="menu-title">{heading()}</div>}
                    </Show>
                    <div class="preset-grid">
                      <For each={group().presets} keyed={(preset) => preset.preset}>
                        {(preset) => (
                          <button
                            type="button"
                            class="menu-item"
                            data-hue="sage"
                            data-testid={`preset-${preset().preset}`}
                            data-on={preset().preset === current() ? 'true' : 'false'}
                            data-changed={
                              preset().preset === current() && props.applied !== current()
                                ? 'true'
                                : 'false'
                            }
                            aria-current={preset().preset === current() ? 'true' : undefined}
                            ref={(element) => {
                              session.explanations.explain(element, () =>
                                preset().about === '' ? null : preset().about,
                              );
                            }}
                            onClick={() => {
                              apply(preset().preset);
                              close();
                            }}
                          >
                            {preset().name}
                          </button>
                        )}
                      </For>
                    </div>
                  </section>
                )}
              </For>
            </div>
          )}
        </Menu>
      </div>
      <button
        type="button"
        class="cell icon-cell"
        data-testid="preset-next"
        aria-label="Next preset"
        onClick={() => {
          move(1);
        }}
      >
        <Icon name="right" />
      </button>
    </div>
  );
}

export function PresetPicker() {
  const session = useContext(SessionContext);
  return (
    <PresetChooser
      module={session.focusedInstrument()?.module}
      applied={session.focusedInstrument()?.preset}
      namedAfter={session.focusedInstrument()?.named_after}
      name={session.focusedInstrument()?.name}
      onApply={(preset) => {
        const instrument = session.focusedInstrument()?.instrument;
        if (instrument === undefined) return;
        session.dispatch({ type: 'apply_preset', instrument, preset });
      }}
    />
  );
}
