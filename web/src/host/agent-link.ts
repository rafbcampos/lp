import type { Action } from '../generated/protocol.ts';
import { parseBridgeMessage } from '../generated/validators.js';
import { type ToCore, encodeAction } from './links.ts';

export type LinkState = 'off' | 'connecting' | 'connected' | 'failed';
export type AgentRequest = Extract<ToCore, { kind: 'agent_act' | 'agent_state' }>;

export interface SocketEvents {
  opened(): void;
  heard(text: string): void;
  closed(): void;
}

export interface LinkSocket {
  send(text: string): void;
  close(): void;
}

export interface LinkParts {
  readonly offered: boolean;
  readonly open: (url: string, events: SocketEvents) => LinkSocket;
  readonly post: (request: AgentRequest) => void;
  readonly gone: () => void;
  readonly changed: (state: LinkState) => void;
  readonly turned: () => void;
}

const THIS_MACHINE = new Set(['localhost', '127.0.0.1', '[::1]']);
const CODE = /^(\d{4,5})-([A-HJ-NP-Z2-9]{8})$/;
const LOWEST_PORT = 1024;
const HIGHEST_PORT = 65_535;
const UNREADABLE = '{"type":"unreadable"}';

export function offeredAt(hostname: string): boolean {
  return THIS_MACHINE.has(hostname);
}

function bridgeAddress(code: string): string | null {
  const [, digits, secret] = CODE.exec(code.trim().toUpperCase()) ?? [];
  if (digits === undefined || secret === undefined) return null;
  const port = Number(digits);
  if (port < LOWEST_PORT || port > HIGHEST_PORT) return null;
  return `ws://127.0.0.1:${port}/?code=${secret}`;
}

export class AgentLink {
  private readonly parts: LinkParts;
  private readonly turns = new Map<number, number>();
  private socket: LinkSocket | null = null;
  private state: LinkState = 'off';
  private forbidden = false;
  private turn = 0;

  constructor(parts: LinkParts) {
    this.parts = parts;
  }

  connect(code: string): boolean {
    if (!this.parts.offered || this.forbidden || this.socket !== null) return false;
    const address = bridgeAddress(code);
    if (address === null) {
      this.become('failed');
      return false;
    }
    this.become('connecting');
    this.socket = this.parts.open(address, {
      opened: () => {
        this.become('connected');
      },
      heard: (text) => {
        this.hear(text);
      },
      closed: () => {
        this.end();
      },
    });
    return true;
  }

  disconnect(): void {
    this.socket?.close();
  }

  forbid(): void {
    this.forbidden = true;
    this.disconnect();
  }

  acted(call: number, events: readonly string[]): void {
    const turn = this.turns.get(call);
    if (turn === undefined) return;
    this.turns.delete(call);
    this.socket?.send(`{"type":"acted","call":${call},"turn":${turn},"events":[${events.join(',')}]}`);
  }

  stated(call: number, events: readonly string[]): void {
    this.socket?.send(`{"type":"state","call":${call},"events":[${events.join(',')}]}`);
  }

  news(events: readonly string[]): void {
    this.socket?.send(`{"type":"news","events":[${events.join(',')}]}`);
  }

  private hear(text: string): void {
    const message = parseBridgeMessage(text);
    if (message === null) {
      this.socket?.send(UNREADABLE);
      return;
    }
    if (message.type === 'read_state') {
      this.parts.post({ kind: 'agent_state', call: message.call });
      return;
    }
    this.turn += 1;
    const turn = this.turn;
    this.turns.set(message.call, turn);
    const byAgent = (action: Action): string => encodeAction({ type: 'by_agent', turn, action });
    this.parts.post({ kind: 'agent_act', call: message.call, actions: message.actions.map(byAgent) });
    this.parts.turned();
  }

  private end(): void {
    const wasConnected = this.state === 'connected';
    this.socket = null;
    this.turns.clear();
    this.become(wasConnected ? 'off' : 'failed');
    if (wasConnected) this.parts.gone();
  }

  private become(state: LinkState): void {
    this.state = state;
    this.parts.changed(state);
  }
}
