import { For, createMemo, onSettled, useContext } from 'solid-js';
import { CONTOUR_HEIGHT, CONTOUR_WIDTH, contourLines } from './contour.ts';
import { hueAt } from './illustration/illustration.ts';
import { SessionContext } from './state/session.ts';

export interface ContourProps {
  seed: number;
  playing: boolean;
}

export function Contour(props: ContourProps) {
  const session = useContext(SessionContext);
  const lines = createMemo(() => contourLines(props.seed));
  let group: SVGGElement | null = null;
  onSettled(() => {
    const calm = window.matchMedia('(prefers-reduced-motion: reduce)');
    let shown = 1;
    return session.loop.watch((levels) => {
      const moves = props.playing && !calm.matches;
      const scale = moves ? 1 + Math.min(0.14, levels.peak * 0.25) : 1;
      if (Math.abs(scale - shown) < 0.004) return;
      shown = scale;
      group?.style.setProperty('transform', `scaleY(${scale.toFixed(3)})`);
    });
  });
  return (
    <svg
      class="contour"
      viewBox={`0 0 ${CONTOUR_WIDTH} ${CONTOUR_HEIGHT}`}
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <g
        class="contour-lines"
        ref={(element) => {
          group = element;
        }}
      >
        <For each={lines()}>
          {(line, index) => (
            <path d={line} data-hue={hueAt(props.seed + (index() < 7 ? 0 : 1))} />
          )}
        </For>
      </g>
    </svg>
  );
}
