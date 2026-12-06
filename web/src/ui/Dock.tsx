import { For, Show, createMemo, useContext } from 'solid-js';
import { Icon } from './icons.tsx';
import { hueAt } from './illustration/illustration.ts';
import { MidiMenu } from './MidiMenu.tsx';
import { moduleGraphic } from './illustration/registry.ts';
import { StagePicture, mirroredParams } from './ModulePage.tsx';
import { Knobs } from './SourceKnobs.tsx';
import { PlayKeys } from './PlayKeys.tsx';
import { ChordPartControls } from './ChordPartControls.tsx';
import { OctaveTools, RecordTools, ScaleLock } from './PlayTools.tsx';
import { PresetPicker } from './PresetPicker.tsx';
import type { InstrumentView, ModuleView } from '../generated/protocol.ts';
import { type Session, SessionContext } from './state/session.ts';

export function soundName(track: string, row: string | undefined): string {
  return row === undefined ? track : `${track} / ${row}`;
}

export function focusedSoundName(session: Session): string {
  const track = session.focusedTrack();
  if (track === undefined) return '';
  const part =
    track.kind.type === 'kit' ? track.kind.rows[session.row()]?.name : session.stepSound()?.name;
  return soundName(track.name, part);
}

export function Dock() {
  const session = useContext(SessionContext);
  const ready = createMemo(() => {
    const instrument = session.focusedInstrument();
    const module = session.focusedModule();
    return instrument === undefined || module === undefined ? null : { instrument, module };
  });
  const missing = createMemo(() => {
    const instrument = session.focusedInstrument();
    return instrument?.available === false ? instrument.module : null;
  });
  const name = createMemo(() => focusedSoundName(session));
  const chords = createMemo(() => session.focusedTrack()?.kind.type === 'chords');
  const mode = createMemo(() => (session.dock() === 'voicing' && !chords() ? 'sound' : session.dock()));
  return (
    <section
      class="panel controls dock"
      data-testid="controls"
      aria-label="Sound"
      data-empty={session.focusedTrack() === undefined ? 'true' : 'false'}
      data-hue={hueAt(session.mirror.transport().focus ?? 0)}>
      <div class="panel-row controls-head dock-head" data-keeps-step="">
        <button
          type="button"
          class="cell tab"
          data-testid="dock-sound"
          data-on={mode() === 'sound' ? 'true' : 'false'}
          onClick={() => {
            session.showDock('sound');
          }}
        >
          Sound
        </button>
        <button
          type="button"
          class="cell tab"
          data-testid="dock-play"
          data-on={mode() === 'play' ? 'true' : 'false'}
          onClick={() => {
            session.showDock('play');
          }}
        >
          Play
        </button>
        <Show when={chords()}>
          <button
            type="button"
            class="cell tab"
            data-testid="dock-voicing"
            data-on={mode() === 'voicing' ? 'true' : 'false'}
            onClick={() => {
              session.showDock('voicing');
            }}
          >
            {session.mirror.catalog()?.chord_words.part.tab ?? ''}
          </button>
        </Show>
        <div class="cell cell-grow dock-name">
          <span class="card-name">{name()}</span>
        </div>
        <Show
          when={mode() !== 'play'}
          fallback={
            <>
              <OctaveTools />
              <Show when={session.focusedTrack()?.kind.type === 'melodic' || session.focusedTrack()?.kind.type === 'chords'}>
                <ScaleLock />
              </Show>
              <MidiMenu />
              <RecordTools />
            </>
          }
        >
          <PresetPicker />
          <button
            type="button"
            class="cell"
            data-testid="synth"
            onClick={() => {
              session.showScreen('synth');
            }}
          >
            <Icon name="open" />
            Synth
          </button>
          <button
            type="button"
            class="cell"
            data-testid="effects"
            onClick={() => {
              session.showEffects();
            }}
          >
            <Icon name="effects" />
            Effects
          </button>
        </Show>
      </div>
      <div class="controls-body dock-body" data-keeps-step="">
        <Show when={mode() !== 'voicing'} fallback={<ChordPartControls />}>
        <Show when={mode() === 'sound'} fallback={<PlayKeys layout="pads" />}>
          <Show
            when={ready()}
            fallback={
              <Show when={missing()}>
                {(module) => <p class="empty">This sound needs {module()}, which is not here</p>}
              </Show>
            }
          >
            {(sound) => (
              <For each={[sound().module.id]}>
                {() => <DockedSound instrument={sound().instrument} module={sound().module} />}
              </For>
            )}
          </Show>
        </Show>
        </Show>
      </div>
    </section>
  );
}

function DockedSound(props: { instrument: InstrumentView; module: ModuleView }) {
  const session = useContext(SessionContext);
  const live = mirroredParams(() => session.picturedSource());
  return (
    <>
      <div class="dock-picture">
        <StagePicture illustration={moduleGraphic(props.module)} params={live} label={props.module.name} />
      </div>
      <Knobs
        instrument={props.instrument}
        module={props.module}
        params={props.module.params.filter((param) => param.main)}
        target="instrument_source"
        values={props.instrument.source}
        live={live}
      />
    </>
  );
}
