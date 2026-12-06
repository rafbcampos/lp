import { Show, createMemo, useContext } from 'solid-js';
import { ApprovalPrompt } from './Approval.tsx';
import { chordWords } from './ChordLane.tsx';
import { Icon } from './icons.tsx';
import { ImportCell } from './ImportCell.tsx';
import { placeOf } from './state/here.ts';
import { SessionContext } from './state/session.ts';

const SAMPLER = 'lp.sampler';

function RailGuide() {
  const session = useContext(SessionContext);
  const words = createMemo(() => {
    const touched = session.explanations.text() ?? session.suggestions.why();
    if (touched !== null) return touched;
    if (session.said() !== '') return session.said();
    const place = session.shelf.place();
    if (place?.type === 'chord') {
      const chord = session.mirror.harmony()?.chords.find((known) => known.step === place.step);
      if (chord !== undefined) return chordWords(chord);
    }
    return '';
  });
  const here = createMemo(() => {
    const lines = session.mirror.catalog()?.screen_words.here;
    if (lines === undefined) return '';
    return lines[
      placeOf({
        screen: session.screen(),
        view: session.view(),
        shelf: session.shelfContent()?.type ?? null,
        track: session.focusedTrack()?.kind.type ?? null,
        sampler: session.focusedInstrument()?.module === SAMPLER,
      })
    ];
  });
  return (
    <>
      <Show when={session.railShown()}>
        <div class="rail-guide">
          <p class="rail-words" id="rail-words" data-testid="rail-words">
            {words()}
          </p>
          <Show when={words() === ''}>
            <p class="rail-here" data-testid="rail-here">
              {here()}
            </p>
          </Show>
          <Show when={session.explanations.hint()}>
            {(hint) => (
              <p class="rail-hint" data-testid="rail-hint">
                {hint()}
              </p>
            )}
          </Show>
        </div>
      </Show>
      <button
        type="button"
        class="cell icon-cell rail-fold"
        data-testid="rail-fold"
        aria-label={session.railShown() ? 'Hide the help' : 'Show the help'}
        aria-expanded={session.railShown() ? 'true' : 'false'}
        onClick={() => {
          session.showRail(!session.railShown());
        }}
      >
        <Icon name={session.railShown() ? 'right' : 'left'} />
      </button>
    </>
  );
}

export function Rail() {
  const session = useContext(SessionContext);
  return (
    <section
      class="panel rail"
      data-testid="rail"
      data-shown={String(session.railShown())}
      aria-label="Help"
    >
      <ImportCell />
      <Show when={session.mirror.request()} fallback={<RailGuide />}>
        {(asked) => <ApprovalPrompt asked={asked()} />}
      </Show>
    </section>
  );
}
