import { type Element as SolidElement, For, Show, createMemo, useContext } from 'solid-js';
import type { CommandKind, LockView, StepView } from '../generated/protocol.ts';
import type { Identity } from './illustration/identity.ts';
import { markerPath } from './illustration/ink.ts';
import { valueOf } from './ParamKnob.tsx';
import { wordsOf } from './state/explanations.ts';
import { SessionContext } from './state/session.ts';
import { lockIdentity, lockParam, lockWords } from './state/step-locks.ts';
import { commandWords, gateWords, levelWords } from './state/step-words.ts';
import { type Chip, chipId, sameChip } from './state/strip.ts';
import { formatValue } from './state/values.ts';

export type GlyphName =
  | 'notes'
  | 'velocity'
  | 'gate'
  | 'sound'
  | 'nudge'
  | 'chance'
  | 'condition'
  | 'add'
  | 'rows'
  | 'fill'
  | CommandKind;

const GLYPHS: Record<GlyphName, string> = {
  notes: 'M4.5 17.5a2.5 2 0 1 0 5 0a2.5 2 0 1 0-5 0M9.5 17.5V7l9-2.5V15M13.5 15a2.5 2 0 1 0 5 0a2.5 2 0 1 0-5 0',
  velocity: 'M5 19v-3M10 19v-7M15 19V8M20 19V4',
  gate: 'M4 8v8M4 12h12M16 8v8M20 10v4',
  sound: 'M3 12c1.5-8 4.5-8 6 0s4.5 8 6 0s4.5-8 6 0',
  nudge: 'M8 4v16M4 8h1M4 16h1M12 12h8M17 9l3 3l-3 3',
  chance: 'M5 5h14v14H5zM9 9h.01M15 9h.01M12 12h.01M9 15h.01M15 15h.01',
  condition: 'M18.5 8A7.5 7.5 0 1 0 19.5 12M19 4v4.5h-4.5',
  add: 'M12 6v12M6 12h12',
  rows: 'M4 6.5h16M4 12h16M4 17.5h16M8 4v16',
  fill: 'M3 12h2.5M8 12h2M12.5 9.5v5M15.5 8v8M18.5 6v12M21.5 4v16',
  glide: 'M3 17h4c5 0 5-10 10-10h4',
  bend: 'M3 17c9 0 14-3 18-11M17.5 6H21v3.5',
  vibrato: 'M2 12c1.2-4 2.8-4 4 0s2.8 4 4 0s2.8-4 4 0s2.8 4 4 0s2.8-4 4 0',
  retrig: 'M4 5v14M9 8v11M14 11v8M19 14v5',
  arp: 'M3 19h4v-4.5h4.5V10H16V5.5h5',
};

const STEP_GLYPHS: readonly GlyphName[] = ['chance', 'nudge'];
const PLAIN: Identity = { hue: 'sage', marker: 0 };

export function Glyph(props: { name: GlyphName }) {
  return (
    <svg class="glyph" data-glyph={props.name} viewBox="0 0 24 24" aria-hidden="true">
      <path d={GLYPHS[props.name]} />
    </svg>
  );
}

export interface ChipFaceProps {
  testid: string;
  chip: Chip;
  name: string;
  value: string;
  on: boolean;
  hue?: string | undefined;
  glyph: SolidElement;
  words?: () => string | null;
  onTap: () => void;
}

export function ChipFace(props: ChipFaceProps) {
  const session = useContext(SessionContext);
  return (
    <button
      type="button"
      class="step-chip"
      data-testid={props.testid}
      data-step-chip={chipId(props.chip)}
      data-hue={props.hue}
      data-on={props.on ? 'true' : 'false'}
      aria-expanded={props.on ? 'true' : 'false'}
      aria-label={props.value === '' ? props.name : `${props.name}: ${props.value}`}
      ref={(element) => {
        const { words } = props;
        if (words !== undefined) session.explanations.explain(element, words);
      }}
      onClick={() => {
        props.onTap();
      }}
    >
      <span class="chip-face">
        {props.glyph}
        <span class="chip-words">
          <span class="chip-name">{props.name}</span>
          <Show when={props.value !== ''}>
            <span class="chip-value" data-testid={`${props.testid}-value`}>
              {props.value}
            </span>
          </Show>
        </span>
      </span>
    </button>
  );
}

export const OWN_SOUND = 'Track sound';

export function useLockWords(): (view: LockView) => string {
  const session = useContext(SessionContext);
  return (view) => {
    const catalog = session.mirror.catalog();
    const param = catalog === null ? undefined : lockParam(catalog, view);
    return param === undefined ? '' : lockWords(param, view);
  };
}

export function LockGlyph(props: { view: LockView }) {
  const session = useContext(SessionContext);
  const identity = createMemo<Identity>(() => {
    const catalog = session.mirror.catalog();
    return catalog === null ? PLAIN : lockIdentity(catalog, props.view);
  });
  return (
    <svg class="marker" data-hue={identity().hue} viewBox="0 0 16 16" aria-hidden="true">
      <path d={markerPath(identity().marker)} />
    </svg>
  );
}

function plain(
  type: 'notes' | 'velocity' | 'gate' | 'instrument' | 'condition' | 'add_command',
): Chip {
  return { type };
}

export interface StepChipsProps {
  view: StepView;
  melodic: boolean;
  active: boolean;
  ranged: boolean;
  onPick: (chip: Chip) => void;
}

export function StepChips(props: StepChipsProps) {
  const session = useContext(SessionContext);
  const wordsOfLock = useLockWords();
  const isOpen = (chip: Chip): boolean => props.active && sameChip(session.strip.opened(), chip);
  const catalog = createMemo(() => session.mirror.catalog());
  const noteNames = createMemo(() =>
    props.view.notes.map((note) => session.mirror.pitches()[note.pitch]?.name ?? '').join(' '),
  );
  const soundName = createMemo(() => {
    const { instrument } = props.view;
    return instrument === null
      ? OWN_SOUND
      : (session.mirror.instrument(instrument)?.name ?? OWN_SOUND);
  });
  const free = createMemo(
    () =>
      catalog()?.commands.filter((option) =>
        props.view.commands.every((known) => known.kind !== option.kind),
      ) ?? [],
  );
  const stepParams = createMemo(
    () =>
      catalog()
        ?.step.params.map((param, index) => ({ param, glyph: STEP_GLYPHS[index] ?? 'chance' }))
        .toReversed() ?? [],
  );

  return (
    <div
      class="strip-chips"
      role="group"
      aria-label="Step"
      data-active={props.active ? 'true' : 'false'}
    >
      <Show when={props.melodic && !props.ranged}>
        <ChipFace
          testid="strip-notes"
          name="Notes"
          value={noteNames()}
          chip={plain('notes')}
          on={isOpen(plain('notes'))}
          glyph={<Glyph name="notes" />}
          onTap={() => {
            props.onPick(plain('notes'));
          }}
        />
      </Show>
      <Show when={!props.ranged}>
        <ChipFace
          testid="strip-velocity"
          name="Velocity"
          value={levelWords(props.view.notes)}
          chip={plain('velocity')}
          on={isOpen(plain('velocity'))}
          glyph={<Glyph name="velocity" />}
          onTap={() => {
            props.onPick(plain('velocity'));
          }}
        />
      </Show>
      <Show when={props.melodic}>
        <ChipFace
          testid="strip-sound"
          name="Sound"
          value={soundName()}
          chip={plain('instrument')}
          on={isOpen(plain('instrument'))}
          glyph={<Glyph name="sound" />}
          words={() => wordsOf(catalog()?.step_help.instrument)}
          onTap={() => {
            props.onPick(plain('instrument'));
          }}
        />
      </Show>
      <Show when={!props.ranged}>
        <ChipFace
          testid="strip-gate"
          name="Gate"
          value={gateWords(props.view.notes)}
          chip={plain('gate')}
          on={isOpen(plain('gate'))}
          glyph={<Glyph name="gate" />}
          words={() => wordsOf(catalog()?.step_help.gate)}
          onTap={() => {
            props.onPick(plain('gate'));
          }}
        />
      </Show>
      <For each={stepParams()}>
        {({ param, glyph }) => (
          <ChipFace
            testid={`strip-${param.name.toLowerCase()}`}
            name={param.name}
            value={formatValue(param, valueOf(props.view.params, param))}
            chip={{ type: 'param', param: param.param }}
            on={isOpen({ type: 'param', param: param.param })}
            glyph={<Glyph name={glyph} />}
            words={() => wordsOf(param.help)}
            onTap={() => {
              props.onPick({ type: 'param', param: param.param });
            }}
          />
        )}
      </For>
      <ChipFace
        testid="strip-condition"
        name="Plays"
        value={props.view.condition_text}
        chip={plain('condition')}
        on={isOpen(plain('condition'))}
        glyph={<Glyph name="condition" />}
        words={() => wordsOf(catalog()?.step_help.condition)}
        onTap={() => {
          props.onPick(plain('condition'));
        }}
      />
      <For
        each={props.view.locks}
        keyed={(view) => chipId({ type: 'lock', target: view.lock.target, param: view.lock.param })}
      >
        {(view) => {
          const chip = (): Chip => ({
            type: 'lock',
            target: view().lock.target,
            param: view().lock.param,
          });
          return (
            <ChipFace
              testid={`strip-${chipId(chip())}`}
              name={`${view().owner} ${view().name}`}
              value={wordsOfLock(view())}
              chip={chip()}
              on={isOpen(chip())}
              glyph={<LockGlyph view={view()} />}
              onTap={() => {
                props.onPick(chip());
              }}
            />
          );
        }}
      </For>
      <For each={props.view.commands} keyed={(command) => command.kind}>
        {(command) => {
          const module = createMemo(
            () => catalog()?.commands.find((option) => option.kind === command().kind)?.module,
          );
          const words = createMemo(() => {
            const known = module();
            return known === undefined ? '' : commandWords(known, command());
          });
          return (
            <ChipFace
              testid={`strip-command-${command().kind}`}
              name={module()?.name ?? ''}
              value={words()}
              chip={{ type: 'command', kind: command().kind }}
              on={isOpen({ type: 'command', kind: command().kind })}
              glyph={<Glyph name={command().kind} />}
              words={() => {
                const known = module();
                return known === undefined ? null : `${known.name}: ${known.teaches}.`;
              }}
              onTap={() => {
                props.onPick({ type: 'command', kind: command().kind });
              }}
            />
          );
        }}
      </For>
      <Show when={free().length > 0}>
        <ChipFace
          testid="strip-add-command"
          name="Command"
          value=""
          chip={plain('add_command')}
          on={isOpen(plain('add_command'))}
          glyph={<Glyph name="add" />}
          onTap={() => {
            props.onPick(plain('add_command'));
          }}
        />
      </Show>
    </div>
  );
}
