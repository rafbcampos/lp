import type { ModTarget, SlotView, TargetView } from '../../generated/protocol.ts';

export type SynthPlace =
  | { readonly type: 'main' }
  | { readonly type: 'page'; readonly name: string }
  | { readonly type: 'slot'; readonly slot: number };

export const MAIN: SynthPlace = { type: 'main' };

export function placeShown(
  place: SynthPlace,
  pages: readonly { readonly name: string }[],
  slots: readonly (SlotView | null)[],
): SynthPlace {
  if (place.type === 'page') {
    return pages.some((page) => page.name === place.name) ? place : MAIN;
  }
  if (place.type === 'slot') {
    return (slots[place.slot] ?? null) === null ? MAIN : place;
  }
  return MAIN;
}

export interface TargetGroup {
  readonly owner: string;
  readonly targets: readonly TargetView[];
}

export function byOwner(targets: readonly TargetView[]): TargetGroup[] {
  const groups = new Map<string, TargetView[]>();
  for (const target of targets) {
    const group = groups.get(target.owner);
    if (group === undefined) groups.set(target.owner, [target]);
    else group.push(target);
  }
  return [...groups].map(([owner, owned]) => ({ owner, targets: owned }));
}

export function sameTarget(a: ModTarget, b: ModTarget): boolean {
  if (a.param !== b.param) return false;
  if (a.type === 'slot') return b.type === 'slot' && a.slot === b.slot;
  return a.type === b.type;
}

export function targetId(target: ModTarget): string {
  return target.type === 'slot'
    ? `slot-${target.slot}-${target.param}`
    : `${target.type}-${target.param}`;
}
