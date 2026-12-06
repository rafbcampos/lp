import { Show, useContext } from 'solid-js';
import { EffectPage } from './EffectPage.tsx';
import { EngineLoad } from './EngineLoad.tsx';
import { FlowPicture } from './FlowPicture.tsx';
import { Icon } from './icons.tsx';
import { SessionContext } from './state/session.ts';
import { StepMarker, stepFocus } from './StepStrip.tsx';

function FlowScreen() {
  const session = useContext(SessionContext);
  const step = stepFocus(session);
  return (
    <section
      class="panel stage synth effects"
      data-testid="effects-screen"
      data-stage=""
      data-keeps-step=""
    >
      <div class="panel-row stage-bar">
        <button
          type="button"
          class="cell"
          data-testid="back"
          onClick={() => {
            session.showScreen('sequencer');
          }}
        >
          <Icon name="left" />
          Grid
        </button>
        <Show
          when={step.span() !== null}
          fallback={
            <div class="cell cell-grow">
              <span class="card-name">Effects</span>
            </div>
          }
        >
          <StepMarker />
        </Show>
        <EngineLoad />
        <button
          type="button"
          class="cell"
          data-testid="synth"
          disabled={session.focusedTrack() === undefined}
          onClick={() => {
            session.showScreen('synth');
          }}
        >
          <Icon name="open" />
          Synth
        </button>
      </div>
      <FlowPicture />
    </section>
  );
}

export function Effects() {
  const session = useContext(SessionContext);
  return (
    <Show
      when={session.effects.current()}
      fallback={
        <div class="screen" data-screen="effects" data-controls="on-stage">
          <FlowScreen />
        </div>
      }
    >
      {(place) => (
        <div class="screen" data-screen="effect">
          <EffectPage place={place()} />
        </div>
      )}
    </Show>
  );
}
