import { For, Show, createMemo, createSignal, onCleanup, useContext } from 'solid-js';
import type { Chip, LoopView, Meter } from '../generated/protocol.ts';
import { ChipButton } from './ChipButton.tsx';
import { Menu } from './Menu.tsx';
import { LoopPicture } from './OfferPicture.tsx';
import { SessionContext } from './state/session.ts';
import { turnStackedTabs } from './tabs.ts';

const TAKEN_BEAT_MS = 700;

function withHits(words: string | undefined, hits: number): string {
  return (words ?? '').replace('{hits}', String(hits));
}

function chipOf(loop: LoopView, track: number): Chip {
  return {
    name: loop.name,
    detail: loop.kind,
    why: loop.why,
    current: false,
    action: { type: 'apply_pattern_template', template: loop.template, track },
  };
}

function sameMeter(one: Meter, other: Meter): boolean {
  return (
    one.numerator === other.numerator &&
    one.denominator === other.denominator &&
    one.grouping.join() === other.grouping.join()
  );
}

function GenreTab(props: { testid: string; name: string; count: number; on: boolean; onChoose: () => void }) {
  return (
    <button
      type="button"
      role="tab"
      class="loop-genre"
      data-testid={props.testid}
      data-on={props.on ? 'true' : 'false'}
      aria-selected={props.on ? 'true' : 'false'}
      tabindex={props.on ? 0 : -1}
      onClick={() => {
        props.onChoose();
      }}
    >
      <span class="loop-genre-name">{props.name}</span>
      <span class="loop-genre-count">{props.count}</span>
    </button>
  );
}

export function LoopMenu(props: { track: number }) {
  const session = useContext(SessionContext);
  const goesElsewhere = (loop: LoopView): boolean => {
    const pattern = session.mirror.pattern();
    const free = session.mirror.grid(props.track)?.takes_any_meter ?? true;
    return pattern !== undefined && !free && !sameMeter(pattern.meter, loop.meter);
  };
  const writtenHits = createMemo(() => {
    const steps = session.mirror.grid(props.track)?.steps ?? 0;
    const kind = session.mirror.track(props.track)?.kind;
    const rows = kind?.type === 'kit' ? kind.rows.length : 0;
    let hits = 0;
    for (let row = 0; row < rows; row += 1) {
      for (let step = 0; step < steps; step += 1) {
        if (session.mirror.step(props.track, row, step) !== undefined) hits += 1;
      }
    }
    return hits;
  });
  const replacing = (loop: LoopView): number => (goesElsewhere(loop) ? 0 : writtenHits());
  const notes = (loop: LoopView): string[] => {
    const elsewhere = goesElsewhere(loop) ? (session.mirror.catalog()?.loop_words.elsewhere ?? '') : '';
    return [loop.meter_words ?? '', elsewhere].filter((note) => note !== '');
  };
  const [chosenGenre, setChosenGenre] = createSignal<string | null>(null);
  const groups = createMemo(() => session.mirror.catalog()?.drum_loops ?? []);
  const shownGroups = createMemo(() => {
    const genre = chosenGenre();
    return genre === null ? groups() : groups().filter((group) => group.genre === genre);
  });
  const menuWords = () => session.mirror.catalog()?.screen_words.loop_menu;
  let closing: ReturnType<typeof setTimeout> | undefined;
  const stopClosing = (): void => {
    clearTimeout(closing);
    closing = undefined;
  };
  onCleanup(stopClosing);
  return (
    <Menu
      testid="drum-loops"
      label="Drum loops"
      onClose={() => {
        stopClosing();
        session.suggestions.close();
      }}
      face={<>Loops</>}
    >
      {(close, open) => (
        <div class="loop-menu">
          <div class="loop-genres" data-hue="sage">
            <div
              class="loop-genre-columns"
              role="tablist"
              aria-label={menuWords()?.genres}
              onKeyDown={turnStackedTabs}
            >
            <GenreTab
              testid="loop-genre-all"
              name={menuWords()?.all ?? ''}
              count={groups().reduce((count, group) => count + group.loops.length, 0)}
              on={chosenGenre() === null}
              onChoose={() => {
                setChosenGenre(null);
              }}
            />
            <For each={groups()} keyed={(group) => group.genre}>
              {(group) => (
                <GenreTab
                  testid={`loop-genre-${group().genre}`}
                  name={group().genre}
                  count={group().loops.length}
                  on={chosenGenre() === group().genre}
                  onChoose={() => {
                    setChosenGenre(group().genre);
                  }}
                />
              )}
            </For>
            </div>
          </div>
          <div class="loop-list" role="tabpanel" data-testid="loop-list">
            <Show when={writtenHits() > 0}>
              <p class="prose loop-replaces" data-testid="loop-replaces">
                {withHits(session.mirror.catalog()?.loop_words.replaces, writtenHits())}
              </p>
            </Show>
            <For each={shownGroups()} keyed={(group) => group.genre}>
              {(group) => (
                <section aria-label={group().genre}>
                  <div class="menu-title">{group().genre}</div>
                  <div class="suggestions">
                    <For each={group().loops} keyed={(loop) => loop.template}>
                      {(loop, index) => (
                        <ChipButton
                          chip={chipOf(loop(), props.track)}
                          testid={`loop-${loop().template}`}
                          hue="sage"
                          order={index()}
                          explained
                          notes={notes(loop())}
                          picture={
                            <Show when={open()}>
                              <LoopPicture loop={loop()} />
                            </Show>
                          }
                          onTaken={() => {
                            const hits = replacing(loop());
                            if (hits > 0) {
                              session.say(withHits(session.mirror.catalog()?.loop_words.replaced, hits));
                            }
                            stopClosing();
                            closing = setTimeout(close, TAKEN_BEAT_MS);
                          }}
                        />
                      )}
                    </For>
                  </div>
                </section>
              )}
            </For>
          </div>
        </div>
      )}
    </Menu>
  );
}
