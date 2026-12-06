import { flush } from 'solid-js';
import { isTyping } from './pointer.ts';
import { KEY_CODES } from './state/key-codes.ts';
import { playedNotes } from './state/played-notes.ts';
import type { Session } from './state/session.ts';

function usesSpace(target: EventTarget | null): boolean {
  return target instanceof HTMLButtonElement || target instanceof HTMLInputElement;
}

function leaveClickedButton(event: MouseEvent): void {
  const byPointer = event.detail > 0;
  const focused = document.activeElement;
  if (byPointer && focused instanceof HTMLButtonElement) focused.blur();
}

export function keyboard(session: Session): () => void {
  const command = (event: KeyboardEvent): boolean => {
    if (event.code === 'KeyZ') session.dispatch({ type: event.shiftKey ? 'redo' : 'undo' });
    else if (event.code === 'KeyY') session.dispatch({ type: 'redo' });
    else return false;
    return true;
  };

  const plain = (event: KeyboardEvent): boolean => {
    if (event.code === 'Space') {
      if (usesSpace(event.target)) return false;
      if (!event.repeat) session.togglePlay();
      return true;
    }
    if (event.code === 'Escape') {
      session.escape();
      flush();
      return false;
    }
    const index = KEY_CODES.indexOf(event.code);
    if (index < 0) return false;
    const key = playedNotes(session.mirror.playSurface())[index];
    if (key === undefined) return false;
    if (!event.repeat) session.press(`key:${event.code}`, key);
    return true;
  };

  const down = (event: KeyboardEvent): void => {
    if (isTyping(event.target) || session.mirror.song() === null || event.altKey) return;
    const handled = event.ctrlKey || event.metaKey ? command(event) : plain(event);
    if (handled) event.preventDefault();
  };
  const up = (event: KeyboardEvent): void => {
    session.release(`key:${event.code}`);
  };
  const letGo = (): void => {
    session.holdFill(false);
    session.releaseHands();
  };
  const hidden = (): void => {
    if (document.visibilityState === 'hidden') letGo();
  };
  const restart = (): void => {
    session.restartFailedSound();
  };
  let byKeyboard: Element | null = null;
  const byPointer = (): void => {
    session.usedKeyboard(false);
  };
  const byKey = (): void => {
    session.usedKeyboard(true);
  };
  const rests = (event: Event): void => {
    if (event.target instanceof Element && event.target.closest('[data-chip], .page-tab') !== null) return;
    if (session.suggestions.stop()) flush();
  };
  const explain = (event: Event): void => {
    session.explanations.reach(event.target instanceof Element ? event.target : null);
  };
  const reach = (event: Event): void => {
    explain(event);
    flush();
  };
  const hover = (event: PointerEvent): void => {
    if (session.holdsSaid()) return;
    if (event.pointerType === 'mouse' && event.buttons === 0) reach(event);
  };
  const moved = (): void => {
    session.pointerMoved();
  };
  const focusIn = (event: FocusEvent): void => {
    if (!(event.target instanceof Element) || !event.target.matches(':focus-visible')) return;
    byKeyboard = event.target;
    explain(event);
  };
  const focusOut = (event: FocusEvent): void => {
    if (byKeyboard === null || event.target !== byKeyboard) return;
    session.explanations.leave(byKeyboard);
    byKeyboard = null;
  };
  const elsewhere = (event: PointerEvent): void => {
    if (!session.selection.isSticky()) return;
    if (!(event.target instanceof Element)) return;
    if (event.target.closest('[data-keeps-step]') !== null) return;
    if (event.shiftKey && event.target.closest('[data-cell]') !== null) return;
    session.selection.clear();
    flush();
  };

  window.addEventListener('keydown', down);
  window.addEventListener('keyup', up);
  window.addEventListener('blur', letGo);
  window.addEventListener('pointerdown', restart);
  window.addEventListener('keydown', restart);
  window.addEventListener('click', leaveClickedButton);
  window.addEventListener('pointerdown', elsewhere, { capture: true });
  window.addEventListener('keydown', byKey, { capture: true });
  window.addEventListener('pointerdown', byPointer, { capture: true });
  window.addEventListener('pointerdown', rests, { capture: true });
  window.addEventListener('click', rests, { capture: true });
  window.addEventListener('pointerdown', reach, { capture: true });
  window.addEventListener('pointerover', hover);
  window.addEventListener('pointermove', moved, { passive: true });
  window.addEventListener('focusin', focusIn);
  window.addEventListener('focusout', focusOut);
  document.addEventListener('visibilitychange', hidden);
  return () => {
    window.removeEventListener('keydown', down);
    window.removeEventListener('keyup', up);
    window.removeEventListener('blur', letGo);
    window.removeEventListener('pointerdown', restart);
    window.removeEventListener('keydown', restart);
    window.removeEventListener('click', leaveClickedButton);
    window.removeEventListener('pointerdown', elsewhere, { capture: true });
    window.removeEventListener('keydown', byKey, { capture: true });
    window.removeEventListener('pointerdown', byPointer, { capture: true });
    window.removeEventListener('pointerdown', rests, { capture: true });
    window.removeEventListener('click', rests, { capture: true });
    window.removeEventListener('pointerdown', reach, { capture: true });
    window.removeEventListener('pointermove', moved);
    window.removeEventListener('pointerover', hover);
    window.removeEventListener('focusin', focusIn);
    window.removeEventListener('focusout', focusOut);
    document.removeEventListener('visibilitychange', hidden);
  };
}
