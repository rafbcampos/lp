import { Show, useContext } from 'solid-js';
import type { AgentRequest } from './state/mirror.ts';
import { SessionContext } from './state/session.ts';

export function ApprovalPrompt(props: { asked: AgentRequest }) {
  const session = useContext(SessionContext);
  return (
    <div
      class="approval"
      role="group"
      aria-label="The agent asks"
      aria-describedby="approval-asks approval-text"
      data-testid="approval"
      data-hue="slate"
    >
      <div class="approval-head">
        <span class="approval-who">
          <span class="lamp" data-lit="true" />
          Agent
        </span>
        <Show when={props.asked.subject}>
          {(subject) => (
            <span class="approval-song">
              <span class="label">Song</span>
              <span class="card-name" data-testid="approval-subject">
                {subject()}
              </span>
            </span>
          )}
        </Show>
      </div>
      <div class="approval-words" aria-live="assertive">
        <p class="approval-asks" id="approval-asks">
          {session.mirror.catalog()?.agent.asks}
        </p>
        <p class="approval-text" id="approval-text" data-testid="approval-text">
          {props.asked.description}
        </p>
      </div>
      <button
        type="button"
        class="cell approval-answer"
        data-testid="decline"
        onClick={() => {
          session.answerAgent(false);
        }}
      >
        Decline
      </button>
      <button
        type="button"
        class="cell approval-answer"
        data-hue="terracotta"
        data-testid="approve"
        onClick={() => {
          session.answerAgent(true);
        }}
      >
        Approve
      </button>
    </div>
  );
}

export function ApprovalStrip() {
  const session = useContext(SessionContext);
  return (
    <Show when={session.mirror.request()}>
      {(asked) => (
        <section class="panel rail approval-strip">
          <ApprovalPrompt asked={asked()} />
        </section>
      )}
    </Show>
  );
}
