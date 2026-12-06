import type { Event as CoreEvent } from '../../generated/protocol.ts';
import type { Unavailable } from '../../host/links.ts';

export type Blocked = Unavailable | 'storage';

export function afterEvent(now: Blocked | null, event: CoreEvent): Blocked | null {
  if (now === 'failed') return now;
  if (event.type === 'rejected' && event.reason.type === 'storage_unavailable') return 'storage';
  return now === 'storage' && event.type !== 'song_list' ? now : null;
}
