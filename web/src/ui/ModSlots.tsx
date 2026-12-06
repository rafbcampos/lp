import { type Element as SolidElement, For, Show, createEffect, createMemo, useContext } from 'solid-js';
import type {
  Catalog,
  InstrumentView,
  ModKind,
  ModuleView,
  SlotView,
  TargetView,
} from '../generated/protocol.ts';
import { EffectMark } from './EffectPicker.tsx';
import { Icon } from './icons.tsx';
import {
  FRAME_EDGE_PX,
  FRAME_INSET_PX,
  FRAME_WIDTH_PX,
  SlotGraphic,
  type SlotStrip,
  SlotStripGraphic,
} from './illustration/slots.ts';
import { Menu } from './Menu.tsx';
import { PlayableStage } from './ModulePage.tsx';
import type { PictureHandle } from './ParamKnob.tsx';
import { Picture } from './Picture.tsx';
import { focusIsLost } from './pointer.ts';
import type { LiveParams } from './state/live-params.ts';
import type { MarkTurner, MarkTurners } from './state/mark-turners.ts';
import { SessionContext } from './state/session.ts';
import { byOwner, sameTarget, targetId } from './state/synth-place.ts';

const KINDS: readonly ModKind[] = ['lfo', 'envelope'];
const AIMLESS = 'Moves nothing';
const NO_SOUND = -1;

export function slotModule(catalog: Catalog, kind: ModKind): ModuleView {
  return kind === 'lfo' ? catalog.lfo : catalog.envelope;
}

function aimOf(target: TargetView | null): string {
  return target === null ? AIMLESS : `${target.owner} · ${target.name}`;
}

export interface ModStripProps {
  instrument: InstrumentView;
  catalog: Catalog;
  lives: readonly LiveParams[];
  open: number | null;
  onOpen: (slot: number) => void;
  onFill: (slot: number, kind: ModKind) => void;
  onEmpty: (slot: number) => void;
}

export function ModStrip(props: ModStripProps) {
  const session = useContext(SessionContext);
  const faces: (HTMLButtonElement | undefined)[] = [];
  let root: HTMLElement | null = null;
  const strip: SlotStrip = {
    instrument: NO_SOUND,
    kinds: [],
    values: props.lives.map((live) => live.values),
  };
  createEffect(
    () => ({
      instrument: props.instrument.instrument,
      kinds: props.instrument.slots.map((slot) => slot?.kind ?? null),
    }),
    ({ instrument, kinds }) => {
      const emptied = kinds.findIndex(
        (kind, slot) => kind === null && (strip.kinds[slot] ?? null) !== null,
      );
      const sameSound = strip.instrument === instrument;
      strip.instrument = instrument;
      for (const [slot, kind] of kinds.entries()) strip.kinds[slot] = kind;
      if (sameSound && emptied >= 0 && focusIsLost() && session.isByKeyboard()) {
        root?.querySelectorAll<HTMLElement>(':scope > .mod-cell')[emptied]?.focus();
      }
    },
  );
  createEffect(
    () => props.open,
    (open) => {
      if (open !== null && session.isByKeyboard()) faces[open]?.focus();
    },
  );
  return (
    <div
      class="panel-body mod-strip"
      ref={(element) => {
        root = element;
      }}
      role="group"
      aria-label="Modulation"
      data-testid="mod-strip"
      style={{
        '--frame-inset': `${FRAME_INSET_PX}px`,
        '--frame-width': `${FRAME_WIDTH_PX}px`,
        '--frame-edge': `${FRAME_EDGE_PX}px`,
      }}
    >
      <div class="mod-strip-canvas" aria-hidden="true">
        <Picture
          loop={session.loop}
          illustration={new SlotStripGraphic(props.catalog.lfo, props.catalog.envelope)}
          params={strip}
          label=""
          testid="mod-pictures"
        />
      </div>
      <For each={props.instrument.slots} keyed={false}>
        {(slot, index) => (
          <Show
            when={slot()}
            fallback={
              <Menu
                testid={`mod-socket-${index}`}
                label={`Modulation slot ${index + 1}: empty, add modulation`}
                title={`Modulation slot ${index + 1}`}
                class="mod-cell mod-socket"
                face={
                  <>
                    <span class="mod-frame">
                      <Icon name="plus" />
                    </span>
                    <span class="mod-words">
                      <span class="mod-name">Add modulation</span>
                    </span>
                  </>
                }
              >
                {(close) => (
                  <For each={KINDS}>
                    {(kind) => (
                      <button
                        type="button"
                        class="menu-item effect-choice"
                        data-hue="sage"
                        data-testid={`mod-add-${index}-${kind}`}
                        onClick={() => {
                          close();
                          props.onFill(index, kind);
                        }}
                      >
                        <EffectMark module={slotModule(props.catalog, kind).id} />
                        <span class="effect-name">{slotModule(props.catalog, kind).name}</span>
                        <span class="prose">{slotModule(props.catalog, kind).teaches}</span>
                      </button>
                    )}
                  </For>
                )}
              </Menu>
            }
          >
            {(filled) => (
              <button
                type="button"
                class="mod-cell mod-slot"
                data-hue="sage"
                data-testid={`mod-open-${index}`}
                data-kind={filled().kind}
                data-on={props.open === index ? 'true' : 'false'}
                aria-pressed={props.open === index ? 'true' : 'false'}
                aria-label={`${filled().name}: ${aimOf(filled().target)}`}
                aria-keyshortcuts="Delete"
                ref={(element) => {
                  faces[index] = element;
                  session.explanations.explain(element, () => {
                    const module = slotModule(props.catalog, filled().kind);
                    return `${module.name}: ${module.teaches}. Tap to open.`;
                  });
                }}
                onClick={() => {
                  props.onOpen(index);
                }}
                onKeyDown={(event) => {
                  if (event.key !== 'Delete') return;
                  event.preventDefault();
                  props.onEmpty(index);
                }}
              >
                <span class="mod-frame" />
                <span class="mod-words">
                  <span class="mod-name">{filled().name}</span>
                  <span class="mod-aim" data-testid={`mod-aim-${index}`}>
                    {aimOf(filled().target)}
                  </span>
                </span>
              </button>
            )}
          </Show>
        )}
      </For>
    </div>
  );
}

function TargetMenu(props: { instrument: number; slot: number; view: SlotView }) {
  const session = useContext(SessionContext);
  const groups = createMemo(() => byOwner(props.view.targets));
  const aimed = (target: TargetView): boolean =>
    props.view.target !== null && sameTarget(props.view.target.target, target.target);
  return (
    <Menu
      testid="mod-target"
      label="Moves"
      value={aimOf(props.view.target)}
      class="mod-target"
      face={
        <>
          <span class="label">Moves</span>
          <span class="mod-target-name" data-testid="mod-target-name">
            {props.view.target?.name ?? AIMLESS}
          </span>
          <span class="mod-target-owner">{props.view.target?.owner}</span>
          <Icon name="down" />
        </>
      }
    >
      {(close) => (
        <div class="target-list" data-testid="mod-targets">
          <For each={groups()}>
            {(group) => (
              <>
                <div class="menu-title">{group.owner}</div>
                <div class="chip-grid three">
                  <For each={group.targets}>
                    {(target) => (
                      <button
                        type="button"
                        class="chip"
                        data-hue="slate"
                        data-testid={`aim-${targetId(target.target)}`}
                        data-on={aimed(target) ? 'true' : 'false'}
                        onClick={() => {
                          close();
                          session.dispatch({
                            type: 'set_mod_target',
                            instrument: props.instrument,
                            slot: props.slot,
                            target: target.target,
                          });
                        }}
                      >
                        {target.name}
                      </button>
                    )}
                  </For>
                </div>
              </>
            )}
          </For>
        </div>
      )}
    </Menu>
  );
}

export interface ModHeadProps {
  instrument: number;
  slot: number;
  view: SlotView;
  module: ModuleView;
  parts: SolidElement;
  onEmpty: (slot: number) => void;
}

export function ModHead(props: ModHeadProps) {
  return (
    <>
      <div class="cell mod-title" data-hue="sage" data-slot={props.slot} data-kind={props.view.kind}>
        <EffectMark module={props.module.id} />
        <span data-testid="mod-name">{props.view.name}</span>
      </div>
      {props.parts}
      <TargetMenu instrument={props.instrument} slot={props.slot} view={props.view} />
      <button
        type="button"
        class="cell mod-empty"
        data-testid="mod-empty"
        onClick={() => {
          props.onEmpty(props.slot);
        }}
      >
        <Icon name="remove" />
        Empty slot
      </button>
    </>
  );
}

export interface SlotPictureProps {
  instrument: number;
  slot: number;
  view: SlotView;
  module: ModuleView;
  live: LiveParams;
  handles: readonly PictureHandle[];
  turners: MarkTurners<MarkTurner>;
}

export function SlotPicture(props: SlotPictureProps) {
  return (
    <PlayableStage
      illustration={
        new SlotGraphic(props.view.kind, props.module, {
          instrument: props.instrument,
          slot: props.slot,
        })
      }
      params={props.live}
      label={props.view.name}
      handles={props.handles}
      turners={props.turners}
    />
  );
}
