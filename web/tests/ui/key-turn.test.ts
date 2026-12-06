import { beforeEach, expect, it } from 'vitest';
import { KeyTurn } from '../../src/ui/state/key-turn.ts';

let log: string[];
let turn: KeyTurn;

beforeEach(() => {
  log = [];
  turn = new KeyTurn({
    begin: () => log.push('begin'),
    end: () => log.push('end'),
  });
});

it('is one gesture however long a key repeats', () => {
  turn.press('ArrowUp');
  turn.press('ArrowUp');
  turn.press('ArrowUp');
  turn.release('ArrowUp');
  expect(log).toEqual(['begin', 'end']);
});

it('lasts until the last of several keys is let go', () => {
  turn.press('ArrowUp');
  turn.press('ArrowDown');
  turn.release('ArrowUp');
  expect(log).toEqual(['begin']);
  turn.release('ArrowDown');
  expect(log).toEqual(['begin', 'end']);
});

it('is a new gesture the next time', () => {
  turn.press('ArrowUp');
  turn.release('ArrowUp');
  turn.press('ArrowUp');
  expect(log).toEqual(['begin', 'end', 'begin']);
});

it('ends when the keys are lost and ignores keys it never saw', () => {
  turn.release('ArrowUp');
  turn.press('ArrowUp');
  turn.releaseAll();
  turn.releaseAll();
  expect(log).toEqual(['begin', 'end']);
});
