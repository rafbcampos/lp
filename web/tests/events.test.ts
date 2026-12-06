import { expect, it } from 'vitest';
import type { Event as CoreEvent } from '../src/generated/protocol.ts';
import { deliverEvents } from '../src/host/events.ts';

const CLOSED = '{"type":"song_closed"}';

function delivered(batch: string[], broken = false): { seen: string[]; problems: number } {
  const seen: string[] = [];
  let problems = 0;
  const listeners = [
    (event: CoreEvent): void => {
      if (broken) throw new Error('a broken listener');
      seen.push(`first ${event.type}`);
    },
    (event: CoreEvent): void => {
      seen.push(`second ${event.type}`);
    },
  ];
  deliverEvents(batch, listeners, () => {
    problems += 1;
  });
  return { seen, problems };
}

it('passes every event to every listener in order', () => {
  expect(delivered([CLOSED]).seen).toEqual(['first song_closed', 'second song_closed']);
});

it('reports a bad event and goes on with the rest of its batch', () => {
  const { seen, problems } = delivered(['{', '{"type":"nonsense"}', CLOSED]);
  expect(seen).toEqual(['first song_closed', 'second song_closed']);
  expect(problems).toBe(2);
});

it('reports a broken listener and goes on with the others', () => {
  const { seen, problems } = delivered([CLOSED, CLOSED], true);
  expect(seen).toEqual(['second song_closed', 'second song_closed']);
  expect(problems).toBe(2);
});
