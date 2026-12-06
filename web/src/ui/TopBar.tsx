import { For, Show, createSignal, onSettled, useContext } from 'solid-js';
import { AgentMenu } from './AgentMenu.tsx';
import { ExportCell } from './ExportCell.tsx';
import { Fader } from './Fader.tsx';
import { Icon } from './icons.tsx';
import { Level } from './Level.tsx';
import { Menu } from './Menu.tsx';
import { MoreOffers, OfferList } from './Offers.tsx';
import { capture } from './pointer.ts';
import { barsWords, meterName, patternWords } from './state/pattern-words.ts';
import { SessionContext } from './state/session.ts';
import { Glyph } from './StepChips.tsx';
import { Tempo } from './Tempo.tsx';
import { ThemeButton } from './ThemeButton.tsx';

const BAR_CHOICES = [1, 2, 4];


function KeyMenu() {
  const session = useContext(SessionContext);
  const key = () => session.mirror.meta()?.key;
  return (
    <Menu
      testid="key"
      label="Key"
      value={session.mirror.meta()?.key_name}
      onClose={() => {
        session.suggestions.close();
      }}
      class="cell key-cell"
      face={
        <>
          <span class="label">Key</span>
          <span class="value">{session.mirror.meta()?.key_name}</span>
        </>
      }
    >
      {() => (
        <div class="key-menu">
          <div class="chip-grid">
            <For each={session.mirror.pitchClasses()} keyed={(pitch) => pitch.class}>
              {(pitch) => (
                <button
                  type="button"
                  class="chip"
                  data-hue="sage"
                  data-testid={`tonic-${pitch().class}`}
                  data-on={key()?.tonic === pitch().class ? 'true' : 'false'}
                  onClick={() => {
                    const now = key();
                    if (now === undefined) return;
                    session.dispatch({
                      type: 'set_key',
                      key: { tonic: pitch().class, scale: now.scale },
                    });
                  }}
                >
                  {pitch().name}
                </button>
              )}
            </For>
          </div>
          <div class="scale-list">
            <For each={session.mirror.catalog()?.scales ?? []}>
              {(scale) => (
                <button
                  type="button"
                  class="menu-item scale"
                  data-hue="sage"
                  data-testid={`scale-${scale.scale}`}
                  data-on={key()?.scale === scale.scale ? 'true' : 'false'}
                  onClick={() => {
                    const now = key();
                    if (now === undefined) return;
                    session.dispatch({
                      type: 'set_key',
                      key: { tonic: now.tonic, scale: scale.scale },
                    });
                  }}
                >
                  <span>{scale.name}</span>
                  <span class="prose">{scale.about}</span>
                </button>
              )}
            </For>
          </div>
          <Show when={session.mirror.catalog()?.offer_words}>
            {(words) => (
              <section class="key-offers" aria-label={words().titles.scale}>
                <div class="panel-row key-offers-head">
                  <span class="menu-title cell-grow">{words().titles.scale}</span>
                  <MoreOffers place={{ type: 'scale' }} words={words()} testid="more-scale-offers" />
                </div>
                <OfferList place={{ type: 'scale' }} words={words()} hue="ochre" prefix="scale-offer" />
              </section>
            )}
          </Show>
        </div>
      )}
    </Menu>
  );
}

function PatternMenu() {
  const session = useContext(SessionContext);
  const [bars, setBars] = createSignal(1);
  const pattern = () => session.mirror.pattern();
  const hints = () => session.mirror.catalog()?.control_hints;
  const patternValue = () => {
    const shown = pattern();
    return shown === undefined ? undefined : `${shown.name}, ${meterName(shown.meter)}`;
  };
  const patternShown = () => {
    const shown = pattern();
    const words = hints();
    return shown === undefined || words === undefined ? '' : patternWords(words, shown);
  };
  return (
    <Menu
      testid="pattern"
      label="Pattern"
      value={patternValue()}
      class="cell pattern-cell"
      face={
        <>
          <span class="label">Pattern</span>
          <span class="value" data-testid="pattern-words">
            {patternShown()}
          </span>
        </>
      }
    >
      {(close) => (
        <div class="pattern-menu">
          <div class="chip-grid">
            <For each={session.mirror.meta()?.patterns ?? []}>
              {(id) => (
                <button
                  type="button"
                  class="chip"
                  data-hue="ochre"
                  data-testid={`pattern-${id}`}
                  data-on={id === session.mirror.meta()?.current_pattern ? 'true' : 'false'}
                  onClick={() => {
                    session.selection.clear();
                    session.dispatch({ type: 'select_pattern', pattern: id });
                  }}
                >
                  {session.mirror.patternById(id)?.name}
                </button>
              )}
            </For>
          </div>
          <button
            type="button"
            class="menu-item"
            data-testid="duplicate-pattern"
            onClick={() => {
              const shown = pattern();
              if (shown === undefined) return;
              session.selection.clear();
              session.dispatch({ type: 'duplicate_pattern', pattern: shown.pattern });
              close();
            }}
          >
            Duplicate this pattern
          </button>
          <div class="menu-title">New pattern</div>
          <div class="chip-grid three">
            <For each={BAR_CHOICES}>
              {(choice) => (
                <button
                  type="button"
                  class="chip"
                  data-hue="slate"
                  data-testid={`bars-${choice}`}
                  data-on={bars() === choice ? 'true' : 'false'}
                  onClick={() => {
                    setBars(choice);
                  }}
                >
                  <Show when={hints()}>{(words) => <>{barsWords(words(), choice)}</>}</Show>
                </button>
              )}
            </For>
          </div>
          <div class="chip-grid">
            <For each={session.mirror.catalog()?.meters ?? []}>
              {(meter) => (
                <button
                  type="button"
                  class="chip"
                  data-hue="slate"
                  data-testid={`meter-${meter.numerator}-${meter.denominator}`}
                  onClick={() => {
                    session.selection.clear();
                    session.dispatch({ type: 'new_pattern', meter, bars: bars() });
                    close();
                  }}
                >
                  {meterName(meter)}
                </button>
              )}
            </For>
          </div>
          <Show when={pattern()}>
            {(shown) => (
              <Fader
                session={session}
                label="Swing"
                testid="swing"
                hue="ochre"
                target={shown()}
                sameTarget={(a, b) => a.pattern === b.pattern}
                percent={shown().swing_percent}
                whole
                reset={0}
                onChange={(percent, gesture, target) => {
                  session.dispatch({
                    type: 'set_swing',
                    pattern: target.pattern,
                    percent,
                    gesture_id: gesture,
                  });
                }}
                onCancel={(gesture) => {
                  session.dispatch({ type: 'cancel_gesture', gesture_id: gesture });
                }}
              />
            )}
          </Show>
        </div>
      )}
    </Menu>
  );
}

function holdsFill(event: KeyboardEvent): boolean {
  return event.key === ' ' || event.key === 'Enter';
}

function FillButton() {
  const session = useContext(SessionContext);
  const held = (): boolean => session.mirror.transport().fill === 'held';
  const release = (): void => {
    session.holdFill(false);
  };
  onSettled(() => release);
  return (
    <button
      type="button"
      class="cell icon-cell hold"
      data-testid="fill"
      data-hue="ochre"
      data-on={held() ? 'true' : 'false'}
      aria-pressed={held() ? 'true' : 'false'}
      aria-label="Hold to play the fill steps"
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        capture(event.currentTarget, event.pointerId);
        session.holdFill(true);
      }}
      onPointerUp={release}
      onPointerCancel={release}
      onLostPointerCapture={release}
      onKeyDown={(event) => {
        if (!holdsFill(event)) return;
        event.preventDefault();
        if (!event.repeat) session.holdFill(true);
      }}
      onKeyUp={(event) => {
        if (holdsFill(event)) release();
      }}
      onBlur={release}
      onContextMenu={(event) => {
        event.preventDefault();
      }}
    >
      <Glyph name="fill" />
      <span class="transport-word">Fill</span>
    </button>
  );
}

export function TopBar() {
  const session = useContext(SessionContext);
  const transport = () => session.mirror.transport();
  return (
    <header class="panel topbar" data-keeps-step="">
      <div class="panel-row bar">
        <button
          type="button"
          class="cell icon-cell"
          data-testid="home"
          aria-label="Songs"
          onClick={() => {
            session.dispatch({ type: 'close_song' });
          }}
        >
          <Icon name="home" />
        </button>
        <button
          type="button"
          class="cell icon-cell"
          data-testid="play"
          data-hue="sage"
          data-on={transport().playing && !transport().song ? 'true' : 'false'}
          aria-pressed={transport().playing && !transport().song ? 'true' : 'false'}
          aria-label="Loop this pattern"
          onClick={() => {
            session.ensureSound();
            session.dispatch({ type: 'play' });
          }}
        >
          <Icon name="play" />
          <span class="transport-word">Loop</span>
        </button>
        <button
          type="button"
          class="cell icon-cell"
          data-testid="play-song"
          data-hue="sage"
          data-on={transport().playing && transport().song ? 'true' : 'false'}
          aria-pressed={transport().playing && transport().song ? 'true' : 'false'}
          aria-label="Play the song from the top"
          disabled={session.mirror.songRows().length === 0}
          onClick={() => {
            session.playSong(0);
          }}
        >
          <Icon name="play" />
          <span class="transport-word">Song</span>
        </button>
        <button
          type="button"
          class="cell icon-cell"
          data-testid="stop"
          aria-label="Stop"
          onClick={() => {
            session.dispatch({ type: 'stop' });
          }}
        >
          <Icon name="stop" />
        </button>
        <button
          type="button"
          class="cell icon-cell"
          data-testid="record"
          data-hue="terracotta"
          data-on={transport().armed ? 'true' : 'false'}
          aria-pressed={transport().armed ? 'true' : 'false'}
          aria-label="Record what you play"
          onClick={() => {
            session.ensureSound();
            session.dispatch({ type: 'set_record_arm', armed: !transport().armed });
          }}
        >
          <Icon name="record" />
        </button>
        <FillButton />
        <Tempo />
        <PatternMenu />
        <KeyMenu />
        <div class="cell cell-grow song-name">
          <span class="card-name">{session.mirror.meta()?.name}</span>
        </div>
        <button
          type="button"
          class="cell icon-cell"
          data-testid="undo"
          aria-label="Undo"
          disabled={session.mirror.meta()?.can_undo !== true}
          onClick={() => {
            session.dispatch({ type: 'undo' });
          }}
        >
          <Icon name="undo" />
        </button>
        <button
          type="button"
          class="cell icon-cell"
          data-testid="redo"
          aria-label="Redo"
          disabled={session.mirror.meta()?.can_redo !== true}
          onClick={() => {
            session.dispatch({ type: 'redo' });
          }}
        >
          <Icon name="redo" />
        </button>
        <AgentMenu />
        <ExportCell />
        <Level />
        <ThemeButton />
      </div>
    </header>
  );
}
