import { For, Show, createSignal, onSettled } from 'solid-js';
import type { Acknowledgement } from '../generated/acknowledgements.ts';
import { Icon } from './icons.tsx';

function Entry(props: { entry: Acknowledgement }) {
  const authors = (): string => props.entry.authors.join(', ');
  return (
    <li>
      <details class="credit" data-testid={`acknowledgement-${props.entry.name}`}>
        <summary class="cell credit-head">
          <Icon name="right" />
          <span class="credit-name">{props.entry.name}</span>
          <span class="quiet credit-licence">{props.entry.licence}</span>
        </summary>
        <div class="credit-body">
          <Show when={authors() !== ''}>
            <p class="prose">By {authors()}</p>
          </Show>
          <Show
            when={props.entry.notice !== ''}
            fallback={<p class="prose">Licence: {props.entry.licence}</p>}
          >
            <pre class="credit-notice">{props.entry.notice}</pre>
          </Show>
        </div>
      </details>
    </li>
  );
}

export function Acknowledgements(props: { onBack: () => void }) {
  const [entries, setEntries] = createSignal<readonly Acknowledgement[]>([]);
  const [state, setState] = createSignal<'loading' | 'ready' | 'failed'>('loading');
  let screen: HTMLElement | null = null;

  const load = async (): Promise<void> => {
    try {
      const { acknowledgements } = await import('../generated/acknowledgements.ts');
      setEntries(acknowledgements);
      setState('ready');
    } catch {
      setState('failed');
    }
  };

  const leaveOnEscape = (event: KeyboardEvent): void => {
    if (event.key === 'Escape') props.onBack();
  };

  onSettled(() => {
    window.addEventListener('keydown', leaveOnEscape);
    screen?.focus();
    void load();
    return () => {
      window.removeEventListener('keydown', leaveOnEscape);
    };
  });

  return (
    <section
      class="panel acknowledgements"
      data-testid="acknowledgements-screen"
      aria-labelledby="acknowledgements-title"
      tabindex="-1"
      ref={(element) => {
        screen = element;
      }}
    >
      <header class="panel-row bar">
        <button
          type="button"
          class="cell"
          data-testid="back"
          onClick={() => {
            props.onBack();
          }}
        >
          <Icon name="left" />
          Home
        </button>
        <h1 class="cell cell-grow bar-name" id="acknowledgements-title">
          Acknowledgements
        </h1>
      </header>
      <div class="panel-body credits">
        <div class="credits-lead">
          <p class="prose">
            Learn &amp; Play is free software under the GNU General Public License, version 3. It
            comes with no warranty.
          </p>
          <p class="prose">It includes the work below. Open a name to read its notice.</p>
        </div>
        <Show when={state() === 'failed'}>
          <p class="prose credits-lead" role="alert">
            The list could not be loaded. Check your connection, then reload the page.
          </p>
        </Show>
        <ul class="credit-list" aria-busy={state() === 'loading' ? 'true' : 'false'}>
          <For each={entries()}>{(entry) => <Entry entry={entry} />}</For>
        </ul>
      </div>
    </section>
  );
}
