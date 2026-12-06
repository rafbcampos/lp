import { expect, it } from 'vitest';
import { FrameThrottle } from '../../src/ui/state/throttle.ts';

function setup() {
  const sent: number[] = [];
  const frames: (() => void)[] = [];
  const throttle = new FrameThrottle<number>(
    (value) => sent.push(value),
    (frame) => frames.push(frame),
  );
  const frame = (): void => {
    const due = frames.splice(0);
    for (const run of due) run();
  };
  return { sent, throttle, frame };
}

it('sends the first value at once and then one per frame, always the latest', () => {
  const { sent, throttle, frame } = setup();
  throttle.push(1);
  throttle.push(2);
  throttle.push(3);
  expect(sent).toEqual([1]);
  frame();
  expect(sent).toEqual([1, 3]);
  frame();
  throttle.push(4);
  expect(sent).toEqual([1, 3, 4]);
});

it('loses nothing when the gesture ends inside a frame', () => {
  const { sent, throttle, frame } = setup();
  throttle.push(1);
  throttle.push(2);
  throttle.finish();
  expect(sent).toEqual([1, 2]);
  frame();
  expect(sent).toEqual([1, 2]);
});

it('forgets a waiting value when it is cancelled', () => {
  const { sent, throttle, frame } = setup();
  throttle.push(1);
  throttle.push(2);
  throttle.cancel();
  frame();
  throttle.finish();
  expect(sent).toEqual([1]);
});
