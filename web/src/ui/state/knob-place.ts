import type { Action, ParamAddress } from '../../generated/protocol.ts';
import { sameAddress } from './chain.ts';
import { type LockPlace, lockAction, sameLockPlace } from './step-locks.ts';

export interface KnobPlace {
  readonly address: ParamAddress;
  readonly lock: LockPlace | null;
}

export function samePlace(a: KnobPlace, b: KnobPlace): boolean {
  return sameAddress(a.address, b.address) && sameLockPlace(a.lock, b.lock);
}

export function knobAction(place: KnobPlace, value: number, gesture: number): Action {
  if (place.lock !== null) return lockAction(place.lock, place.address.param, value, gesture);
  return { type: 'set_param', address: place.address, value, gesture_id: gesture };
}
