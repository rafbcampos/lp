import { createEffect, createRoot, flush } from 'solid-js';
import { expect, it } from 'vitest';
import { Table } from '../../src/ui/state/table.ts';

it('keeps watching a key nobody has written yet', () => {
  const table = new Table<string, number>();
  const seen: (number | undefined)[] = [];
  const dispose = createRoot((stop) => {
    createEffect(
      () => table.get('a'),
      (value) => {
        seen.push(value);
      },
    );
    return stop;
  });
  flush();
  table.set('a', 1);
  flush();
  table.delete('a');
  flush();
  expect(seen).toEqual([undefined, 1, undefined]);
  dispose();
});

it('holds nothing for keys that nobody watches any more', () => {
  const table = new Table<number, number>();
  const dispose = createRoot((stop) => {
    for (let key = 0; key < 50; key++) {
      createEffect(
        () => table.get(key),
        () => undefined,
      );
    }
    return stop;
  });
  flush();
  expect(table.watched()).toBe(50);
  dispose();
  flush();
  expect(table.watched()).toBe(0);
});

it('holds nothing for a key that is only read once', () => {
  const table = new Table<number, number>();
  table.set(1, 5);
  expect(table.get(1)).toBe(5);
  expect(table.watched()).toBe(0);
});
