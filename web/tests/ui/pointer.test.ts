import { expect, it } from 'vitest';
import { capture } from '../../src/ui/pointer.ts';

function elementThatThrows(error: Error) {
  return {
    isConnected: true,
    setPointerCapture: () => {
      throw error;
    },
  };
}

it('lets a pointer that no longer exists go', () => {
  expect(() => {
    capture(elementThatThrows(new DOMException('gone', 'NotFoundError')), 1);
  }).not.toThrow();
});

it('hides no other failure', () => {
  expect(() => {
    capture(elementThatThrows(new DOMException('bad', 'InvalidStateError')), 1);
  }).toThrow('bad');
  expect(() => {
    capture(elementThatThrows(new Error('broken')), 1);
  }).toThrow('broken');
});
