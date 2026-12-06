import type { InstrumentView, ModuleView, ParamValue, ParamView } from '../generated/protocol.ts';
import { ParamKnobs } from './ParamKnob.tsx';
import type { LiveParams } from './state/live-params.ts';
import type { MarkTurner, MarkTurners } from './state/mark-turners.ts';

export type KnobOwner = 'instrument_source' | 'instrument_shell';

export interface KnobsProps {
  instrument: InstrumentView;
  module: ModuleView;
  params: readonly ParamView[];
  target: KnobOwner;
  values: readonly ParamValue[];
  live: LiveParams;
  turners?: MarkTurners<MarkTurner> | undefined;
}

export function Knobs(props: KnobsProps) {
  return (
    <ParamKnobs
      module={props.module}
      params={props.params}
      values={props.values}
      live={props.live}
      turners={props.turners}
      address={(param) => ({
        type: props.target,
        instrument: props.instrument.instrument,
        param,
      })}
    />
  );
}
