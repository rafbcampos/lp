type TabKeys = KeyboardEvent & { currentTarget: HTMLElement };

const ACROSS: ReadonlyMap<string, number> = new Map([
  ['ArrowLeft', -1],
  ['ArrowRight', 1],
]);

const ACROSS_AND_DOWN: ReadonlyMap<string, number> = new Map([
  ...ACROSS,
  ['ArrowUp', -1],
  ['ArrowDown', 1],
]);

function turnBy(turns: ReadonlyMap<string, number>, event: TabKeys): void {
  const turn = turns.get(event.key);
  const focused = event.target;
  if (turn === undefined || !(focused instanceof HTMLElement)) return;
  const tabs = [...event.currentTarget.querySelectorAll<HTMLElement>('[role="tab"]')];
  const at = tabs.indexOf(focused);
  if (at < 0) return;
  event.preventDefault();
  const next = tabs[(at + turn + tabs.length) % tabs.length];
  next?.focus();
  next?.click();
}

export function turnTabs(event: TabKeys): void {
  turnBy(ACROSS, event);
}

export function turnStackedTabs(event: TabKeys): void {
  turnBy(ACROSS_AND_DOWN, event);
}
