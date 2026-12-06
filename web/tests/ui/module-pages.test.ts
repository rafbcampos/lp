import { describe, expect, it } from 'vitest';
import type { ModuleView, ParamView } from '../../src/generated/protocol.ts';
import {
  FIRST_PAGE,
  modulePages,
  pageShown,
  paramsOn,
  stageTapped,
} from '../../src/ui/state/module-pages.ts';

function param(id: number, main: boolean): ParamView {
  return {
    param: id,
    name: `p${id}`,
    unit: 'percent',
    min: 0,
    max: 100,
    curve: 'linear',
    default: 0.5,
    steps: null,
    labels: [],
    main,
    visual: 'level',
    help: { what: '', listen: '', when: '' },
  };
}

function module(id: string, params: ParamView[], pages: ModuleView['pages']): ModuleView {
  return { id, name: id, kind: 'source', teaches: '', help: null, one_shot: false, sidechain: false, cost: 'heavy', pages, params };
}

const shell = module(
  'lp.shell',
  [param(0, true), param(1, false), param(2, false), param(3, false), param(4, false)],
  [],
);

const engine = module(
  'lp.va',
  [param(0, true), param(1, true), param(2, true), param(3, true), param(4, false), param(5, false)],
  [
    { name: 'Oscillators', owner: 'module', params: [4, 5], part: 0, parts: 1 },
    { name: 'Filter', owner: 'shell', params: [0, 1, 2], part: 0, parts: 2 },
    { name: 'Filter', owner: 'shell', params: [3, 4], part: 1, parts: 2 },
  ],
);

const names = (params: readonly ParamView[]): string[] => params.map((known) => known.name);

describe('the pages of a module', () => {
  it('put the main controls first and gather the parts of a stage under its name', () => {
    const pages = modulePages(engine, shell);
    expect(names(pages.first)).toEqual(['p0', 'p1', 'p2', 'p3']);
    expect(pages.stages.map((stage) => [stage.name, stage.parts.length])).toEqual([
      ['Oscillators', 1],
      ['Filter', 2],
    ]);
  });

  it('take a stage the shell owns from the shell, not from the engine', () => {
    const pages = modulePages(engine, shell);
    expect(names(paramsOn(pages, { stage: 'Filter', part: 1 }))).toEqual(['p3', 'p4']);
    expect(paramsOn(pages, { stage: 'Filter', part: 0 })[0]?.main).toBe(true);
  });

  it('leave out the stages of a shell that is not given', () => {
    expect(modulePages(engine).stages.map((stage) => stage.name)).toEqual(['Oscillators']);
  });

  it('reach every control of a page in at most two taps from the first page', () => {
    const pages = modulePages(engine, shell);
    const reached = new Set(pages.first.map((known) => `module/${known.param}`));
    for (const stage of pages.stages) {
      let place = stageTapped(pages, FIRST_PAGE, stage.name);
      for (const known of paramsOn(pages, place)) reached.add(`${stage.owner}/${known.param}`);
      place = stageTapped(pages, place, stage.name);
      for (const known of paramsOn(pages, place)) reached.add(`${stage.owner}/${known.param}`);
    }
    expect(reached.size).toBe(engine.params.length + shell.params.length);
  });
});

describe('moving between pages', () => {
  const pages = modulePages(engine, shell);

  it('opens the first part of a stage, and the next part on a second tap, coming round', () => {
    const filter = stageTapped(pages, FIRST_PAGE, 'Filter');
    expect(filter).toEqual({ stage: 'Filter', part: 0 });
    const second = stageTapped(pages, filter, 'Filter');
    expect(second).toEqual({ stage: 'Filter', part: 1 });
    expect(stageTapped(pages, second, 'Filter')).toEqual({ stage: 'Filter', part: 0 });
    expect(stageTapped(pages, second, 'Oscillators')).toEqual({ stage: 'Oscillators', part: 0 });
  });

  it('falls back to the first page when the stage is gone, and to the last part that is left', () => {
    expect(pageShown(pages, { stage: 'Envelope', part: 0 })).toBe(FIRST_PAGE);
    expect(pageShown(pages, { stage: 'Filter', part: 5 })).toEqual({ stage: 'Filter', part: 1 });
    expect(pageShown(pages, { stage: 'Oscillators', part: 1 })).toEqual({
      stage: 'Oscillators',
      part: 0,
    });
  });
});
