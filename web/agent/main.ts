import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';

import { bridgeTexts } from '../src/generated/agent.ts';
import { Door } from './door.ts';
import { mcpServer } from './server.ts';
import { originsFrom, portFrom } from './settings.ts';
import { Tools } from './tools.ts';

const PATIENCE_MS = 15_000;

const door = await Door.open({
  port: portFrom(process.env['LP_AGENT_PORT']),
  origins: originsFrom(process.env['LP_AGENT_ORIGINS']),
  patienceMs: PATIENCE_MS,
  announce: (code) => {
    process.stderr.write(`Learn & Play pairing code: ${code}\n${bridgeTexts.pairing}\n`);
  },
});

process.stdin.once('end', () => {
  void door.close();
});

await mcpServer(new Tools(door)).connect(new StdioServerTransport());
