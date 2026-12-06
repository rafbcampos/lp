import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { StdioClientTransport } from '@modelcontextprotocol/sdk/client/stdio.js';
import { type Page, expect } from '@playwright/test';
import { z } from 'zod';

import type { Action, Event as CoreEvent, View } from '../src/generated/protocol.ts';
import { isEvent } from '../src/generated/validators.js';

const CODE = /pairing code: (\d+-[A-Z2-9]{8})/g;

const events = z.array(z.custom<CoreEvent>((value) => isEvent(value)));
const told = z.object({ events, turn: z.number().optional() });
const texts = z.object({ content: z.array(z.object({ type: z.literal('text'), text: z.string() })) });

export interface Told {
  readonly events: readonly CoreEvent[];
  readonly turn?: number | undefined;
}

export class Bridge {
  private readonly client: Client;
  private heard = '';

  private constructor(client: Client) {
    this.client = client;
  }

  static async start(origin: string): Promise<Bridge> {
    const transport = new StdioClientTransport({
      command: 'node',
      args: ['agent/main.ts'],
      env: { ...process.env, LP_AGENT_ORIGINS: origin },
      stderr: 'pipe',
    });
    const bridge = new Bridge(new Client({ name: 'learn-and-play-e2e', version: '0' }));
    transport.stderr?.on('data', (chunk: Buffer) => {
      bridge.heard += chunk.toString('utf8');
    });
    await bridge.client.connect(transport);
    return bridge;
  }

  async code(): Promise<string> {
    await expect.poll(() => this.codes().length).toBeGreaterThan(0);
    return this.codes().at(-1) ?? '';
  }

  async pair(page: Page): Promise<void> {
    await page.getByTestId('agent').click();
    await page.getByTestId('agent-code').fill(await this.code());
    await page.getByTestId('agent-connect').click();
    await expect(page.getByTestId('agent-mark')).toHaveAttribute('data-state', 'connected');
  }

  act(actions: readonly Action[]): Promise<Told> {
    return this.call('act', { actions });
  }

  show(view: View): Promise<Told> {
    return this.call('show', { view });
  }

  readState(kinds: readonly CoreEvent['type'][]): Promise<Told> {
    return this.call('read_state', { kinds });
  }

  async text(tool: string, input: Record<string, object | string>): Promise<string> {
    const answer = texts.parse(await this.client.callTool({ name: tool, arguments: input }));
    return answer.content.map((part) => part.text).join('');
  }

  async stop(): Promise<void> {
    await this.client.close();
  }

  private async call(tool: string, input: Record<string, object>): Promise<Told> {
    return told.parse(JSON.parse(await this.text(tool, input)));
  }

  private codes(): string[] {
    return [...this.heard.matchAll(CODE)].map((found) => found[1] ?? '');
  }
}
