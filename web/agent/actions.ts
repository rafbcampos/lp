import { actionContracts } from '../src/generated/agent.ts';
import type { ActionContract, ActionKind, Effect, Reversal } from '../src/generated/protocol.ts';
import { schema } from '../src/generated/schema.ts';

export type Json = null | boolean | number | string | Json[] | { readonly [key: string]: Json };

export interface Described {
  readonly name: ActionKind;
  readonly description: string;
  readonly effect: Effect;
  readonly reversal: Reversal;
  readonly waits_for_approval: boolean;
  readonly schema?: Json;
}

export interface Description {
  readonly actions: readonly Described[];
  readonly unknown: readonly string[];
}

export interface Wanted {
  readonly effect?: Effect | undefined;
  readonly names?: readonly string[] | undefined;
}

const REFERENCE = '#/$defs/';
const RECURSIVE = 'Action';
const definitions: { readonly [name: string]: Json } = schema.$defs;
const sendable = actionContracts.filter((row) => row.agent !== 'refuse');

function isRecord(value: Json): value is { readonly [key: string]: Json } {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function resolved(value: Json, open: ReadonlySet<string>): Json {
  if (Array.isArray(value)) return value.map((item) => resolved(item, open));
  if (!isRecord(value)) return value;
  const reference = value['$ref'];
  if (typeof reference === 'string' && reference.startsWith(REFERENCE)) {
    const name = reference.slice(REFERENCE.length);
    if (name === RECURSIVE || open.has(name)) return { $ref: name };
    return resolved(definitions[name] ?? null, new Set(open).add(name));
  }
  return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, resolved(item, open)]));
}

function field(value: Json, key: string): Json {
  return isRecord(value) ? (value[key] ?? null) : null;
}

function tagOf(variant: Json): Json {
  return field(field(field(variant, 'properties'), 'type'), 'const');
}

function schemaOf(name: ActionKind): Json {
  const variants = field(definitions[RECURSIVE] ?? null, 'oneOf');
  const found = Array.isArray(variants) ? variants.find((variant) => tagOf(variant) === name) : null;
  return resolved(found ?? null, new Set<string>());
}

function described(row: ActionContract, withSchema: boolean): Described {
  const told = {
    name: row.kind,
    description: row.description,
    effect: row.contract.effect,
    reversal: row.contract.reversal,
    waits_for_approval: row.agent === 'ask',
  };
  return withSchema ? { ...told, schema: schemaOf(row.kind) } : told;
}

export function describeActions(wanted: Wanted): Description {
  const names = wanted.names ?? null;
  const narrowed = wanted.effect !== undefined || names !== null;
  const actions = sendable
    .filter((row) => wanted.effect === undefined || row.contract.effect === wanted.effect)
    .filter((row) => names === null || names.includes(row.kind))
    .map((row) => described(row, narrowed));
  const known = new Set<string>(sendable.map((row) => row.kind));
  return { actions, unknown: (names ?? []).filter((name) => !known.has(name)) };
}
