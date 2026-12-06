import { createSignal } from 'solid-js';
import type { HelpText } from '../../generated/protocol.ts';

export interface Nested {
  readonly parentElement: Nested | null;
  readonly isConnected: boolean;
}

export type Words = () => string | null;

export function wordsOf(help: HelpText | undefined): string | null {
  return help === undefined ? null : `${help.what} ${help.listen}`;
}

export class Explanations {
  private readonly words = new WeakMap<Nested, Words>();
  private readonly hints = new WeakMap<Nested, Words>();
  private readonly touched = createSignal<Nested | null>(null);

  explain(element: Nested, words: Words, hint?: Words): void {
    this.words.set(element, words);
    if (hint !== undefined) this.hints.set(element, hint);
  }

  reach(element: Nested | null): void {
    this.touched[1](() => this.nearest(element));
  }

  leave(element: Nested | null): void {
    const left = this.nearest(element);
    this.touched[1]((now) => (now === left ? null : now));
  }

  dropGone(): void {
    this.touched[1]((now) => (now?.isConnected === false ? null : now));
  }

  clear(): void {
    this.touched[1](null);
  }

  text(): string | null {
    return this.found(this.words);
  }

  hint(): string | null {
    return this.found(this.hints);
  }

  private found(from: WeakMap<Nested, Words>): string | null {
    let at = this.touched[0]();
    while (at !== null) {
      const words = from.get(at)?.() ?? null;
      if (words !== null && words !== '') return words;
      at = at.parentElement;
    }
    return null;
  }

  private nearest(element: Nested | null): Nested | null {
    let at = element;
    while (at !== null && !this.words.has(at)) at = at.parentElement;
    return at;
  }
}
