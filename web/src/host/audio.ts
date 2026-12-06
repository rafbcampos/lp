import type { Telemetry } from '../generated/protocol.ts';
import { SAMPLE_RATE } from '../generated/records.ts';
import { BATCH_HEADER_BYTES, BatchPool, batchLength, setBatchLength } from './batch.ts';
import {
  type EngineLoss,
  type TrackNote,
  readReplies,
  writeLiveNoteOff,
  writeLiveNoteOn,
} from './records.ts';

const SPARE_BATCHES = 8;

export type TelemetryListener = (telemetry: Telemetry) => void;
export type ScopeListener = (samples: Float32Array) => void;
export type LossListener = (loss: EngineLoss) => void;

export interface AudioDevice {
  readonly port: MessagePort;
  link(editor: MessagePort): void;
  latencySeconds(): number;
  currentSeconds(): number;
  wake(): void;
  close(): void;
  onFailure(listener: () => void): void;
}

export type OpenDevice = () => Promise<AudioDevice>;

export interface EngineListener {
  engineStarted(editorPort: MessagePort): void;
  replied(record: Uint8Array): void;
  outputLatencyChanged(frames: number): void;
}

export class AudioHost {
  private device: AudioDevice | null = null;
  private starting: Promise<void> | null = null;
  private reportedLatency = -1;
  private shut = false;
  private readonly pool = new BatchPool(SPARE_BATCHES);
  private readonly telemetryListeners = new Set<TelemetryListener>();
  private readonly scopeListeners = new Set<ScopeListener>();
  private readonly lossListeners = new Set<LossListener>();
  private readonly failureListeners = new Set<() => void>();
  private readonly engine: EngineListener;
  private readonly openDevice: OpenDevice;

  constructor(engine: EngineListener, openDevice: OpenDevice) {
    this.engine = engine;
    this.openDevice = openDevice;
  }

  get running(): boolean {
    return this.device !== null;
  }

  start(): Promise<void> {
    if (this.shut) return Promise.resolve();
    if (this.starting !== null) return this.starting;
    const attempt = this.open();
    this.starting = attempt;
    void this.forgetIfItFails(attempt);
    return attempt;
  }

  shutDown(): void {
    this.shut = true;
    this.device?.close();
    this.device = null;
  }

  private async forgetIfItFails(attempt: Promise<void>): Promise<void> {
    try {
      await attempt;
    } catch {
      if (this.starting === attempt) this.starting = null;
    }
  }

  private async open(): Promise<void> {
    const device = await this.openDevice();
    if (this.shut) {
      device.close();
      return;
    }
    device.port.addEventListener('message', (event: MessageEvent<ArrayBuffer>) => {
      this.receive(device, event.data);
    });
    device.port.start();
    device.onFailure(() => {
      this.failed(device);
    });
    const channel = new MessageChannel();
    device.link(channel.port1);
    this.device = device;
    this.engine.engineStarted(channel.port2);
  }

  private failed(device: AudioDevice): void {
    if (this.device !== device) return;
    this.device = null;
    this.starting = null;
    device.close();
    for (const listener of this.failureListeners) listener();
  }

  onFailure(listener: () => void): () => void {
    this.failureListeners.add(listener);
    return () => {
      this.failureListeners.delete(listener);
    };
  }

  wake(): void {
    this.device?.wake();
  }

  noteOn(note: TrackNote, velocity: number): void {
    this.send((view) => writeLiveNoteOn(view, BATCH_HEADER_BYTES, note, velocity));
  }

  noteOff(note: TrackNote): void {
    this.send((view) => writeLiveNoteOff(view, BATCH_HEADER_BYTES, note));
  }

  onTelemetry(listener: TelemetryListener): () => void {
    this.telemetryListeners.add(listener);
    return () => {
      this.telemetryListeners.delete(listener);
    };
  }

  onScope(listener: ScopeListener): () => void {
    this.scopeListeners.add(listener);
    return () => {
      this.scopeListeners.delete(listener);
    };
  }

  onLoss(listener: LossListener): () => void {
    this.lossListeners.add(listener);
    return () => {
      this.lossListeners.delete(listener);
    };
  }

  outputLatencySeconds(): number {
    return this.device?.latencySeconds() ?? 0;
  }

  currentFrame(): number {
    return (this.device?.currentSeconds() ?? 0) * SAMPLE_RATE;
  }

  private send(write: (view: DataView) => number): void {
    if (this.device === null) return;
    const batch = this.pool.take();
    const view = new DataView(batch);
    setBatchLength(view, write(view) - BATCH_HEADER_BYTES);
    this.device.port.postMessage(batch, [batch]);
  }

  private receive(device: AudioDevice, batch: ArrayBuffer): void {
    const view = new DataView(batch);
    const length = batchLength(view);
    if (length === 0) {
      this.pool.give(batch);
      return;
    }
    readReplies(view, BATCH_HEADER_BYTES, length, {
      telemetry: (telemetry) => {
        this.reportLatency();
        for (const listener of this.telemetryListeners) listener(telemetry);
      },
      scope: (samples) => {
        for (const listener of this.scopeListeners) listener(samples);
      },
      lost: (loss) => {
        for (const listener of this.lossListeners) listener(loss);
      },
      forEditor: (record) => {
        this.engine.replied(record);
      },
    });
    setBatchLength(view, 0);
    device.port.postMessage(batch, [batch]);
  }

  private reportLatency(): void {
    const frames = Math.round(this.outputLatencySeconds() * SAMPLE_RATE);
    if (Math.abs(frames - this.reportedLatency) < SAMPLE_RATE / 1000) return;
    this.reportedLatency = frames;
    this.engine.outputLatencyChanged(frames);
  }
}
