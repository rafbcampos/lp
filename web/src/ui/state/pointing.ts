import type { SynthPage, View } from '../../generated/protocol.ts';
import type { ChainPlace } from './chain.ts';
import type { GridView, Screen } from './session.ts';

export type PointedSynth =
  | { readonly type: 'main' }
  | { readonly type: 'page'; readonly stage: string; readonly part: number }
  | { readonly type: 'slot'; readonly slot: number };

export interface Stand {
  readonly screen: Screen;
  readonly grid?: GridView;
  readonly chord?: number;
  readonly effect?: ChainPlace | null;
  readonly synth?: { readonly row: number; readonly place: PointedSynth };
}

function pointedSynth(page: SynthPage): PointedSynth {
  if (page.type === 'named') return { type: 'page', stage: page.name, part: page.part ?? 0 };
  return page;
}

type Stands = { readonly [Type in View['type']]: (view: Extract<View, { type: Type }>) => Stand | null };

const STANDS: Stands = {
  home: () => null,
  overview: () => ({ screen: 'sequencer', grid: 'overview' }),
  kit_editor: () => ({ screen: 'sequencer', grid: 'track' }),
  pitch_editor: () => ({ screen: 'sequencer', grid: 'track' }),
  chord: (view) => ({ screen: 'sequencer', chord: view.step }),
  section: () => ({ screen: 'sequencer' }),
  synth: (view) => ({ screen: 'synth', synth: { row: view.row, place: pointedSynth(view.page) } }),
  effects: () => ({ screen: 'effects', effect: null }),
  effect: (view) => ({
    screen: 'effects',
    effect: { type: 'slot', chain: view.chain, slot: view.slot },
  }),
  eq: (view) => ({ screen: 'effects', effect: { type: 'eq', chain: view.chain } }),
};

function standing<Type extends View['type']>(view: Extract<View, { type: Type }>, type: Type): Stand | null {
  return STANDS[type](view);
}

export function standOf(view: View): Stand | null {
  return standing(view, view.type);
}

export class Pointing {
  private readonly apply: (view: View) => void;
  private readonly later: (run: () => void) => void;
  private holds = 0;
  private waiting: View | null = null;

  constructor(apply: (view: View) => void, later: (run: () => void) => void) {
    this.apply = apply;
    this.later = later;
  }

  show(view: View): void {
    if (this.holds === 0) this.apply(view);
    else this.waiting = view;
  }

  held(): void {
    this.holds += 1;
  }

  released(): void {
    this.holds = Math.max(0, this.holds - 1);
    if (this.holds === 0 && this.waiting !== null) {
      this.later(() => {
        this.showWaiting();
      });
    }
  }

  private showWaiting(): void {
    const view = this.waiting;
    if (this.holds > 0 || view === null) return;
    this.waiting = null;
    this.apply(view);
  }
}
