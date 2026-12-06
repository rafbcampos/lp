import { createSignal, flush } from 'solid-js';
import { expect, it } from 'vitest';
import { Explanations } from '../../src/ui/state/explanations.ts';

interface Place {
  readonly parentElement: Place | null;
  readonly isConnected: boolean;
}

const room: Place = { parentElement: null, isConnected: true };
const knob: Place = { parentElement: room, isConnected: true };
const needle: Place = { parentElement: knob, isConnected: true };

it('says what the touched control, or the control around it, has to say', () => {
  const rail = new Explanations();
  rail.explain(knob, () => 'Opens the filter');
  rail.reach(needle);
  flush();
  expect(rail.text()).toBe('Opens the filter');
  rail.reach(room);
  flush();
  expect(rail.text()).toBeNull();
});

it('follows a text that changes while it is shown', () => {
  const rail = new Explanations();
  const [text, setText] = createSignal('Am');
  rail.explain(knob, text);
  rail.reach(knob);
  setText('Dm');
  flush();
  expect(rail.text()).toBe('Dm');
});

it('looks further out when the nearest control has nothing to say now', () => {
  const rail = new Explanations();
  rail.explain(needle, () => null);
  rail.explain(knob, () => 'The knob');
  rail.reach(needle);
  flush();
  expect(rail.text()).toBe('The knob');
});

it('forgets only the control that was left', () => {
  const rail = new Explanations();
  rail.explain(knob, () => 'The knob');
  rail.explain(room, () => 'The room');
  rail.reach(knob);
  rail.leave(room);
  flush();
  expect(rail.text()).toBe('The knob');
  rail.leave(knob);
  flush();
  expect(rail.text()).toBeNull();
});

it('stops speaking for a control that is no longer there', () => {
  const rail = new Explanations();
  const tile = { parentElement: null, isConnected: true };
  rail.explain(tile, () => 'Am7');
  rail.reach(tile);
  rail.dropGone();
  flush();
  expect(rail.text()).toBe('Am7');
  tile.isConnected = false;
  rail.dropGone();
  flush();
  expect(rail.text()).toBeNull();
});

it('carries how to turn the touched control beside what it does, even when it says nothing else', () => {
  const rail = new Explanations();
  rail.explain(knob, () => 'Opens the filter', () => 'Drag or scroll');
  rail.explain(room, () => null, () => 'Tap in time');
  rail.reach(needle);
  flush();
  expect(rail.text()).toBe('Opens the filter');
  expect(rail.hint()).toBe('Drag or scroll');
  rail.reach(room);
  flush();
  expect(rail.text()).toBeNull();
  expect(rail.hint()).toBe('Tap in time');
});
