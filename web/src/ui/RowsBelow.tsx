import { onSettled, useContext } from 'solid-js';
import { Icon } from './icons.tsx';
import { rowsBelow } from './state/row-sound.ts';
import { SessionContext } from './state/session.ts';

export function RowsBelow() {
  const session = useContext(SessionContext);
  let mark: HTMLDivElement | null = null;
  let scroller: HTMLElement | null = null;

  onSettled(() => {
    const shown = mark;
    const box = shown?.closest<HTMLElement>('.grid-body') ?? null;
    const rows = shown?.parentElement ?? null;
    if (shown === null || box === null || rows === null) return undefined;
    scroller = box;
    const look = (): void => {
      shown.setAttribute('data-below', String(rowsBelow(box)));
    };
    const observer = new ResizeObserver(look);
    observer.observe(box);
    observer.observe(rows);
    box.addEventListener('scroll', look, { passive: true });
    look();
    return () => {
      observer.disconnect();
      box.removeEventListener('scroll', look);
    };
  });

  return (
    <div
      class="rows-below"
      data-below="false"
      ref={(element) => {
        mark = element;
      }}
    >
      <button
        type="button"
        class="rows-below-more"
        data-testid="rows-below"
        onClick={() => {
          scroller?.scrollBy({ top: scroller.clientHeight / 2, behavior: 'smooth' });
        }}
      >
        <Icon name="down" />
        {session.mirror.catalog()?.offer_words.more}
      </button>
    </div>
  );
}
