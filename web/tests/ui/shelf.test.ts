import { flush } from 'solid-js';
import { expect, it } from 'vitest';
import { Shelf } from '../../src/ui/state/shelf.ts';

it('opens one thing at a time and closes it when it is asked for again', () => {
  const shelf = new Shelf();
  shelf.toggle({ type: 'chord', step: 0 });
  shelf.toggle({ type: 'chord', step: 16 });
  flush();
  expect(shelf.place()).toEqual({ type: 'chord', step: 16 });
  shelf.toggle({ type: 'chord', step: 16 });
  flush();
  expect(shelf.place()).toBeNull();
});

it('tells places of one kind apart', () => {
  const shelf = new Shelf();
  shelf.open({ type: 'chord', step: 16 });
  flush();
  expect(shelf.isOpenOn('chord')).toBe(true);
  expect(shelf.isOpenOn('section')).toBe(false);
  expect(shelf.shows({ type: 'chord', step: 16 })).toBe(true);
  expect(shelf.shows({ type: 'chord', step: 0 })).toBe(false);
});

it('follows the section the core has selected', () => {
  const shelf = new Shelf();
  shelf.followSection(2);
  expect(shelf.isOpenOn('section')).toBe(true);
  shelf.followSection(3);
  expect(shelf.isOpenOn('section')).toBe(true);
  shelf.followSection(null);
  expect(shelf.isOpenOn('section')).toBe(false);
});

it('lets another shelf take the place of a section without being pulled back', () => {
  const shelf = new Shelf();
  shelf.followSection(2);
  shelf.open({ type: 'chord', step: 0 });
  shelf.followSection(2);
  expect(shelf.isOpenOn('chord')).toBe(true);
  shelf.followSection(null);
  expect(shelf.isOpenOn('chord')).toBe(true);
});

it('tells the offers of one place from those of another', () => {
  const shelf = new Shelf();
  shelf.open({ type: 'offers', place: { type: 'bass', track: 1 } });
  flush();
  expect(shelf.isOpenOn('offers')).toBe(true);
  expect(shelf.shows({ type: 'offers', place: { type: 'bass', track: 1 } })).toBe(true);
  expect(shelf.shows({ type: 'offers', place: { type: 'melody', track: 1 } })).toBe(false);
  expect(shelf.shows({ type: 'offers', place: { type: 'bass', track: 2 } })).toBe(false);
  shelf.toggle({ type: 'offers', place: { type: 'bass', track: 1 } });
  flush();
  expect(shelf.place()).toBeNull();
});
