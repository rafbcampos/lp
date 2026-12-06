import { type Element as SolidElement, For, Show, createEffect, useContext } from 'solid-js';
import type { ParamValue } from '../generated/protocol.ts';
import { STAGE_DESIGN } from './illustration/design.ts';
import type { Illustration, ModuleGraphic, ModuleParams } from './illustration/illustration.ts';
import type { Hears } from './loop.ts';
import type { PictureHandle } from './ParamKnob.tsx';
import { Picture } from './Picture.tsx';
import { PlayablePicture } from './PlayablePicture.tsx';
import { LiveParams } from './state/live-params.ts';
import type { MarkTurner, MarkTurners } from './state/mark-turners.ts';
import {
  FIRST_PAGE,
  type ModulePages,
  type PagePlace,
  pageShown,
  stageOf,
  stageTapped,
} from './state/module-pages.ts';
import { SessionContext } from './state/session.ts';
import { turnTabs } from './tabs.ts';

export function mirroredParams(values: () => readonly ParamValue[]): LiveParams {
  const live = new LiveParams();
  createEffect(values, (known) => {
    live.mirror(known);
  });
  return live;
}

export interface StagePictureProps<Params> {
  illustration: Illustration<Params>;
  params: Params;
  label: string;
  hears?: Hears | undefined;
  testid?: string | undefined;
}

export function StagePicture<Params>(props: StagePictureProps<Params>) {
  const session = useContext(SessionContext);
  return (
    <Picture
      loop={session.loop}
      illustration={props.illustration}
      params={props.params}
      label={props.label}
      hears={props.hears}
      testid={props.testid}
      design={STAGE_DESIGN}
    />
  );
}

export interface PlayableStageProps {
  illustration: ModuleGraphic;
  params: ModuleParams;
  label: string;
  hears?: Hears | undefined;
  handles: readonly PictureHandle[];
  turners: MarkTurners<MarkTurner>;
}

export function PlayableStage(props: PlayableStageProps) {
  return (
    <PlayablePicture
      illustration={props.illustration}
      params={props.params}
      label={props.label}
      hears={props.hears}
      design={STAGE_DESIGN}
      handles={props.handles}
      turners={props.turners}
    />
  );
}

export interface PageTabsProps {
  pages: ModulePages;
  place: PagePlace;
  onPlace: (place: PagePlace) => void;
  elsewhere?: boolean;
}

const FIRST_NAME = 'Main';

export function PageTabs(props: PageTabsProps) {
  const shown = () => pageShown(props.pages, props.place);
  const on = (stage: string): boolean => props.elsewhere !== true && shown().stage === stage;
  const parts = () => (props.elsewhere === true ? 1 : (stageOf(props.pages, shown())?.parts.length ?? 1));
  const tab = (stage: string, name: string) => (
    <button
      type="button"
      role="tab"
      class="cell tab page-tab-name"
      data-testid={`page-${name.toLowerCase()}`}
      data-on={on(stage) ? 'true' : 'false'}
      aria-selected={on(stage) ? 'true' : 'false'}
      onClick={() => {
        props.onPlace(
          props.elsewhere === true
            ? pageShown(props.pages, { stage, part: 0 })
            : stageTapped(props.pages, props.place, stage),
        );
      }}
    >
      {name}
    </button>
  );
  return (
    <>
      <div class="page-tabs" role="tablist" aria-label="Pages" onKeyDown={turnTabs}>
        {tab(FIRST_PAGE.stage, FIRST_NAME)}
        <For each={props.pages.stages}>{(stage) => tab(stage.name, stage.name)}</For>
      </div>
      <Show when={parts() > 1}>
        <div class="page-parts" role="group" aria-label={`Parts of ${shown().stage}`}>
          <For each={Array.from({ length: parts() }, (_, part) => part)}>
            {(part) => (
              <button
                type="button"
                class="cell tab page-part"
                data-testid={`page-part-${part + 1}`}
                data-on={shown().part === part ? 'true' : 'false'}
                aria-pressed={shown().part === part ? 'true' : 'false'}
                aria-label={`${shown().stage}, part ${part + 1} of ${parts()}`}
                onClick={() => {
                  props.onPlace({ stage: shown().stage, part });
                }}
              >
                {part + 1}
              </button>
            )}
          </For>
        </div>
      </Show>
    </>
  );
}

export interface ControlsProps {
  head: SolidElement;
  children: SolidElement;
  testid?: string | undefined;
  hue?: string | undefined;
  empty?: boolean;
}

export function Controls(props: ControlsProps) {
  return (
    <section
      class="panel controls"
      data-testid={props.testid ?? 'controls'}
      data-hue={props.hue}
      data-empty={props.empty === true ? 'true' : 'false'}
      aria-label="Controls"
    >
      <div class="panel-row controls-head" data-keeps-step="">
        {props.head}
      </div>
      <div class="controls-body" data-keeps-step="">
        {props.children}
      </div>
    </section>
  );
}
