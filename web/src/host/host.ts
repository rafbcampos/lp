import type { Action } from '../generated/protocol.ts';
import { AgentLink, type LinkState, offeredAt } from './agent-link.ts';
import { openWebSocket } from './agent-socket.ts';
import { AudioHost } from './audio.ts';
import { openWebAudio } from './audio-device.ts';
import { type EventListener, deliverEvents } from './events.ts';
import {
  type FromCore,
  type ImportProgress,
  type ToCore,
  type Unavailable,
  encodeAction,
} from './links.ts';

export type UnavailableListener = (reason: Unavailable) => void;

export interface UploadProgress {
  readonly sample: number;
  readonly sentFrames: number;
  readonly frames: number;
}

export type UploadWatcher = (progress: UploadProgress) => void;

export type ImportWatcher = (progress: ImportProgress) => void;

export type DamageWatcher = (sample: number) => void;

const SAMPLE_FILES = '.wav,.aif,.aiff,.flac,.mp3,.ogg,audio/*';

export interface AgentWatcher {
  changed(state: LinkState): void;
  turned(): void;
}

export class Host {
  readonly audio: AudioHost;
  readonly agent: AgentLink;
  readonly agentOffered = offeredAt(location.hostname);
  private readonly worker: Worker;
  private readonly listeners = new Set<EventListener>();
  private readonly unavailableListeners = new Set<UnavailableListener>();
  private readonly agentWatchers = new Set<AgentWatcher>();
  private readonly uploadWatchers = new Set<UploadWatcher>();
  private readonly importWatchers = new Set<ImportWatcher>();
  private readonly damageWatchers = new Set<DamageWatcher>();

  constructor() {
    this.agent = new AgentLink({
      offered: this.agentOffered,
      open: openWebSocket,
      post: (request) => {
        this.post(request);
      },
      gone: () => {
        this.dispatch({ type: 'agent_gone' });
      },
      changed: (state) => {
        for (const watcher of this.agentWatchers) watcher.changed(state);
      },
      turned: () => {
        for (const watcher of this.agentWatchers) watcher.turned();
      },
    });
    this.worker = new Worker(new URL('core-worker.ts', import.meta.url), { type: 'module' });
    this.worker.addEventListener('message', (event: MessageEvent<FromCore>) => {
      this.receive(event.data);
    });
    this.worker.addEventListener('error', () => {
      this.unavailable('failed');
    });
    this.audio = new AudioHost({
      engineStarted: (port) => {
        this.post({ kind: 'engine', port }, [port]);
      },
      replied: (records) => {
        this.post({ kind: 'replies', records });
      },
      outputLatencyChanged: (frames) => {
        this.dispatch({ type: 'set_output_latency', frames });
      },
    }, openWebAudio);
  }

  dispatch(action: Action): void {
    this.post({ kind: 'action', json: encodeAction(action) });
  }

  onEvent(listener: EventListener): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  onUnavailable(listener: UnavailableListener): () => void {
    this.unavailableListeners.add(listener);
    return () => {
      this.unavailableListeners.delete(listener);
    };
  }

  onAgent(watcher: AgentWatcher): () => void {
    this.agentWatchers.add(watcher);
    return () => {
      this.agentWatchers.delete(watcher);
    };
  }

  onUpload(watcher: UploadWatcher): () => void {
    this.uploadWatchers.add(watcher);
    return () => {
      this.uploadWatchers.delete(watcher);
    };
  }

  cancelUpload(sample: number): void {
    this.post({ kind: 'cancel_upload', sample });
  }

  onImport(watcher: ImportWatcher): () => void {
    this.importWatchers.add(watcher);
    return () => {
      this.importWatchers.delete(watcher);
    };
  }

  onDamagedSample(watcher: DamageWatcher): () => void {
    this.damageWatchers.add(watcher);
    return () => {
      this.damageWatchers.delete(watcher);
    };
  }

  cancelImport(): void {
    this.post({ kind: 'cancel_import' });
  }

  saveBeforeLeaving(): () => void {
    const save = (): void => {
      this.dispatch({ type: 'save' });
    };
    const saveWhenHidden = (): void => {
      if (document.visibilityState === 'hidden') save();
    };
    window.addEventListener('beforeunload', save);
    window.addEventListener('pagehide', save);
    document.addEventListener('visibilitychange', saveWhenHidden);
    return () => {
      window.removeEventListener('beforeunload', save);
      window.removeEventListener('pagehide', save);
      document.removeEventListener('visibilitychange', saveWhenHidden);
    };
  }

  async keepStorage(): Promise<void> {
    await navigator.storage.persist();
  }

  private post(message: ToCore, transfer: Transferable[] = []): void {
    this.worker.postMessage(message, transfer);
  }

  private receive(message: FromCore): void {
    switch (message.kind) {
      case 'events':
        deliverEvents(message.events, this.listeners, reportError);
        return;
      case 'unavailable':
        this.unavailable(message.reason);
        return;
      case 'save':
        saveToDisk(message.name, message.file);
        return;
      case 'pick':
        this.pickFile();
        return;
      case 'pick_sample':
        this.pickSample();
        return;
      case 'upload':
        for (const watcher of this.uploadWatchers) watcher(message);
        return;
      case 'import':
        for (const watcher of this.importWatchers) watcher(message);
        return;
      case 'sample_damaged':
        for (const watcher of this.damageWatchers) watcher(message.sample);
        return;
      case 'agent_acted':
        this.agent.acted(message.call, message.events);
        return;
      case 'agent_state':
        this.agent.stated(message.call, message.events);
        return;
      case 'agent_news':
        this.agent.news(message.events);
    }
  }

  private unavailable(reason: Unavailable): void {
    this.agent.forbid();
    if (reason === 'failed') this.audio.shutDown();
    for (const listener of this.unavailableListeners) listener(reason);
  }

  private pickFile(): void {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.lnp';
    input.addEventListener('change', () => {
      void this.sendPicked(input.files?.[0]);
    });
    input.click();
  }

  private pickSample(): void {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = SAMPLE_FILES;
    input.addEventListener('change', () => {
      this.sendSample(input.files?.[0]);
    });
    input.click();
  }

  private sendSample(file: File | undefined): void {
    if (file !== undefined) this.post({ kind: 'sample_file', file });
  }

  private async sendPicked(file: File | undefined): Promise<void> {
    if (file === undefined) return;
    const bytes = new Uint8Array(await file.arrayBuffer());
    this.post({ kind: 'picked', bytes }, [bytes.buffer]);
  }
}

function saveToDisk(name: string, file: Blob): void {
  const url = URL.createObjectURL(file);
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
}
