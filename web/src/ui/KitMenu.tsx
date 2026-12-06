import { For, Show, createMemo, onCleanup, useContext } from 'solid-js';

import type { Action, BankWords, Chip, KitRowView, KitView } from '../generated/protocol.ts';
import { Icon } from './icons.tsx';
import { hueAt } from './illustration/illustration.ts';
import { Menu } from './Menu.tsx';
import { SessionContext } from './state/session.ts';

const TAKEN_BEAT_MS = 700;
const MOST_CLICKS = 2;

function chipOf(kit: KitView, track: number, inUse: boolean): Chip {
  return {
    name: kit.name,
    detail: '',
    why: kit.about,
    current: inUse,
    action: { type: 'use_kit', track, kit: kit.kit },
  };
}

function isHeard(audition: Action | null, kit: KitView, track: number): boolean {
  return audition?.type === 'use_kit' && audition.kit === kit.kit && audition.track === track;
}

function soundsOf(kit: KitView): string {
  return kit.rows.map((row) => row.name).join(' · ');
}

function holder(pointer: number): string {
  return `row:kit:${pointer}`;
}

function KitSounds(props: { track: number; rows: readonly KitRowView[]; words: BankWords }) {
  const session = useContext(SessionContext);
  const release = (event: PointerEvent): void => {
    session.release(holder(event.pointerId));
  };
  return (
    <div class="kit-sounds" data-chip="" data-testid="kit-sounds" role="group" aria-label={props.words.tap_kit}>
      <span class="kit-sounds-word">{props.words.tap_kit}</span>
      <For each={props.rows}>
        {(row, index) => (
          <button
            type="button"
            class="kit-sound"
            data-hue={hueAt(index())}
            data-testid={`kit-sound-${index()}`}
            onPointerDown={(event) => {
              if (event.button !== 0) return;
              session.press(holder(event.pointerId), {
                track: props.track,
                row: index(),
                pitch: row.pitch,
                velocity: session.mirror.playSurface().velocity,
              });
            }}
            onPointerUp={release}
            onPointerCancel={release}
            onPointerLeave={release}
          >
            {row.name}
          </button>
        )}
      </For>
    </div>
  );
}

function KitChoice(props: {
  kit: KitView;
  track: number;
  rows: readonly KitRowView[];
  inUse: boolean;
  words: BankWords;
  order: number;
  onTaken: () => void;
}) {
  const session = useContext(SessionContext);
  const chip = createMemo(() => chipOf(props.kit, props.track, props.inUse));
  const state = () => session.suggestions.state(chip());
  const inHand = () => state() === 'trying';
  const taken = () => session.suggestions.wasTaken(chip());
  const heard = () => isHeard(session.mirror.transport().audition, props.kit, props.track);
  const fetching = () => (inHand() && !heard() ? session.importing() : null);
  return (
    <>
      <button
        type="button"
        class="suggestion kit-choice"
        data-chip=""
        data-testid={`kit-${props.kit.kit}`}
        data-hue="sage"
        data-state={state()}
        data-heard={heard() ? 'true' : 'false'}
        data-taken={taken() ? 'true' : 'false'}
        data-in-use={props.inUse ? 'true' : 'false'}
        aria-pressed={inHand() ? 'mixed' : props.inUse ? 'true' : 'false'}
        style={{ '--order': String(props.order) }}
        ref={(element) => {
          session.explanations.explain(element, () => props.kit.about);
        }}
        onKeyDown={(event) => {
          if (event.repeat && (event.key === 'Enter' || event.key === ' ')) event.preventDefault();
        }}
        onClick={(event) => {
          if (event.detail > MOST_CLICKS) return;
          if (session.suggestions.tap(chip()) === 'taken') props.onTaken();
        }}
      >
        <span class="suggestion-lamp" aria-hidden="true" />
        <span class="suggestion-name">{props.kit.name}</span>
        <span class="suggestion-why prose">{props.kit.about}</span>
        <span class="suggestion-detail">{soundsOf(props.kit)}</span>
        <Show
          when={fetching()}
          fallback={
            <span class="suggestion-detail kit-step" data-testid={taken() ? 'taken' : undefined}>
              {taken()
                ? session.mirror.catalog()?.offer_words.taken
                : inHand()
                  ? props.words.use_kit
                  : props.inUse
                    ? props.words.kit_in_use
                    : props.words.hear_kit}
            </span>
          }
        >
          {(status) => (
            <span
              class="suggestion-detail kit-step kit-fetch"
              data-testid="kit-fetching"
              role="progressbar"
              aria-valuemin="0"
              aria-valuemax="100"
              aria-valuenow={Math.round(status().share * 100)}
              aria-valuetext={status().words}
            >
              {status().words}
              <span class="kit-fetch-line" aria-hidden="true">
                <span class="kit-fetch-fill" style={{ transform: `scaleX(${status().share.toFixed(3)})` }} />
              </span>
            </span>
          )}
        </Show>
      </button>
      <Show when={heard()}>
        <KitSounds track={props.track} rows={props.rows} words={props.words} />
      </Show>
    </>
  );
}

function KitList(props: { track: number | null; words: BankWords; close: () => void }) {
  const session = useContext(SessionContext);
  const kits = () => session.mirror.catalog()?.kits ?? [];
  const kind = () => (props.track === null ? undefined : session.mirror.track(props.track)?.kind);
  const rows = createMemo<readonly KitRowView[]>(() => {
    const known = kind();
    return known?.type === 'kit' ? known.rows : [];
  });
  const inUse = (kit: KitView): boolean => {
    const known = kind();
    return known?.type === 'kit' && known.kits.includes(kit.kit);
  };
  const swapped = createMemo<{ readonly track: number } | null>(
    () => (props.track === null ? null : { track: props.track }),
    { equals: (a, b) => a?.track === b?.track },
  );
  let closing: ReturnType<typeof setTimeout> | undefined;
  const stopClosing = (): void => {
    clearTimeout(closing);
    closing = undefined;
  };
  onCleanup(stopClosing);
  return (
    <div class="kit-list" data-testid="kit-list" data-swaps={props.track === null ? 'false' : 'true'}>
      <Show when={props.track !== null}>
        <p class="prose kit-note" data-testid="kit-note">
          {props.words.use_kit_note}
        </p>
      </Show>
      <For each={kits()}>
        {(kit, index) => (
          <section class="kit-card" aria-label={kit.name}>
            <Show
              when={swapped()}
              keyed
              fallback={
                <div class="kit-about">
                  <span class="suggestion-name">{kit.name}</span>
                  <span class="suggestion-why prose">{kit.about}</span>
                  <span class="suggestion-detail">{soundsOf(kit)}</span>
                </div>
              }
            >
              {(onto) => (
                <KitChoice
                  kit={kit}
                  track={onto.track}
                  rows={rows()}
                  inUse={inUse(kit)}
                  words={props.words}
                  order={index()}
                  onTaken={() => {
                    stopClosing();
                    closing = setTimeout(props.close, TAKEN_BEAT_MS);
                  }}
                />
              )}
            </Show>
            <button
              type="button"
              class="cell kit-add"
              data-testid={`kit-add-${kit.kit}`}
              onClick={() => {
                stopClosing();
                props.close();
                session.dispatch({ type: 'add_kit', kit: kit.kit });
              }}
            >
              <Icon name="plus" />
              {props.words.take_kit}
            </button>
          </section>
        )}
      </For>
    </div>
  );
}

export function KitMenu(props: { track: number | null; place: 'grid' | 'sampler' }) {
  const session = useContext(SessionContext);
  const words = createMemo(() => session.mirror.catalog()?.sample_words.bank);
  return (
    <Show when={words()}>
      {(shown) => (
        <Menu
          testid={props.place === 'grid' ? 'kit' : 'kits'}
          label={props.place === 'grid' ? shown().kit : shown().kits}
          class="cell"
          onClose={() => {
            session.releaseHands();
            session.suggestions.close();
          }}
          face={
            <Show when={props.place === 'sampler'} fallback={<>{shown().kit}</>}>
              <span class="engine-name">{shown().kits}</span>
              <Icon name="down" />
            </Show>
          }
        >
          {(close) => <KitList track={props.track} words={shown()} close={close} />}
        </Menu>
      )}
    </Show>
  );
}
