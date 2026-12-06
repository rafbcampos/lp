import { Show, createMemo, useContext } from 'solid-js';
import type { SongRowView } from '../generated/protocol.ts';
import { ChordBoard } from './ChordBoard.tsx';
import { OffersShelf } from './Offers.tsx';
import { SectionShelf } from './SectionShelf.tsx';
import { SessionContext } from './state/session.ts';

export function Shelf() {
  const session = useContext(SessionContext);
  const content = createMemo(() => session.shelfContent());
  const section = createMemo<SongRowView | undefined>(() => {
    const shown = content();
    return shown?.type === 'section' ? shown.row : undefined;
  });
  const chord = createMemo(
    () => {
      const shown = content();
      return shown?.type === 'chord' ? { step: shown.step } : undefined;
    },
    { equals: (a, b) => a?.step === b?.step },
  );
  const offers = createMemo(() => {
    const shown = content();
    return shown?.type === 'offers' ? shown.place : undefined;
  });
  return (
    <>
      <Show when={section()}>{(row) => <SectionShelf row={row()} />}</Show>
      <Show when={chord()} keyed>{(shown) => <ChordBoard step={shown.step} />}</Show>
      <Show when={offers()}>{(place) => <OffersShelf place={place()} />}</Show>
    </>
  );
}
