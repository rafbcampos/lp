import { type Element as SolidElement, Show, onSettled, useContext } from 'solid-js';
import { Icon } from './icons.tsx';
import { SessionContext } from './state/session.ts';

export interface ShelfFrameProps {
  name: string;
  head: SolidElement;
  children: SolidElement;
}

const CHOICES = ['[data-state="current"]', '[data-chip]', 'button:not(:disabled)', '[tabindex="0"]'];

function firstChoice(shelf: HTMLElement): HTMLElement | null {
  for (const choice of CHOICES) {
    const found = shelf.querySelector<HTMLElement>(`.shelf-body ${choice}`);
    if (found !== null) return found;
  }
  return shelf.querySelector<HTMLElement>('button');
}

export function ShelfFrame(props: ShelfFrameProps) {
  const session = useContext(SessionContext);
  let shelf: HTMLElement | null = null;
  onSettled(() => {
    if (session.isByKeyboard() && shelf !== null) firstChoice(shelf)?.focus();
    return () => {
      if (!session.isByKeyboard()) return;
      queueMicrotask(() => {
        const opener = session.opener();
        const lost = document.activeElement === null || document.activeElement === document.body;
        if (lost && opener?.isConnected === true) opener.focus();
      });
    };
  });
  return (
    <section
      class="shelf"
      data-testid="shelf"
      aria-label={props.name}
      ref={(element) => {
        shelf = element;
      }}
    >
      <div class="panel-row shelf-head">
        {props.head}
        <Show when={session.suggestions.takenName()}>
          {(name) => (
            <span class="cell taken-note" data-testid="taken-note" role="status">
              {session.mirror.catalog()?.offer_words.taken}: {name()}
            </span>
          )}
        </Show>
        <button
          type="button"
          class="cell icon-cell"
          data-testid="shelf-close"
          aria-label="Close"
          onClick={() => {
            session.closeShelf();
          }}
        >
          <Icon name="close" />
        </button>
      </div>
      <div class="panel-body shelf-body" id="shelf-body" role="tabpanel" aria-label={props.name}>
        {props.children}
      </div>
    </section>
  );
}
