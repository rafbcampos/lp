import { createSignal } from 'solid-js';
import type { CommandKind, ParamTarget, StepView } from '../../generated/protocol.ts';
import { type RangeWay, lockOn, targetId } from './step-locks.ts';

export type Chip =
  | { readonly type: 'notes' }
  | { readonly type: 'velocity' }
  | { readonly type: 'gate' }
  | { readonly type: 'instrument' }
  | { readonly type: 'condition' }
  | { readonly type: 'param'; readonly param: number }
  | { readonly type: 'lock'; readonly target: ParamTarget; readonly param: number }
  | { readonly type: 'command'; readonly kind: CommandKind }
  | { readonly type: 'add_command' };

export function chipId(chip: Chip): string {
  if (chip.type === 'param') return `param-${chip.param}`;
  if (chip.type === 'lock') return `lock-${targetId(chip.target)}-${chip.param}`;
  if (chip.type === 'command') return `command-${chip.kind}`;
  return chip.type;
}

export function sameChip(a: Chip | null, b: Chip | null): boolean {
  if (a === null || b === null) return a === b;
  return chipId(a) === chipId(b);
}

export function chipOn(chip: Chip | null, view: StepView | undefined, ranged: boolean): Chip | null {
  if (chip === null || view === undefined) return null;
  if (chip.type === 'lock') {
    return lockOn(view, chip.target, chip.param) === undefined ? null : chip;
  }
  if (chip.type === 'command') {
    return view.commands.some((command) => command.kind === chip.kind) ? chip : null;
  }
  const oneStepOnly = chip.type === 'notes' || chip.type === 'velocity' || chip.type === 'gate';
  return oneStepOnly && ranged ? null : chip;
}

export class Strip {
  private readonly chipState = createSignal<Chip | null>(null, { equals: sameChip });
  private readonly expandedState = createSignal(false);
  private readonly wayState = createSignal<RangeWay>('same');
  private chip: Chip | null = null;

  opened(): Chip | null {
    return this.chipState[0]();
  }

  open(chip: Chip): void {
    this.put(chip);
  }

  toggle(chip: Chip): void {
    this.put(sameChip(this.chip, chip) ? null : chip);
  }

  close(): void {
    this.put(null);
  }

  expanded(): boolean {
    return this.expandedState[0]();
  }

  expand(expanded: boolean): void {
    this.expandedState[1](expanded);
  }

  way(): RangeWay {
    return this.wayState[0]();
  }

  setWay(way: RangeWay): void {
    this.wayState[1](way);
  }

  reset(): void {
    this.put(null);
    this.expand(false);
    this.setWay('same');
  }

  private put(chip: Chip | null): void {
    this.chip = chip;
    this.chipState[1](chip);
  }
}
