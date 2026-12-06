import { For, createMemo, useContext } from 'solid-js';
import type { ModuleView, ParamAddress, ParamValue, ParamView } from '../generated/protocol.ts';
import { type Identity, identities } from './illustration/identity.ts';
import type { Hue } from './illustration/illustration.ts';
import { Knob } from './Knob.tsx';
import { type KnobPlace, knobAction, samePlace } from './state/knob-place.ts';
import type { LiveParams } from './state/live-params.ts';
import type { MarkTurner, MarkTurners } from './state/mark-turners.ts';
import { type StepSpan, isRange } from './state/selection.ts';
import { SessionContext } from './state/session.ts';
import { knobStep, lockOn, sameLockPlace } from './state/step-locks.ts';

export interface ParamKnobProps {
  param: ParamView;
  values: readonly ParamValue[];
  marker: number;
  hue: Hue;
  live: LiveParams;
  address: ParamAddress;
  origin?: number | null | undefined;
  turners?: MarkTurners<MarkTurner> | undefined;
}

export function valueOf(values: readonly ParamValue[], param: ParamView): number {
  return values.find((known) => known.param === param.param)?.value ?? param.default;
}

export function spanWords(span: StepSpan): string {
  return isRange(span) ? `${span.first + 1}–${span.last + 1}` : String(span.first + 1);
}

export function ParamKnob(props: ParamKnobProps) {
  const session = useContext(SessionContext);
  const base = createMemo(() => valueOf(props.values, props.param));
  const lockPlace = createMemo(() => session.lockPlace(props.address), {
    equals: sameLockPlace,
  });
  const lock = createMemo(() => {
    const place = lockPlace();
    if (place === null) return undefined;
    const { track, row } = place.span;
    const stands = knobStep(place, (step) => session.mirror.step(track, row, step) !== undefined);
    return lockOn(session.mirror.step(track, row, stands), place.target, props.param.param);
  });
  const stepWords = createMemo(() => {
    const at = lockPlace();
    return at === null ? null : spanWords(at.span);
  });
  const place = createMemo<KnobPlace>(() => ({ address: props.address, lock: lockPlace() }));

  const clear = ({ address, lock: at }: KnobPlace): boolean => {
    if (at === null) return false;
    session.selection.turn(at.anchor);
    session.clearLocks(at.span, at.target, address.param);
    return true;
  };

  return (
    <Knob
      session={session}
      param={props.param}
      value={lock()?.shown ?? base()}
      marker={props.marker}
      hue={props.hue}
      locked={lock() !== undefined}
      step={stepWords()}
      live={props.live}
      place={place()}
      samePlace={samePlace}
      origin={props.origin}
      turners={props.turners}
      onChange={(value, gesture, at) => {
        if (at.lock !== null) session.selection.turn(at.lock.anchor);
        session.dispatch(knobAction(at, value, gesture));
      }}
      onTap={clear}
    />
  );
}

export interface ParamKnobsProps {
  module: ModuleView;
  params: readonly ParamView[];
  values: readonly ParamValue[];
  live: LiveParams;
  address: (param: number) => ParamAddress;
  identify?: (param: ParamView) => Identity;
  originOf?: (param: ParamView) => number | null;
  turners?: MarkTurners<MarkTurner> | undefined;
}

export interface PictureHandle extends Identity {
  readonly param: ParamView;
}

function handlesOf(params: readonly ParamView[], known: readonly Identity[]): readonly PictureHandle[] {
  return params.map((param, index) => ({
    param,
    marker: known[index]?.marker ?? 0,
    hue: known[index]?.hue ?? 'sage',
  }));
}

export function pictureHandles(module: ModuleView, params: readonly ParamView[]): readonly PictureHandle[] {
  return handlesOf(params, identities(module.params, params));
}

export function wholePictureHandles(module: ModuleView, params: readonly ParamView[]): readonly PictureHandle[] {
  return handlesOf(module.params, identities(module.params, module.params)).filter((handle) =>
    params.some((shown) => shown.param === handle.param.param),
  );
}

export function ParamKnobs(props: ParamKnobsProps) {
  const known = createMemo(() => {
    const { identify } = props;
    return identify === undefined
      ? identities(props.module.params, props.params)
      : props.params.map(identify);
  });
  return (
    <For each={props.params} keyed={(param) => `${props.module.id}/${param.param}`}>
      {(param, index) => (
        <ParamKnob
          param={param()}
          values={props.values}
          marker={known()[index()]?.marker ?? 0}
          hue={known()[index()]?.hue ?? 'sage'}
          live={props.live}
          address={props.address(param().param)}
          origin={props.originOf?.(param())}
          turners={props.turners}
        />
      )}
    </For>
  );
}
