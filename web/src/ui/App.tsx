import { Match, Show, Switch, createEffect, createMemo, onSettled } from 'solid-js';
import { ApprovalStrip } from './Approval.tsx';
import { Effects } from './Effects.tsx';
import { Home } from './Home.tsx';
import { keyboard } from './keyboard.ts';
import { Rail } from './Rail.tsx';
import { Sequencer } from './Sequencer.tsx';
import { Session, SessionContext } from './state/session.ts';
import { Synth } from './Synth.tsx';
import { applyTheme, watchSystemTheme } from './theme.ts';
import { TopBar } from './TopBar.tsx';
import { UnavailablePanel } from './UnavailablePanel.tsx';

export function App() {
  const session = new Session();
  const ready = createMemo(
    () => session.mirror.catalog() !== null && session.mirror.songs() !== null,
  );

  createEffect(
    () => session.mirror.theme(),
    (theme) => {
      applyTheme(theme);
      session.loop.restyle();
    },
  );

  onSettled(() => {
    const disconnect = session.connect();
    const unlisten = keyboard(session);
    const unwatch = watchSystemTheme(() => {
      session.loop.restyle();
    });
    const stopSaving = session.host.saveBeforeLeaving();
    void session.host.keepStorage();
    return () => {
      stopSaving();
      disconnect();
      unlisten();
      unwatch();
    };
  });

  return (
    <SessionContext value={session}>
      <main class="app" data-song={session.mirror.song() === null ? 'false' : 'true'}>
        <Show when={session.unavailable()}>
          {(reason) => <UnavailablePanel reason={reason()} />}
        </Show>
        <Show when={ready() && session.unavailable() === null}>
          <Show
            when={session.mirror.song() !== null}
            fallback={
              <>
                <Home />
                <ApprovalStrip />
              </>
            }
          >
            <TopBar />
            <Switch fallback={<Sequencer />}>
              <Match when={session.screen() === 'synth'}>
                <Synth />
              </Match>
              <Match when={session.screen() === 'effects'}>
                <Effects />
              </Match>
            </Switch>
            <Rail />
          </Show>
        </Show>
        <div class="notice" role="status" data-shown={session.notice() === '' ? 'false' : 'true'}>
          {session.notice()}
        </div>
      </main>
    </SessionContext>
  );
}
