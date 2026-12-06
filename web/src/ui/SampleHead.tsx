import { For, Show, createMemo, useContext } from 'solid-js';

import type { Action, SampleUseView, SamplerWords, SliceBy, StepDiv } from '../generated/protocol.ts';
import { Fader } from './Fader.tsx';
import { SessionContext } from './state/session.ts';

type Way = SliceBy['type'];

interface WayChoice {
  readonly way: Way;
  readonly testid: string;
  readonly name: (words: SamplerWords) => string;
  readonly help: (words: SamplerWords) => string;
  readonly cut: (used: SampleUseView) => SliceBy;
}

const WAYS: readonly WayChoice[] = [
  {
    way: 'onsets',
    testid: 'cut-hits',
    name: (words) => words.by_hits,
    help: (words) => words.by_hits_help,
    cut: (used) => used.ways.hits,
  },
  {
    way: 'equal',
    testid: 'cut-equal',
    name: (words) => words.by_equal,
    help: (words) => words.by_equal_help,
    cut: (used) => used.ways.equal,
  },
  {
    way: 'grid',
    testid: 'cut-grid',
    name: (words) => words.by_grid,
    help: (words) => words.by_grid_help,
    cut: (used) => used.ways.grid,
  },
];

export interface SampleHeadProps {
  instrument: number;
  used: SampleUseView;
  words: SamplerWords;
}

export function SampleHead(props: SampleHeadProps) {
  const session = useContext(SessionContext);
  const sliced = createMemo(() => props.used.mode.type === 'sliced');
  const way = createMemo<Way | null>(() => (sliced() ? (props.used.cut?.type ?? null) : null));
  const cut = (by: SliceBy, gesture?: number): void => {
    const action: Action =
      gesture === undefined
        ? { type: 'slice_sample', instrument: props.instrument, by }
        : { type: 'slice_sample', instrument: props.instrument, by, gesture_id: gesture };
    session.dispatch(action);
  };
  const sensitivity = createMemo(() => {
    const hits = props.used.ways.hits;
    return hits.type === 'onsets' ? hits.sensitivity : 0;
  });
  const parts = createMemo(() => {
    const equal = props.used.ways.equal;
    return equal.type === 'equal' ? equal.parts : 0;
  });
  const step = createMemo<StepDiv | null>(() => {
    const grid = props.used.ways.grid;
    return grid.type === 'grid' ? grid.step : null;
  });
  const explained = (words: () => string) => (element: HTMLElement) => {
    session.explanations.explain(element, words);
  };

  return (
    <div class="panel-row sample-head" data-testid="sample-head">
      <div class="sample-switch" role="radiogroup" aria-label={`${props.words.whole} · ${props.words.slices}`}>
        <button
          type="button"
          role="radio"
          class="cell tab"
          data-testid="sample-whole"
          data-hue="sage"
          data-on={sliced() ? 'false' : 'true'}
          aria-checked={sliced() ? 'false' : 'true'}
          ref={explained(() => props.words.whole_help)}
          onClick={() => {
            if (sliced()) {
              session.dispatch({ type: 'set_sample_mode', instrument: props.instrument, mode: props.used.ways.whole });
            }
          }}
        >
          {props.words.whole}
        </button>
        <button
          type="button"
          role="radio"
          class="cell tab"
          data-testid="sample-slices"
          data-hue="ochre"
          data-on={sliced() ? 'true' : 'false'}
          aria-checked={sliced() ? 'true' : 'false'}
          ref={explained(() => props.words.slices_help)}
          onClick={() => {
            if (!sliced()) {
              session.dispatch({ type: 'set_sample_mode', instrument: props.instrument, mode: { type: 'sliced' } });
            }
          }}
        >
          {props.words.slices}
        </button>
      </div>
      <Show when={sliced()}>
        <div class="sample-ways" role="radiogroup" aria-label={props.words.slices}>
          <For each={WAYS}>
            {(choice) => (
              <button
                type="button"
                role="radio"
                class="cell tab"
                data-testid={choice.testid}
                data-hue="slate"
                data-on={way() === choice.way ? 'true' : 'false'}
                aria-checked={way() === choice.way ? 'true' : 'false'}
                ref={explained(() => choice.help(props.words))}
                onClick={() => {
                  if (way() !== choice.way) cut(choice.cut(props.used));
                }}
              >
                {choice.name(props.words)}
              </button>
            )}
          </For>
        </div>
        <Show when={way() === 'onsets'}>
          <Fader
            session={session}
            label={props.words.sensitivity}
            testid="sensitivity"
            hue="slate"
            target={props.instrument}
            sameTarget={(a, b) => a === b}
            percent={sensitivity() * 100}
            whole
            reset={50}
            onChange={(percent, gesture) => {
              cut({ type: 'onsets', sensitivity: percent / 100 }, gesture);
            }}
            onCancel={(_gesture, before) => {
              cut({ type: 'onsets', sensitivity: before / 100 });
            }}
          />
        </Show>
        <Show when={way() === 'equal'}>
          <div class="sample-counts" role="radiogroup" aria-label={props.words.parts}>
            <For each={props.used.ways.part_counts}>
              {(count) => (
                <button
                  type="button"
                  role="radio"
                  class="cell tab count"
                  data-testid={`parts-${count}`}
                  data-hue="slate"
                  data-on={parts() === count ? 'true' : 'false'}
                  aria-checked={parts() === count ? 'true' : 'false'}
                  aria-label={`${count} ${props.words.parts}`}
                  ref={explained(() => props.words.by_equal_help)}
                  onClick={() => {
                    cut({ type: 'equal', parts: count });
                  }}
                >
                  {count}
                </button>
              )}
            </For>
          </div>
        </Show>
        <Show when={way() === 'grid'}>
          <div class="sample-counts" role="radiogroup" aria-label={props.words.grid_step}>
            <For each={props.used.ways.grid_steps}>
              {(choice) => (
                <button
                  type="button"
                  role="radio"
                  class="cell tab count"
                  data-testid={`grid-${choice.step}`}
                  data-hue="slate"
                  data-on={step() === choice.step ? 'true' : 'false'}
                  aria-checked={step() === choice.step ? 'true' : 'false'}
                  ref={explained(() => props.words.by_grid_help)}
                  onClick={() => {
                    cut({ type: 'grid', step: choice.step });
                  }}
                >
                  {choice.name}
                </button>
              )}
            </For>
          </div>
        </Show>
      </Show>
    </div>
  );
}
