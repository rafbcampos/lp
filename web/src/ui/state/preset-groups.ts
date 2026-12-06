import type { PresetView, PurposeView } from '../../generated/protocol.ts';

export interface PresetGroup {
  readonly key: string;
  readonly heading: string | null;
  readonly presets: readonly PresetView[];
}

const UNGROUPED = 'ungrouped';

export function presetGroups(
  presets: readonly PresetView[],
  purposes: readonly PurposeView[],
): readonly PresetGroup[] {
  const named: PresetGroup[] = purposes.flatMap((known) => {
    const held = presets.filter((preset) => preset.purpose === known.purpose);
    return held.length === 0 ? [] : [{ key: known.purpose, heading: known.name, presets: held }];
  });
  const listed = new Set(purposes.map((known) => known.purpose));
  const loose = presets.filter((preset) => preset.purpose === null || !listed.has(preset.purpose));
  return loose.length === 0 ? named : [...named, { key: UNGROUPED, heading: null, presets: loose }];
}

export function shownOrder(groups: readonly PresetGroup[]): readonly PresetView[] {
  return groups.flatMap((group) => group.presets);
}

export function stepFrom(
  order: readonly PresetView[],
  applied: string | null | undefined,
  by: number,
): PresetView | undefined {
  const index = order.findIndex((known) => known.preset === applied);
  const count = order.length;
  return order[index < 0 ? 0 : (((index + by) % count) + count) % count];
}
