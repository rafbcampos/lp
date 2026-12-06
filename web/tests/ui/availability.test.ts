import { expect, it } from 'vitest';
import type { Event as CoreEvent } from '../../src/generated/protocol.ts';
import { afterEvent } from '../../src/ui/state/availability.ts';

const songs: CoreEvent = { type: 'song_list', songs: [] };
const profile: CoreEvent = { type: 'profile', theme: 'system' };
const closed: CoreEvent = { type: 'song_closed' };
const unreadable: CoreEvent = {
  type: 'rejected',
  reason: { type: 'storage_unavailable' },
  gesture_id: null,
  turn: null,
};

it('is blocked when the songs cannot be read, until they are listed', () => {
  expect(afterEvent(null, unreadable)).toBe('storage');
  expect(afterEvent('storage', profile)).toBe('storage');
  expect(afterEvent('storage', closed)).toBe('storage');
  expect(afterEvent('storage', songs)).toBeNull();
});

it('is over as soon as this tab hears the editor', () => {
  expect(afterEvent('other_tab', profile)).toBeNull();
  expect(afterEvent('other_tab', songs)).toBeNull();
});

it('does not recover from a failed core', () => {
  expect(afterEvent('failed', songs)).toBe('failed');
});

it('stays available', () => {
  expect(afterEvent(null, profile)).toBeNull();
});
