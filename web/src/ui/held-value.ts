import { createEffect, onSettled, untrack } from 'solid-js';
import { HeldControl } from './state/held-control.ts';
import type { Session } from './state/session.ts';

export interface HeldValueOptions<Target, Look> {
  readonly session: Session;
  readonly target: () => Target;
  readonly sameTarget: (a: Target, b: Target) => boolean;
  readonly mirror: () => number;
  readonly look: () => Look;
  readonly paint: (value: number, look: Look) => void;
  readonly send: (value: number, gesture: number, target: Target) => void;
  readonly cancel: (gesture: number, before: number) => void;
  readonly released?: () => void;
}

export function createHeldValue<Target, Look>(
  options: HeldValueOptions<Target, Look>,
): HeldControl<Target> {
  let look: { readonly now: Look } | null = null;
  const control = new HeldControl<Target>({
    gestureId: () => options.session.gestureId(),
    target: () => untrack(options.target),
    sameTarget: options.sameTarget,
    mirror: () => untrack(options.mirror),
    paint: (value) => {
      if (look !== null) options.paint(value, look.now);
    },
    send: options.send,
    cancel: options.cancel,
    released: () => {
      options.released?.();
    },
  });

  createEffect(
    () => ({ value: options.mirror(), target: options.target(), look: options.look() }),
    (now) => {
      look = { now: now.look };
      control.mirrorChanged();
    },
  );

  onSettled(() => {
    const stop = options.session.mirror.onRejected((rejected) => {
      control.rejected(rejected.gesture_id);
    });
    return () => {
      stop();
      control.dispose();
    };
  });

  return control;
}
