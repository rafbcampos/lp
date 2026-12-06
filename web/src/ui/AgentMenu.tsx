import { Show, createEffect, createSignal, flush, useContext } from 'solid-js';
import type { LinkState } from '../host/agent-link.ts';
import { Menu } from './Menu.tsx';
import { SessionContext } from './state/session.ts';

const ACTING_MS = 900;

const STATE_WORDS: Record<LinkState, string | undefined> = {
  off: undefined,
  connecting: 'connecting',
  connected: 'connected',
  failed: 'not connected',
};

function AgentMark() {
  const session = useContext(SessionContext);
  const [acting, setActing] = createSignal(false);

  createEffect(
    () => session.agentTurns(),
    () => {
      setActing(true);
      const resting = setTimeout(() => {
        setActing(false);
        flush();
      }, ACTING_MS);
      return () => {
        clearTimeout(resting);
      };
    },
    { defer: true },
  );

  return (
    <span
      class="lamp agent-mark"
      data-testid="agent-mark"
      data-state={session.agent()}
      data-acting={String(acting())}
      aria-hidden="true"
    />
  );
}

function AgentPanel(props: { close: () => void }) {
  const session = useContext(SessionContext);
  let field: HTMLInputElement | null = null;

  const connect = (): void => {
    if (field !== null) session.connectAgent(field.value);
  };

  createEffect(
    () => session.agent(),
    (state) => {
      if (state === 'connected') props.close();
    },
    { defer: true },
  );

  return (
    <div class="agent-menu" data-testid="agent-menu" data-state={session.agent()}>
      <p class="prose" data-testid="agent-allows">
        {session.mirror.catalog()?.agent.allows}
      </p>
      <Show
        when={session.agent() === 'connected'}
        fallback={
          <>
            <div class="agent-row">
              <input
                class="cell cell-grow agent-code"
                data-testid="agent-code"
                aria-label="Pairing code"
                aria-describedby={session.agent() === 'failed' ? 'agent-failed' : undefined}
                placeholder="Pairing code"
                autocomplete="off"
                autocapitalize="characters"
                spellcheck={false}
                autofocus
                ref={(element) => {
                  field = element;
                }}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') connect();
                }}
              />
              <button
                type="button"
                class="cell agent-connect"
                data-hue="slate"
                data-testid="agent-connect"
                disabled={session.agent() === 'connecting'}
                onClick={connect}
              >
                {session.agent() === 'connecting' ? 'Connecting' : 'Connect'}
              </button>
            </div>
            <Show when={session.agent() === 'failed'}>
              <p class="prose agent-failed" id="agent-failed" role="alert" data-hue="terracotta">
                {session.mirror.catalog()?.agent.failed}
              </p>
            </Show>
          </>
        }
      >
        <div class="agent-row" data-hue="slate">
          <div class="cell cell-grow agent-connected">
            <span class="lamp" data-lit="true" />
            Connected
          </div>
          <button
            type="button"
            class="cell"
            data-testid="agent-disconnect"
            onClick={() => {
              session.disconnectAgent();
            }}
          >
            Disconnect
          </button>
        </div>
      </Show>
    </div>
  );
}

export function AgentMenu() {
  const session = useContext(SessionContext);
  return (
    <Show when={session.agentOffered()}>
      <Menu
        testid="agent"
        label="Agent"
        value={STATE_WORDS[session.agent()]}
        class="cell icon-cell agent-cell"
        face={
          <>
            <AgentMark />
            <span class="transport-word">Agent</span>
          </>
        }
      >
        {(close) => <AgentPanel close={close} />}
      </Menu>
    </Show>
  );
}
