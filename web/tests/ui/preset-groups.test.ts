import { describe, expect, it } from 'vitest';
import type { PresetView, Purpose, PurposeView } from '../../src/generated/protocol.ts';
import { presetGroups, shownOrder, stepFrom } from '../../src/ui/state/preset-groups.ts';

const PURPOSES: readonly PurposeView[] = [
  { purpose: 'bass', name: 'Bass' },
  { purpose: 'keys', name: 'Keys' },
  { purpose: 'pad', name: 'Pad' },
  { purpose: 'lead', name: 'Lead' },
  { purpose: 'pluck', name: 'Pluck' },
];

function preset(id: string, purpose: Purpose | null): PresetView {
  return { preset: id, name: id, module: 'lp.va', purpose, about: '' };
}

const lead = preset('va/lead', 'lead');
const deepBass = preset('va/deep-bass', 'bass');
const pad = preset('va/pad', 'pad');
const rubberBass = preset('va/rubber-bass', 'bass');
const pluck = preset('va/pluck', 'pluck');
const melodic = [lead, deepBass, pad, rubberBass, pluck];

const room = preset('reverb/room', null);
const hall = preset('reverb/hall', null);

describe('the preset menu groups presets by what they are for', () => {
  it('gives one group per purpose, in the order the catalog lists purposes, named by the catalog', () => {
    const groups = presetGroups(melodic, PURPOSES);
    expect(groups.map((group) => group.heading)).toEqual(['Bass', 'Pad', 'Lead', 'Pluck']);
    expect(groups.map((group) => group.presets.map((known) => known.preset))).toEqual([
      ['va/deep-bass', 'va/rubber-bass'],
      ['va/pad'],
      ['va/lead'],
      ['va/pluck'],
    ]);
  });

  it('shows no group for a purpose the module has no preset for', () => {
    const headings = presetGroups(melodic, PURPOSES).map((group) => group.heading);
    expect(headings).not.toContain('Keys');
  });

  it('takes its headings from the catalog, so renaming a purpose renames its group', () => {
    const renamed = PURPOSES.map((known) => (known.purpose === 'bass' ? { ...known, name: 'Low end' } : known));
    expect(presetGroups([deepBass], renamed).map((group) => group.heading)).toEqual(['Low end']);
  });

  it('leaves presets that are for nothing in particular in one group without a heading', () => {
    const groups = presetGroups([room, hall], PURPOSES);
    expect(groups).toHaveLength(1);
    expect(groups[0]?.heading).toBeNull();
    expect(groups[0]?.presets.map((known) => known.preset)).toEqual(['reverb/room', 'reverb/hall']);
  });

  it('keeps a preset whose purpose the catalog does not list among the ungrouped ones', () => {
    const groups = presetGroups([lead, deepBass], [{ purpose: 'bass', name: 'Bass' }]);
    expect(groups.map((group) => group.heading)).toEqual(['Bass', null]);
    expect(groups[1]?.presets).toEqual([lead]);
  });

  it('has no groups when the module has no presets', () => {
    expect(presetGroups([], PURPOSES)).toEqual([]);
  });
});

describe('the preset arrows step through presets in the order the menu shows them', () => {
  const order = shownOrder(presetGroups(melodic, PURPOSES));

  it('reads the groups top to bottom', () => {
    expect(order.map((known) => known.preset)).toEqual([
      'va/deep-bass',
      'va/rubber-bass',
      'va/pad',
      'va/lead',
      'va/pluck',
    ]);
  });

  it('moves to the neighbour shown next, across a group boundary', () => {
    expect(stepFrom(order, 'va/rubber-bass', 1)?.preset).toBe('va/pad');
    expect(stepFrom(order, 'va/pad', -1)?.preset).toBe('va/rubber-bass');
  });

  it('wraps around at either end', () => {
    expect(stepFrom(order, 'va/pluck', 1)?.preset).toBe('va/deep-bass');
    expect(stepFrom(order, 'va/deep-bass', -1)?.preset).toBe('va/pluck');
  });

  it('starts at the first shown preset when the sound is not one of them', () => {
    expect(stepFrom(order, null, 1)?.preset).toBe('va/deep-bass');
    expect(stepFrom(order, 'va/edited', -1)?.preset).toBe('va/deep-bass');
  });

  it('has nowhere to go without presets', () => {
    expect(stepFrom([], 'va/lead', 1)).toBeUndefined();
  });
});
