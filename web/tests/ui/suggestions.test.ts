import { flush } from 'solid-js';
import { expect, it } from 'vitest';
import type { Action, Chip } from '../../src/generated/protocol.ts';
import { Suggestions } from '../../src/ui/state/suggestions.ts';

function chip(template: string, current = false): Chip {
  return {
    name: template,
    detail: '',
    why: `why ${template}`,
    current,
    action: { type: 'apply_pattern_template', template, track: 0 },
  };
}

const first = chip('first');
const second = chip('second');

function setUp(): { sent: Action[]; suggestions: Suggestions } {
  const sent: Action[] = [];
  return {
    sent,
    suggestions: new Suggestions((action) => {
      sent.push(action);
    }),
  };
}

it('lets a chip be heard on the first tap and takes it on the second', () => {
  const { sent, suggestions } = setUp();
  suggestions.tap(first);
  flush();
  expect(suggestions.state(first)).toBe('trying');
  expect(suggestions.state(second)).toBe('idle');
  suggestions.heard(first.action);
  suggestions.tap(first);
  flush();
  expect(sent).toEqual([{ type: 'audition', action: first.action }, first.action]);
  expect(suggestions.state(first)).toBe('idle');
});

it('says what each tap did, so a take can be followed by showing what it wrote', () => {
  const { suggestions } = setUp();
  expect(suggestions.tap(first)).toBe('trying');
  expect(suggestions.tap(first)).toBe('taken');
  expect(suggestions.tap(first)).toBe('ignored');
  suggestions.heard(null);
  expect(suggestions.tap(chip('current', true))).toBe('stopped');
});

it('takes on the second tap even when the report of the trial arrives between the taps', () => {
  const { sent, suggestions } = setUp();
  expect(suggestions.tap(first)).toBe('trying');
  suggestions.heard(null);
  suggestions.heard(first.action);
  expect(suggestions.tap(first)).toBe('taken');
  expect(sent.at(-1)).toEqual(first.action);
});

it('moves from one chip to another without taking either', () => {
  const { sent, suggestions } = setUp();
  suggestions.tap(first);
  suggestions.heard(first.action);
  suggestions.tap(second);
  suggestions.heard(first.action);
  flush();
  expect(suggestions.state(second)).toBe('trying');
  expect(sent).toEqual([
    { type: 'audition', action: first.action },
    { type: 'audition', action: second.action },
  ]);
});

it('keeps a tap that is ahead of an older report of silence', () => {
  const { suggestions } = setUp();
  suggestions.tap(first);
  suggestions.heard(null);
  flush();
  expect(suggestions.state(first)).toBe('trying');
});

it('rests when the core ends the audition', () => {
  const { suggestions } = setUp();
  suggestions.tap(first);
  suggestions.heard(first.action);
  suggestions.heard(null);
  flush();
  expect(suggestions.state(first)).toBe('idle');
  expect(suggestions.stop()).toBe(false);
});

it('stops what is heard once, and says nothing when nothing is heard', () => {
  const { sent, suggestions } = setUp();
  expect(suggestions.stop()).toBe(false);
  suggestions.tap(first);
  suggestions.heard(first.action);
  expect(suggestions.stop()).toBe(true);
  expect(suggestions.stop()).toBe(false);
  expect(sent.at(-1)).toEqual({ type: 'stop_audition' });
  expect(sent).toHaveLength(2);
});

it('goes back to the user’s own version when the current chip is tapped', () => {
  const { sent, suggestions } = setUp();
  const mine = chip('mine', true);
  suggestions.tap(first);
  suggestions.tap(mine);
  flush();
  expect(sent.at(-1)).toEqual({ type: 'stop_audition' });
  expect(suggestions.state(mine)).toBe('current');
});

it('keeps a chip that cannot be heard in hand, so a second tap takes it', () => {
  const { sent, suggestions } = setUp();
  suggestions.tap(first);
  suggestions.refused({ type: 'cannot_audition' });
  flush();
  expect(suggestions.state(first)).toBe('chosen');
  suggestions.tap(first);
  expect(sent.at(-1)).toEqual(first.action);
});

it('lets go of a chip refused for any other reason', () => {
  const { suggestions } = setUp();
  suggestions.tap(first);
  suggestions.refused({ type: 'unknown_template' });
  flush();
  expect(suggestions.state(first)).toBe('idle');
});

it('lets go of a kit that could not be fetched or has no room, and keeps one that is still on its way', () => {
  const kit: Chip = {
    name: 'Acoustic',
    detail: '',
    why: 'A recorded kit',
    current: false,
    action: { type: 'use_kit', track: 0, kit: 'acoustic' },
  };
  const { suggestions } = setUp();
  suggestions.tap(kit);
  suggestions.heard(null);
  flush();
  expect(suggestions.state(kit)).toBe('trying');
  suggestions.refused({ type: 'sample_refused', problem: 'kit_unavailable' });
  flush();
  expect(suggestions.state(kit)).toBe('idle');
  suggestions.tap(kit);
  suggestions.refused({ type: 'sample_no_room', place: 'storage', sample_bytes: 9, held_bytes: 1, most_bytes: 2 });
  flush();
  expect(suggestions.state(kit)).toBe('idle');
});

it('lets go of a loop that does not fit the pattern', () => {
  const { suggestions } = setUp();
  suggestions.tap(first);
  suggestions.refused({ type: 'out_of_range' });
  flush();
  expect(suggestions.state(first)).toBe('idle');
});

it('follows an audition that was started elsewhere', () => {
  const { suggestions } = setUp();
  suggestions.heard(second.action);
  flush();
  expect(suggestions.state(second)).toBe('trying');
});

it('does not start again a chip that was just taken, until the core has answered', () => {
  const { sent, suggestions } = setUp();
  suggestions.tap(first);
  suggestions.tap(first);
  suggestions.tap(first);
  flush();
  expect(sent).toEqual([{ type: 'audition', action: first.action }, first.action]);
  suggestions.heard(first.action);
  suggestions.tap(first);
  expect(sent).toHaveLength(2);
  suggestions.heard(null);
  suggestions.tap(first);
  expect(sent.at(-1)).toEqual({ type: 'audition', action: first.action });
});

it('puts everything down when another song takes over', () => {
  const { sent, suggestions } = setUp();
  suggestions.tap(first);
  suggestions.refused({ type: 'cannot_audition' });
  suggestions.reset();
  flush();
  expect(suggestions.state(first)).toBe('idle');
  expect(suggestions.why()).toBeNull();
  expect(sent).toHaveLength(1);
});

it('keeps the reason of a chip tried, put down and tried again before the core answers', () => {
  const { suggestions } = setUp();
  suggestions.tap(first);
  suggestions.stop();
  suggestions.tap(first);
  suggestions.heard(first.action);
  suggestions.heard(null);
  suggestions.heard(first.action);
  flush();
  expect(suggestions.state(first)).toBe('trying');
  expect(suggestions.why()).toBe('why first');
});

it('holds on to a chip while something unrelated is refused', () => {
  const { suggestions } = setUp();
  suggestions.tap(first);
  suggestions.refused({ type: 'nothing_to_undo' });
  suggestions.refused({ type: 'storage_failed' });
  flush();
  expect(suggestions.state(first)).toBe('trying');
});

it('remembers what was taken until something else is tried, the take is refused or the menu closes', () => {
  const { suggestions } = setUp();
  suggestions.tap(first);
  suggestions.tap(first);
  flush();
  expect(suggestions.wasTaken(first)).toBe(true);
  expect(suggestions.takenName()).toBe('first');
  expect(suggestions.wasTaken(second)).toBe(false);
  suggestions.refused({ type: 'nothing_to_undo' });
  flush();
  expect(suggestions.wasTaken(first)).toBe(true);

  suggestions.tap(second);
  flush();
  expect(suggestions.wasTaken(first)).toBe(false);
  expect(suggestions.takenName()).toBeNull();

  suggestions.tap(second);
  flush();
  suggestions.refused({ type: 'unknown_template' });
  flush();
  expect(suggestions.wasTaken(second)).toBe(false);

  suggestions.tap(first);
  suggestions.tap(first);
  suggestions.reset();
  flush();
  expect(suggestions.takenName()).toBeNull();
});
