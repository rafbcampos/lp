import { Show, createMemo, useContext } from 'solid-js';
import { Fader } from './Fader.tsx';
import { Icon } from './icons.tsx';
import { SessionContext } from './state/session.ts';

function PadBankTools() {
  const session = useContext(SessionContext);
  const words = createMemo(() => session.mirror.catalog()?.sample_words.screen);
  const bank = createMemo(() => session.mirror.playSurface().bank);
  const shift = (by: number): void => {
    session.releaseAll();
    session.dispatch({ type: 'shift_pad_bank', by });
  };
  return (
    <Show when={words()}>
      {(said) => (
        <>
          <button
            type="button"
            class="cell icon-cell"
            data-testid="pads-back"
            aria-label={said().pads_back}
            disabled={bank()?.can_back !== true}
            onClick={() => {
              shift(-1);
            }}
          >
            <Icon name="left" />
          </button>
          <span class="cell quiet octave" data-testid="pad-bank">
            {said()
              .pad_bank.replace('{first}', String(bank()?.first ?? 0))
              .replace('{last}', String(bank()?.last ?? 0))}
          </span>
          <button
            type="button"
            class="cell icon-cell"
            data-testid="pads-forward"
            aria-label={said().pads_forward}
            disabled={bank()?.can_forward !== true}
            onClick={() => {
              shift(1);
            }}
          >
            <Icon name="right" />
          </button>
        </>
      )}
    </Show>
  );
}

export function OctaveTools() {
  const session = useContext(SessionContext);
  return (
    <Show when={session.mirror.playSurface().kind === 'slice_pads'} fallback={<KeyOctaveTools />}>
      <PadBankTools />
    </Show>
  );
}

function KeyOctaveTools() {
  const session = useContext(SessionContext);
  const shift = (by: number): void => {
    session.releaseAll();
    session.dispatch({ type: 'shift_octave', by });
  };
  const octave = createMemo(() => session.mirror.playSurface().octave);
  return (
    <Show when={session.focusedTrack()?.kind.type === 'melodic' || session.focusedTrack()?.kind.type === 'chords'}>
      <button
        type="button"
        class="cell icon-cell"
        data-testid="octave-down"
        aria-label="One octave down"
        disabled={!session.mirror.playSurface().can_shift_down}
        onClick={() => {
          shift(-1);
        }}
      >
        <Icon name="left" />
      </button>
      <span class="cell quiet octave">
        Octave {octave() > 0 ? `+${octave()}` : octave()}
      </span>
      <button
        type="button"
        class="cell icon-cell"
        data-testid="octave-up"
        aria-label="One octave up"
        disabled={!session.mirror.playSurface().can_shift_up}
        onClick={() => {
          shift(1);
        }}
      >
        <Icon name="right" />
      </button>
    </Show>
  );
}

export function ScaleLock() {
  const session = useContext(SessionContext);
  const on = createMemo(() => session.mirror.playSurface().scale_lock);
  return (
    <button
      type="button"
      class="cell toggle"
      data-testid="scale-lock"
      data-hue="sage"
      data-on={on() ? 'true' : 'false'}
      aria-pressed={on() ? 'true' : 'false'}
      onClick={() => {
        session.releaseAll();
        session.dispatch({ type: 'set_scale_lock', on: !on() });
      }}
    >
      <span class="lamp" data-lit={on() ? 'true' : 'false'} />
      Scale lock
    </button>
  );
}

export function RecordTools() {
  const session = useContext(SessionContext);
  return (
    <>
      <Fader
        session={session}
        label="Quantise"
        testid="quantise"
        hue="slate"
        target={null}
        sameTarget={() => true}
        percent={session.mirror.transport().quantise}
        whole
        reset={100}
        onChange={(percent) => {
          session.dispatch({ type: 'set_quantise', amount: percent });
        }}
        onCancel={(_gesture, before) => {
          session.dispatch({ type: 'set_quantise', amount: before });
        }}
      />
      <button
        type="button"
        class="cell toggle"
        data-testid="arm"
        data-hue="terracotta"
        data-on={session.mirror.transport().armed ? 'true' : 'false'}
        aria-pressed={session.mirror.transport().armed ? 'true' : 'false'}
        onClick={() => {
          session.ensureSound();
          session.dispatch({
            type: 'set_record_arm',
            armed: !session.mirror.transport().armed,
          });
        }}
      >
        <span class="lamp" data-lit={session.mirror.transport().armed ? 'true' : 'false'} />
        Record
      </button>
    </>
  );
}
