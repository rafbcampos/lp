import type { TrackGrid } from '../generated/protocol.ts';
import type { Session } from './state/session.ts';

export function playheadStep(session: Session, grid: TrackGrid, time: number): number | null {
  const { clock } = session.loop;
  const pattern = session.mirror.pattern();
  if (pattern === undefined || clock.pattern !== pattern.pattern) return null;
  const at = clock.position(
    time,
    session.host.audio.outputLatencySeconds(),
    grid.columns.length * grid.step_ticks,
  );
  return at === null ? null : at / grid.step_ticks;
}
