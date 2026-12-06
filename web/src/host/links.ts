import type { Action } from '../generated/protocol.ts';

export interface EngineLink {
  readonly editor: MessagePort;
}

export type ToCore =
  | { readonly kind: 'action'; readonly json: string }
  | { readonly kind: 'engine'; readonly port: MessagePort }
  | { readonly kind: 'replies'; readonly records: Uint8Array }
  | { readonly kind: 'picked'; readonly bytes: Uint8Array }
  | { readonly kind: 'sample_file'; readonly file: File }
  | { readonly kind: 'cancel_import' }
  | { readonly kind: 'cancel_upload'; readonly sample: number }
  | { readonly kind: 'agent_act'; readonly call: number; readonly actions: readonly string[] }
  | { readonly kind: 'agent_state'; readonly call: number };

export type Unavailable = 'other_tab' | 'failed';

export type ImportStage = 'reading' | 'fetching' | 'analysing' | 'storing' | 'finished' | 'failed';

export interface ImportProgress {
  readonly stage: ImportStage;
  readonly name: string;
  readonly done: number;
  readonly of: number;
}

export type FromCore =
  | { readonly kind: 'unavailable'; readonly reason: Unavailable }
  | { readonly kind: 'events'; readonly events: readonly string[] }
  | { readonly kind: 'save'; readonly name: string; readonly file: Blob }
  | { readonly kind: 'pick' }
  | { readonly kind: 'pick_sample' }
  | ({ readonly kind: 'import' } & ImportProgress)
  | { readonly kind: 'sample_damaged'; readonly sample: number }
  | {
      readonly kind: 'upload';
      readonly sample: number;
      readonly sentFrames: number;
      readonly frames: number;
    }
  | { readonly kind: 'agent_acted'; readonly call: number; readonly events: readonly string[] }
  | { readonly kind: 'agent_state'; readonly call: number; readonly events: readonly string[] }
  | { readonly kind: 'agent_news'; readonly events: readonly string[] };

export function encodeAction(action: Action): string {
  return JSON.stringify(action);
}
