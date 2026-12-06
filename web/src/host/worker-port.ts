import type { HostPort } from '../../wasm/lp_web_core.js';
import { BatchPool, sendRecords } from './batch.ts';
import type { Journal } from './journal.ts';
import { SAMPLE_FILE_MOST_BYTES } from '../generated/records.ts';
import { type FromCore, type ImportStage, type ToCore, encodeAction } from './links.ts';
import type { SampleJobs } from './sample-jobs.ts';
import { Uploads, readStoredWav } from './samples.ts';

const SPARE_BATCHES = 16;
const LIST_ATTEMPTS = 4;

export interface EditorCore {
  dispatch(json: string): boolean;
  settle(): void;
  engine_reply(records: Uint8Array): void;
  listed(keys: string[]): void;
  list_failed(): void;
  read(key: string, bytes: Uint8Array): void;
  read_missing(key: string): void;
  read_failed(key: string): void;
  written(key: string, ok: boolean): void;
  replaced(to: string, ok: boolean): void;
  deleted(key: string, ok: boolean): void;
  file_picked(bytes: Uint8Array): void;
  sample_analysed(meta: string): void;
  kit_analysed(kit: string, files: string[], metas: string[]): void;
  sample_failed(problem: string): void;
  storage_estimated(usage: number, quota: number): void;
  render_ready(run: number): void;
  state(): string[];
}

export interface Files {
  list(): Promise<string[]>;
  read(key: string): Promise<Uint8Array | null>;
  write(key: string, bytes: Uint8Array): Promise<void>;
  replace(from: string, to: string): Promise<void>;
  delete(key: string): Promise<void>;
}

export type Fetch = (path: string) => Promise<Uint8Array>;

export interface StorageEstimate {
  readonly usage: number;
  readonly quota: number;
}

export interface WorkerParts {
  readonly createCore: (port: HostPort) => EditorCore;
  readonly files: Files;
  readonly fetchKitFile: Fetch;
  readonly jobs: SampleJobs;
  readonly estimate: () => Promise<StorageEstimate | null>;
  readonly journal: Journal;
  readonly post: (message: FromCore, transfer?: Transferable[]) => void;
  readonly later: (run: () => void) => void;
  readonly listRetryMs: number;
}

async function succeeds(operation: Promise<void>): Promise<boolean> {
  try {
    await operation;
    return true;
  } catch {
    return false;
  }
}

export class WorkerPort implements HostPort {
  private readonly parts: WorkerParts;
  private readonly core: EditorCore;
  private readonly pool = new BatchPool(SPARE_BATCHES);
  private link: MessagePort | null = null;
  private queue: Promise<void> = Promise.resolve();
  private events: string[] = [];
  private news: string[] = [];
  private pending: Blob[] = [];
  private readonly uploads = new Uploads();
  private readonly analysed = new Map<string, Uint8Array>();
  private importing = 0;
  private started = 0;
  private pumping = false;
  private settling = false;
  private returned: (() => void) | null = null;

  constructor(parts: WorkerParts) {
    this.parts = parts;
    this.core = parts.createCore(this);
  }

  receive(message: ToCore): void {
    switch (message.kind) {
      case 'action':
        this.dispatch(message.json);
        break;
      case 'engine':
        this.connect(message.port);
        break;
      case 'replies':
        this.core.engine_reply(message.records);
        break;
      case 'picked':
        this.core.file_picked(message.bytes);
        break;
      case 'sample_file':
        void this.importFile(message.file);
        break;
      case 'cancel_import':
        this.importing += 1;
        this.parts.jobs.cancel();
        break;
      case 'cancel_upload':
        this.uploads.cancel(message.sample);
        break;
      case 'agent_act':
        this.actForAgent(message.call, message.actions);
        break;
      case 'agent_state':
        this.parts.post({ kind: 'agent_state', call: message.call, events: this.core.state() });
        break;
    }
    this.flushEvents();
  }

  tick(now: number): void {
    this.dispatch(encodeAction({ type: 'tick', now_ms: Math.round(now) }));
    this.flushEvents();
  }

  settled(): Promise<void> {
    return this.queue;
  }

  engine(records: Uint8Array): void {
    if (this.link !== null) sendRecords(this.link, this.pool, records);
  }

  event(json: string, news: boolean): void {
    this.events.push(json);
    if (news) this.news.push(json);
  }

  list(): void {
    this.enqueue(() => this.listWithin(LIST_ATTEMPTS));
  }

  read(key: string): void {
    this.enqueue(async () => {
      let bytes: Uint8Array | null;
      try {
        bytes = await this.parts.files.read(key);
      } catch {
        this.core.read_failed(key);
        return;
      }
      if (bytes === null) this.core.read_missing(key);
      else this.core.read(key, bytes);
    });
  }

  journal(key: string, lent: Uint8Array): void {
    this.parts.journal.record(key, lent.slice());
  }

  forget(key: string): void {
    this.parts.journal.forget(key);
  }

  write(key: string, lent: Uint8Array): void {
    this.store(key, lent.slice());
  }

  private store(key: string, bytes: Uint8Array): void {
    this.enqueue(async () => {
      const ok = await succeeds(this.parts.files.write(key, bytes));
      if (key.startsWith('blobs/')) this.progress(ok ? 'finished' : 'failed', key, 1, 1);
      this.core.written(key, ok);
    });
  }

  replace(from: string, to: string): void {
    this.enqueue(async () => {
      const ok = await succeeds(this.parts.files.replace(from, to));
      this.core.replaced(to, ok);
    });
  }

  remove(key: string): void {
    this.enqueue(async () => {
      const ok = await succeeds(this.parts.files.delete(key));
      this.core.deleted(key, ok);
    });
  }

  saveFile(name: string, bytes: Uint8Array): void {
    this.parts.post({ kind: 'save', name, file: new Blob([new Uint8Array(bytes)]) });
  }

  pickFile(): void {
    this.parts.post({ kind: 'pick' });
  }

  pickSample(): void {
    this.parts.post({ kind: 'pick_sample' });
  }

  uploadSample(sample: number, key: string, frames: number, channels: number): void {
    const analysed = this.analysed.get(key);
    this.enqueue(async () => {
      const bytes = analysed ?? (await this.parts.files.read(key).catch(() => null));
      const verified =
        bytes === null
          ? null
          : await this.parts.jobs.run({ kind: 'verify', key, frames, channels, bytes: bytes.slice() });
      const audio = bytes !== null && verified?.kind === 'verified' && verified.matches ? readStoredWav(bytes) : null;
      const fits = audio !== null && audio.channels === channels && audio.values.length === frames * channels;
      if (audio === null || !fits) {
        this.parts.post({ kind: 'sample_damaged', sample });
        return;
      }
      this.uploads.add(sample, audio);
      this.pump();
    });
  }

  keepSample(key: string): void {
    const bytes = this.analysed.get(key);
    this.analysed.delete(key);
    if (bytes === undefined) {
      this.core.written(key, false);
      return;
    }
    this.progress('storing', key, 0, 1);
    this.store(key, bytes);
  }

  estimateStorage(): void {
    void this.estimateNow();
  }

  private async estimateNow(): Promise<void> {
    const estimate = await this.parts.estimate().catch(() => null);
    if (estimate !== null) this.core.storage_estimated(estimate.usage, estimate.quota);
    this.flushEvents();
  }

  fetchKit(kit: string, files: string[]): void {
    void this.fetchKitFiles(kit, files);
  }

  renderNext(run: number): void {
    setTimeout(() => {
      this.core.render_ready(run);
      this.flushEvents();
    });
  }

  appendFile(bytes: Uint8Array): void {
    this.pending.push(new Blob([new Uint8Array(bytes)]));
  }

  finishFile(name: string, header: Uint8Array): void {
    const file = new Blob([new Uint8Array(header), ...this.pending]);
    this.pending = [];
    this.parts.post({ kind: 'save', name, file });
  }

  discardFile(): void {
    this.pending = [];
  }

  private progress(stage: ImportStage, name: string, done: number, of: number): void {
    this.parts.post({ kind: 'import', stage, name, done, of });
  }

  private fail(name: string, problem: string): void {
    this.progress('failed', name, 0, 1);
    this.core.sample_failed(problem);
    this.flushEvents();
  }

  private async importFile(file: File): Promise<void> {
    const attempt = this.startImport();
    if (file.size > SAMPLE_FILE_MOST_BYTES) {
      this.fail(file.name, 'file_too_large');
      return;
    }
    this.progress('reading', file.name, 0, 1);
    const bytes = await file.arrayBuffer().then((buffer) => new Uint8Array(buffer)).catch(() => null);
    if (attempt !== this.importing) {
      this.fail(file.name, 'cancelled');
      return;
    }
    if (bytes === null) {
      this.fail(file.name, 'not_audio');
      return;
    }
    this.progress('analysing', file.name, 0, 1);
    const result = await this.parts.jobs.run({ kind: 'analyse', name: file.name, bytes });
    if (result.kind !== 'analysed') {
      this.fail(file.name, result.kind === 'failed' ? result.problem : 'decoder_failed');
      return;
    }
    const key = `blobs/${result.hash}`;
    this.analysed.set(key, result.wav);
    this.core.sample_analysed(result.meta);
    if (this.analysed.has(key)) this.progress('finished', file.name, 1, 1);
    this.flushEvents();
  }

  private startImport(): number {
    this.importing += 1;
    this.started = this.importing;
    this.analysed.clear();
    return this.importing;
  }

  private async fetchKitFiles(kit: string, files: string[]): Promise<void> {
    const attempt = this.startImport();
    const metas = await this.kitFrom(kit, files, [], attempt);
    if (metas === null) return;
    const held = this.analysed.size;
    this.core.kit_analysed(kit, files, metas);
    if (this.analysed.size === held) this.progress('finished', kit, files.length, files.length);
    this.flushEvents();
  }

  private async kitFrom(kit: string, files: string[], metas: string[], attempt: number): Promise<string[] | null> {
    const file = files[metas.length];
    if (file === undefined) return metas;
    this.progress('fetching', kit, metas.length, files.length);
    const bytes = await this.parts.fetchKitFile(file).catch(() => null);
    if (attempt < this.started) return null;
    if (attempt !== this.importing) {
      this.fail(kit, 'cancelled');
      return null;
    }
    if (bytes === null) {
      this.fail(kit, 'kit_unavailable');
      return null;
    }
    this.progress('analysing', kit, metas.length, files.length);
    const result = await this.parts.jobs.run({ kind: 'analyse', name: file, bytes });
    if (attempt < this.started) return null;
    if (result.kind !== 'analysed') {
      this.fail(kit, result.kind === 'failed' && result.problem === 'cancelled' ? 'cancelled' : 'kit_unavailable');
      return null;
    }
    this.analysed.set(`blobs/${result.hash}`, result.wav);
    return this.kitFrom(kit, files, [...metas, result.meta], attempt);
  }

  private pump(): void {
    if (this.pumping) return;
    this.pumping = true;
    this.sendNextChunk();
  }

  private sendNextChunk(): void {
    const step = this.link === null ? null : this.uploads.next();
    if (step === null || this.link === null) {
      this.pumping = false;
      return;
    }
    this.returned = () => {
      this.sendNextChunk();
    };
    sendRecords(this.link, this.pool, step.records);
    this.parts.post({ kind: 'upload', ...step.progress });
  }

  private async listWithin(attempts: number): Promise<void> {
    if (attempts === 0) {
      this.core.list_failed();
      return;
    }
    let keys: string[];
    try {
      await this.parts.journal.recover(this.parts.files);
      keys = await this.parts.files.list();
    } catch {
      await new Promise((resolve) => {
        setTimeout(resolve, this.parts.listRetryMs);
      });
      await this.listWithin(attempts - 1);
      return;
    }
    this.core.listed(keys);
  }

  private enqueue(operation: () => Promise<void>): void {
    this.queue = this.after(this.queue, operation);
  }

  private async after(previous: Promise<void>, operation: () => Promise<void>): Promise<void> {
    await previous;
    await operation();
    this.flushEvents();
  }

  private dispatch(json: string): void {
    if (!this.core.dispatch(json) || this.settling) return;
    this.settling = true;
    this.parts.later(() => {
      this.settling = false;
      this.core.settle();
      this.flushEvents();
    });
  }

  private actForAgent(call: number, actions: readonly string[]): void {
    if (this.settling) this.core.settle();
    this.flushEvents();
    for (const json of actions) this.dispatch(json);
    const caused = this.events;
    this.news = [];
    this.flushEvents();
    this.parts.post({ kind: 'agent_acted', call, events: caused });
  }

  private flushEvents(): void {
    if (this.events.length > 0) {
      this.parts.post({ kind: 'events', events: this.events });
      this.events = [];
    }
    if (this.news.length > 0) {
      this.parts.post({ kind: 'agent_news', events: this.news });
      this.news = [];
    }
  }

  private connect(port: MessagePort): void {
    this.link = port;
    port.addEventListener('message', (event: MessageEvent<ArrayBuffer>) => {
      this.pool.give(event.data);
      const returned = this.returned;
      this.returned = null;
      returned?.();
    });
    port.start();
    this.dispatch(encodeAction({ type: 'engine_ready' }));
    this.pump();
  }
}
