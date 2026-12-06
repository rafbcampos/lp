import { Show, createSignal, flush } from 'solid-js';

export type EntryClosedBy = 'key' | 'focus';

export interface ValueEntryProps {
  open: boolean;
  label: string;
  shown: () => string;
  read: (text: string) => number | null;
  take: (value: number) => void;
  close: (by: EntryClosedBy) => void;
}

export function ValueEntry(props: ValueEntryProps) {
  const [refused, setRefused] = createSignal(false);
  let done = false;

  const finish = (by: EntryClosedBy): void => {
    done = true;
    setRefused(false);
    props.close(by);
  };

  const offer = (text: string, by: EntryClosedBy): void => {
    const value = props.read(text);
    if (value === null && by === 'key') {
      setRefused(true);
      flush();
      return;
    }
    finish(by);
    if (value !== null) props.take(value);
  };

  return (
    <Show when={props.open}>
      <input
        ref={(element) => {
          done = false;
          element.value = props.shown();
          queueMicrotask(() => {
            element.focus({ preventScroll: true });
            element.select();
          });
        }}
        class="value-entry"
        type="text"
        enterkeyhint="done"
        autocomplete="off"
        spellcheck={false}
        data-testid="value-entry"
        aria-label={props.label}
        aria-invalid={refused() ? 'true' : 'false'}
        onInput={() => {
          if (!refused()) return;
          setRefused(false);
          flush();
        }}
        onKeyDown={(event) => {
          event.stopPropagation();
          if (event.key === 'Enter') {
            event.preventDefault();
            offer(event.currentTarget.value, 'key');
          } else if (event.key === 'Escape') {
            event.preventDefault();
            finish('key');
          }
        }}
        onBlur={(event) => {
          if (!done) offer(event.currentTarget.value, 'focus');
        }}
      />
    </Show>
  );
}
