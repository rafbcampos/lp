import { McpServer } from '@modelcontextprotocol/sdk/server/mcp.js';
import type { CallToolResult } from '@modelcontextprotocol/sdk/types.js';
import { z } from 'zod';

import { actionContracts, bridgeTexts } from '../src/generated/agent.ts';
import type { Tool } from '../src/generated/protocol.ts';
import type { Answer, Tools } from './tools.ts';

const NAME = 'learn-and-play';
const VERSION = '0.1.0';

const effects = [...new Set(actionContracts.map((row) => row.contract.effect))];
const tagged = z.looseObject({ type: z.string() });

function describing(tool: Tool): string {
  const found = bridgeTexts.tools.find((text) => text.tool === tool);
  if (found === undefined) throw new Error(`the content has no description of ${tool}`);
  return found.description;
}

function result(answer: Answer): CallToolResult {
  return { content: [{ type: 'text', text: answer.text }], isError: answer.failed };
}

export function mcpServer(tools: Tools): McpServer {
  const server = new McpServer(
    { name: NAME, version: VERSION },
    { instructions: bridgeTexts.instructions },
  );
  server.registerTool('status', { description: describing('status') }, async () =>
    result(await tools.status()),
  );
  server.registerTool(
    'describe_actions',
    {
      description: describing('describe_actions'),
      inputSchema: {
        effect: z.enum(effects).optional(),
        names: z.array(z.string()).optional(),
      },
    },
    ({ effect, names }) => result(tools.describeActions({ effect, names })),
  );
  server.registerTool(
    'read_state',
    {
      description: describing('read_state'),
      inputSchema: { kinds: z.array(z.string()).optional() },
    },
    async ({ kinds }) => result(await tools.readState(kinds)),
  );
  server.registerTool(
    'act',
    { description: describing('act'), inputSchema: { actions: z.array(tagged) } },
    async ({ actions }) => result(await tools.act(actions)),
  );
  server.registerTool(
    'show',
    { description: describing('show'), inputSchema: { view: tagged } },
    async ({ view }) => result(await tools.show(view)),
  );
  return server;
}
