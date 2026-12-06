import { For, createMemo, onSettled, useContext } from 'solid-js';
import type { ChainAddress } from '../generated/protocol.ts';
import { moduleMark } from './illustration/registry.ts';
import { MenuFrame, coverStage, placeBeside, returnFocus } from './Menu.tsx';
import { CostBars } from './StageLevel.tsx';
import { wordsOf } from './state/explanations.ts';
import { costWords } from './state/path-words.ts';
import { SessionContext } from './state/session.ts';

export function EffectMark(props: { module: string }) {
  return (
    <svg class="effect-mark" viewBox="0 0 24 24" aria-hidden="true">
      <path d={moduleMark(props.module)} />
    </svg>
  );
}

export interface EffectPickerProps {
  chain: ChainAddress;
  opener: () => HTMLElement | null;
  onPanel: (panel: HTMLElement) => void;
}

export function EffectPicker(props: EffectPickerProps) {
  const session = useContext(SessionContext);
  let panel: HTMLDivElement | null = null;
  const effects = createMemo(
    () => session.mirror.catalog()?.modules.filter((module) => module.kind === 'effect') ?? [],
  );
  const toggled = (event: ToggleEvent): void => {
    const opener = props.opener();
    if (panel === null) return;
    if (event.newState !== 'open') {
      returnFocus(panel, opener);
      return;
    }
    if (opener !== null) placeBeside(opener, panel);
  };
  const opening = (event: ToggleEvent): void => {
    const opener = props.opener();
    if (event.newState === 'open' && opener !== null && panel !== null) coverStage(opener, panel);
  };
  onSettled(() => {
    const target = panel;
    if (target === null) throw new Error('the picker settled before it was attached');
    target.addEventListener('beforetoggle', opening);
    target.addEventListener('toggle', toggled);
    return () => {
      target.removeEventListener('beforetoggle', opening);
      target.removeEventListener('toggle', toggled);
    };
  });
  return (
    <div
      class="menu effect-picker"
      popover="auto"
      data-testid="effect-picker"
      ref={(element) => {
        panel = element;
        props.onPanel(element);
      }}
    >
      <MenuFrame
        title="Add an effect"
        onClose={() => {
          panel?.hidePopover();
        }}
      >
        <For each={effects()}>
          {(module) => (
            <button
              type="button"
              class="menu-item effect-choice"
              data-hue="sage"
              data-testid={`add-${module.id}`}
              ref={(element) => {
                session.explanations.explain(
                  element,
                  () => wordsOf(module.help ?? undefined),
                  () => {
                    const words = session.mirror.catalog()?.screen_words.effects;
                    return words === undefined ? null : costWords(words, module.cost);
                  },
                );
              }}
              onClick={() => {
                panel?.hidePopover();
                session.dispatch({ type: 'add_insert', chain: props.chain, module: module.id });
              }}
            >
              <EffectMark module={module.id} />
              <span class="effect-name">{module.name}</span>
              <span class="prose">{module.teaches}</span>
              <span class="effect-cost" data-testid={`cost-of-${module.id}`} data-cost={module.cost}>
                <CostBars cost={module.cost} />
                <span class="cost-word">
                  {session.mirror.catalog()?.screen_words.effects[module.cost]}
                </span>
              </span>
            </button>
          )}
        </For>
      </MenuFrame>
    </div>
  );
}
