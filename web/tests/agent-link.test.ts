import { describe, expect, it } from 'vitest';

import type { Action, AppMessage } from '../src/generated/protocol.ts';
import { parseAction, parseAppMessage } from '../src/generated/validators.js';
import {
  AgentLink,
  type AgentRequest,
  type LinkSocket,
  type LinkState,
  type SocketEvents,
  offeredAt,
} from '../src/host/agent-link.ts';

const CODE = '40123-ABCD2345';
const KICK: Action = { type: 'put_step', track: 0, row: 0, step: 3 };
const CLOSED = '{"type":"song_closed"}';

class FakeSocket implements LinkSocket {
  readonly url: string;
  readonly events: SocketEvents;
  readonly sent: string[] = [];
  closes = 0;

  constructor(url: string, events: SocketEvents) {
    this.url = url;
    this.events = events;
  }

  send(text: string): void {
    this.sent.push(text);
  }

  close(): void {
    this.closes += 1;
    this.events.closed();
  }

  answers(): (AppMessage | null)[] {
    return this.sent.map(parseAppMessage);
  }
}

function rig(offered = true) {
  const sockets: FakeSocket[] = [];
  const posted: AgentRequest[] = [];
  const states: LinkState[] = [];
  const seen = { gone: 0, turns: 0 };
  const link = new AgentLink({
    offered,
    open: (url, events) => {
      const socket = new FakeSocket(url, events);
      sockets.push(socket);
      return socket;
    },
    post: (request) => {
      posted.push(request);
    },
    gone: () => {
      seen.gone += 1;
    },
    changed: (state) => {
      states.push(state);
    },
    turned: () => {
      seen.turns += 1;
    },
  });
  return { link, sockets, posted, states, seen };
}

function paired() {
  const all = rig();
  all.link.connect(CODE);
  const socket = all.sockets[0];
  if (socket === undefined) throw new Error('the link opened no socket');
  socket.events.opened();
  return { ...all, socket };
}

function act(call: number, actions: readonly Action[]): string {
  return JSON.stringify({ type: 'act', call, actions });
}

function wrapped(request: AgentRequest | undefined): Action[] {
  if (request?.kind !== 'agent_act') return [];
  return request.actions.map((json) => {
    const action = parseAction(json);
    if (action === null) throw new Error(`the link posted something that is no action: ${json}`);
    return action;
  });
}

describe('pairing', () => {
  it('connects only to this machine, with the code the person typed', () => {
    const { link, sockets, states } = rig();
    expect(link.connect(` ${CODE.toLowerCase()} `)).toBe(true);
    expect(sockets.map((socket) => socket.url)).toEqual(['ws://127.0.0.1:40123/?code=ABCD2345']);
    sockets[0]?.events.opened();
    expect(states).toEqual(['connecting', 'connected']);
  });

  it('opens nothing for a code that names no port of this machine', () => {
    const codes = ['', 'ABCD2345', '80-ABCD2345', '70000-ABCD2345', '40123-', '40123-abc', 'evil.example:80-ABCD2345', '40123-ABCD2345@evil.example'];
    const outcomes = codes.map((code) => {
      const { link, sockets, states } = rig();
      return { code, connected: link.connect(code), sockets: sockets.length, states };
    });
    const refused = codes.map((code) => ({ code, connected: false, sockets: 0, states: ['failed'] }));
    expect(outcomes).toEqual(refused);
  });

  it('holds one agent at a time', () => {
    const { link, sockets } = paired();
    expect(link.connect('40124-ABCD2345')).toBe(false);
    expect(sockets).toHaveLength(1);
  });

  it('fails when the bridge does not take the code', () => {
    const { link, sockets, states, seen } = rig();
    link.connect(CODE);
    sockets[0]?.events.closed();
    expect(states).toEqual(['connecting', 'failed']);
    expect(seen.gone).toBe(0);
    expect(link.connect(CODE)).toBe(true);
  });

  it('is offered only where the app is served from this machine', () => {
    expect(['localhost', '127.0.0.1', '[::1]'].map(offeredAt)).toEqual([true, true, true]);
    expect(['learn-and-play.example', 'localhost.example', '192.168.1.5'].map(offeredAt)).toEqual([false, false, false]);
    const { link, sockets, states } = rig(false);
    expect(link.connect(CODE)).toBe(false);
    expect(sockets).toEqual([]);
    expect(states).toEqual([]);
  });

  it('is refused in a tab that does not own the editor, and ends if the tab loses it', () => {
    const fresh = rig();
    fresh.link.forbid();
    expect(fresh.link.connect(CODE)).toBe(false);
    expect(fresh.sockets).toEqual([]);

    const { link, socket, states, seen } = paired();
    link.forbid();
    expect(socket.closes).toBe(1);
    expect(states).toEqual(['connecting', 'connected', 'off']);
    expect(seen.gone).toBe(1);
  });
});

describe('a turn', () => {
  it('reaches the editor with every action marked as the agent’s, under its own number', () => {
    const { socket, posted, seen } = paired();
    socket.events.heard(act(5, [KICK, { type: 'play' }]));
    socket.events.heard(act(6, [KICK]));
    expect(posted.map((request) => [request.kind, request.call])).toEqual([['agent_act', 5], ['agent_act', 6]]);
    expect(wrapped(posted[0])).toEqual([
      { type: 'by_agent', turn: 1, action: KICK },
      { type: 'by_agent', turn: 1, action: { type: 'play' } },
    ]);
    expect(wrapped(posted[1])).toEqual([{ type: 'by_agent', turn: 2, action: KICK }]);
    expect(seen.turns).toBe(2);
  });

  it('is answered with its events and its number', () => {
    const { link, socket } = paired();
    socket.events.heard(act(5, [KICK]));
    link.acted(5, [CLOSED, CLOSED]);
    expect(socket.answers()).toEqual([
      { type: 'acted', call: 5, turn: 1, events: [{ type: 'song_closed' }, { type: 'song_closed' }] },
    ]);
  });

  it('can reach the editor as nothing but marked actions and requests for the state', () => {
    const { socket, posted } = paired();
    const marked: Action = { type: 'by_agent', turn: 9, action: { type: 'delete_song', song: 1 } };
    const heard = [
      act(1, [KICK]),
      act(2, [marked]),
      '{"type":"read_state","call":3}',
      '{"type":"delete_song","song":1}',
      '{"type":"act","call":4,"actions":[{"type":"put_step","track":"x"}]}',
      '{"type":"act","call":5,"actions":"all of them"}',
      '{"kind":"action","json":"{\\"type\\":\\"delete_song\\",\\"song\\":1}"}',
      'not json',
      '',
    ];
    for (const text of heard) socket.events.heard(text);
    expect(posted.map((request) => request.kind)).toEqual(['agent_act', 'agent_act', 'agent_state']);
    for (const request of posted) {
      for (const action of wrapped(request)) expect(action.type).toBe('by_agent');
    }
    expect(wrapped(posted[1])).toEqual([{ type: 'by_agent', turn: 2, action: marked }]);
    expect(socket.answers()).toEqual(Array.from({ length: 6 }, () => ({ type: 'unreadable' })));
  });
});

describe('what the agent hears', () => {
  it('is the state it asked for', () => {
    const { link, socket, posted } = paired();
    socket.events.heard('{"type":"read_state","call":8}');
    expect(posted).toEqual([{ kind: 'agent_state', call: 8 }]);
    link.stated(8, [CLOSED]);
    expect(socket.answers()).toEqual([{ type: 'state', call: 8, events: [{ type: 'song_closed' }] }]);
  });

  it('is what became of a request, while it is connected', () => {
    const { link, socket } = paired();
    link.news([CLOSED]);
    expect(socket.answers()).toEqual([{ type: 'news', events: [{ type: 'song_closed' }] }]);
    socket.events.closed();
    link.news([CLOSED]);
    link.acted(5, [CLOSED]);
    link.stated(5, [CLOSED]);
    expect(socket.sent).toHaveLength(1);
  });
});

describe('the end of a connection', () => {
  it('is told to the editor once, whoever ends it', () => {
    const lost = paired();
    lost.socket.events.closed();
    expect([lost.seen.gone, lost.states.at(-1)]).toEqual([1, 'off']);

    const left = paired();
    left.link.disconnect();
    expect([left.socket.closes, left.seen.gone, left.states.at(-1)]).toEqual([1, 1, 'off']);
    left.link.disconnect();
    expect(left.seen.gone).toBe(1);
  });

  it('starts turn numbers where the last connection left them', () => {
    const { link, socket, sockets, posted } = paired();
    socket.events.heard(act(1, [KICK]));
    socket.events.closed();
    link.connect(CODE);
    sockets[1]?.events.opened();
    sockets[1]?.events.heard(act(1, [KICK]));
    expect(wrapped(posted[1])).toEqual([{ type: 'by_agent', turn: 2, action: KICK }]);
  });
});
