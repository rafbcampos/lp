import { Table } from './table.ts';

export interface StepKey {
  readonly track: number;
  readonly row: number;
  readonly step: number;
  readonly pitch?: number;
}

export type Agreement = 'same' | 'near' | 'apart';

interface Ahead<Value> {
  readonly key: StepKey;
  readonly value: Value;
  readonly gesture: number;
  readonly released: boolean;
}

const EXPIRE_MS = 1_000;

function nameOf(key: StepKey): string {
  return `${key.track}/${key.row}/${key.step}/${key.pitch ?? ''}`;
}

export class StepsAhead<Value> {
  private readonly table = new Table<string, Ahead<Value>>();
  private readonly expiries = new Map<string, ReturnType<typeof setTimeout>>();
  private readonly settled: (key: StepKey) => Value;
  private readonly compare: (ahead: Value, settled: Value) => Agreement;

  constructor(
    settled: (key: StepKey) => Value,
    compare: (ahead: Value, settled: Value) => Agreement,
  ) {
    this.settled = settled;
    this.compare = compare;
  }

  get(key: StepKey): Value | undefined {
    return this.table.get(nameOf(key))?.value;
  }

  peek(key: StepKey): Value | undefined {
    return this.table.peek(nameOf(key))?.value;
  }

  set(key: StepKey, value: Value, gesture: number): void {
    const name = nameOf(key);
    this.forgetExpiry(name);
    this.table.set(name, { key, value, gesture, released: false });
  }

  release(gesture: number): void {
    for (const name of this.table.keys()) {
      const ahead = this.table.peek(name);
      if (ahead?.gesture !== gesture) continue;
      this.table.set(name, { ...ahead, released: true });
      this.forgetExpiry(name);
      this.expiries.set(
        name,
        setTimeout(() => {
          this.drop(name);
        }, EXPIRE_MS),
      );
    }
    this.agree();
  }

  agree(): void {
    for (const name of this.table.keys()) {
      const ahead = this.table.peek(name);
      if (ahead === undefined) continue;
      const agreement = this.compare(ahead.value, this.settled(ahead.key));
      if (agreement === 'same' || (agreement === 'near' && ahead.released)) this.drop(name);
    }
  }

  reject(gesture: number): void {
    for (const name of this.table.keys()) {
      if (this.table.peek(name)?.gesture === gesture) this.drop(name);
    }
  }

  clear(): void {
    for (const name of this.table.keys()) this.drop(name);
  }

  private forgetExpiry(name: string): void {
    clearTimeout(this.expiries.get(name));
    this.expiries.delete(name);
  }

  private drop(name: string): void {
    this.forgetExpiry(name);
    this.table.delete(name);
  }
}
