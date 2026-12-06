import { expect, it } from 'vitest';
import { Pulse } from '../../src/ui/illustration/pulse.ts';

it('pushes on a hit and comes to rest', () => {
  const pulse = new Pulse();
  expect(pulse.force()).toBe(0);
  pulse.hear(0.4, 16);
  expect(pulse.force()).toBe(1);
  pulse.hear(0.3, 160);
  expect(pulse.force()).toBeGreaterThan(0);
  expect(pulse.force()).toBeLessThan(1);
  pulse.hear(0.1, 400);
  expect(pulse.force()).toBe(0);
});

it('counts one hit while its level is still rising', () => {
  const pulse = new Pulse();
  pulse.hear(0.2, 16);
  pulse.hear(0.3, 16);
  pulse.hear(0.4, 16);
  expect(pulse.hits).toBe(1);
  pulse.hear(0.1, 200);
  pulse.hear(0.4, 16);
  expect(pulse.hits).toBe(2);
});

it('rests at silence', () => {
  const pulse = new Pulse();
  for (let frame = 0; frame < 60; frame++) pulse.hear(0, 16);
  expect(pulse.force()).toBe(0);
  expect(pulse.hits).toBe(0);
});
