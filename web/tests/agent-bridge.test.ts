import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { InMemoryTransport } from '@modelcontextprotocol/sdk/inMemory.js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { WebSocket } from 'ws';

import { describeActions } from '../agent/actions.ts';
import { App } from '../agent/app.ts';
import { Door } from '../agent/door.ts';
import { mcpServer } from '../agent/server.ts';
import { LOCAL_ORIGINS, originsFrom, portFrom } from '../agent/settings.ts';
import { type Pairing, Tools } from '../agent/tools.ts';
import { actionContracts, bridgeTexts } from '../src/generated/agent.ts';
import type { Action } from '../src/generated/protocol.ts';
import { parseBridgeMessage } from '../src/generated/validators.js';

const APP_ORIGIN = 'http://localhost:4173';
const KICK: Action = { type: 'put_step', track: 0, row: 0, step: 3 };
const CLOSED = { type: 'song_closed' };
const META = {
  type: 'project_meta',
  song: 2,
  name: 'Night drive',
  tempo_cbpm: 12_000,
  key: { tonic: 'a', scale: 'natural_minor' },
  key_name: 'A natural minor',
  current_pattern: 0,
  patterns: [0],
  length_seconds: 8,
  can_undo: false,
  can_redo: false,
};

const doors: Door[] = [];
const sockets: WebSocket[] = [];

afterEach(async () => {
  for (const socket of sockets.splice(0)) socket.terminate();
  await Promise.all(doors.splice(0).map((door) => door.close()));
});

async function openDoor() {
  const codes: string[] = [];
  const door = await Door.open({
    port: 0,
    origins: [APP_ORIGIN],
    patienceMs: 1_000,
    announce: (code) => codes.push(code),
  });
  doors.push(door);
  return { door, codes };
}

function knock(code: string, origin: string | null): Promise<'let in' | 'refused'> {
  const [port, secret] = code.split('-');
  const options = origin === null ? {} : { origin };
  const socket = new WebSocket(`ws://127.0.0.1:${port}/?code=${secret}`, options);
  sockets.push(socket);
  return new Promise((resolve) => {
    socket.once('open', () => {
      resolve('let in');
    });
    socket.once('error', () => {
      resolve('refused');
    });
  });
}

function closed(socket: WebSocket | undefined): Promise<void> {
  return new Promise((resolve) => {
    socket?.once('close', () => {
      resolve();
    });
    socket?.close();
  });
}


describe('the door of the bridge', () => {
  it('lets in the app that brings the code, and the code works once', async () => {
    const { door, codes } = await openDoor();
    const code = codes[0] ?? '';
    expect(code).toMatch(/^\d{4,5}-[A-HJ-NP-Z2-9]{8}$/);
    expect(door.code()).toBe(code);
    expect(await knock(code, APP_ORIGIN)).toBe('let in');
    await vi.waitUntil(() => door.app() !== null);
    expect(door.code()).toBeNull();

    expect(await knock(code, APP_ORIGIN)).toBe('refused');
    await closed(sockets[0]);
    await vi.waitUntil(() => codes.length === 2);
    expect(door.app()).toBeNull();
    expect(codes[1]).not.toBe(code);
    expect(await knock(code, APP_ORIGIN)).toBe('refused');
    expect(await knock(codes[1] ?? '', APP_ORIGIN)).toBe('let in');
  });

  it('refuses a page it does not know, whatever code it brings', async () => {
    const { door, codes } = await openDoor();
    const code = codes[0] ?? '';
    expect(await knock(code, 'http://evil.example')).toBe('refused');
    expect(await knock(code, null)).toBe('refused');
    expect(door.code()).toBe(code);
    expect(await knock(code, APP_ORIGIN)).toBe('let in');
  });

  it('refuses a wrong code and keeps the right one good', async () => {
    const { door, codes } = await openDoor();
    const code = codes[0] ?? '';
    const [port] = code.split('-');
    expect(await knock(`${port}-AAAAAAAA`, APP_ORIGIN)).toBe('refused');
    expect(await knock(`${port}-`, APP_ORIGIN)).toBe('refused');
    expect(door.app()).toBeNull();
    expect(await knock(code, APP_ORIGIN)).toBe('let in');
  });

  it('holds one app at a time', async () => {
    const { door, codes } = await openDoor();
    expect(await knock(codes[0] ?? '', APP_ORIGIN)).toBe('let in');
    await vi.waitUntil(() => door.app() !== null);
    const first = door.app();
    expect(await knock(codes[0] ?? '', APP_ORIGIN)).toBe('refused');
    expect(door.app()).toBe(first);
    expect(codes).toHaveLength(1);
  });

  it('knows the pages of this machine and those it is told of', () => {
    expect(LOCAL_ORIGINS).toContain('http://localhost:5173');
    expect(LOCAL_ORIGINS).toContain(APP_ORIGIN);
    expect(originsFrom(undefined)).toEqual(LOCAL_ORIGINS);
    expect(originsFrom(' https://play.example , ')).toEqual([...LOCAL_ORIGINS, 'https://play.example']);
    expect([portFrom(undefined), portFrom('47000')]).toEqual([0, 47_000]);
    expect(() => portFrom('seventy')).toThrow('LP_AGENT_PORT');
  });
});

function paired(patienceMs = 1_000) {
  const sent: string[] = [];
  const app = new App((text) => sent.push(text), patienceMs);
  const pairing: Pairing = { code: () => null, app: () => app };
  return { app, sent, tools: new Tools(pairing) };
}

function hear(app: App, message: object): void {
  app.hear(JSON.stringify(message));
}

describe('act', () => {
  it('refuses a turn with an action that does not fit its schema, and sends nothing', async () => {
    const { sent, tools } = paired();
    const answer = await tools.act([{ type: 'play' }, { type: 'put_step', track: 'drums' }, { type: 'nonsense' }]);
    expect(answer.failed).toBe(true);
    expect(JSON.parse(answer.text)).toEqual({
      sent: false,
      not_fitting_their_schema: [
        { index: 1, type: 'put_step' },
        { index: 2, type: 'nonsense' },
      ],
    });
    expect(sent).toEqual([]);
  });

  it('sends a fitting turn and answers with what it caused', async () => {
    const { app, sent, tools } = paired();
    const waiting = tools.act([KICK, { type: 'play' }]);
    expect(sent.map(parseBridgeMessage)).toEqual([
      { type: 'act', call: 1, actions: [KICK, { type: 'play' }] },
    ]);
    hear(app, { type: 'acted', call: 1, turn: 7, events: [CLOSED] });
    const answer = await waiting;
    expect(answer.failed).toBe(false);
    expect(JSON.parse(answer.text)).toEqual({ turn: 7, events: [CLOSED], news: [] });
  });

  it('passes on what became of an earlier request with the next answer, once', async () => {
    const { app, tools } = paired();
    const answered = {
      type: 'approval',
      approval: { type: 'answered', request: 1, turn: 3, answer: 'declined' },
    };
    hear(app, { type: 'news', events: [answered] });
    const first = tools.readState(['song_closed']);
    hear(app, { type: 'state', call: 1, events: [CLOSED, META] });
    expect(JSON.parse((await first).text)).toEqual({ events: [CLOSED], news: [answered] });
    const second = tools.readState(undefined);
    hear(app, { type: 'state', call: 2, events: [CLOSED, META] });
    expect(JSON.parse((await second).text)).toEqual({ events: [CLOSED, META], news: [] });
  });

  it('shows a view as a turn of one action, if the view fits', async () => {
    const { app, sent, tools } = paired();
    const waiting = tools.show({ type: 'pitch_editor', track: 1 });
    hear(app, { type: 'acted', call: 1, turn: 1, events: [] });
    await waiting;
    expect(sent.map(parseBridgeMessage)).toEqual([
      { type: 'act', call: 1, actions: [{ type: 'show', view: { type: 'pitch_editor', track: 1 } }] },
    ]);
    expect((await tools.show({ type: 'somewhere' })).failed).toBe(true);
    expect(sent).toHaveLength(1);
  });
});

describe('status', () => {
  it('names the open song', async () => {
    const { app, tools } = paired();
    const waiting = tools.status();
    hear(app, { type: 'state', call: 1, events: [CLOSED, META] });
    expect(JSON.parse((await waiting).text)).toEqual({
      paired: true,
      open_song: { song: 2, name: 'Night drive' },
      news: [],
    });
  });

  it('says how to pair while no app is there, also when the app leaves mid-call', async () => {
    const unpaired = { paired: false, pairing_code: '47000-ABCD2345', to_pair: bridgeTexts.pairing };
    const nobody = new Tools({ code: () => '47000-ABCD2345', app: () => null });
    const answer = await nobody.act([KICK]);
    expect([answer.failed, JSON.parse(answer.text)]).toEqual([true, unpaired]);

    const sent: string[] = [];
    const app = new App((text) => sent.push(text), 1_000);
    const leaving = new Tools({ code: () => '47000-ABCD2345', app: () => app });
    const waiting = leaving.status();
    app.left();
    expect(JSON.parse((await waiting).text)).toEqual(unpaired);
  });

  it('reports an app that does not answer', async () => {
    const { tools } = paired(5);
    const answer = await tools.act([KICK]);
    expect([answer.failed, JSON.parse(answer.text)]).toEqual([true, { paired: true, answered: false }]);
  });
});

describe('describe_actions', () => {
  it('lists what an agent may send and leaves out what only the host can', () => {
    const { actions, unknown } = describeActions({});
    const names = actions.map((action) => action.name);
    const hostOnly = actionContracts.filter((row) => row.contract.reach === 'host_only');
    expect(names).toContain('put_step');
    expect(hostOnly.length).toBeGreaterThan(5);
    expect(hostOnly.filter((row) => names.includes(row.kind))).toEqual([]);
    expect(names).toHaveLength(actionContracts.length - hostOnly.length);
    expect(actions.every((action) => action.schema === undefined)).toBe(true);
    expect(unknown).toEqual([]);
  });

  it('gives the named actions with their schemas and says which wait for the person', () => {
    const { actions, unknown } = describeActions({ names: ['put_step', 'delete_song', 'tick', 'fly'] });
    expect(unknown).toEqual(['tick', 'fly']);
    expect(actions.map((action) => [action.name, action.waits_for_approval, action.reversal])).toEqual([
      ['delete_song', true, 'none'],
      ['put_step', false, 'undo'],
    ]);
    expect(actions[1]?.schema).toMatchObject({
      type: 'object',
      required: ['type', 'track', 'row', 'step'],
      properties: { type: { const: 'put_step' }, track: { type: 'integer' } },
    });
  });

  it('narrows by effect, and names an action inside an action instead of repeating it', () => {
    const library = describeActions({ effect: 'library' }).actions;
    const expected = ['close_song', 'delete_song', 'forget_sample', 'new_song', 'open_song', 'rename_song'];
    expect(new Set(library.map((action) => action.name))).toEqual(new Set(expected));
    const [audition] = describeActions({ names: ['audition'] }).actions;
    expect(audition?.schema).toMatchObject({ properties: { action: { $ref: 'Action' } } });
  });
});

describe('the server an agent talks to', () => {
  it('offers the five tools in the words of the content and answers a call', async () => {
    const { tools } = paired();
    const [near, far] = InMemoryTransport.createLinkedPair();
    const client = new Client({ name: 'test', version: '0' });
    await Promise.all([mcpServer(tools).connect(far), client.connect(near)]);
    const listed = await client.listTools();
    expect(new Map(listed.tools.map((tool) => [tool.name, tool.description]))).toEqual(
      new Map(bridgeTexts.tools.map((text) => [text.tool, text.description])),
    );
    expect(client.getInstructions()).toBe(bridgeTexts.instructions);
    const answer = await client.callTool({ name: 'act', arguments: { actions: [{ type: 'nonsense' }] } });
    expect(answer.isError).toBe(true);
    await client.close();
  });
});
