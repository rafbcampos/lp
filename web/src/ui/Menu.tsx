import { type Element as SolidElement, createSignal, flush, onSettled, useContext } from 'solid-js';
import type { HelpText } from '../generated/protocol.ts';
import { Icon } from './icons.tsx';
import { wordsOf } from './state/explanations.ts';
import { SessionContext } from './state/session.ts';

export interface MenuProps {
  testid: string;
  label: string;
  title?: string;
  help?: HelpText | undefined;
  value?: string | undefined;
  onClose?: () => void;
  class?: string;
  face: SolidElement;
  children: (close: () => void, open: () => boolean) => SolidElement;
}

const EDGE_PX = 20;

export function coverStage(face: HTMLElement, panel: HTMLElement): boolean {
  const stage = face.closest('.app')?.querySelector<HTMLElement>('[data-stage]');
  if (stage === null || stage === undefined) return false;
  const box = stage.getBoundingClientRect();
  panel.setAttribute('data-place', 'stage');
  panel.style.left = `${box.left}px`;
  panel.style.top = `${box.top}px`;
  panel.style.width = `${box.width}px`;
  panel.style.height = `${box.height}px`;
  return true;
}

export function placeBeside(face: HTMLElement, panel: HTMLElement): void {
  if (coverStage(face, panel)) return;
  const box = face.getBoundingClientRect();
  const size = panel.getBoundingClientRect();
  const left = Math.min(box.left, window.innerWidth - size.width - EDGE_PX);
  const below = box.bottom + 6;
  const fits = below + size.height < window.innerHeight - EDGE_PX;
  panel.style.left = `${Math.max(EDGE_PX, left)}px`;
  panel.style.top = `${fits ? below : Math.max(EDGE_PX, box.top - size.height - 6)}px`;
}

export function returnFocus(panel: HTMLElement, opener: HTMLElement | null): void {
  const active = document.activeElement;
  const lost = active === null || active === document.body || panel.contains(active);
  if (lost && opener?.isConnected === true) opener.focus();
}

export function MenuFrame(props: { title: string; onClose: () => void; children: SolidElement }) {
  return (
    <div class="menu-frame">
      <div class="menu-body">{props.children}</div>
      <div class="panel-row menu-head">
        <span class="cell cell-grow menu-name">{props.title}</span>
        <button
          type="button"
          class="cell icon-cell"
          data-testid="menu-close"
          aria-label="Close"
          onClick={() => {
            props.onClose();
          }}
        >
          <Icon name="close" />
        </button>
      </div>
    </div>
  );
}

export function Menu(props: MenuProps) {
  const session = useContext(SessionContext);
  let face: HTMLButtonElement | null = null;
  let panel: HTMLDivElement | null = null;
  const [open, setOpen] = createSignal(false);

  const close = (): void => {
    panel?.hidePopover();
  };

  const toggled = (event: ToggleEvent): void => {
    if (event.newState === 'open') {
      if (face !== null && panel !== null) placeBeside(face, panel);
      return;
    }
    if (panel !== null) returnFocus(panel, face);
    setOpen(false);
    props.onClose?.();
  };

  const opening = (event: ToggleEvent): void => {
    if (event.newState !== 'open') return;
    setOpen(true);
    flush();
    if (face !== null && panel !== null) coverStage(face, panel);
  };

  onSettled(() => {
    const target = panel;
    if (face === null || target === null) throw new Error('the menu settled before it was attached');
    face.popoverTargetElement = target;
    target.addEventListener('beforetoggle', opening);
    target.addEventListener('toggle', toggled);
    return () => {
      target.removeEventListener('beforetoggle', opening);
      target.removeEventListener('toggle', toggled);
    };
  });

  return (
    <>
      <button
        type="button"
        class={props.class ?? 'cell'}
        data-testid={props.testid}
        aria-label={props.value === undefined ? props.label : `${props.label}: ${props.value}`}
        ref={(element) => {
          face = element;
          session.explanations.explain(element, () => wordsOf(props.help));
        }}
      >
        {props.face}
      </button>
      <div
        class="menu"
        popover="auto"
        aria-label={props.title ?? props.label}
        ref={(element) => {
          panel = element;
        }}
      >
        <MenuFrame title={props.title ?? props.label} onClose={close}>
          {props.children(close, open)}
        </MenuFrame>
      </div>
    </>
  );
}
