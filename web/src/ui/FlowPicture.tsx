import { For, Show, createEffect, createMemo, createSignal, flush, onSettled, useContext } from 'solid-js';
import type { ChainAddress, ParamAddress, ParamValue, TrackMix } from '../generated/protocol.ts';
import { EffectChain, EqTile } from './EffectChain.tsx';
import { EffectPicker } from './EffectPicker.tsx';
import { Icon } from './icons.tsx';
import { FlowGraphic, type FlowStreams } from './illustration/flow.ts';
import {
  type FlowKey,
  type FlowLane,
  type FlowStage,
  flowStreams,
} from './illustration/flow-streams.ts';
import { HUES, type Hue, hueAt } from './illustration/illustration.ts';
import { mirroredParams } from './ModulePage.tsx';
import { OutMeter } from './OutMeter.tsx';
import { TrackMeter } from './Overview.tsx';
import { ParamKnob } from './ParamKnob.tsx';
import { Picture } from './Picture.tsx';
import { StageLevel } from './StageLevel.tsx';
import { busName } from './state/chain.ts';
import {
  FADER_STAGE,
  type Reading,
  STAGES,
  TRACK_STAGES,
  stageIn,
} from './state/path-levels.ts';
import { fill, stageWords } from './state/path-words.ts';
import { SessionContext } from './state/session.ts';
import { turnTabs } from './tabs.ts';

const LEVEL = 0;
const PAN = 1;
const FIRST_SEND = 2;
const MASTER_HUE = 'sage';
const MASTER: ChainAddress = { type: 'master' };

const READ_EVERY_MS = 200;
const MARKS: readonly Reading['mark'][] = ['steady', 'quiet', 'silent', 'hot'];

function busHue(bus: number): Hue {
  return HUES[FIRST_SEND + bus] ?? 'slate';
}

function stagesIn(lane: Element | null | undefined, base: DOMRect): FlowStage[] {
  return [...(lane?.querySelectorAll<HTMLElement>(':scope > [data-flow]') ?? [])].map((tile) => {
    const box = tile.getBoundingClientRect();
    const room = tile.hasAttribute('data-flow-tail')
      ? Number.parseFloat(getComputedStyle(tile).paddingRight)
      : 0;
    return {
      left: box.left - base.left,
      right: box.right - base.left - room,
      top: box.top - base.top,
      bottom: box.bottom - base.top,
      stage: Number(tile.dataset['flow']),
      bypassed: tile.dataset['bypass'] === 'true',
    };
  });
}

function TrackTab(props: { track: TrackMix }) {
  const session = useContext(SessionContext);
  const focused = createMemo(() => session.mirror.transport().focus === props.track.track);
  return (
    <button
      type="button"
      role="tab"
      class="flow-track"
      data-testid={`stream-${props.track.track}`}
      data-flow-track={props.track.track}
      data-hue={hueAt(props.track.track)}
      data-on={focused() ? 'true' : 'false'}
      data-mute={props.track.mute ? 'true' : 'false'}
      aria-selected={focused() ? 'true' : 'false'}
      aria-label={`${props.track.name}${props.track.mute ? ', muted' : ''}${props.track.solo ? ', solo' : ''}`}
      onClick={() => {
        session.focus(props.track.track);
      }}
    >
      <span class="flow-track-name">{props.track.name}</span>
      <span class="flow-track-state" data-kind="mute">{props.track.mute ? 'M' : ''}</span>
      <span class="flow-track-state" data-kind="solo">{props.track.solo ? 'S' : ''}</span>
      <TrackMeter track={props.track.track} />
    </button>
  );
}

function TrackSwitches(props: { track: TrackMix }) {
  const session = useContext(SessionContext);
  return (
    <div class="flow-switches">
      <button
        type="button"
        class="switch"
        data-testid="flow-mute"
        data-on={props.track.mute ? 'true' : 'false'}
        aria-pressed={props.track.mute ? 'true' : 'false'}
        aria-label={`Mute ${props.track.name}`}
        onClick={() => {
          session.dispatch({
            type: 'set_track_mute',
            track: props.track.track,
            mute: !props.track.mute,
          });
        }}
      >
        <span>M</span>
      </button>
      <button
        type="button"
        class="switch"
        data-testid="flow-solo"
        data-on={props.track.solo ? 'true' : 'false'}
        aria-pressed={props.track.solo ? 'true' : 'false'}
        aria-label={`Solo ${props.track.name}`}
        onClick={() => {
          session.dispatch({
            type: 'set_track_solo',
            track: props.track.track,
            solo: !props.track.solo,
          });
        }}
      >
        <span>S</span>
      </button>
    </div>
  );
}

export function FlowPicture() {
  const session = useContext(SessionContext);
  const streams: FlowStreams = { streams: [], arrows: [] };
  const [heard, setHeard] = createSignal(0);
  const [row, setRow] = createSignal<number | null>(null);
  const [picking, setPicking] = createSignal<ChainAddress>(MASTER);
  let picker: HTMLElement | null = null;
  let opener: HTMLElement | null = null;
  let root: HTMLElement | null = null;
  let field: HTMLElement | null = null;
  let stale = true;

  const track = createMemo(() => session.focusedTrack());
  const rows = createMemo(() => {
    const kind = track()?.kind;
    return kind?.type === 'kit' ? kind.rows : [];
  });
  const shownRow = createMemo(() => {
    const chosen = row();
    return chosen !== null && chosen < rows().length ? chosen : null;
  });
  const chain = createMemo<ChainAddress | null>(
    () => {
      const shown = track();
      return shown === undefined ? null : { type: 'track', track: shown.track };
    },
    { equals: (a, b) => a?.type === 'track' && b?.type === 'track' && a.track === b.track },
  );
  const mix = createMemo<readonly ParamValue[]>(() => {
    const chosen = shownRow();
    return (chosen === null ? track()?.mix : rows()[chosen]?.mix) ?? [];
  });
  const live = mirroredParams(mix);
  const hue = createMemo(() => hueAt(track()?.track ?? 0));
  const mixParams = createMemo(() => session.mirror.catalog()?.mix.params ?? []);
  const addressOf = (param: number): ParamAddress => {
    const chosen = shownRow();
    const shown = track()?.track ?? 0;
    return chosen === null
      ? { type: 'track_mix', track: shown, param }
      : { type: 'kit_row_mix', track: shown, row: chosen, param };
  };
  const sound = createMemo(() => session.focusedInstrument()?.name ?? '');
  const drawn = createMemo(() => [
    session.mirror.usedTracks(),
    session.mirror.transport().focus,
    session.mirror.buses(),
    session.mirror.master(),
    rows().length,
    shownRow(),
  ]);
  const words = createMemo(() => session.mirror.catalog()?.screen_words.effects);
  const reading = (stage: number, chainIn: number): Reading => {
    heard();
    return session.loop.path.reading(stage, chainIn);
  };
  const about = (line: string | undefined, stage: number, chainIn: number): string | null => {
    const lines = words();
    if (lines === undefined || line === undefined) return null;
    return stageWords(lines, line, reading(stage, chainIn));
  };

  createEffect(drawn, () => {
    stale = true;
  });

  const laneOf = (id: string, ink: Hue, base: DOMRect): FlowLane => {
    const lane = root?.querySelector(`[data-lane="${id}"]`);
    const box = lane?.getBoundingClientRect() ?? base;
    return {
      left: box.left - base.left,
      right: box.right - base.left,
      middle: box.top - base.top + box.height / 2,
      top: box.top - base.top,
      hue: ink,
      stages: stagesIn(lane, base),
    };
  };

  const keysIn = (base: DOMRect): FlowKey[] => {
    const slots = [...(root?.querySelectorAll<HTMLElement>('.slot[data-key]') ?? [])];
    return slots.flatMap((slot) => {
      const { key } = slot.dataset;
      if (key === undefined || key === '') return [];
      const box = slot.getBoundingClientRect();
      return [
        {
          source: Number(key),
          hue: hueAt(Number(key)),
          x: box.left - base.left + box.width / 2,
          y: box.top - base.top,
        },
      ];
    });
  };

  const layOut = (): void => {
    if (field === null || root === null) return;
    const base = field.getBoundingClientRect();
    const lane = root.querySelector('[data-lane="master"]');
    const master = lane?.getBoundingClientRect() ?? base;
    const out = lane?.querySelector('.out-meter')?.getBoundingClientRect() ?? master;
    const flow = flowStreams({
      tracks: session.mirror.usedTracks().flatMap((known) => {
        const tab = root?.querySelector(`[data-flow-track="${known.track}"]`);
        if (tab === null || tab === undefined) return [];
        const box = tab.getBoundingClientRect();
        return [
          {
            track: known.track,
            hue: hueAt(known.track),
            x: box.left - base.left + box.width / 2,
            focused: session.mirror.transport().focus === known.track,
          },
        ];
      }),
      lane: laneOf('track', hue(), base),
      buses: session.mirror.buses().map((bus) => laneOf(`bus-${bus.bus}`, busHue(bus.bus), base)),
      master: {
        x: master.left - base.left + master.width / 2,
        top: master.top - base.top,
        bottom: out.top - base.top,
        hue: MASTER_HUE,
        stages: stagesIn(lane, base),
      },
      keys: keysIn(base),
      tap: shownRow() === null ? 'after-fader' : 'at-source',
      faderStage: FADER_STAGE,
      liveSend: (bus) => live.values[FIRST_SEND + bus] ?? 0,
    });
    streams.streams = flow.streams;
    streams.arrows = flow.arrows;
  };

  const digest = (): number => {
    const { path } = session.loop;
    let read = 0;
    for (let stage = 0; stage < STAGES; stage++) {
      const change = path.change(stage);
      const rounded = Number.isFinite(change) ? Math.round(change) : 0;
      read = (read * 31 + MARKS.indexOf(path.mark(stage)) * 512 + rounded + 256) % 2147483647;
    }
    return read;
  };

  onSettled(() => {
    const watched = field;
    if (watched === null) throw new Error('the picture settled before it was attached');
    const observer = new ResizeObserver(() => {
      stale = true;
    });
    observer.observe(watched);
    let readAt = 0;
    let read = 0;
    const unwatch = session.loop.watch((_, time) => {
      if (time - readAt >= READ_EVERY_MS) {
        readAt = time;
        const now = digest();
        if (now !== read) {
          read = now;
          setHeard((count) => count + 1);
        }
      }
      if (!stale) return;
      stale = false;
      layOut();
    });
    if (session.isByKeyboard()) {
      const back = session.effects.lastOpened();
      const id = back === null ? null : `open-${back}`;
      root?.querySelector<HTMLElement>(`[data-testid="${id}"]`)?.focus();
    }
    return () => {
      observer.disconnect();
      unwatch();
    };
  });

  const pick = (at: ChainAddress, socket: HTMLElement): void => {
    opener = socket;
    setPicking(at);
    flush();
  };

  const knob = (param: number) => (
    <Show when={mixParams()[param]}>
      {(view) => (
        <ParamKnob
          param={view()}
          values={mix()}
          marker={param}
          hue={HUES[param] ?? 'sage'}
          live={live}
          address={addressOf(param)}
        />
      )}
    </Show>
  );

  return (
    <div
      class="flow-picture"
      ref={(element) => {
        root = element;
      }}
    >
      <div class="panel-row flow-strip" role="tablist" aria-label="Tracks" onKeyDown={turnTabs}>
        <For each={session.mirror.usedTracks()} keyed={(known) => known.track}>
          {(known) => <TrackTab track={known()} />}
        </For>
      </div>
      <Show when={rows().length > 0}>
        <div class="panel-row sound-tabs flow-rows" role="tablist" aria-label="Sounds">
          <button
            type="button"
            role="tab"
            class="cell tab"
            data-testid="mix-kit"
            data-hue={hue()}
            data-on={shownRow() === null ? 'true' : 'false'}
            aria-selected={shownRow() === null ? 'true' : 'false'}
            onClick={() => {
              setRow(null);
            }}
          >
            All
          </button>
          <For each={rows()} keyed={false}>
            {(known, index) => (
              <button
                type="button"
                role="tab"
                class="cell tab"
                data-testid={`mix-row-${index}`}
                data-hue={hueAt(index)}
                data-on={shownRow() === index ? 'true' : 'false'}
                aria-selected={shownRow() === index ? 'true' : 'false'}
                onClick={() => {
                  setRow(index);
                }}
              >
                {known().name}
              </button>
            )}
          </For>
          <span class="cell cell-grow" />
        </div>
      </Show>
      <div class="flow-scroll">
        <div
          class="flow-field"
          style={{ '--slots': String((session.mirror.catalog()?.insert_slots ?? 0) + 1) }}
          ref={(element) => {
            field = element;
          }}
        >
          <div class="flow-canvas" aria-hidden="true">
            <Picture loop={session.loop} illustration={new FlowGraphic()} params={streams} label="" />
          </div>
          <div class="flow-lanes">
            <div class="lane" data-lane="track" role="group" aria-label={track()?.name ?? 'Track'}>
              <Show when={chain()} keyed fallback={<p class="empty">Add a track to begin</p>}>
                {(shown) => (
                  <>
                    <button
                      type="button"
                      class="flow-source"
                      data-testid="flow-synth"
                      data-hue={hue()}
                      data-flow={stageIn(shown)}
                      ref={(element) => {
                        session.explanations.explain(element, () =>
                          about(words()?.source, stageIn(shown), stageIn(shown)),
                        );
                      }}
                      onClick={() => {
                        session.showScreen('synth');
                      }}
                    >
                      <span class="flow-source-name">{track()?.name}</span>
                      <span class="flow-source-sound">{rows().length > 0 ? 'Kit' : sound()}</span>
                      <Icon name="open" />
                      <StageLevel stage={stageIn(shown)} upright />
                    </button>
                    <EffectChain
                      chain={shown}
                      hue={hue()}
                      upright={false}
                      onPick={pick}
                      pickerOf={() => picker}
                      reading={reading}
                    />
                    <EqTile chain={shown} hue={hue()} upright={false} reading={reading} />
                    <div
                      class="flow-tail"
                      data-flow={FADER_STAGE}
                      data-flow-tail=""
                      ref={(element) => {
                        session.explanations.explain(element, () =>
                          about(words()?.fader, FADER_STAGE, TRACK_STAGES),
                        );
                      }}
                    >
                      {knob(LEVEL)}
                      {knob(PAN)}
                      <Show when={track()}>{(known) => <TrackSwitches track={known()} />}</Show>
                      <span class="tail-level" data-hue={hue()}>
                        <StageLevel stage={FADER_STAGE} upright />
                      </span>
                    </div>
                  </>
                )}
              </Show>
            </div>
            <For each={session.mirror.buses()} keyed={(bus) => bus.bus}>
              {(bus) => {
                const at = (): Extract<ChainAddress, { type: 'bus' }> => ({ type: 'bus', bus: bus().bus });
                return (
                  <div
                    class="lane"
                    data-lane={`bus-${at().bus}`}
                    role="group"
                    aria-label={busName(at().bus)}
                  >
                    <div
                      class="flow-send"
                      data-hue={busHue(at().bus)}
                      data-flow={stageIn(at())}
                      ref={(element) => {
                        session.explanations.explain(element, () => {
                          const lines = words();
                          if (lines === undefined) return null;
                          const line = shownRow() === null ? lines.send : lines.row_send;
                          return about(
                            fill(line, { bus: busName(at().bus) }),
                            stageIn(at()),
                            stageIn(at()),
                          );
                        });
                      }}
                    >
                      <Show when={track()}>{knob(FIRST_SEND + at().bus)}</Show>
                      <StageLevel stage={stageIn(at())} upright />
                    </div>
                    <EffectChain
                      chain={at()}
                      hue={busHue(at().bus)}
                      upright={false}
                      onPick={pick}
                      pickerOf={() => picker}
                      reading={reading}
                    />
                    <EqTile chain={at()} hue={busHue(at().bus)} upright={false} reading={reading} />
                    <div class="flow-tail">
                      <span
                        class="lane-label"
                        ref={(element) => {
                          session.explanations.explain(element, () => {
                            const line = words()?.bus_out;
                            return line === undefined ? null : fill(line, { bus: busName(at().bus) });
                          });
                        }}
                      >
                        {busName(at().bus)}
                      </span>
                    </div>
                  </div>
                );
              }}
            </For>
          </div>
          <div class="master-lane" data-lane="master" role="group" aria-label="Master">
            <div
              class="master-in"
              data-hue={MASTER_HUE}
              data-flow={stageIn(MASTER)}
              ref={(element) => {
                session.explanations.explain(element, () =>
                  about(words()?.master_in, stageIn(MASTER), stageIn(MASTER)),
                );
              }}
            >
              <span class="lane-label">Master</span>
              <StageLevel stage={stageIn(MASTER)} upright={false} />
            </div>
            <EffectChain
              chain={MASTER}
              hue={MASTER_HUE}
              upright
              onPick={pick}
              pickerOf={() => picker}
              reading={reading}
            />
            <EqTile chain={MASTER} hue={MASTER_HUE} upright reading={reading} />
            <OutMeter />
          </div>
        </div>
      </div>
      <EffectPicker
        chain={picking()}
        opener={() => opener}
        onPanel={(panel) => {
          picker = panel;
        }}
      />
    </div>
  );
}
