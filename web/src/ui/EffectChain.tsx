import { For, Show, createEffect, createMemo, untrack, useContext } from 'solid-js';
import type { ChainAddress, FxView } from '../generated/protocol.ts';
import { EffectMark } from './EffectPicker.tsx';
import { CostBars, StageLevel } from './StageLevel.tsx';
import { Icon } from './icons.tsx';
import type { Hue } from './illustration/illustration.ts';
import { capture } from './pointer.ts';
import { chainId, chainName, insertsOf } from './state/chain.ts';
import { type Reading, stageAfterEq, stageAfterSlot, stageIn } from './state/path-levels.ts';
import { fill, slotWords, stageWords } from './state/path-words.ts';
import { SessionContext } from './state/session.ts';
import { SlotDrag } from './state/slot-drag.ts';

const DROP_SETTLE_MS = 600;
const EARLIER = new Set(['ArrowLeft', 'ArrowUp']);
const LATER = new Set(['ArrowRight', 'ArrowDown']);

export interface EffectChainProps {
  chain: ChainAddress;
  hue: Hue;
  upright: boolean;
  onPick: (chain: ChainAddress, opener: HTMLElement) => void;
  pickerOf: () => HTMLElement | null;
  reading: (stage: number, chainIn: number) => Reading;
}

interface Grip {
  readonly pointer: number;
  readonly slot: number;
  readonly drag: SlotDrag;
}

export function effectName(
  session: { mirror: { catalog: () => { modules: readonly { id: string; name: string }[] } | null } },
  fx: FxView,
): string {
  return (
    session.mirror.catalog()?.modules.find((known) => known.id === fx.module)?.name ?? fx.module
  );
}

export function EffectChain(props: EffectChainProps) {
  const session = useContext(SessionContext);
  const tiles: (HTMLDivElement | undefined)[] = [];
  let grip: Grip | null = null;
  let dragged = false;
  let settling: ReturnType<typeof setTimeout> | undefined;
  const inserts = createMemo(() => insertsOf(session.mirror, props.chain));
  const order = createMemo(() =>
    inserts()
      .map((fx) => fx.module)
      .join(' '),
  );
  const sockets = createMemo(() =>
    Array.from(
      { length: (session.mirror.catalog()?.insert_slots ?? 0) - inserts().length },
      (_, index) => inserts().length + index,
    ),
  );
  const id = createMemo(() => chainId(props.chain));
  const name = createMemo(() => chainName(session.mirror, props.chain));
  const words = createMemo(() => session.mirror.catalog()?.screen_words.effects);
  const moduleOf = (fx: FxView) =>
    session.mirror.catalog()?.modules.find((known) => known.id === fx.module);
  const tracksWith = (module: string): number =>
    props.chain.type === 'track'
      ? session.mirror
          .usedTracks()
          .filter((track) => track.inserts.some((fx) => fx.module === module)).length
      : 0;
  const said = (fx: FxView, slot: number): string | null => {
    const lines = words();
    const module = moduleOf(fx);
    if (lines === undefined || module === undefined) return null;
    const before = inserts()[slot - 1];
    const after = inserts()[slot + 1];
    return slotWords(lines, {
      name: module.name,
      teaches: module.teaches,
      chain: props.chain.type,
      slot,
      before: before === undefined ? null : effectName(session, before),
      after: after === undefined ? null : effectName(session, after),
      bypass: fx.bypass,
      wet: fx.wet,
      cost: module.cost,
      tracksWithIt: tracksWith(fx.module),
      reading: props.reading(stageAfterSlot(props.chain, slot), stageIn(props.chain)),
    });
  };

  const shift = (shiftOf: (slot: number) => number, held: number | null): void => {
    for (const [slot, tile] of tiles.entries()) {
      if (tile === undefined) continue;
      const by = shiftOf(slot);
      tile.style.transform = by === 0 ? '' : `translate${props.upright ? 'Y' : 'X'}(${by}px)`;
      tile.toggleAttribute('data-dragged', slot === held);
      tile.toggleAttribute('data-drop', held !== null && slot !== held);
    }
  };

  const settle = (): void => {
    clearTimeout(settling);
    for (const tile of tiles) tile?.removeAttribute('data-sliding');
    shift(() => 0, null);
  };

  createEffect(order, () => {
    if (grip === null) return;
    dragged = grip.slot < untrack(inserts).length;
    grip = null;
    settle();
  });

  createEffect(inserts, () => {
    if (grip === null) settle();
  });

  const centres = (): number[] =>
    untrack(inserts).flatMap((_, slot) => {
      const box = tiles[slot]?.getBoundingClientRect();
      if (box === undefined) return [];
      return [props.upright ? box.top + box.height / 2 : box.left + box.width / 2];
    });

  const along = (event: PointerEvent): number => (props.upright ? event.clientY : event.clientX);

  const press = (event: PointerEvent & { currentTarget: HTMLElement }, slot: number): void => {
    if (event.button !== 0 || grip !== null) return;
    settle();
    dragged = false;
    capture(event.currentTarget, event.pointerId);
    grip = { pointer: event.pointerId, slot, drag: new SlotDrag(slot, centres(), along(event)) };
  };

  const pull = (event: PointerEvent, slot: number): void => {
    if (grip === null || grip.pointer !== event.pointerId) return;
    const { drag } = grip;
    drag.to(along(event));
    if (!drag.moved()) return;
    dragged = true;
    for (const [index, tile] of tiles.entries()) {
      tile?.toggleAttribute('data-sliding', index !== slot);
    }
    shift((index) => drag.shiftOf(index), slot);
  };

  const drop = (event: PointerEvent, slot: number): void => {
    if (grip === null || grip.pointer !== event.pointerId) return;
    const { drag } = grip;
    grip = null;
    const to = drag.target();
    if (!drag.moved() || to === slot) {
      settle();
      return;
    }
    shift((index) => drag.restOf(index), null);
    settling = setTimeout(settle, DROP_SETTLE_MS);
    session.dispatch({ type: 'move_insert', chain: props.chain, from: slot, to });
  };

  const letGo = (event: PointerEvent): void => {
    if (grip === null || grip.pointer !== event.pointerId) return;
    grip = null;
    settle();
  };

  const byKey = (event: KeyboardEvent, slot: number): void => {
    if (event.key === 'Delete') {
      event.preventDefault();
      session.dispatch({ type: 'remove_insert', chain: props.chain, slot });
      return;
    }
    if (!event.shiftKey) return;
    const by = EARLIER.has(event.key) ? -1 : LATER.has(event.key) ? 1 : 0;
    const to = slot + by;
    if (by === 0 || to < 0 || to >= inserts().length) return;
    event.preventDefault();
    session.dispatch({ type: 'move_insert', chain: props.chain, from: slot, to });
    tiles[to]?.querySelector('button')?.focus();
  };

  return (
    <>
      <For each={inserts()} keyed={false}>
        {(fx, slot) => (
          <div
            class="slot"
            data-testid={`slot-${id()}-${slot}`}
            data-hue={props.hue}
            data-module={fx().module}
            data-bypass={fx().bypass ? 'true' : 'false'}
            data-available={fx().available ? 'true' : 'false'}
            data-key={fx().sidechain ?? ''}
            data-flow={stageAfterSlot(props.chain, slot)}
            data-order={slot + 1}
            ref={(element) => {
              tiles[slot] = element;
            }}
          >
            <button
              type="button"
              class="slot-face"
              data-testid={`open-${id()}-${slot}`}
              aria-label={`${name()}, slot ${slot + 1}: ${effectName(session, fx())}${fx().available ? '' : ', not here'}`}
              aria-keyshortcuts="Shift+ArrowLeft Shift+ArrowRight Delete"
              ref={(element) => {
                session.explanations.explain(
                  element,
                  () => said(fx(), slot),
                  () => words()?.reorder ?? null,
                );
              }}
              onPointerDown={(event) => {
                press(event, slot);
              }}
              onPointerMove={(event) => {
                pull(event, slot);
              }}
              onPointerUp={(event) => {
                drop(event, slot);
              }}
              onPointerCancel={letGo}
              onLostPointerCapture={letGo}
              onKeyDown={(event) => {
                byKey(event, slot);
              }}
              onClick={() => {
                if (dragged) {
                  dragged = false;
                  return;
                }
                session.effects.open({ type: 'slot', chain: props.chain, slot });
              }}
            >
              <span class="slot-order" data-testid={`order-${id()}-${slot}`}>
                {slot + 1}
              </span>
              <span class="slot-grip" aria-hidden="true" />
              <EffectMark module={fx().module} />
              <span class="slot-name">{effectName(session, fx())}</span>
              <span class="slot-wet">
                {fx().available ? (fx().wet < 1 ? `${Math.round(fx().wet * 100)}%` : '') : 'Not here'}
              </span>
              <Show when={moduleOf(fx())}>
                {(module) => (
                  <span class="slot-cost" data-testid={`cost-${id()}-${slot}`} data-cost={module().cost}>
                    <CostBars cost={module().cost} />
                  </span>
                )}
              </Show>
            </button>
            <button
              type="button"
              class="slot-power"
              data-testid={`bypass-${id()}-${slot}`}
              aria-pressed={fx().bypass ? 'true' : 'false'}
              aria-label={`Bypass ${effectName(session, fx())}`}
              onClick={() => {
                session.dispatch({
                  type: 'set_insert_bypass',
                  chain: props.chain,
                  slot,
                  bypass: !fx().bypass,
                });
              }}
            >
              <span class="lamp" data-lit={fx().bypass ? 'false' : 'true'} />
              <span class="slot-state">{fx().bypass ? 'Off' : 'On'}</span>
            </button>
            <StageLevel stage={stageAfterSlot(props.chain, slot)} upright={!props.upright} />
          </div>
        )}
      </For>
      <For each={sockets()}>
        {(slot) => (
          <button
            type="button"
            class="socket"
            data-testid={`socket-${id()}-${slot}`}
            data-hue={props.hue}
            data-flow={stageAfterSlot(props.chain, slot)}
            aria-label={`${name()}, slot ${slot + 1}: empty, add an effect`}
            aria-haspopup="menu"
            ref={(element) => {
              queueMicrotask(() => {
                const picker = props.pickerOf();
                if (picker !== null) element.popoverTargetElement = picker;
              });
            }}
            onClick={(event) => {
              props.onPick(props.chain, event.currentTarget);
            }}
          >
            <Icon name="plus" />
          </button>
        )}
      </For>
    </>
  );
}

export function EqTile(props: {
  chain: ChainAddress;
  hue: Hue;
  upright: boolean;
  reading: (stage: number, chainIn: number) => Reading;
}) {
  const session = useContext(SessionContext);
  const eq = createMemo(() => session.mirror.catalog()?.eq);
  return (
    <div class="slot eq-tile" data-hue={props.hue} data-flow={stageAfterEq(props.chain)}>
      <button
        type="button"
        class="slot-face"
        data-testid={`open-${chainId(props.chain)}-eq`}
        aria-label={`${chainName(session.mirror, props.chain)}: ${eq()?.name ?? ''}`}
        ref={(element) => {
          session.explanations.explain(element, () => {
            const module = eq();
            const lines = session.mirror.catalog()?.screen_words.effects;
            if (module === undefined || lines === undefined) return null;
            return stageWords(
              lines,
              fill(lines.eq, { name: module.name, teaches: module.teaches }),
              props.reading(stageAfterEq(props.chain), stageIn(props.chain)),
            );
          });
        }}
        onClick={() => {
          session.effects.open({ type: 'eq', chain: props.chain });
        }}
      >
        <Show when={eq()}>{(module) => <EffectMark module={module().id} />}</Show>
        <span class="slot-name">{eq()?.name}</span>
      </button>
      <StageLevel stage={stageAfterEq(props.chain)} upright={!props.upright} />
    </div>
  );
}
