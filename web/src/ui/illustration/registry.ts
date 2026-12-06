import { AcidGraphic, acidMark, acidWave } from '../../../../modules/acid/graphic.ts';
import { ChorusGraphic, chorusMark, chorusResponse, chorusWave } from '../../../../modules/chorus/graphic.ts';
import { CompressorGraphic, compressorMark, compressorResponse } from '../../../../modules/compressor/graphic.ts';
import { DelayGraphic, delayMark, delayResponse } from '../../../../modules/delay/graphic.ts';
import {
  DistortionGraphic,
  distortionMark, distortionResponse,
  distortionWave,
} from '../../../../modules/distortion/graphic.ts';
import { DriveGraphic, driveMark, driveResponse, driveWave } from '../../../../modules/drive/graphic.ts';
import { DrumGraphic, drumWave } from '../../../../modules/drum/graphic.ts';
import { FilterGraphic, filterMark, filterResponse, filterWave } from '../../../../modules/filter/graphic.ts';
import { FmGraphic } from '../../../../modules/fm/graphic.ts';
import { GrainGraphic, grainMark } from '../../../../modules/grain/graphic.ts';
import { PadGraphic } from '../../../../modules/pad/graphic.ts';
import { ResonatorGraphic, resonatorMark } from '../../../../modules/resonator/graphic.ts';
import { ReverbGraphic, reverbMark, reverbResponse } from '../../../../modules/reverb/graphic.ts';
import { SamplerGraphic, samplerMark } from '../../../../modules/sampler/graphic.ts';
import { SpaceGraphic, spaceMark, spaceResponse } from '../../../../modules/space/graphic.ts';
import { StringGraphic } from '../../../../modules/string/graphic.ts';
import { VaGraphic, vaWave } from '../../../../modules/va/graphic.ts';
import { WavetableGraphic } from '../../../../modules/wavetable/graphic.ts';
import type { ModuleView, ParamView } from '../../generated/protocol.ts';
import type { Response } from './curves.ts';
import { EqGraphic, eqMark } from './eq.ts';
import type { ModuleGraphic } from './illustration.ts';
import { PageGraphic, type Wave } from './shared.ts';
import { envelopeMark, lfoMark } from './slots.ts';

type Make = (module: ModuleView) => ModuleGraphic;

const GRAPHICS: ReadonlyMap<string, Make> = new Map<string, Make>([
  ['lp.va', () => new VaGraphic()],
  ['lp.drum', () => new DrumGraphic()],
  ['lp.fm', (module) => new FmGraphic(module)],
  ['lp.wavetable', () => new WavetableGraphic()],
  ['lp.acid', (module) => new AcidGraphic(module)],
  ['lp.chorus', (module) => new ChorusGraphic(module)],
  ['lp.drive', (module) => new DriveGraphic(module)],
  ['lp.distortion', (module) => new DistortionGraphic(module)],
  ['lp.filter', (module) => new FilterGraphic(module)],
  ['lp.compressor', (module) => new CompressorGraphic(module)],
  ['lp.delay', (module) => new DelayGraphic(module)],
  ['lp.reverb', (module) => new ReverbGraphic(module)],
  ['lp.space', (module) => new SpaceGraphic(module)],
  ['lp.resonator', (module) => new ResonatorGraphic(module)],
  ['lp.grain', (module) => new GrainGraphic(module)],
  ['lp.eq', (module) => new EqGraphic(module)],
  ['lp.string', () => new StringGraphic()],
  ['lp.pad', () => new PadGraphic()],
  ['lp.sampler', () => new SamplerGraphic()],
]);

export function moduleGraphic(module: ModuleView): ModuleGraphic {
  const make = GRAPHICS.get(module.id);
  return make === undefined
    ? new PageGraphic(
        module.params,
        module.params.filter((param) => param.main),
      )
    : make(module);
}

const WAVES: ReadonlyMap<string, Wave> = new Map<string, Wave>([
  ['lp.va', vaWave],
  ['lp.drum', drumWave],
  ['lp.acid', acidWave],
  ['lp.chorus', chorusWave],
  ['lp.drive', driveWave],
  ['lp.distortion', distortionWave],
  ['lp.filter', filterWave],
]);

const RESPONSES: ReadonlyMap<string, Response> = new Map<string, Response>([
  ['lp.chorus', chorusResponse],
  ['lp.compressor', compressorResponse],
  ['lp.delay', delayResponse],
  ['lp.distortion', distortionResponse],
  ['lp.drive', driveResponse],
  ['lp.filter', filterResponse],
  ['lp.reverb', reverbResponse],
  ['lp.space', spaceResponse],
]);

const PAGES: ReadonlyMap<string, Make> = new Map<string, Make>([
  ['lp.eq', (module) => new EqGraphic(module)],
]);

export function pageGraphic(module: ModuleView, page: readonly ParamView[]): ModuleGraphic {
  return (
    PAGES.get(module.id)?.(module) ??
    new PageGraphic(module.params, page, WAVES.get(module.id), RESPONSES.get(module.id))
  );
}

const MARKS: ReadonlyMap<string, string> = new Map<string, string>([
  ['lp.acid', acidMark],
  ['lp.chorus', chorusMark],
  ['lp.drive', driveMark],
  ['lp.distortion', distortionMark],
  ['lp.filter', filterMark],
  ['lp.compressor', compressorMark],
  ['lp.delay', delayMark],
  ['lp.reverb', reverbMark],
  ['lp.space', spaceMark],
  ['lp.resonator', resonatorMark],
  ['lp.grain', grainMark],
  ['lp.sampler', samplerMark],
  ['lp.eq', eqMark],
  ['lp.lfo', lfoMark],
  ['lp.envelope', envelopeMark],
]);

const PLAIN_MARK = 'M4 12h4l3-6l3 12l3-6h3';

export function moduleMark(module: string): string {
  return MARKS.get(module) ?? PLAIN_MARK;
}
