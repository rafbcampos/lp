import type {
  CommandView,
  Condition,
  ModuleView,
  NoteView,
  StepView,
  TrackGrid,
} from '../../generated/protocol.ts';
import { type StepSpan, isRange } from './selection.ts';
import { formatValue } from './values.ts';

export interface StepPlace {
  readonly bar: number | null;
  readonly inBar: number;
}

export function stepPlace(grid: TrackGrid, step: number): StepPlace {
  const bar = grid.bar_starts.findLastIndex((start) => start <= step);
  const start = grid.bar_starts[bar] ?? 0;
  return { bar: grid.bar_starts.length > 1 ? bar + 1 : null, inBar: step - start + 1 };
}

export function stepWords(grid: TrackGrid, step: number): string {
  const { bar, inBar } = stepPlace(grid, step);
  return bar === null ? `step ${inBar}` : `bar ${bar}, step ${inBar}`;
}

export function spanName(grid: TrackGrid, span: StepSpan): string {
  if (!isRange(span)) return stepWords(grid, span.first);
  const first = stepPlace(grid, span.first);
  const last = stepPlace(grid, span.last);
  if (first.bar === null) return `steps ${first.inBar} to ${last.inBar}`;
  if (first.bar === last.bar) return `bar ${first.bar}, steps ${first.inBar} to ${last.inBar}`;
  return `bar ${first.bar} step ${first.inBar} to bar ${last.bar} step ${last.inBar}`;
}

export function levelWords(notes: readonly NoteView[]): string {
  const loudest = Math.max(0, ...notes.map((note) => note.level));
  return `${Math.round(loudest * 100)}%`;
}

export function lengthWords(steps: number): string {
  const count = Number(steps.toFixed(2));
  return `${count} ${count === 1 ? 'step' : 'steps'}`;
}

export function longestGate(notes: readonly NoteView[]): number {
  return Math.max(0, ...notes.map((note) => note.gate_steps));
}

export function gateWords(notes: readonly NoteView[]): string {
  const lengths = notes.map((note) => note.gate_steps);
  const shortest = Math.min(...lengths);
  const longest = Math.max(...lengths);
  if (lengths.length === 0) return lengthWords(0);
  if (shortest === longest) return lengthWords(longest);
  return `${Number(shortest.toFixed(2))} to ${lengthWords(longest)}`;
}

const EVERY_TIME = 100;

export function sometimesWords(step: StepView | undefined): string | null {
  if (step === undefined) return null;
  const parts = [
    ...(step.condition.type === 'always' ? [] : [step.condition_text]),
    ...(step.probability < EVERY_TIME ? [`${step.probability}% chance`] : []),
  ];
  return parts.length === 0 ? null : parts.join(', ');
}

export function conditionId(condition: Condition): string {
  return condition.type === 'nth'
    ? `nth-${condition.play}-${condition.of}`
    : condition.type.replace('_', '-');
}

export function sameCondition(a: Condition, b: Condition): boolean {
  return conditionId(a) === conditionId(b);
}

export function commandWords(module: ModuleView, command: CommandView): string {
  return module.params
    .map((param) => {
      const known = command.params.find((value) => value.param === param.param);
      return formatValue(param, known?.value ?? param.default);
    })
    .join(', ');
}
