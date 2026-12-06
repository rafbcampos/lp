import { For, Show, createMemo, useContext } from 'solid-js';
import { Menu } from './Menu.tsx';
import { SessionContext } from './state/session.ts';

export function MidiMenu() {
  const session = useContext(SessionContext);
  const on = createMemo(() => session.midiState() === 'on');
  const connected = createMemo(() => on() && session.midiDevices().length > 0);
  return (
    <Menu
      testid="midi"
      label="MIDI"
      value={connected() ? session.midiDevices().join(', ') : undefined}
      class="cell toggle midi"
      face={
        <>
          <span class="lamp" data-hue="sage" data-lit={connected() ? 'true' : 'false'} />
          <span class={connected() ? '' : 'quiet'}>MIDI</span>
        </>
      }
    >
      {() => (
        <div class="midi-menu" data-testid="midi-menu" data-state={session.midiState()}>
          <Show when={session.midiState() === 'off'}>
            <p class="prose">Play with a MIDI keyboard or pads.</p>
          </Show>
          <Show when={session.midiState() === 'refused'}>
            <p class="prose">
              This browser did not allow MIDI. Allow it for this site in the browser’s settings,
              then try again.
            </p>
          </Show>
          <Show when={session.midiState() === 'starting'}>
            <p class="prose">Waiting for the browser’s permission</p>
          </Show>
          <Show when={on() && !connected()}>
            <p class="prose">Nothing is plugged in. A device shows here as soon as it is.</p>
          </Show>
          <Show when={connected()}>
            <For each={session.midiDevices()}>
              {(name) => (
                <div class="menu-item midi-device" data-hue="sage" data-testid="midi-device">
                  <span class="lamp" data-lit="true" />
                  {name}
                </div>
              )}
            </For>
          </Show>
          <Show when={session.midiState() === 'off' || session.midiState() === 'refused'}>
            <button
              type="button"
              class="menu-item"
              data-testid="midi-connect"
              onClick={() => {
                session.ensureSound();
                session.startMidi();
              }}
            >
              {session.midiState() === 'refused' ? 'Try again' : 'Connect'}
            </button>
          </Show>
        </div>
      )}
    </Menu>
  );
}
