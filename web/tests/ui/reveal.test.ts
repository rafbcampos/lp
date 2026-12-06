import { flush } from 'solid-js';
import { expect, it } from 'vitest';
import type { OfferView, OfferWrites } from '../../src/generated/protocol.ts';
import { PitchReveal, lineTop } from '../../src/ui/state/reveal.ts';

function offer(writes: OfferWrites): OfferView {
  return {
    offer: 1,
    technique: 'Walking bass',
    plain: '',
    spice: 'warm',
    reason: '',
    summary: '',
    writes,
    action: { type: 'take_offer', place: { type: 'bass', track: 2 }, offer: 1 },
  };
}

const note = (step: number, pitch: number) => ({ step, pitch, velocity: 100, gate_ticks: 240 });

it('a taken line is shown from its highest note, and only a line is', () => {
  expect(lineTop(offer({ type: 'notes', track: 2, notes: [note(0, 36), note(4, 43), note(8, 40)] }))).toEqual({
    track: 2,
    top: 43,
  });
  expect(lineTop(offer({ type: 'notes', track: 2, notes: [] }))).toBeNull();
  expect(lineTop(offer({ type: 'key', key: { tonic: 'd', scale: 'dorian' }, name: 'D dorian' }))).toBeNull();
  expect(lineTop(offer({ type: 'chords', chords: [], bars: 1 }))).toBeNull();
});

it('asks the pitch editor of that track, and asks again for every take', () => {
  const reveal = new PitchReveal();
  expect(reveal.wanted(2)).toBeNull();
  reveal.show({ track: 2, top: 43 });
  flush();
  const once = reveal.wanted(2);
  expect(once?.top).toBe(43);
  expect(reveal.wanted(1)).toBeNull();
  reveal.show({ track: 2, top: 43 });
  flush();
  expect(reveal.wanted(2)).not.toBe(once);
  expect(reveal.wanted(2)?.top).toBe(43);
});
