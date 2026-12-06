import type { Event as CoreEvent } from '../generated/protocol.ts';
import { parseEvent } from '../generated/validators.js';

export type EventListener = (event: CoreEvent) => void;

function attempt(work: () => void, report: (problem: Error) => void): void {
  try {
    work();
  } catch (problem) {
    report(problem instanceof Error ? problem : new Error(String(problem)));
  }
}

function read(json: string): CoreEvent {
  const event = parseEvent(json);
  if (event === null) throw new Error('the editor sent an event of an unexpected shape');
  return event;
}

export function deliverEvents(
  batch: readonly string[],
  listeners: Iterable<EventListener>,
  report: (problem: Error) => void,
): void {
  const all = [...listeners];
  for (const json of batch) {
    attempt(() => {
      const event = read(json);
      for (const listener of all) {
        attempt(() => {
          listener(event);
        }, report);
      }
    }, report);
  }
}
