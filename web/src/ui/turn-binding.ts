import { capture, isTyping } from './pointer.ts';
import type { DragWay, TurnGesture } from './state/turn-gesture.ts';

export interface TurnBindingHooks {
  readonly value: () => Element | null;
  readonly key?: (event: KeyboardEvent) => boolean;
}

function within(outer: Element | null, target: EventTarget | null): boolean {
  return outer !== null && target instanceof Node && outer.contains(target);
}

function keepMenuAway(event: Event): void {
  event.preventDefault();
}

export interface TurnBinding {
  readonly press: (event: PointerEvent, way: DragWay | null) => void;
  readonly wheel: (event: WheelEvent) => void;
  readonly dispose: () => void;
}

export function bindTurning(element: HTMLElement, gesture: TurnGesture, hooks: TurnBindingHooks): () => void {
  const binding = turnBinding(element, gesture, hooks);
  const down = (event: PointerEvent): void => {
    binding.press(event, null);
  };
  element.addEventListener('pointerdown', down);
  element.addEventListener('wheel', binding.wheel, { passive: false });
  return () => {
    element.removeEventListener('pointerdown', down);
    element.removeEventListener('wheel', binding.wheel);
    binding.dispose();
  };
}

export function turnBinding(element: HTMLElement, gesture: TurnGesture, hooks: TurnBindingHooks): TurnBinding {
  const showHeld = (): void => {
    if (gesture.gripped()) element.setAttribute('data-held', 'true');
    else element.removeAttribute('data-held');
  };
  const press = (event: PointerEvent, way: DragWay | null): void => {
    if (isTyping(event.target)) return;
    const gripped = gesture.down(event, within(hooks.value(), event.target), way);
    if (gripped) element.focus({ preventScroll: true });
    if (gesture.gripped()) capture(element, event.pointerId);
    showHeld();
  };
  const move = (event: PointerEvent): void => {
    gesture.move(event);
  };
  const up = (event: PointerEvent): void => {
    gesture.up(event);
    showHeld();
  };
  const cancel = (event: PointerEvent): void => {
    gesture.cancel(event);
    showHeld();
  };
  const lost = (event: PointerEvent): void => {
    gesture.lost(event);
    showHeld();
  };
  const wheel = (event: WheelEvent): void => {
    if (isTyping(event.target)) return;
    if (gesture.wheel(event)) event.preventDefault();
  };
  const key = (event: KeyboardEvent): void => {
    if (isTyping(event.target)) return;
    if (hooks.key?.(event) === true || gesture.key(event)) event.preventDefault();
  };
  const keyUp = (event: KeyboardEvent): void => {
    gesture.keyUp(event.key);
  };
  const blur = (): void => {
    gesture.settle();
  };
  element.addEventListener('pointermove', move);
  element.addEventListener('pointerup', up);
  element.addEventListener('pointercancel', cancel);
  element.addEventListener('lostpointercapture', lost);
  element.addEventListener('keydown', key);
  element.addEventListener('keyup', keyUp);
  element.addEventListener('blur', blur);
  element.addEventListener('contextmenu', keepMenuAway);
  const dispose = (): void => {
    gesture.settle();
    element.removeEventListener('pointermove', move);
    element.removeEventListener('pointerup', up);
    element.removeEventListener('pointercancel', cancel);
    element.removeEventListener('lostpointercapture', lost);
    element.removeEventListener('keydown', key);
    element.removeEventListener('keyup', keyUp);
    element.removeEventListener('blur', blur);
    element.removeEventListener('contextmenu', keepMenuAway);
  };
  return { press, wheel, dispose };
}
