import { type Element as SolidElement, For, Show, createEffect, createMemo, createSignal, useContext } from 'solid-js';
import type { InstrumentView, ModKind, ModuleView, PageOwner } from '../generated/protocol.ts';
import { MOD_SLOTS } from '../generated/records.ts';
import { focusedSoundName } from './Dock.tsx';
import { EffectMark } from './EffectPicker.tsx';
import { Icon } from './icons.tsx';
import { hueAt } from './illustration/illustration.ts';
import { moduleGraphic, pageGraphic } from './illustration/registry.ts';
import { SLOT_AMOUNT } from './illustration/slots.ts';
import { Menu } from './Menu.tsx';
import { ModHead, ModStrip, SlotPicture, slotModule } from './ModSlots.tsx';
import { Controls, PageTabs, PlayableStage, mirroredParams } from './ModulePage.tsx';
import { BankMenu } from './BankMenu.tsx';
import { KitMenu } from './KitMenu.tsx';
import { SampleMenu } from './SampleMenu.tsx';
import { SampleStage } from './SampleStage.tsx';
import { SampleWelcome } from './SampleWelcome.tsx';
import { ParamKnobs, pictureHandles, wholePictureHandles } from './ParamKnob.tsx';
import { PlayKeys } from './PlayKeys.tsx';
import { OctaveTools } from './PlayTools.tsx';
import { PresetPicker } from './PresetPicker.tsx';
import { Knobs } from './SourceKnobs.tsx';
import { LiveParams } from './state/live-params.ts';
import { type MarkTurner, MarkTurners } from './state/mark-turners.ts';
import {
  FIRST_PAGE,
  type ModulePages,
  type PagePlace,
  isFirstPage,
  modulePages,
  pageShown,
  paramsOn,
  stageOf,
} from './state/module-pages.ts';
import { wordsOf } from './state/explanations.ts';
import { SessionContext } from './state/session.ts';
import { stillPoint } from './state/values.ts';
import { StepMarker, stepFocus } from './StepStrip.tsx';

interface OpenSlot {
  readonly slot: number;
}

function EngineMenu(props: { instrument: InstrumentView | undefined }) {
  const session = useContext(SessionContext);
  const sources = createMemo(
    () => session.mirror.catalog()?.modules.filter((module) => module.kind === 'source') ?? [],
  );
  const current = createMemo(() =>
    sources().find((module) => module.id === props.instrument?.module),
  );
  return (
    <Menu
      testid="engine"
      label="Engine"
      help={current()?.help ?? undefined}
      value={current()?.name}
      class="cell cell-grow engine-face"
      face={
        <>
          <EffectMark module={current()?.id ?? ''} />
          <span class="engine-name">{current()?.name}</span>
          <span class="prose engine-teaches">Teaches {current()?.teaches}</span>
          <Icon name="down" />
        </>
      }
    >
      {(close) => (
        <div class="engine-list" role="radiogroup" aria-label="Engine">
          <For each={sources()}>
            {(module) => (
              <button
                type="button"
                role="radio"
                class="menu-item engine"
                data-testid={`engine-${module.id}`}
                ref={(element) => {
                  session.explanations.explain(element, () => wordsOf(module.help ?? undefined));
                }}
                data-on={props.instrument?.module === module.id ? 'true' : 'false'}
                aria-checked={props.instrument?.module === module.id ? 'true' : 'false'}
                data-hue="sage"
                onClick={() => {
                  close();
                  const sound = props.instrument;
                  if (sound === undefined || sound.module === module.id) return;
                  session.dispatch({
                    type: 'set_engine',
                    instrument: sound.instrument,
                    module: module.id,
                  });
                }}
              >
                <span class="lamp" data-lit={props.instrument?.module === module.id ? 'true' : 'false'} />
                <span>{module.name}</span>
                <span class="prose">Teaches {module.teaches}</span>
              </button>
            )}
          </For>
        </div>
      )}
    </Menu>
  );
}

function SoundTabs() {
  const session = useContext(SessionContext);
  const rows = createMemo(() => {
    const kind = session.focusedTrack()?.kind;
    return kind?.type === 'kit' ? kind.rows : [];
  });
  return (
    <Show when={rows().length > 0}>
      <div class="sound-tabs" role="tablist" aria-label="Sounds">
        <For each={rows()} keyed={false}>
          {(row, index) => (
            <button
              type="button"
              role="tab"
              class="cell tab"
              data-testid={`sound-${index}`}
              data-hue={hueAt(index)}
              data-on={session.row() === index ? 'true' : 'false'}
              aria-selected={session.row() === index ? 'true' : 'false'}
              onClick={() => {
                session.setRow(index);
              }}
            >
              {row().name}
            </button>
          )}
        </For>
      </div>
    </Show>
  );
}

function slotPlaces(pages: ModulePages): PagePlace[] {
  return [
    FIRST_PAGE,
    ...pages.stages.flatMap((stage) => stage.parts.map((_, part) => ({ stage: stage.name, part }))),
  ];
}

function SlotParts(props: { pages: ModulePages; place: PagePlace; onPlace: (place: PagePlace) => void }) {
  const places = createMemo(() => slotPlaces(props.pages));
  const at = createMemo(() =>
    places().findIndex(
      (known) => known.stage === props.place.stage && known.part === props.place.part,
    ),
  );
  return (
    <Show when={places().length > 1}>
      <div class="page-parts" role="group" aria-label="Pages of this slot">
        <For each={places()}>
          {(known, index) => (
            <button
              type="button"
              class="cell tab page-part"
              data-testid={`slot-page-${index() + 1}`}
              data-on={at() === index() ? 'true' : 'false'}
              aria-pressed={at() === index() ? 'true' : 'false'}
              aria-label={`Slot page ${index() + 1} of ${places().length}`}
              onClick={() => {
                props.onPlace(known);
              }}
            >
              {index() + 1}
            </button>
          )}
        </For>
      </div>
    </Show>
  );
}

function SynthPages(props: { instrument: InstrumentView; module: ModuleView }) {
  const session = useContext(SessionContext);
  const [place, setPlace] = createSignal<PagePlace>(FIRST_PAGE);
  const [slot, setSlot] = createSignal<OpenSlot | null>(null);
  const [slotPlace, setSlotPlace] = createSignal<PagePlace>(FIRST_PAGE);
  const shell = createMemo(() => session.mirror.catalog()?.shell);
  const pages = createMemo(() => modulePages(props.module, shell()));
  const shown = createMemo(() => pageShown(pages(), place()));
  const owner = createMemo<PageOwner>(() => stageOf(pages(), shown())?.owner ?? 'module');
  const params = createMemo(() => paramsOn(pages(), shown()));
  const turners = new MarkTurners<MarkTurner>();

  const source = mirroredParams(() =>
    isFirstPage(shown()) ? session.picturedSource() : props.instrument.source,
  );
  const shellLive = mirroredParams(() => props.instrument.shell);
  const sampled = createMemo(() => {
    const used = props.instrument.sample;
    const track = session.focusedTrack();
    const words = session.mirror.catalog()?.sample_words.screen;
    if (props.module.id !== 'lp.sampler' || used === null || track === undefined || words === undefined) {
      return null;
    }
    const sample = session.mirror.samples().samples.find((one) => one.sample === used.sample);
    if (sample === undefined) return null;
    const row = track.kind.type === 'kit' ? session.row() : 0;
    return { sample, track: track.track, row, words };
  });
  const welcome = createMemo(() => {
    const words = session.mirror.catalog()?.sample_words.screen;
    return props.module.id === 'lp.sampler' && props.instrument.sample === null ? words : undefined;
  });
  const lives = Array.from({ length: MOD_SLOTS }, () => new LiveParams());
  createEffect(
    () => props.instrument.slots,
    (slots) => {
      for (const [index, view] of slots.entries()) lives[index]?.mirror(view?.params ?? []);
    },
  );

  const opened = createMemo(() => {
    const open = slot();
    const catalog = session.mirror.catalog();
    const view = open === null ? null : (props.instrument.slots[open.slot] ?? null);
    const live = open === null ? undefined : lives[open.slot];
    if (open === null || view === null || live === undefined || catalog === null) return null;
    const module = slotModule(catalog, view.kind);
    return { slot: open.slot, view, live, module, pages: modulePages(module) };
  });
  const pictureKey = createMemo(() => {
    const open = opened();
    if (open !== null) return `slot/${props.instrument.instrument}/${open.slot}/${open.view.kind}`;
    const now = shown();
    return `${props.module.id}/${now.stage}/${now.part}`;
  });

  const showPage = (next: PagePlace): void => {
    setSlot(null);
    setPlace(next);
  };
  const openSlot = (index: number): void => {
    setSlotPlace(FIRST_PAGE);
    setSlot({ slot: index });
  };
  const toggleSlot = (index: number): void => {
    if (opened()?.slot === index) setSlot(null);
    else openSlot(index);
  };
  let amountWanted: ModKind | null = null;
  const fill = (index: number, kind: ModKind): void => {
    session.dispatch({ type: 'set_mod_slot', instrument: props.instrument.instrument, slot: index, kind });
    amountWanted = kind;
    openSlot(index);
  };
  createEffect(
    () => opened()?.view.kind ?? null,
    (kind) => {
      const wanted = amountWanted;
      if (wanted === null || kind !== wanted) return;
      const amount = document.querySelector<HTMLElement>(
        `[data-testid="controls"] [data-testid="knob-${SLOT_AMOUNT[wanted]}"]`,
      );
      if (amount === null) return;
      amountWanted = null;
      amount.focus();
      session.explanations.reach(amount);
    },
  );
  const empty = (index: number): void => {
    session.dispatch({ type: 'set_mod_slot', instrument: props.instrument.instrument, slot: index, kind: null });
  };

  createEffect(
    () => session.pointedSynth(),
    (pointed) => {
      if (pointed === null) return;
      if (pointed.type === 'slot') openSlot(pointed.slot);
      else showPage(pointed.type === 'page' ? { stage: pointed.stage, part: pointed.part } : FIRST_PAGE);
      session.followedSynthPoint();
    },
  );

  return (
    <SynthFrame
      instrument={props.instrument}
      body={
        <div class="stage-body">
          <For each={[pictureKey()]}>
            {() => (
              <Show
                when={opened()}
                fallback={
                  <div class="stage-picture">
                    <Show
                      when={isFirstPage(shown())}
                      fallback={
                        <PlayableStage
                          illustration={pageGraphic(
                            owner() === 'shell' ? (shell() ?? props.module) : props.module,
                            params(),
                          )}
                          params={owner() === 'shell' ? shellLive : source}
                          label={shown().stage}
                          handles={pictureHandles(
                            owner() === 'shell' ? (shell() ?? props.module) : props.module,
                            params(),
                          )}
                          turners={turners}
                        />
                      }
                    >
                      <Show
                        when={sampled()}
                        fallback={
                          <Show
                            when={welcome()}
                            fallback={
                              <PlayableStage
                                illustration={moduleGraphic(props.module)}
                                params={source}
                                label={props.module.name}
                                handles={pictureHandles(props.module, params())}
                                turners={turners}
                              />
                            }
                          >
                            {(words) => <SampleWelcome instrument={props.instrument.instrument} words={words()} />}
                          </Show>
                        }
                      >
                        {(heard) => (
                          <For each={[heard().sample.sample]}>
                            {() => (
                              <SampleStage
                                instrument={props.instrument}
                                sample={heard().sample}
                                source={source}
                                track={heard().track}
                                row={heard().row}
                                label={heard().words.picture}
                                help={heard().words.picture_help}
                                words={heard().words}
                              />
                            )}
                          </For>
                        )}
                      </Show>
                    </Show>
                  </div>
                }
              >
                {(open) => (
                  <div
                    class="stage-picture mod-page"
                    data-testid="mod-page"
                    data-slot={open().slot}
                    data-kind={open().view.kind}
                  >
                    <SlotPicture
                      instrument={props.instrument.instrument}
                      slot={open().slot}
                      view={open().view}
                      module={open().module}
                      live={open().live}
                      handles={wholePictureHandles(open().module, paramsOn(open().pages, slotPlace()))}
                      turners={turners}
                    />
                  </div>
                )}
              </Show>
            )}
          </For>
          <aside class="stage-side">
            <Show when={session.mirror.catalog()}>
              {(catalog) => (
                <ModStrip
                  instrument={props.instrument}
                  catalog={catalog()}
                  lives={lives}
                  open={opened()?.slot ?? null}
                  onOpen={toggleSlot}
                  onFill={fill}
                  onEmpty={empty}
                />
              )}
            </Show>
          </aside>
        </div>
      }
      controls={
        <Controls
          head={
            <Show
              when={opened()}
              fallback={<PageTabs pages={pages()} place={place()} onPlace={showPage} />}
            >
              {(open) => (
                <>
                  <PageTabs
                    pages={{ first: pages().first, stages: [] }}
                    place={FIRST_PAGE}
                    onPlace={showPage}
                    elsewhere
                  />
                  <ModHead
                    instrument={props.instrument.instrument}
                    slot={open().slot}
                    view={open().view}
                    module={open().module}
                    parts={
                      <SlotParts pages={open().pages} place={slotPlace()} onPlace={setSlotPlace} />
                    }
                    onEmpty={empty}
                  />
                </>
              )}
            </Show>
          }
        >
          <Show
            when={opened()}
            fallback={
              <Show
                when={owner() === 'shell' && !isFirstPage(shown())}
                fallback={
                  <Knobs
                    instrument={props.instrument}
                    module={props.module}
                    params={params()}
                    target="instrument_source"
                    values={props.instrument.source}
                    live={source}
                    turners={turners}
                  />
                }
              >
                <Show when={shell()}>
                  {(known) => (
                    <Knobs
                      instrument={props.instrument}
                      module={known()}
                      params={params()}
                      target="instrument_shell"
                      values={props.instrument.shell}
                      live={shellLive}
                      turners={turners}
                    />
                  )}
                </Show>
              </Show>
            }
          >
            {(open) => (
              <ParamKnobs
                module={open().module}
                params={paramsOn(open().pages, slotPlace())}
                values={open().view.params}
                live={open().live}
                originOf={stillPoint}
                turners={turners}
                address={(param) => ({
                  type: 'instrument_slot',
                  instrument: props.instrument.instrument,
                  slot: open().slot,
                  param,
                })}
              />
            )}
          </Show>
        </Controls>
      }
    />
  );
}

interface SynthFrameProps {
  instrument: InstrumentView | undefined;
  body: SolidElement;
  controls: SolidElement;
}

function SynthFrame(props: SynthFrameProps) {
  const session = useContext(SessionContext);
  const step = stepFocus(session);
  const kitTrack = createMemo(() => {
    const track = session.focusedTrack();
    return track?.kind.type === 'kit' ? track.track : null;
  });
  return (
    <>
      <section class="panel stage synth" data-testid="synth-screen" data-stage="" data-keeps-step="">
        <div class="panel-row stage-bar">
          <button
            type="button"
            class="cell"
            data-testid="back"
            onClick={() => {
              session.showScreen('sequencer');
            }}
          >
            <Icon name="left" />
            Grid
          </button>
          <div class="cell cell-grow dock-name">
            <span class="card-name" data-testid="synth-sound">
              {focusedSoundName(session)}
            </span>
          </div>
          <PresetPicker />
          <button
            type="button"
            class="cell"
            data-testid="effects"
            onClick={() => {
              session.showEffects();
            }}
          >
            <Icon name="effects" />
            Effects
          </button>
        </div>
        <Show
          when={step.span() !== null}
          fallback={
            <div class="panel-row stage-context">
              <SoundTabs />
              <EngineMenu instrument={props.instrument} />
              <Show when={props.instrument?.module === 'lp.sampler' ? props.instrument : undefined}>
                {(sampler) => (
                  <>
                    <SampleMenu instrument={sampler()} />
                    <KitMenu track={kitTrack()} place="sampler" />
                    <BankMenu />
                  </>
                )}
              </Show>
            </div>
          }
        >
          <StepMarker />
        </Show>
        {props.body}
      </section>
      <div class="panel keys-row">
        <OctaveTools />
        <PlayKeys layout="strip" />
      </div>
      {props.controls}
    </>
  );
}


export function Synth() {
  const session = useContext(SessionContext);
  const ready = createMemo(() => {
    const sound = session.focusedInstrument();
    const module = session.focusedModule();
    return sound === undefined || module === undefined ? null : { sound, module };
  });
  return (
    <div class="screen" data-screen="synth" data-keys="">
      <Show
        when={ready()}
        fallback={
          <SynthFrame
            instrument={undefined}
            body={<div class="stage-body" />}
            controls={
              <Controls head={<span class="cell cell-grow" />} empty>
                <span />
              </Controls>
            }
          />
        }
      >
        {(shown) => (
          <For each={[shown().module.id]}>
            {() => <SynthPages instrument={shown().sound} module={shown().module} />}
          </For>
        )}
      </Show>
    </div>
  );
}
