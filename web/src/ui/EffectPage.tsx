import {
  type Element as SolidElement,
  For,
  Show,
  createEffect,
  createMemo,
  createSignal,
  onSettled,
  useContext,
} from 'solid-js';
import type { ChainAddress, FxView, ModuleView, ParamView } from '../generated/protocol.ts';
import { effectName } from './EffectChain.tsx';
import { EffectMark } from './EffectPicker.tsx';
import { Fader } from './Fader.tsx';
import { Icon } from './icons.tsx';
import { eqBands } from './illustration/eq.ts';
import type { Identity } from './illustration/identity.ts';
import { hueAt } from './illustration/illustration.ts';
import { moduleGraphic, pageGraphic } from './illustration/registry.ts';
import type { Hears } from './loop.ts';
import { Menu } from './Menu.tsx';
import { Controls, PageTabs, PlayableStage, StagePicture, mirroredParams } from './ModulePage.tsx';
import { ParamKnobs, pictureHandles } from './ParamKnob.tsx';
import { PresetChooser } from './PresetPicker.tsx';
import {
  type ChainPlace,
  chainName,
  eqAddress,
  eqOf,
  insertAddress,
  insertsOf,
  sameChain,
} from './state/chain.ts';
import { wordsOf } from './state/explanations.ts';
import { type MarkTurner, MarkTurners } from './state/mark-turners.ts';
import {
  FIRST_PAGE,
  type PagePlace,
  isFirstPage,
  modulePages,
  pageShown,
  paramsOn,
} from './state/module-pages.ts';
import { type Session, SessionContext } from './state/session.ts';
import { StepMarker, stepFocus } from './StepStrip.tsx';
import { turnTabs } from './tabs.ts';

const OWN_SOUND = 'Its own sound';
const CUSTOM = 'Custom';

interface SlotPlace {
  readonly chain: ChainAddress;
  readonly slot: number;
}

function sameSlot(a: SlotPlace, b: SlotPlace): boolean {
  return a.slot === b.slot && sameChain(a.chain, b.chain);
}

function hearing(chain: ChainAddress, key: number | null): Hears {
  const track = chain.type === 'track' ? chain.track : null;
  const own: Hears['track'] = (levels) =>
    track === null ? levels.peak : (levels.tracks[track] ?? 0);
  return { track: own, key: key === null ? own : (levels) => levels.tracks[key] ?? 0 };
}

function ChainTabs(props: { place: ChainPlace }) {
  const session = useContext(SessionContext);
  const chain = createMemo(() => props.place.chain);
  const inserts = createMemo(() => insertsOf(session.mirror, chain()));
  const slot = createMemo(() => (props.place.type === 'slot' ? props.place.slot : null));
  return (
    <div
      class="chain-tabs"
      role="tablist"
      aria-label={chainName(session.mirror, chain())}
      onKeyDown={turnTabs}
    >
      <For each={inserts()} keyed={false}>
        {(fx, index) => (
          <button
            type="button"
            role="tab"
            class="cell tab chain-tab"
            data-testid={`chain-tab-${index}`}
            data-on={slot() === index ? 'true' : 'false'}
            data-bypass={fx().bypass ? 'true' : 'false'}
            aria-selected={slot() === index ? 'true' : 'false'}
            onClick={() => {
              session.effects.open({ type: 'slot', chain: chain(), slot: index });
            }}
          >
            <EffectMark module={fx().module} />
            {effectName(session, fx())}
          </button>
        )}
      </For>
      <button
        type="button"
        role="tab"
        class="cell tab chain-tab"
        data-testid="chain-tab-eq"
        data-on={slot() === null ? 'true' : 'false'}
        aria-selected={slot() === null ? 'true' : 'false'}
        onClick={() => {
          session.effects.open({ type: 'eq', chain: chain() });
        }}
      >
        <EffectMark module={session.mirror.catalog()?.eq.id ?? ''} />
        {session.mirror.catalog()?.eq.name}
      </button>
    </div>
  );
}

function SidechainPicker(props: { place: SlotPlace; fx: FxView }) {
  const session = useContext(SessionContext);
  const name = createMemo(() => {
    const source = props.fx.sidechain;
    return source === null ? OWN_SOUND : (session.mirror.track(source)?.name ?? '');
  });
  const choose = (source: number | null): void => {
    session.dispatch({
      type: 'set_insert_sidechain',
      chain: props.place.chain,
      slot: props.place.slot,
      source,
    });
  };
  return (
    <Menu
      testid="sidechain"
      label="Listens to"
      help={session.mirror.catalog()?.slot_help.sidechain}
      value={name()}
      class="cell sidechain"
      face={
        <>
          <span class="label">Listens to</span>
          <span class="value">{name()}</span>
        </>
      }
    >
      {(close) => (
        <>
          <button
            type="button"
            class="menu-item"
            data-hue="sage"
            data-testid="sidechain-own"
            data-on={props.fx.sidechain === null ? 'true' : 'false'}
            onClick={() => {
              choose(null);
              close();
            }}
          >
            {OWN_SOUND}
          </button>
          <For each={session.mirror.usedTracks()} keyed={(track) => track.track}>
            {(track) => (
              <button
                type="button"
                class="menu-item"
                data-hue={hueAt(track().track)}
                data-testid={`sidechain-${track().track}`}
                data-on={props.fx.sidechain === track().track ? 'true' : 'false'}
                onClick={() => {
                  choose(track().track);
                  close();
                }}
              >
                {track().name}
              </button>
            )}
          </For>
        </>
      )}
    </Menu>
  );
}

function SlotMenu(props: { place: SlotPlace }) {
  const session = useContext(SessionContext);
  const count = createMemo(() => insertsOf(session.mirror, props.place.chain).length);
  const move = (by: number): void => {
    const { chain, slot } = props.place;
    session.dispatch({ type: 'move_insert', chain, from: slot, to: slot + by });
    session.effects.open({ type: 'slot', chain, slot: slot + by });
  };
  return (
    <Menu testid="effect-menu" label="More" class="cell icon-cell" face={<Icon name="more" />}>
      {(close) => (
        <>
          <button
            type="button"
            class="menu-item"
            data-testid="move-earlier"
            disabled={props.place.slot === 0}
            onClick={() => {
              close();
              move(-1);
            }}
          >
            Move earlier
          </button>
          <button
            type="button"
            class="menu-item"
            data-testid="move-later"
            disabled={props.place.slot >= count() - 1}
            onClick={() => {
              close();
              move(1);
            }}
          >
            Move later
          </button>
          <button
            type="button"
            class="menu-item"
            data-hue="terracotta"
            data-testid="remove-effect"
            onClick={() => {
              close();
              session.dispatch({
                type: 'remove_insert',
                chain: props.place.chain,
                slot: props.place.slot,
              });
            }}
          >
            Remove
          </button>
        </>
      )}
    </Menu>
  );
}

function SlotControls(props: { place: SlotPlace; fx: FxView; module: ModuleView }) {
  const session = useContext(SessionContext);
  return (
    <>
      <Fader
        session={session}
        label="Wet"
        help={session.mirror.catalog()?.slot_help.wet}
        testid="wet"
        hue="slate"
        target={props.place}
        sameTarget={sameSlot}
        percent={props.fx.wet * 100}
        reset={100}
        onChange={(percent, gesture, place) => {
          session.dispatch({
            type: 'set_insert_wet',
            chain: place.chain,
            slot: place.slot,
            wet: percent / 100,
            gesture_id: gesture,
          });
        }}
        onCancel={(gesture) => {
          session.dispatch({ type: 'cancel_gesture', gesture_id: gesture });
        }}
      />
      <button
        type="button"
        class="cell effect-power"
        ref={(element) => {
          session.explanations.explain(element, () =>
            wordsOf(session.mirror.catalog()?.slot_help.bypass),
          );
        }}
        data-testid="bypass"
        data-hue="sage"
        data-on={props.fx.bypass ? 'false' : 'true'}
        aria-pressed={props.fx.bypass ? 'true' : 'false'}
        aria-label={`Bypass ${props.module.name}`}
        onClick={() => {
          session.dispatch({
            type: 'set_insert_bypass',
            chain: props.place.chain,
            slot: props.place.slot,
            bypass: !props.fx.bypass,
          });
        }}
      >
        <span class="lamp" data-lit={props.fx.bypass ? 'false' : 'true'} />
        {props.fx.bypass ? 'Bypassed' : 'On'}
      </button>
    </>
  );
}

interface FrameProps {
  place: ChainPlace;
  body: SolidElement;
  controls: SolidElement;
}

interface Shown {
  readonly place: SlotPlace;
  readonly fx: FxView;
}

function shownOf(session: Session, place: ChainPlace): Shown | null {
  if (place.type === 'eq') return null;
  const fx = insertsOf(session.mirror, place.chain)[place.slot];
  return fx === undefined ? null : { place: { chain: place.chain, slot: place.slot }, fx };
}

function moduleOf(session: Session, shown: Shown | null): ModuleView | undefined {
  const fx = shown?.fx;
  return fx === undefined || !fx.available
    ? undefined
    : session.mirror.catalog()?.modules.find((known) => known.id === fx.module);
}

function EffectHead(props: { place: ChainPlace }) {
  const session = useContext(SessionContext);
  const shown = createMemo<Shown | null>(() => shownOf(session, props.place));
  const module = createMemo(() => moduleOf(session, shown()));
  return (
    <div class="panel-row stage-context effect-head">
      <Show
        when={shown()}
        fallback={
          <span class="cell effect-title" data-testid="effect-title">
            {session.mirror.catalog()?.eq.name}
          </span>
        }
      >
        {(now) => (
          <>
            <span class="cell effect-title" data-testid="effect-title">
              {effectName(session, now().fx)}
            </span>
            <span class="cell cell-grow prose effect-teaches">
              {module() === undefined ? '' : `Teaches ${module()?.teaches ?? ''}`}
            </span>
            <Show when={module()}>
              {(known) => (
                <>
                  <Show when={known().sidechain}>
                    <SidechainPicker place={now().place} fx={now().fx} />
                  </Show>
                  <PresetChooser
                    module={known().id}
                    applied={now().fx.preset}
                    name={
                      session.mirror
                        .catalog()
                        ?.presets.find((preset) => preset.preset === now().fx.preset)?.name ??
                      CUSTOM
                    }
                    onApply={(preset) => {
                      session.dispatch({
                        type: 'apply_insert_preset',
                        chain: now().place.chain,
                        slot: now().place.slot,
                        preset,
                      });
                    }}
                  />
                </>
              )}
            </Show>
          </>
        )}
      </Show>
    </div>
  );
}

function EffectFrame(props: FrameProps) {
  const session = useContext(SessionContext);
  const step = stepFocus(session);
  let back: HTMLButtonElement | null = null;
  const shown = createMemo<Shown | null>(() => shownOf(session, props.place));
  onSettled(() => {
    if (session.isByKeyboard()) back?.focus();
  });
  return (
    <>
      <section
        class="panel stage synth effect-page"
        data-testid="effect-screen"
        data-stage=""
        data-keeps-step=""
      >
        <div class="panel-row stage-bar">
          <button
            type="button"
            class="cell"
            data-testid="back"
            ref={(element) => {
              back = element;
            }}
            onClick={() => {
              session.effects.close();
            }}
          >
            <Icon name="left" />
            Effects
          </button>
          <div class="cell dock-name">
            <span class="card-name" data-testid="effect-chain">
              {chainName(session.mirror, props.place.chain)}
            </span>
          </div>
          <ChainTabs place={props.place} />
          <span class="cell cell-grow" />
          <Show when={shown()}>{(now) => <SlotMenu place={now().place} />}</Show>
        </div>
        <Show when={step.span() !== null} fallback={<EffectHead place={props.place} />}>
          <StepMarker />
        </Show>
        {props.body}
      </section>
      {props.controls}
    </>
  );
}

function hearingSidechain(chain: ChainAddress, fx: () => FxView): Hears {
  let keyed = hearing(chain, null);
  createEffect(
    () => hearing(chain, fx().sidechain),
    (next) => {
      keyed = next;
    },
  );
  return {
    track: (levels) => keyed.track(levels),
    key: (levels) => keyed.key(levels),
  };
}

function SlotBody(props: {
  chainPlace: ChainPlace;
  place: SlotPlace;
  fx: FxView;
  module: ModuleView;
}) {
  const [place, setPlace] = createSignal<PagePlace>(FIRST_PAGE);
  const pages = createMemo(() => modulePages(props.module));
  const shown = createMemo(() => pageShown(pages(), place()));
  const live = mirroredParams(() => props.fx.params);
  const turners = new MarkTurners<MarkTurner>();
  const listening = hearingSidechain(props.place.chain, () => props.fx);
  return (
    <EffectFrame
      place={props.chainPlace}
      body={
        <div class="stage-body" data-bypass={props.fx.bypass ? 'true' : 'false'}>
          <div class="stage-picture">
            <For each={[`${shown().stage}/${shown().part}`]}>
              {() => (
                <PlayableStage
                  illustration={
                    isFirstPage(shown())
                      ? moduleGraphic(props.module)
                      : pageGraphic(props.module, paramsOn(pages(), shown()))
                  }
                  params={live}
                  label={isFirstPage(shown()) ? props.module.name : shown().stage}
                  hears={listening}
                  handles={pictureHandles(props.module, paramsOn(pages(), shown()))}
                  turners={turners}
                />
              )}
            </For>
          </div>
        </div>
      }
      controls={
        <Controls
          head={
            <>
              <PageTabs pages={pages()} place={place()} onPlace={setPlace} />
              <span class="cell cell-grow" />
              <SlotControls place={props.place} fx={props.fx} module={props.module} />
            </>
          }
        >
          <ParamKnobs
            module={props.module}
            params={paramsOn(pages(), shown())}
            values={props.fx.params}
            live={live}
            turners={turners}
            address={(param) => insertAddress(props.place.chain, props.place.slot, param)}
          />
        </Controls>
      }
    />
  );
}

function EqBody(props: { chainPlace: ChainPlace; chain: ChainAddress; eq: ModuleView }) {
  const session = useContext(SessionContext);
  const [place, setPlace] = createSignal<PagePlace>(FIRST_PAGE);
  const pages = createMemo(() => modulePages(props.eq));
  const shown = createMemo(() => pageShown(pages(), place()));
  const bands = createMemo(() => eqBands(props.eq));
  const identify = (param: ParamView): Identity => {
    const band = bands().findIndex(
      ({ frequency, gain, width }) =>
        param.param === frequency.param || param.param === gain.param || param.param === width.param,
    );
    return { hue: hueAt(band), marker: band };
  };
  const values = createMemo(() => eqOf(session.mirror, props.chain));
  const live = mirroredParams(values);
  const hears = hearing(props.chain, null);
  return (
    <EffectFrame
      place={props.chainPlace}
      body={
        <div class="stage-body">
          <div class="stage-picture">
            <StagePicture
              illustration={moduleGraphic(props.eq)}
              params={live}
              label={props.eq.name}
              hears={hears}
            />
          </div>
        </div>
      }
      controls={
        <Controls
          head={
            <>
              <PageTabs pages={pages()} place={place()} onPlace={setPlace} />
              <span class="cell cell-grow" />
            </>
          }
        >
          <ParamKnobs
            module={props.eq}
            params={paramsOn(pages(), shown())}
            values={values()}
            live={live}
            identify={identify}
            address={(param) => eqAddress(props.chain, param)}
          />
        </Controls>
      }
    />
  );
}

export function EffectPage(props: { place: ChainPlace }) {
  const session = useContext(SessionContext);
  const shown = createMemo<Shown | null>(() => shownOf(session, props.place));
  const module = createMemo(() => moduleOf(session, shown()));
  const body = createMemo<string>(() => {
    const now = shown();
    return now === null ? '' : `${now.place.slot}/${now.fx.module}`;
  });
  const opened = createMemo<SlotPlace | null>(() => shown()?.place ?? null, {
    equals: (a, b) => (a === null || b === null ? a === b : sameSlot(a, b)),
  });
  createEffect(opened, (place) => {
    session.showInsert(place);
  });
  onSettled(() => () => {
    session.showInsert(null);
  });
  return (
    <Show
      when={shown()}
      fallback={
        <Show when={session.mirror.catalog()?.eq}>
          {(eq) => <EqBody chainPlace={props.place} chain={props.place.chain} eq={eq()} />}
        </Show>
      }
    >
      {(now) => (
        <Show
          when={module()}
          fallback={
            <EffectFrame
              place={props.place}
              body={
                <div class="stage-body">
                  <p class="empty" data-testid="effect-missing">
                    This effect needs {now().fx.module}, which is not here
                  </p>
                </div>
              }
              controls={
                <Controls head={<span class="cell cell-grow" />} empty>
                  <span />
                </Controls>
              }
            />
          }
        >
          {(known) => (
            <For each={[body()]}>
              {() => (
                <SlotBody
                  chainPlace={props.place}
                  place={now().place}
                  fx={now().fx}
                  module={known()}
                />
              )}
            </For>
          )}
        </Show>
      )}
    </Show>
  );
}
