import { createSignal } from 'solid-js';

export interface SelectedStep {
  readonly track: number;
  readonly row: number;
  readonly step: number;
  readonly pitch?: number;
}

export interface StepSpan {
  readonly track: number;
  readonly row: number;
  readonly first: number;
  readonly last: number;
}

export function sameStep(a: SelectedStep | null, b: SelectedStep | null): boolean {
  if (a === null || b === null) return a === b;
  return a.track === b.track && a.row === b.row && a.step === b.step;
}

export function sameSpan(a: StepSpan | null, b: StepSpan | null): boolean {
  if (a === null || b === null) return a === b;
  return a.track === b.track && a.row === b.row && a.first === b.first && a.last === b.last;
}

export function isRange(span: StepSpan): boolean {
  return span.last > span.first;
}

function spanOf(step: SelectedStep | null, reach: number | null): StepSpan | null {
  if (step === null) return null;
  const other = reach ?? step.step;
  return {
    track: step.track,
    row: step.row,
    first: Math.min(step.step, other),
    last: Math.max(step.step, other),
  };
}

export class Selection {
  private readonly state = createSignal<SelectedStep | null>(null, { equals: sameStep });
  private readonly reachState = createSignal<number | null>(null);
  private readonly stickyState = createSignal(false);
  private now: SelectedStep | null = null;
  private reach: number | null = null;
  private sticky = false;
  private turned = false;
  private readonly emptied: () => void;
  private readonly stepsOf: (track: number) => number;

  constructor(stepsOf: (track: number) => number, emptied: () => void = () => undefined) {
    this.stepsOf = stepsOf;
    this.emptied = emptied;
  }

  current(): SelectedStep | null {
    return this.state[0]();
  }

  peek(): SelectedStep | null {
    return this.now;
  }

  span(): StepSpan | null {
    return spanOf(this.state[0](), this.reachState[0]());
  }

  spanNow(): StepSpan | null {
    return spanOf(this.now, this.reach);
  }

  includes(step: SelectedStep): boolean {
    const span = this.span();
    if (span === null || span.track !== step.track || span.row !== step.row) return false;
    return step.step >= span.first && step.step <= span.last;
  }

  isSticky(): boolean {
    return this.sticky;
  }

  stays(): boolean {
    return this.stickyState[0]();
  }

  hold(step: SelectedStep): void {
    this.setSticky(false);
    this.turned = false;
    this.put(step);
  }

  stick(step: SelectedStep): void {
    if (sameStep(this.now, step)) this.setSticky(true);
  }

  select(step: SelectedStep): void {
    this.hold(step);
    this.setSticky(true);
  }

  extend(step: SelectedStep, to: number): void {
    if (this.sticky && sameStep(this.now, step)) this.setReach(this.within(step.track, to));
  }

  reachTo(step: SelectedStep): boolean {
    const from = this.now;
    if (!this.sticky || from === null) return false;
    if (from.track !== step.track || from.row !== step.row) return false;
    this.setReach(this.within(step.track, step.step));
    return true;
  }

  unhold(step: SelectedStep): void {
    if (!sameStep(this.now, step)) return;
    if (!this.sticky || this.turned) this.clear();
  }

  turn(step: SelectedStep): void {
    if (sameStep(this.now, step)) this.turned = true;
  }

  wasTurned(): boolean {
    return this.turned;
  }

  keepWithin(exists: (step: SelectedStep) => boolean): void {
    if (this.now === null) return;
    if (!exists(this.now)) this.clear();
    else if (this.reach !== null) this.setReach(this.within(this.now.track, this.reach));
  }

  private within(track: number, step: number): number {
    return Math.max(0, Math.min(this.stepsOf(track) - 1, step));
  }

  clear(): void {
    this.setSticky(false);
    this.turned = false;
    this.put(null);
    this.emptied();
  }

  private put(step: SelectedStep | null): void {
    this.now = step;
    this.setReach(null);
    this.state[1](step);
  }

  private setReach(reach: number | null): void {
    this.reach = reach;
    this.reachState[1](reach);
  }

  private setSticky(sticky: boolean): void {
    this.sticky = sticky;
    this.stickyState[1](sticky);
  }
}
