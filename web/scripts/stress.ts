import { readFileSync } from 'node:fs';
import { basename } from 'node:path';

import { SAMPLE_RATE } from '../src/generated/records.ts';
import { wholeRecordsWithin } from '../src/host/batch.ts';
import { WasmEngine } from '../src/host/engine-wasm.ts';
import { type CommandLog, parseLog } from '../tests/support/golden.ts';

const QUANTUM = 128;
const SETTLED_SECONDS = 1;
const USAGE = 'usage: node scripts/stress.ts <engine.wasm> <log.lplog> [more logs]';

function say(line: string): void {
  process.stdout.write(`${line}\n`);
}

function push(engine: WasmEngine, records: Uint8Array): void {
  let start = 0;
  while (start < records.length) {
    const end = wholeRecordsWithin(records, start, engine.commandCapacity);
    if (end === start) throw new Error('a record is larger than the command buffer');
    engine.push(records.subarray(start, end));
    start = end;
  }
}

function millisecondsOfEachSecond(engine: WasmEngine, log: CommandLog): number[] {
  const seconds: number[] = [];
  let next = 0;
  let began = performance.now();
  for (let frame = 0; frame + QUANTUM <= log.frames; frame += QUANTUM) {
    for (let entry = log.entries[next]; entry !== undefined && entry.frame <= frame; ) {
      push(engine, entry.records);
      next += 1;
      entry = log.entries[next];
    }
    if (engine.process(QUANTUM) === 0) throw new Error('the engine rendered nothing');
    engine.drain();
    if ((frame + QUANTUM) % SAMPLE_RATE < QUANTUM) {
      const now = performance.now();
      seconds.push(now - began);
      began = now;
    }
  }
  return seconds.slice(SETTLED_SECONDS);
}

function median(values: readonly number[]): number {
  const sorted = values.toSorted((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)] ?? Number.NaN;
}

const [wasmPath, ...logPaths] = process.argv.slice(2);
if (wasmPath === undefined || logPaths.length === 0) throw new Error(USAGE);
const wasm = readFileSync(wasmPath);
for (const logPath of logPaths) {
  const log = parseLog(readFileSync(logPath));
  const each = millisecondsOfEachSecond(new WasmEngine(wasm), log).map((ms) => ms / 10);
  const shares = each.map((share) => share.toFixed(1)).join(' ');
  say(`${basename(logPath)}: ${median(each).toFixed(1)}% of real time as WASM; second by second ${shares}`);
}
