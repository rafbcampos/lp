import { For, Show, createMemo, createSignal, useContext } from 'solid-js';

import type { Action } from '../generated/protocol.ts';
import { Icon } from './icons.tsx';
import { Menu } from './Menu.tsx';
import { budgetLines, deletion, sampleLine } from './state/bank.ts';
import { SessionContext } from './state/session.ts';

export function BankMenu() {
  const session = useContext(SessionContext);
  const words = createMemo(() => session.mirror.catalog()?.sample_words.bank);
  const bank = () => session.mirror.bank();
  const [asking, setAsking] = createSignal<{ hash: string; words: string; action: Action } | null>(null);
  return (
    <Show when={words()}>
      {(shown) => (
        <Menu
          testid="bank"
          label={shown().title}
          value={budgetLines(bank()?.budget ?? EMPTY, shown())[0] ?? ''}
          class="cell"
          face={
            <>
              <span class="engine-name">{shown().title}</span>
              <Icon name="down" />
            </>
          }
        >
          {() => (
            <div class="engine-list bank-list" role="group" aria-label={shown().title}>
              <For each={budgetLines(bank()?.budget ?? EMPTY, shown())}>
                {(line) => (
                  <p class="prose bank-budget" data-testid="bank-budget">
                    {line}
                  </p>
                )}
              </For>
              <For each={bank()?.samples ?? []}>
                {(sample) => (
                  <div class="menu-item engine bank-sample" data-testid={`bank-${sample.name}`}>
                    <span class="menu-name" title={sample.name}>{sample.name}</span>
                    <span class="prose">{sampleLine(sample, shown())}</span>
                    <Show
                      when={asking()?.hash === sample.hash ? asking() : null}
                      fallback={
                        <button
                          type="button"
                          class="cell"
                          data-testid={`bank-delete-${sample.name}`}
                          onClick={() => {
                            const chosen = deletion(sample, shown());
                            if (chosen.kind === 'outright') session.dispatch(chosen.action);
                            else setAsking({ hash: sample.hash, words: chosen.words, action: chosen.action });
                          }}
                        >
                          {sample.open === null ? shown().delete : shown().remove}
                        </button>
                      }
                    >
                      {(question) => (
                        <span class="bank-confirm" role="alertdialog" aria-label={question().words}>
                          <span class="prose">{question().words}</span>
                          <button
                            type="button"
                            class="cell"
                            data-testid={`bank-keep-${sample.name}`}
                            onClick={() => {
                              setAsking(null);
                            }}
                          >
                            {shown().keep}
                          </button>
                          <button
                            type="button"
                            class="cell"
                            data-testid={`bank-confirm-${sample.name}`}
                            onClick={() => {
                              session.dispatch(question().action);
                              setAsking(null);
                            }}
                          >
                            {shown().confirm}
                          </button>
                        </span>
                      )}
                    </Show>
                  </div>
                )}
              </For>
            </div>
          )}
        </Menu>
      )}
    </Show>
  );
}

const EMPTY = {
  bank_bytes: 0,
  bank_room: null,
  song_bytes: 0,
  song_most_bytes: 0,
  song_samples: 0,
  song_most_samples: 0,
  sample_most_frames: 0,
};
