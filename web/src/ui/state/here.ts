import type { HereWords } from '../../generated/protocol.ts';

export type Place = keyof HereWords;

export interface Whereabouts {
  readonly screen: 'sequencer' | 'synth' | 'effects';
  readonly view: 'overview' | 'track';
  readonly shelf: 'chord' | 'section' | 'offers' | null;
  readonly track: 'kit' | 'melodic' | 'chords' | 'empty' | null;
  readonly sampler: boolean;
}

const EDITORS: Readonly<Record<'kit' | 'melodic' | 'chords', Place>> = {
  kit: 'kit_editor',
  melodic: 'pitch_editor',
  chords: 'chords_track',
};
const SHELVES: Readonly<Record<'chord' | 'section' | 'offers', Place>> = {
  chord: 'chord_board',
  section: 'section',
  offers: 'ideas',
};

export function placeOf(where: Whereabouts): Place {
  if (where.screen === 'effects') return 'effects';
  if (where.screen === 'synth') return where.sampler ? 'sampler' : 'synth';
  if (where.shelf !== null) return SHELVES[where.shelf];
  if (where.view === 'overview' || where.track === null || where.track === 'empty') return 'overview';
  return EDITORS[where.track];
}
