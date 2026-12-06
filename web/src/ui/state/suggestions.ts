import { createSignal } from 'solid-js';
import type { Action, Chip, Reason } from '../../generated/protocol.ts';

export type ChipState = 'idle' | 'current' | 'trying' | 'chosen';

export type TapResult = 'trying' | 'taken' | 'stopped' | 'ignored';

interface InHand {
  readonly print: string;
  readonly why: string | null;
  readonly silent: boolean;
}

interface Kept {
  readonly print: string;
  readonly name: string;
}

function printOf(action: Action): string {
  return JSON.stringify(action);
}

const REFUSES_A_SUGGESTION: ReadonlySet<Reason['type']> = new Set<Reason['type']>([
  'unknown_track',
  'unknown_pattern',
  'unknown_instrument',
  'unknown_preset',
  'unknown_template',
  'unknown_chord',
  'wrong_track_kind',
  'out_of_range',
  'limit_reached',
  'invalid_document',
  'unknown_offer',
  'unknown_kit',
  'sample_refused',
  'sample_no_room',
]);

export class Suggestions {
  private readonly shown = createSignal<InHand | null>(null);
  private readonly kept = createSignal<Kept | null>(null);
  private readonly dispatch: (action: Action) => void;
  private now: InHand | null = null;
  private last: InHand | null = null;
  private taken: string | null = null;
  private confirmed = false;

  constructor(dispatch: (action: Action) => void) {
    this.dispatch = dispatch;
  }

  state(chip: Chip): ChipState {
    const held = this.shown[0]();
    if (held !== null && held.print === printOf(chip.action)) {
      return held.silent ? 'chosen' : 'trying';
    }
    return chip.current ? 'current' : 'idle';
  }

  wasTaken(chip: Chip): boolean {
    return this.kept[0]()?.print === printOf(chip.action);
  }

  takenName(): string | null {
    return this.kept[0]()?.name ?? null;
  }

  why(): string | null {
    return this.shown[0]()?.why ?? null;
  }

  tap(chip: Chip): TapResult {
    const print = printOf(chip.action);
    if (this.taken === print) return 'ignored';
    if (this.now?.print === print) {
      this.hold(null);
      this.taken = print;
      this.kept[1]({ print, name: chip.name });
      this.dispatch(chip.action);
      return 'taken';
    }
    if (chip.current) {
      this.stop();
      return 'stopped';
    }
    this.hold({ print, why: chip.why, silent: false });
    this.dispatch({ type: 'audition', action: chip.action });
    return 'trying';
  }

  stop(): boolean {
    if (this.now === null) return false;
    this.hold(null);
    this.dispatch({ type: 'stop_audition' });
    return true;
  }

  close(): boolean {
    this.kept[1](null);
    return this.stop();
  }

  reset(): void {
    this.hold(null);
    this.kept[1](null);
    this.last = null;
    this.taken = null;
  }

  answered(): void {
    this.taken = null;
  }

  heard(audition: Action | null): void {
    const print = audition === null ? null : printOf(audition);
    if (print === null) this.taken = null;
    if (this.now === null) {
      if (print === null || print === this.taken) return;
      const known = this.last?.print === print ? this.last : null;
      this.hold({ print, why: known?.why ?? null, silent: false });
      this.confirmed = true;
      return;
    }
    if (print === this.now.print) this.confirmed = true;
    else if (print === null && this.confirmed) this.hold(null);
  }

  refused(reason: Reason): void {
    this.taken = null;
    if (REFUSES_A_SUGGESTION.has(reason.type)) this.kept[1](null);
    if (this.now === null || this.confirmed) return;
    if (reason.type === 'cannot_audition') this.hold({ ...this.now, silent: true });
    else if (REFUSES_A_SUGGESTION.has(reason.type)) this.hold(null);
  }

  private hold(next: InHand | null): void {
    this.now = next;
    if (next !== null) {
      this.last = next;
      this.kept[1](null);
    }
    this.confirmed = false;
    this.shown[1](next);
  }
}
