import { useContext } from 'solid-js';

import type { SamplerWords } from '../generated/protocol.ts';
import { Icon } from './icons.tsx';
import { SessionContext } from './state/session.ts';

export function SampleWelcome(props: { instrument: number; words: SamplerWords }) {
  const session = useContext(SessionContext);
  return (
    <div class="sample-welcome" data-testid="sample-welcome">
      <p class="welcome-title">{props.words.welcome_title}</p>
      <p class="prose welcome-note">{props.words.welcome_note}</p>
      <button
        type="button"
        class="cell welcome-import"
        data-testid="welcome-import"
        data-hue="ochre"
        onClick={() => {
          session.ensureSound();
          session.dispatch({ type: 'import_sample', instrument: props.instrument });
        }}
      >
        <Icon name="plus" />
        {props.words.welcome_import}
      </button>
      <p class="prose welcome-kits">{props.words.welcome_kits}</p>
    </div>
  );
}
