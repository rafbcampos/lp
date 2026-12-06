import { Show, useContext } from 'solid-js';
import { type Blocked } from './state/availability.ts';
import { SessionContext } from './state/session.ts';
import { Contour } from './Contour.tsx';

interface Words {
  readonly title: string;
  readonly text: string;
}

const WORDS: Record<Blocked, Words> = {
  other_tab: {
    title: 'Open in another tab',
    text: 'Close the other tab to continue here.',
  },
  storage: {
    title: 'Your songs cannot be read right now',
    text: 'Nothing has been changed.',
  },
  failed: {
    title: 'Something went wrong',
    text: 'Reload the page to go on. Saved songs are kept.',
  },
};

export function UnavailablePanel(props: { reason: Blocked }) {
  const session = useContext(SessionContext);
  return (
    <section
      class="panel unavailable"
      role="alert"
      data-testid="unavailable"
      data-reason={props.reason}
    >
      <div class="unavailable-picture">
        <Contour seed={3} playing={false} />
      </div>
      <h1 class="unavailable-title">{WORDS[props.reason].title}</h1>
      <p class="prose">{WORDS[props.reason].text}</p>
      <Show when={props.reason === 'storage'}>
        <button
          type="button"
          class="chip try-again"
          data-hue="sage"
          data-testid="try-again"
          onClick={() => {
            session.dispatch({ type: 'start' });
          }}
        >
          Try again
        </button>
      </Show>
    </section>
  );
}
