import { createSignal, flush } from 'solid-js';
import type {
  ChainAddress,
  FxView,
  ParamAddress,
  ParamValue,
} from '../../generated/protocol.ts';
import type { Mirror } from './mirror.ts';

export type ChainPlace =
  | { readonly type: 'slot'; readonly chain: ChainAddress; readonly slot: number }
  | { readonly type: 'eq'; readonly chain: ChainAddress };

export function sameChain(a: ChainAddress, b: ChainAddress): boolean {
  if (a.type === 'track') {
    return b.type === 'track' && a.track === b.track;
  }
  if (a.type === 'bus') {
    return b.type === 'bus' && a.bus === b.bus;
  }
  return b.type === 'master';
}

export function chainId(chain: ChainAddress): string {
  if (chain.type === 'track') {
    return 'track';
  }
  if (chain.type === 'bus') {
    return `bus-${chain.bus}`;
  }
  return 'master';
}

export function busName(bus: number): string {
  return `Bus ${String.fromCharCode('A'.charCodeAt(0) + bus)}`;
}

export function chainName(mirror: Mirror, chain: ChainAddress): string {
  if (chain.type === 'track') {
    return mirror.track(chain.track)?.name ?? '';
  }
  if (chain.type === 'bus') {
    return busName(chain.bus);
  }
  return 'Master';
}

export function insertAddress(chain: ChainAddress, slot: number, param: number): ParamAddress {
  if (chain.type === 'track') {
    return { type: 'track_insert', track: chain.track, slot, param };
  }
  if (chain.type === 'bus') {
    return { type: 'bus_insert', bus: chain.bus, slot, param };
  }
  return { type: 'master_insert', slot, param };
}

export function eqAddress(chain: ChainAddress, param: number): ParamAddress {
  if (chain.type === 'track') {
    return { type: 'track_eq', track: chain.track, param };
  }
  if (chain.type === 'bus') {
    return { type: 'bus_eq', bus: chain.bus, param };
  }
  return { type: 'master_eq', param };
}

function partsOf(address: ParamAddress): readonly (string | number)[] {
  return Object.entries(address)
    .toSorted(([a], [b]) => a.localeCompare(b))
    .map(([, value]) => value);
}

export function sameAddress(a: ParamAddress, b: ParamAddress): boolean {
  const others = partsOf(b);
  const parts = partsOf(a);
  return parts.length === others.length && parts.every((part, index) => part === others[index]);
}

interface Chain {
  readonly inserts: readonly FxView[];
  readonly eq: readonly ParamValue[];
}

const NO_CHAIN: Chain = { inserts: [], eq: [] };

function chainOf(mirror: Mirror, chain: ChainAddress): Chain | null {
  if (chain.type === 'track') {
    const track = mirror.track(chain.track);
    return track === undefined || track.kind.type === 'empty' ? null : track;
  }
  if (chain.type === 'bus') {
    return mirror.bus(chain.bus) ?? null;
  }
  return mirror.master();
}

export function insertsOf(mirror: Mirror, chain: ChainAddress): readonly FxView[] {
  return (chainOf(mirror, chain) ?? NO_CHAIN).inserts;
}

export function eqOf(mirror: Mirror, chain: ChainAddress): readonly ParamValue[] {
  return (chainOf(mirror, chain) ?? NO_CHAIN).eq;
}

export class EffectsPlace {
  private readonly mirror: Mirror;
  private readonly state = createSignal<ChainPlace | null>(null);
  private last: ChainPlace | null = null;

  constructor(mirror: Mirror) {
    this.mirror = mirror;
  }

  current(): ChainPlace | null {
    const place = this.state[0]();
    return place !== null && this.exists(place) ? place : null;
  }

  open(place: ChainPlace): void {
    this.last = place;
    this.state[1](place);
  }

  lastOpened(): string | null {
    if (this.last === null) return null;
    return `${chainId(this.last.chain)}-${this.last.type === 'eq' ? 'eq' : this.last.slot}`;
  }

  close(): boolean {
    const wasOpen = this.current() !== null;
    this.state[1](null);
    return wasOpen;
  }

  settle(): void {
    flush();
    if (this.current() === null) this.state[1](null);
  }

  private exists(place: ChainPlace): boolean {
    if (place.type === 'eq') return chainOf(this.mirror, place.chain) !== null;
    return insertsOf(this.mirror, place.chain)[place.slot] !== undefined;
  }
}
