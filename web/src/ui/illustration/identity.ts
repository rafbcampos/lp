import type { ParamView } from '../../generated/protocol.ts';
import { HUES, type Hue, hueAt } from './illustration.ts';

export interface Identity {
  readonly hue: Hue;
  readonly marker: number;
}

export function identities(
  all: readonly ParamView[],
  shown: readonly ParamView[],
): readonly Identity[] {
  const mains = all.filter((param) => param.main);
  const mainOf = (param: ParamView): number =>
    mains.findIndex((known) => known.param === param.param);
  const taken = new Set(shown.map(mainOf).filter((index) => index >= 0).map(hueAt));
  const order = [...HUES.filter((hue) => !taken.has(hue)), ...HUES.filter((hue) => taken.has(hue))];
  let others = 0;
  return shown.map((param) => {
    const main = mainOf(param);
    if (main >= 0) return { hue: hueAt(main), marker: main };
    const hue = order[others % order.length] ?? 'sage';
    const marker = HUES.length + others;
    others += 1;
    return { hue, marker };
  });
}
