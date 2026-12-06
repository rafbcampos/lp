import type { ModuleView, PageOwner, ParamView } from '../../generated/protocol.ts';

export interface PageStage {
  readonly name: string;
  readonly owner: PageOwner;
  readonly parts: readonly (readonly ParamView[])[];
}

export interface ModulePages {
  readonly first: readonly ParamView[];
  readonly stages: readonly PageStage[];
}

export interface PagePlace {
  readonly stage: string;
  readonly part: number;
}

export const FIRST_PAGE: PagePlace = { stage: '', part: 0 };

export function isFirstPage(place: PagePlace): boolean {
  return place.stage === FIRST_PAGE.stage;
}

function resolved(owner: ModuleView, ids: readonly number[]): ParamView[] {
  return ids.flatMap((id) => owner.params.find((param) => param.param === id) ?? []);
}

export function modulePages(module: ModuleView, shell?: ModuleView): ModulePages {
  const stages: PageStage[] = [];
  for (const page of module.pages) {
    const owner = page.owner === 'shell' ? shell : module;
    if (owner === undefined) continue;
    const params = resolved(owner, page.params);
    const last = stages.at(-1);
    if (page.part > 0 && last?.name === page.name && last.owner === page.owner) {
      stages[stages.length - 1] = { ...last, parts: [...last.parts, params] };
    } else {
      stages.push({ name: page.name, owner: page.owner, parts: [params] });
    }
  }
  return { first: module.params.filter((param) => param.main), stages };
}

export function stageOf(pages: ModulePages, place: PagePlace): PageStage | undefined {
  return pages.stages.find((stage) => stage.name === place.stage);
}

export function pageShown(pages: ModulePages, place: PagePlace): PagePlace {
  const stage = stageOf(pages, place);
  if (stage === undefined) return FIRST_PAGE;
  return { stage: stage.name, part: Math.min(Math.max(0, place.part), stage.parts.length - 1) };
}

export function paramsOn(pages: ModulePages, place: PagePlace): readonly ParamView[] {
  const shown = pageShown(pages, place);
  if (isFirstPage(shown)) return pages.first;
  return stageOf(pages, shown)?.parts[shown.part] ?? [];
}

export function stageTapped(pages: ModulePages, place: PagePlace, stage: string): PagePlace {
  const shown = pageShown(pages, place);
  const parts = stageOf(pages, { stage, part: 0 })?.parts.length ?? 1;
  if (shown.stage !== stage) return pageShown(pages, { stage, part: 0 });
  return { stage, part: (shown.part + 1) % parts };
}
