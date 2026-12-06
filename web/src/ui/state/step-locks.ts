import type {
  Action,
  Catalog,
  LockMode,
  LockView,
  ModuleView,
  ParamAddress,
  ParamTarget,
  ParamValue,
  ParamView,
  StepView,
} from '../../generated/protocol.ts';
import { eqBands } from '../illustration/eq.ts';
import { type Identity, identities } from '../illustration/identity.ts';
import { HUES, hueAt } from '../illustration/illustration.ts';
import { type SelectedStep, type StepSpan, isRange, sameSpan } from './selection.ts';
import { formatValue } from './values.ts';

export type RangeWay = 'same' | 'ramp';

export interface LockPlace {
  readonly anchor: SelectedStep;
  readonly span: StepSpan;
  readonly target: ParamTarget;
  readonly way: RangeWay;
}

export interface StepSound {
  readonly track: number;
  readonly instrument: number | null;
}

const PLAIN: Identity = { hue: 'sage', marker: 0 };

export function targetId(target: ParamTarget): string {
  if (target.type === 'mod_slot') return `mod-${target.slot}`;
  if (target.type === 'insert') return `insert-${target.slot}`;
  if (target.type === 'bus_insert') return `bus-${target.bus}-${target.slot}`;
  if (target.type === 'master_insert') return `master-${target.slot}`;
  return target.type;
}

export function sameTarget(a: ParamTarget, b: ParamTarget): boolean {
  return targetId(a) === targetId(b);
}

export function sameLockPlace(a: LockPlace | null, b: LockPlace | null): boolean {
  if (a === null || b === null) return a === b;
  return sameSpan(a.span, b.span) && sameTarget(a.target, b.target) && a.way === b.way;
}

export function lockTarget(address: ParamAddress, sound: StepSound): ParamTarget | null {
  if (address.type === 'bus_insert') {
    return { type: 'bus_insert', bus: address.bus, slot: address.slot };
  }
  if (address.type === 'master_insert') return { type: 'master_insert', slot: address.slot };
  if (
    address.type === 'instrument_source' ||
    address.type === 'instrument_shell' ||
    address.type === 'instrument_slot'
  ) {
    if (address.instrument !== sound.instrument) return null;
    if (address.type === 'instrument_slot') return { type: 'mod_slot', slot: address.slot };
    return { type: address.type === 'instrument_source' ? 'source' : 'shell' };
  }
  if (
    address.type === 'track_insert' ||
    address.type === 'track_mix' ||
    address.type === 'track_eq'
  ) {
    if (address.track !== sound.track) return null;
    if (address.type === 'track_insert') return { type: 'insert', slot: address.slot };
    return { type: address.type };
  }
  return null;
}

export function lockOn(
  step: StepView | undefined,
  target: ParamTarget,
  param: number,
): LockView | undefined {
  return step?.locks.find(({ lock }) => lock.param === param && sameTarget(lock.target, target));
}

export function overlaid(
  values: readonly ParamValue[],
  step: StepView | undefined,
  target: ParamTarget,
): readonly ParamValue[] {
  if (step === undefined || step.locks.length === 0) return values;
  return values.map((known) => ({
    param: known.param,
    value: lockOn(step, target, known.param)?.shown ?? known.value,
  }));
}

export function knobStep(place: LockPlace, exists: (step: number) => boolean): number {
  const { first, last } = place.span;
  const steps = Array.from({ length: last - first + 1 }, (_, index) => first + index).filter(exists);
  const shown = place.way === 'ramp' ? steps.at(-1) : steps[0];
  return shown ?? place.anchor.step;
}

function rangeAction(
  place: LockPlace,
  param: number,
  value: number,
  mode: LockMode,
  gesture: number,
): Action {
  const { track, row, first, last } = place.span;
  return {
    type: 'write_locks',
    track,
    row,
    step: first,
    to: last,
    target: place.target,
    param,
    to_value: value,
    mode,
    gesture_id: gesture,
  };
}

export function lockAction(place: LockPlace, param: number, value: number, gesture: number): Action {
  const { span, target } = place;
  if (isRange(span)) {
    return rangeAction(place, param, value, place.way === 'ramp' ? 'absolute' : 'relative', gesture);
  }
  const { track, row, first } = span;
  return {
    type: 'write_lock',
    track,
    row,
    step: first,
    target,
    param,
    value,
    mode: 'absolute',
    gesture_id: gesture,
  };
}

export function relockAction(
  place: LockPlace,
  held: LockMode,
  param: number,
  value: number,
  gesture: number,
): Action {
  if (!isRange(place.span) && held === 'relative') {
    return rangeAction(place, param, value, 'relative', gesture);
  }
  return lockAction(place, param, value, gesture);
}

export function describedBy(catalog: Catalog, module: string): ModuleView | undefined {
  const builtIn = [catalog.shell, catalog.mix, catalog.eq, catalog.lfo, catalog.envelope];
  return [...builtIn, ...catalog.modules].find((known) => known.id === module);
}

export function lockParam(catalog: Catalog, view: LockView): ParamView | undefined {
  return describedBy(catalog, view.module)?.params.find(
    (param) => param.param === view.lock.param,
  );
}

function pageWith(catalog: Catalog, module: ModuleView, param: number): readonly ParamView[] {
  const ofShell = module.id === catalog.shell.id;
  const hosts = ofShell ? catalog.modules : [module];
  const page = hosts
    .flatMap((host) => host.pages)
    .find((known) => (known.owner === 'shell') === ofShell && known.params.includes(param));
  if (page === undefined) return module.params;
  return page.params.flatMap((id) => module.params.find((known) => known.param === id) ?? []);
}

export function lockIdentity(catalog: Catalog, view: LockView): Identity {
  const module = describedBy(catalog, view.module);
  if (module === undefined) return PLAIN;
  const { param } = view.lock;
  const index = module.params.findIndex((known) => known.param === param);
  if (index < 0) return PLAIN;
  if (module.id === catalog.eq.id) {
    const band = eqBands(module).findIndex((known) =>
      [known.frequency, known.gain, known.width].some((part) => part.param === param),
    );
    return { hue: hueAt(band), marker: band };
  }
  if (module.id === catalog.mix.id) return { hue: HUES[index] ?? 'sage', marker: index };
  if (module.id === catalog.lfo.id || module.id === catalog.envelope.id) {
    return identities(module.params, module.params)[index] ?? PLAIN;
  }
  const mains = module.params.filter((known) => known.main);
  const shown = mains.some((known) => known.param === param)
    ? mains
    : pageWith(catalog, module, param);
  const place = shown.findIndex((known) => known.param === param);
  return identities(module.params, shown)[place] ?? PLAIN;
}

export interface LockMark extends Identity {
  readonly place: number;
  readonly id: string;
}

export interface LockMarks {
  readonly marks: readonly LockMark[];
  readonly more: number;
}

const CORNERS = 4;
export const MARK_PLACES = 6;
const NO_MARKS: LockMarks = { marks: [], more: 0 };

export function lockMarks(catalog: Catalog, step: StepView | undefined): LockMarks {
  if (step === undefined || step.locks.length === 0) return NO_MARKS;
  const known = step.locks.map((view) => {
    const identity = lockIdentity(catalog, view);
    const main = lockParam(catalog, view)?.main === true && view.lock.target.type === 'source';
    return { view, identity, main };
  });
  const room = known.length > MARK_PLACES ? MARK_PLACES - 1 : MARK_PLACES;
  const shown = [...known.filter(({ main }) => main), ...known.filter(({ main }) => !main)].slice(
    0,
    room,
  );
  const taken = new Set(shown.filter(({ main }) => main).map(({ identity }) => identity.marker % CORNERS));
  const free = Array.from({ length: room }, (_, place) => place).filter((place) => !taken.has(place));
  const marks = shown.flatMap(({ view, identity, main }) => {
    const place = main ? identity.marker % CORNERS : free.shift();
    if (place === undefined) return [];
    return [{ ...identity, place, id: `${targetId(view.lock.target)}-${view.lock.param}` }];
  });
  return { marks, more: known.length - marks.length };
}

export function lockWords(param: ParamView, view: LockView): string {
  const { lock } = view;
  const value = formatValue(param, view.shown);
  const spread = lock.random > 0 ? `, give or take ${Math.round(lock.random * 100)}%` : '';
  const moved = lock.mode === 'relative' ? `moved to ${value}` : value;
  return `${moved}${spread}${lock.ramp ? ', glides on' : ''}`;
}
