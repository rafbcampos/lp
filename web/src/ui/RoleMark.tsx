import type { RoleKind } from '../generated/protocol.ts';

interface Mark {
  readonly path: string;
  readonly word: string;
}

const MARKS: Record<RoleKind, Mark> = {
  chord_tone: { path: 'M2.5 2.5H9.5V9.5H2.5z', word: 'tone' },
  passing: { path: 'M1.5 9L10.5 3M7 2.6l3.5.4l-1 3.4', word: 'pass' },
  neighbour: { path: 'M1.5 8.5Q6 -1 10.5 8.5', word: 'near' },
  leap: { path: 'M2 10.5V4h4V1.5h4', word: 'leap' },
  resolution: { path: 'M6 1.5V10M2.5 6.5L6 10l3.5-3.5', word: 'land' },
  colour: { path: 'M6 1.5a4.5 4.5 0 1 1 0 9a4.5 4.5 0 1 1 0-9z', word: 'tint' },
  outside: { path: 'M6 1L11 6L6 11L1 6z', word: 'out' },
};

export function RoleMark(props: { kind: RoleKind }) {
  return (
    <span class="role-mark" data-kind={props.kind}>
      <svg viewBox="0 0 12 12" aria-hidden="true">
        <path d={MARKS[props.kind].path} />
      </svg>
      <span class="role-word">{MARKS[props.kind].word}</span>
    </span>
  );
}
