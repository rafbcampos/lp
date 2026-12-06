import { For, Match, Show, Switch, createMemo, useContext } from 'solid-js';
import type {
  CommandKind,
  LockView,
  ModuleView,
  ParamView,
  StepView,
} from '../generated/protocol.ts';
import { Fader } from './Fader.tsx';
import { Icon } from './icons.tsx';
import { type Identity, identities } from './illustration/identity.ts';
import { Knob } from './Knob.tsx';
import { valueOf } from './ParamKnob.tsx';
import { Glyph, OWN_SOUND } from './StepChips.tsx';
import { wordsOf } from './state/explanations.ts';
import { LiveParams } from './state/live-params.ts';
import { type SelectedStep, type StepSpan, isRange, sameSpan } from './state/selection.ts';
import { SessionContext } from './state/session.ts';
import {
  type LockPlace,
  knobStep,
  lockIdentity,
  lockOn,
  lockParam,
  relockAction,
  sameLockPlace,
  sameTarget,
} from './state/step-locks.ts';
import { conditionId, lengthWords, longestGate, sameCondition } from './state/step-words.ts';
import { QUARTER_STEP, steppedLength } from './state/note-length.ts';
import type { Chip } from './state/strip.ts';

const never = (): boolean => false;

export interface StepDrawerProps {
  anchor: SelectedStep;
  span: StepSpan;
  view: StepView;
  chip: Chip;
}

interface Run {
  readonly track: number;
  readonly row: number;
  readonly step: number;
  readonly to?: number;
}

function runOf(span: StepSpan): Run {
  const { track, row, first, last } = span;
  return isRange(span) ? { track, row, step: first, to: last } : { track, row, step: first };
}

function ModuleKnobs(props: {
  module: ModuleView;
  params: readonly ParamView[];
  span: StepSpan;
  valueOf: (param: ParamView) => number;
  onChange: (param: number, value: number, gesture: number, span: StepSpan) => void;
}) {
  const session = useContext(SessionContext);
  const live = new LiveParams();
  const known = createMemo(() => identities(props.module.params, props.params));
  return (
    <For each={props.params} keyed={(param) => `${props.module.id}/${param.param}`}>
      {(param, index) => (
        <Knob
          session={session}
          param={param()}
          value={props.valueOf(param())}
          marker={known()[index()]?.marker ?? 0}
          hue={known()[index()]?.hue ?? 'sage'}
          locked={false}
          live={live}
          place={props.span}
          samePlace={sameSpan}
          onChange={(value, gesture, span) => {
            props.onChange(param().param, value, gesture, span);
          }}
          onTap={never}
        />
      )}
    </For>
  );
}

function StepParamControl(props: { span: StepSpan; view: StepView; param: number }) {
  const session = useContext(SessionContext);
  return (
    <Show when={session.mirror.catalog()?.step}>
      {(known) => (
        <ModuleKnobs
          module={known()}
          params={known().params.filter((param) => param.param === props.param)}
          span={props.span}
          valueOf={(param) => valueOf(props.view.params, param)}
          onChange={(param, value, gesture, span) => {
            session.dispatch({
              type: 'set_step_param',
              ...runOf(span),
              param,
              value,
              gesture_id: gesture,
            });
          }}
        />
      )}
    </Show>
  );
}

function RemoveButton(props: { testid: string; label: string; onRemove: () => void }) {
  return (
    <button
      type="button"
      class="drawer-button"
      data-hue="terracotta"
      data-testid={props.testid}
      onClick={() => {
        props.onRemove();
      }}
    >
      <Icon name="remove" />
      {props.label}
    </button>
  );
}

function CommandControl(props: { span: StepSpan; view: StepView; kind: CommandKind }) {
  const session = useContext(SessionContext);
  const module = createMemo(
    () =>
      session.mirror.catalog()?.commands.find((option) => option.kind === props.kind)?.module,
  );
  const values = createMemo(
    () => props.view.commands.find((command) => command.kind === props.kind)?.params ?? [],
  );
  return (
    <Show when={module()}>
      {(known) => (
        <>
          <ModuleKnobs
            module={known()}
            params={known().params}
            span={props.span}
            valueOf={(param) => valueOf(values(), param)}
            onChange={(param, value, gesture, span) => {
              session.dispatch({
                type: 'set_step_command',
                ...runOf(span),
                kind: props.kind,
                param,
                value,
                gesture_id: gesture,
              });
            }}
          />
          <span class="drawer-rest" />
          <RemoveButton
            testid="remove-command"
            label={`Remove ${known().name}`}
            onRemove={() => {
              session.dispatch({
                type: 'clear_step_command',
                ...runOf(props.span),
                kind: props.kind,
              });
            }}
          />
        </>
      )}
    </Show>
  );
}

function AddCommand(props: { span: StepSpan; view: StepView }) {
  const session = useContext(SessionContext);
  const free = createMemo(
    () =>
      session.mirror
        .catalog()
        ?.commands.filter((option) =>
          props.view.commands.every((known) => known.kind !== option.kind),
        ) ?? [],
  );
  return (
    <div class="drawer-list" role="group" aria-label="Add a command">
      <For each={free()} keyed={(option) => option.kind}>
        {(option) => (
          <button
            type="button"
            class="chip drawer-choice"
            data-hue="sage"
            data-testid={`add-${option().kind}`}
            ref={(element) => {
              session.explanations.explain(
                element,
                () => `${option().module.name}: ${option().module.teaches}.`,
              );
            }}
            onClick={() => {
              const first = option().module.params[0];
              if (first === undefined) return;
              session.dispatch({
                type: 'set_step_command',
                ...runOf(props.span),
                kind: option().kind,
                param: first.param,
                value: first.default,
              });
              session.strip.open({ type: 'command', kind: option().kind });
            }}
          >
            <Glyph name={option().kind} />
            {option().module.name}
          </button>
        )}
      </For>
    </div>
  );
}

function ConditionList(props: { span: StepSpan; view: StepView }) {
  const session = useContext(SessionContext);
  return (
    <div
      class="drawer-list"
      role="group"
      aria-label="When this step plays"
      ref={(element) => {
        session.explanations.explain(element, () =>
          wordsOf(session.mirror.catalog()?.step_help.condition),
        );
      }}
    >
      <For each={session.mirror.catalog()?.conditions ?? []}>
        {(option) => (
          <button
            type="button"
            class="chip drawer-choice"
            data-hue="sage"
            data-testid={`condition-${conditionId(option.condition)}`}
            data-on={sameCondition(option.condition, props.view.condition) ? 'true' : 'false'}
            aria-pressed={sameCondition(option.condition, props.view.condition) ? 'true' : 'false'}
            onClick={() => {
              session.dispatch({
                type: 'set_step_condition',
                ...runOf(props.span),
                condition: option.condition,
              });
            }}
          >
            {option.text}
          </button>
        )}
      </For>
    </div>
  );
}

function SoundList(props: { span: StepSpan; view: StepView }) {
  const session = useContext(SessionContext);
  const choose = (instrument: number | null): void => {
    const { track, step, to } = runOf(props.span);
    session.dispatch(
      to === undefined
        ? { type: 'set_step_instrument', track, step, instrument }
        : { type: 'set_step_instrument', track, step, to, instrument },
    );
  };
  return (
    <div
      class="drawer-list"
      role="group"
      aria-label="Sound of this step"
      ref={(element) => {
        session.explanations.explain(element, () =>
          wordsOf(session.mirror.catalog()?.step_help.instrument),
        );
      }}
    >
      <button
        type="button"
        class="chip drawer-choice"
        data-hue="sage"
        data-testid="step-sound-own"
        data-on={props.view.instrument === null ? 'true' : 'false'}
        aria-pressed={props.view.instrument === null ? 'true' : 'false'}
        onClick={() => {
          choose(null);
        }}
      >
        {OWN_SOUND}
      </button>
      <For each={session.mirror.instrumentList()} keyed={(sound) => sound.instrument}>
        {(sound) => (
          <button
            type="button"
            class="chip drawer-choice"
            data-hue="sage"
            data-testid={`step-sound-${sound().instrument}`}
            data-on={props.view.instrument === sound().instrument ? 'true' : 'false'}
            aria-pressed={props.view.instrument === sound().instrument ? 'true' : 'false'}
            onClick={() => {
              choose(sound().instrument);
            }}
          >
            {sound().name}
          </button>
        )}
      </For>
    </div>
  );
}

function VelocityControl(props: { anchor: SelectedStep; view: StepView }) {
  const session = useContext(SessionContext);
  const level = createMemo(() => Math.max(0, ...props.view.notes.map((note) => note.level)));
  return (
    <Fader
      session={session}
      label="Velocity"
      testid="step-velocity"
      hue="sage"
      percent={level() * 100}
      target={props.anchor}
      sameTarget={(a, b) => a.track === b.track && a.row === b.row && a.step === b.step}
      onChange={(percent, gesture, { track, row, step }) => {
        session.dispatch({
          type: 'set_step_velocity',
          track,
          row,
          step,
          pitch: null,
          velocity: percent / 100,
          gesture_id: gesture,
        });
      }}
      onCancel={(gesture) => {
        session.dispatch({ type: 'cancel_gesture', gesture_id: gesture });
      }}
    />
  );
}

function GateControl(props: { anchor: SelectedStep; view: StepView }) {
  const session = useContext(SessionContext);
  const length = createMemo(() => longestGate(props.view.notes));
  const resize = (direction: 1 | -1, fine: boolean): void => {
    const { track, row, step } = props.anchor;
    session.dispatch({
      type: 'resize_note',
      track,
      row,
      step,
      pitch: null,
      length_steps: steppedLength(length(), direction, fine),
    });
  };
  return (
    <div class="drawer-stepper" role="group" aria-label="Gate">
      <button
        type="button"
        class="drawer-button icon-only"
        data-testid="gate-shorter"
        aria-label="Shorter"
        disabled={length() <= QUARTER_STEP}
        onClick={(event) => {
          resize(-1, event.shiftKey);
        }}
      >
        <Icon name="minus" />
      </button>
      <span class="drawer-value" data-testid="gate-length">
        {lengthWords(length())}
      </span>
      <button
        type="button"
        class="drawer-button icon-only"
        data-testid="gate-longer"
        aria-label="Longer"
        onClick={(event) => {
          resize(1, event.shiftKey);
        }}
      >
        <Icon name="plus" />
      </button>
    </div>
  );
}

function NoteList(props: { anchor: SelectedStep; view: StepView }) {
  const session = useContext(SessionContext);
  return (
    <div class="drawer-list" role="group" aria-label="Notes">
      <For each={props.view.notes} keyed={(note) => note.pitch}>
        {(note) => {
          const name = (): string => session.mirror.pitches()[note().pitch]?.name ?? '';
          return (
            <button
              type="button"
              class="chip drawer-choice"
              data-hue="terracotta"
              data-testid={`remove-note-${note().pitch}`}
              aria-label={`Remove ${name()}`}
              onClick={() => {
                session.dispatch({
                  type: 'remove_note',
                  track: props.anchor.track,
                  step: props.anchor.step,
                  pitch: note().pitch,
                });
              }}
            >
              {name()}
              <span class="quiet">{Math.round(note().level * 100)}%</span>
              <Icon name="close" />
            </button>
          );
        }}
      </For>
    </div>
  );
}

interface LockShape {
  readonly anchor: SelectedStep;
  readonly lock: LockView;
}

function sameShape(a: LockShape, b: LockShape): boolean {
  return (
    a.anchor.track === b.anchor.track &&
    a.anchor.row === b.anchor.row &&
    a.anchor.step === b.anchor.step &&
    a.lock.lock.param === b.lock.lock.param &&
    sameTarget(a.lock.lock.target, b.lock.lock.target)
  );
}

function LockControl(props: { anchor: SelectedStep; span: StepSpan; lock: LockView }) {
  const session = useContext(SessionContext);
  const live = new LiveParams();
  const param = createMemo(() => {
    const catalog = session.mirror.catalog();
    return catalog === null ? undefined : lockParam(catalog, props.lock);
  });
  const identity = createMemo<Identity>(() => {
    const catalog = session.mirror.catalog();
    return catalog === null ? { hue: 'sage', marker: 0 } : lockIdentity(catalog, props.lock);
  });
  const place = createMemo<LockPlace>(
    () => ({
      anchor: props.anchor,
      span: props.span,
      target: props.lock.lock.target,
      way: session.strip.way(),
    }),
    { equals: sameLockPlace },
  );
  const shown = createMemo(() => {
    const at = place();
    const { track, row } = at.span;
    const stands = knobStep(at, (step) => session.mirror.step(track, row, step) !== undefined);
    const lock = lockOn(session.mirror.step(track, row, stands), at.target, props.lock.lock.param);
    return lock?.shown ?? props.lock.shown;
  });
  const shape = (ramp: boolean, random: number, gesture?: number): void => {
    const { track, row, step } = props.anchor;
    const { target, param: id } = props.lock.lock;
    session.dispatch(
      gesture === undefined
        ? { type: 'shape_lock', track, row, step, target, param: id, ramp, random }
        : { type: 'shape_lock', track, row, step, target, param: id, ramp, random, gesture_id: gesture },
    );
  };
  return (
    <Show when={param()}>
      {(known) => (
        <>
          <Knob
            session={session}
            param={known()}
            value={shown()}
            marker={identity().marker}
            hue={identity().hue}
            locked={true}
            live={live}
            place={place()}
            samePlace={sameLockPlace}
            onChange={(value, gesture, at) => {
              session.dispatch(
                relockAction(at, props.lock.lock.mode, known().param, value, gesture),
              );
            }}
            onTap={never}
          />
          <button
            type="button"
            class="drawer-button toggle"
            data-hue="sage"
            data-testid="lock-glide"
            data-on={props.lock.lock.ramp ? 'true' : 'false'}
            aria-pressed={props.lock.lock.ramp ? 'true' : 'false'}
            ref={(element) => {
              session.explanations.explain(element, () =>
                wordsOf(session.mirror.catalog()?.step_help.ramp),
              );
            }}
            onClick={() => {
              shape(!props.lock.lock.ramp, props.lock.lock.random);
            }}
          >
            <span class="lamp" data-lit={props.lock.lock.ramp ? 'true' : 'false'} />
            Glide to the next
          </button>
          <Fader
            session={session}
            label="Random"
            help={session.mirror.catalog()?.step_help.random}
            testid="lock-random"
            hue="slate"
            percent={props.lock.lock.random * 100}
            reset={0}
            target={{ anchor: props.anchor, lock: props.lock }}
            sameTarget={sameShape}
            onChange={(percent, gesture) => {
              shape(props.lock.lock.ramp, percent / 100, gesture);
            }}
            onCancel={(gesture) => {
              session.dispatch({ type: 'cancel_gesture', gesture_id: gesture });
            }}
          />
          <span class="drawer-rest" />
          <RemoveButton
            testid="remove-lock"
            label="Remove lock"
            onRemove={() => {
              session.clearLocks(props.span, props.lock.lock.target, known().param);
            }}
          />
        </>
      )}
    </Show>
  );
}

export function StepDrawer(props: StepDrawerProps) {
  const lock = createMemo(() => {
    const { chip } = props;
    if (chip.type !== 'lock') return undefined;
    return props.view.locks.find(
      (view) => view.lock.param === chip.param && sameTarget(view.lock.target, chip.target),
    );
  });
  const param = createMemo(() => (props.chip.type === 'param' ? props.chip.param : null));
  const command = createMemo(() => (props.chip.type === 'command' ? props.chip.kind : null));
  return (
    <div class="strip-drawer" data-testid="strip-drawer" data-chip={props.chip.type}>
      <Switch>
        <Match when={props.chip.type === 'notes'}>
          <NoteList anchor={props.anchor} view={props.view} />
        </Match>
        <Match when={props.chip.type === 'velocity'}>
          <VelocityControl anchor={props.anchor} view={props.view} />
        </Match>
        <Match when={props.chip.type === 'gate'}>
          <GateControl anchor={props.anchor} view={props.view} />
        </Match>
        <Match when={props.chip.type === 'instrument'}>
          <SoundList span={props.span} view={props.view} />
        </Match>
        <Match when={props.chip.type === 'condition'}>
          <ConditionList span={props.span} view={props.view} />
        </Match>
        <Match when={props.chip.type === 'add_command'}>
          <AddCommand span={props.span} view={props.view} />
        </Match>
        <Match when={param() !== null}>
          <StepParamControl span={props.span} view={props.view} param={param() ?? 0} />
        </Match>
        <Match when={command()} keyed>
          {(kind) => <CommandControl span={props.span} view={props.view} kind={kind} />}
        </Match>
        <Match when={lock()}>
          {(known) => <LockControl anchor={props.anchor} span={props.span} lock={known()} />}
        </Match>
      </Switch>
    </div>
  );
}
