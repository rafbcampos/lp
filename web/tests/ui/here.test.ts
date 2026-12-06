import { expect, it } from 'vitest';
import { type Whereabouts, placeOf } from '../../src/ui/state/here.ts';

const grid: Whereabouts = { screen: 'sequencer', view: 'track', shelf: null, track: 'kit', sampler: false };

it('names the editor of the track in focus, and the overview when no track is open', () => {
  expect(placeOf(grid)).toBe('kit_editor');
  expect(placeOf({ ...grid, track: 'melodic' })).toBe('pitch_editor');
  expect(placeOf({ ...grid, track: 'chords' })).toBe('chords_track');
  expect(placeOf({ ...grid, view: 'overview' })).toBe('overview');
  expect(placeOf({ ...grid, track: null })).toBe('overview');
});

it('names an open shelf rather than the grid it stands in for', () => {
  expect(placeOf({ ...grid, shelf: 'chord' })).toBe('chord_board');
  expect(placeOf({ ...grid, shelf: 'offers' })).toBe('ideas');
  expect(placeOf({ ...grid, view: 'overview', shelf: 'section' })).toBe('section');
});

it('names the sound screens whatever the grid was showing, and the sampler apart from the other engines', () => {
  expect(placeOf({ ...grid, screen: 'synth', shelf: 'chord' })).toBe('synth');
  expect(placeOf({ ...grid, screen: 'synth', sampler: true })).toBe('sampler');
  expect(placeOf({ ...grid, screen: 'effects', sampler: true })).toBe('effects');
});
