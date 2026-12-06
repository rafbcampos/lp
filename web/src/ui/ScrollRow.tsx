import { type Element as SolidElement, createSignal, flush, onSettled } from 'solid-js';
import { Icon } from './icons.tsx';
import { type Reach, reachOf, wheelTravel } from './state/scroll-row.ts';

export interface ScrollRowProps {
  class: string;
  children: SolidElement;
}

const PAGE_SHARE = 0.8;
const NOWHERE: Reach = { before: false, after: false };

export function ScrollRow(props: ScrollRowProps) {
  let track: HTMLDivElement | null = null;
  let content: HTMLDivElement | null = null;
  const [reach, setReach] = createSignal<Reach>(NOWHERE, {
    equals: (a, b) => a.before === b.before && a.after === b.after,
  });

  const measure = (): void => {
    if (track === null) return;
    setReach(reachOf(track.scrollLeft, track.clientWidth, track.scrollWidth));
    flush();
  };

  const page = (direction: number): void => {
    track?.scrollBy({ left: direction * track.clientWidth * PAGE_SHARE });
  };

  const wheel = (event: WheelEvent): void => {
    if (track === null) return;
    const travel = wheelTravel(event, reachOf(track.scrollLeft, track.clientWidth, track.scrollWidth));
    if (travel === 0) return;
    event.preventDefault();
    track.scrollBy({ left: travel, behavior: 'instant' });
  };

  onSettled(() => {
    const scroller = track;
    if (scroller === null || content === null) {
      throw new Error('the row settled before it was attached');
    }
    const observer = new ResizeObserver(measure);
    observer.observe(scroller);
    observer.observe(content);
    scroller.addEventListener('wheel', wheel, { passive: false });
    return () => {
      observer.disconnect();
      scroller.removeEventListener('wheel', wheel);
    };
  });

  const edge = (side: 'before' | 'after', direction: number) => (
    <button
      type="button"
      class="scroll-edge"
      data-side={side}
      data-testid={`scroll-${side}`}
      tabindex={-1}
      aria-hidden="true"
      hidden={!reach()[side]}
      onPointerDown={(event) => {
        event.preventDefault();
      }}
      onClick={() => {
        page(direction);
      }}
    >
      <Icon name={side === 'before' ? 'left' : 'right'} />
    </button>
  );

  return (
    <div class={`scroll-row ${props.class}`}>
      {edge('before', -1)}
      <div
        class="scroll-track"
        ref={(element) => {
          track = element;
        }}
        onScroll={measure}
      >
        <div
          class="scroll-content"
          ref={(element) => {
            content = element;
          }}
        >
          {props.children}
        </div>
      </div>
      {edge('after', 1)}
    </div>
  );
}
