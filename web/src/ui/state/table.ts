import { type Accessor, createSignal, getObserver } from 'solid-js';

interface Slot<Value> {
  readonly read: Accessor<Value | undefined>;
  readonly write: (value: Value | undefined) => void;
}

function slot<Value>(initial: Value | undefined, unobserved: () => void): Slot<Value> {
  const [read, set] = createSignal<{ readonly value: Value | undefined }>(
    { value: initial },
    { equals: (a, b) => a.value === b.value, unobserved },
  );
  return {
    read: () => read().value,
    write: (value) => {
      set({ value });
    },
  };
}

export class Table<Key, Value> {
  private readonly values = new Map<Key, Value>();
  private readonly slots = new Map<Key, Slot<Value>>();

  get(key: Key): Value | undefined {
    if (getObserver() === null) return this.values.get(key);
    const known = this.slots.get(key);
    if (known !== undefined) return known.read();
    const added = slot(this.values.get(key), () => {
      if (this.slots.get(key) === added) this.slots.delete(key);
    });
    this.slots.set(key, added);
    return added.read();
  }

  watched(): number {
    return this.slots.size;
  }

  peek(key: Key): Value | undefined {
    return this.values.get(key);
  }

  set(key: Key, value: Value): void {
    this.values.set(key, value);
    this.slots.get(key)?.write(value);
  }

  delete(key: Key): void {
    this.values.delete(key);
    this.slots.get(key)?.write(undefined);
  }

  clear(): void {
    for (const key of this.keys()) this.delete(key);
  }

  keys(): Key[] {
    return [...this.values.keys()];
  }
}
