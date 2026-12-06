import { onSettled, useContext } from 'solid-js';
import type { ModuleCost } from '../generated/protocol.ts';
import { type Mark, meterShare } from './state/path-levels.ts';
import { costBars } from './state/path-words.ts';
import { SessionContext } from './state/session.ts';

const STEP = 0.01;
const BARS = [1, 2, 3];

export function markText(mark: Mark, change: number, silent: string, hot: string): string {
  if (mark === 'hot') return hot;
  if (mark === 'silent') return silent;
  if (mark === 'quiet') return `−${Math.round(Math.abs(change))} dB`;
  return '';
}

export function StageLevel(props: { stage: number; upright: boolean }) {
  const session = useContext(SessionContext);
  let root: HTMLSpanElement | null = null;
  let fill: HTMLSpanElement | null = null;
  let badge: HTMLSpanElement | null = null;
  onSettled(() => {
    let shown = -1;
    let marked: Mark | null = null;
    let fallen = 0;
    return session.loop.watch(() => {
      const { path } = session.loop;
      const share = meterShare(path.shown[props.stage] ?? 0);
      if (Math.abs(share - shown) >= STEP || (share === 0 && shown !== 0)) {
        shown = share;
        const scale = props.upright ? `scaleY(${share.toFixed(3)})` : `scaleX(${share.toFixed(3)})`;
        fill?.style.setProperty('transform', scale);
        root?.setAttribute('data-level', share.toFixed(2));
      }
      const mark = path.mark(props.stage);
      const change = mark === 'quiet' ? Math.round(path.change(props.stage)) : 0;
      if (mark === marked && change === fallen) return;
      marked = mark;
      fallen = change;
      root?.setAttribute('data-mark', mark);
      if (badge === null) return;
      const words = session.mirror.catalog()?.screen_words.effects;
      badge.textContent = markText(mark, change, words?.mark_silent ?? '', words?.mark_hot ?? '');
    });
  });
  return (
    <span
      class="stage-level"
      data-testid={`stage-${props.stage}`}
      data-upright={props.upright ? 'true' : 'false'}
      data-mark="steady"
      data-level="0.00"
      ref={(element) => {
        root = element;
      }}
    >
      <span class="stage-meter" aria-hidden="true">
        <span
          class="stage-fill"
          ref={(element) => {
            fill = element;
          }}
        />
      </span>
      <span
        class="stage-mark"
        data-testid={`mark-${props.stage}`}
        ref={(element) => {
          badge = element;
        }}
      />
    </span>
  );
}

export function CostBars(props: { cost: ModuleCost }) {
  const session = useContext(SessionContext);
  const word = (): string => session.mirror.catalog()?.screen_words.effects[props.cost] ?? '';
  return (
    <span class="cost-bars" data-cost={props.cost} role="img" aria-label={word()} title={word()}>
      {BARS.map((bar) => (
        <span class="cost-bar" data-on={bar <= costBars(props.cost) ? 'true' : 'false'} />
      ))}
    </span>
  );
}
