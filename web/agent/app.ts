import type { Action, AppMessage, BridgeMessage, Event as CoreEvent } from '../src/generated/protocol.ts';
import { parseAppMessage } from '../src/generated/validators.js';

export interface Acted {
  readonly turn: number;
  readonly events: readonly CoreEvent[];
}

interface Waiting<Answer> {
  readonly answer: (answer: Answer) => void;
  readonly fail: (problem: Error) => void;
  readonly timer: ReturnType<typeof setTimeout>;
}

export class AppGone extends Error {}
export class AppSilent extends Error {}

export class App {
  private readonly send: (text: string) => void;
  private readonly patienceMs: number;
  private readonly turns = new Map<number, Waiting<Acted>>();
  private readonly states = new Map<number, Waiting<readonly CoreEvent[]>>();
  private news: CoreEvent[] = [];
  private calls = 0;

  constructor(send: (text: string) => void, patienceMs: number) {
    this.send = send;
    this.patienceMs = patienceMs;
  }

  act(actions: readonly Action[]): Promise<Acted> {
    return this.ask(this.turns, (call) => ({ type: 'act', call, actions: [...actions] }));
  }

  readState(): Promise<readonly CoreEvent[]> {
    return this.ask(this.states, (call) => ({ type: 'read_state', call }));
  }

  takeNews(): readonly CoreEvent[] {
    const news = this.news;
    this.news = [];
    return news;
  }

  hear(text: string): void {
    const message = parseAppMessage(text);
    if (message !== null) this.receive(message);
  }

  left(): void {
    for (const waiting of [...this.turns.values(), ...this.states.values()]) {
      clearTimeout(waiting.timer);
      waiting.fail(new AppGone());
    }
    this.turns.clear();
    this.states.clear();
  }

  private receive(message: AppMessage): void {
    switch (message.type) {
      case 'acted':
        this.settle(this.turns, message.call, { turn: message.turn, events: message.events });
        return;
      case 'state':
        this.settle(this.states, message.call, message.events);
        return;
      case 'news':
        this.news.push(...message.events);
        return;
      case 'unreadable':
    }
  }

  private ask<Answer>(
    waiting: Map<number, Waiting<Answer>>,
    message: (call: number) => BridgeMessage,
  ): Promise<Answer> {
    this.calls += 1;
    const call = this.calls;
    return new Promise((answer, fail) => {
      const timer = setTimeout(() => {
        waiting.delete(call);
        fail(new AppSilent());
      }, this.patienceMs);
      waiting.set(call, { answer, fail, timer });
      this.send(JSON.stringify(message(call)));
    });
  }

  private settle<Answer>(waiting: Map<number, Waiting<Answer>>, call: number, answer: Answer): void {
    const found = waiting.get(call);
    if (found === undefined) return;
    waiting.delete(call);
    clearTimeout(found.timer);
    found.answer(answer);
  }
}
