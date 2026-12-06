import { describe, expect, it } from 'vitest';

import { tickOnceOpen } from '../src/host/ticks.ts';

describe('ticks', () => {
  it('do not pile up while the editor is still waiting to open, and run once it has', async () => {
    const timers: (() => void)[] = [];
    const ticked: string[] = [];
    const opening = new Promise<string>((resolve) => {
      setTimeout(resolve, 5, 'the editor');
    });
    const ticking = tickOnceOpen(
      opening,
      (run) => {
        timers.push(run);
      },
      (port) => {
        ticked.push(port);
      },
    );
    await Promise.resolve();
    expect(timers).toEqual([]);
    await ticking;
    expect(timers).toHaveLength(1);
    timers[0]?.();
    timers[0]?.();
    expect(ticked).toEqual(['the editor', 'the editor']);
  });
});
