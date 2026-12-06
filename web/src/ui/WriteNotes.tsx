import { useContext } from 'solid-js';
import type { ChordNotes } from '../generated/protocol.ts';
import { SessionContext, type Session } from './state/session.ts';

function notesTrack(session: Session): number | null {
  const focused = session.focusedTrack();
  if (focused?.kind.type === 'melodic') return focused.track;
  const melodic = session.mirror.usedTracks().filter((track) => track.kind.type === 'melodic');
  return (melodic.find((track) => track.role !== 'bass') ?? melodic[0])?.track ?? null;
}

export function WriteNotes(props: { chords: ChordNotes; testid: string; label: string }) {
  const session = useContext(SessionContext);
  const track = () => notesTrack(session);
  return (
    <button
      type="button"
      class="cell"
      data-chip=""
      data-testid={props.testid}
      data-track={track() ?? undefined}
      disabled={track() === null}
      onClick={() => {
        const target = track();
        if (target !== null) session.dispatch({ type: 'write_chord_notes', track: target, chords: props.chords });
      }}
    >
      {props.label}
    </button>
  );
}
