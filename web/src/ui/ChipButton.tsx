import { type Element as SolidElement, For, Show, useContext } from 'solid-js';
import type { Chip } from '../generated/protocol.ts';
import type { Hue } from './illustration/illustration.ts';
import { SessionContext } from './state/session.ts';

const MOST_CLICKS = 2;

export interface ChipButtonProps {
  chip: Chip;
  testid: string;
  hue: Hue;
  order: number;
  explained?: boolean;
  notes?: readonly string[];
  onTaken?: () => void;
  picture?: SolidElement;
}

export function ChipButton(props: ChipButtonProps) {
  const session = useContext(SessionContext);
  const state = () => session.suggestions.state(props.chip);
  const inHand = () => state() === 'trying' || state() === 'chosen';
  const taken = () => session.suggestions.wasTaken(props.chip);
  const words = () => session.mirror.catalog()?.offer_words;
  return (
    <button
      type="button"
      class="suggestion"
      data-chip=""
      data-testid={props.testid}
      data-hue={props.hue}
      data-state={state()}
      data-taken={taken() ? 'true' : 'false'}
      aria-describedby="rail-words"
      aria-pressed={inHand() ? 'mixed' : state() === 'current' ? 'true' : 'false'}
      style={{ '--order': String(props.order) }}
      ref={(element) => {
        session.explanations.explain(element, () => props.chip.why);
      }}
      onKeyDown={(event) => {
        if (event.repeat && (event.key === 'Enter' || event.key === ' ')) event.preventDefault();
      }}
      onClick={(event) => {
        if (event.detail > MOST_CLICKS) return;
        if (session.suggestions.tap(props.chip) === 'taken') props.onTaken?.();
      }}
    >
      <span class="suggestion-lamp" aria-hidden="true" />
      <span class="suggestion-name">{props.chip.name}</span>
      <Show when={props.chip.detail !== ''}>
        <span class="suggestion-detail">{props.chip.detail}</span>
      </Show>
      {props.picture}
      <For each={props.notes ?? []}>
        {(note) => <span class="suggestion-detail suggestion-note">{note}</span>}
      </For>
      <Show when={props.explained === true}>
        <span class="suggestion-why prose">{props.chip.why}</span>
      </Show>
      <Show when={inHand()}>
        <span class="suggestion-detail suggestion-keep">{words()?.keep}</span>
      </Show>
      <Show when={taken()}>
        <span class="suggestion-detail suggestion-taken" data-testid="taken">
          {words()?.taken}
        </span>
      </Show>
    </button>
  );
}
