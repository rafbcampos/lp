import { expect, it } from 'vitest';
import { LiveParams } from '../../src/ui/state/live-params.ts';

it('shows the held value over the mirror until the gesture ends', () => {
  const params = new LiveParams();
  params.mirror([{ param: 4, value: 0.25 }]);
  params.hold(4, 0.5);
  params.mirror([{ param: 4, value: 0.75 }]);
  expect(params.values[4]).toBe(0.5);
  params.release(4);
  expect(params.values[4]).toBe(0.75);
});
