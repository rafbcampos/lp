import { describe, expect, it } from 'vitest';

import { Journal } from '../src/host/journal.ts';
import type { FromCore } from '../src/host/links.ts';
import { FakeJournalFile } from './support/journal-file.ts';
import { type EditorCore, type Files, WorkerPort } from '../src/host/worker-port.ts';
import { type Job, type JobResult, type JobWorker, SampleJobs } from '../src/host/sample-jobs.ts';
import { SAMPLE_FILE_MOST_BYTES } from '../src/generated/records.ts';

const TONE: readonly number[] = [0.25, 0.5, -0.5, -0.25];

class FakeCore implements EditorCore {
  readonly calls: string[] = [];
  held: string[] = [];
  onDispatch: (json: string) => void = () => {};
  onKit: () => void = () => {};
  onSettle: () => void = () => {};

  waits = false;

  dispatch(json: string): boolean {
    this.calls.push(`dispatch ${json}`);
    this.onDispatch(json);
    return this.waits;
  }
  settle(): void {
    this.calls.push('settle');
    this.onSettle();
  }
  engine_reply(records: Uint8Array): void {
    this.calls.push(`reply ${Array.from(records).join()}`);
  }
  listed(keys: string[]): void {
    this.calls.push(`listed ${keys.join()}`);
  }
  list_failed(): void {
    this.calls.push('list failed');
  }
  read(key: string, bytes: Uint8Array): void {
    this.calls.push(`read ${key} ${Array.from(bytes).join()}`);
  }
  read_missing(key: string): void {
    this.calls.push(`missing ${key}`);
  }
  read_failed(key: string): void {
    this.calls.push(`read failed ${key}`);
  }
  written(key: string, ok: boolean): void {
    this.calls.push(`written ${key} ${ok}`);
  }
  replaced(to: string, ok: boolean): void {
    this.calls.push(`replaced ${to} ${ok}`);
  }
  deleted(key: string, ok: boolean): void {
    this.calls.push(`deleted ${key} ${ok}`);
  }
  file_picked(bytes: Uint8Array): void {
    this.calls.push(`picked ${bytes.length}`);
  }
  sample_analysed(meta: string): void {
    this.calls.push(`analysed ${meta}`);
  }
  kit_analysed(kit: string, files: string[], metas: string[]): void {
    this.calls.push(`kit ${kit} ${files.join()} ${metas.join()}`);
    this.onKit();
  }
  sample_failed(problem: string): void {
    this.calls.push(`failed ${problem}`);
  }
  storage_estimated(usage: number, quota: number): void {
    this.calls.push(`estimated ${usage} ${quota}`);
  }
  render_ready(run: number): void {
    this.calls.push(`render ${run}`);
  }
  state(): string[] {
    this.calls.push('state');
    return this.held;
  }
}

class FakeFiles implements Files {
  readonly log: string[] = [];
  readonly stored = new Map<string, Uint8Array>();
  failures = 0;
  slow = 0;

  private async step(name: string): Promise<void> {
    this.log.push(`${name} begins`);
    await new Promise((resolve) => {
      setTimeout(resolve, this.slow);
    });
    this.log.push(`${name} ends`);
    if (this.failures > 0) {
      this.failures -= 1;
      throw new Error('the disk said no');
    }
  }

  async list(): Promise<string[]> {
    await this.step('list');
    return [...this.stored.keys()];
  }
  async read(key: string): Promise<Uint8Array | null> {
    await this.step(`read ${key}`);
    return this.stored.get(key) ?? null;
  }
  async write(key: string, bytes: Uint8Array): Promise<void> {
    await this.step(`write ${key}`);
    this.stored.set(key, bytes);
  }
  async replace(from: string, to: string): Promise<void> {
    await this.step(`replace ${from} ${to}`);
  }
  async delete(key: string): Promise<void> {
    await this.step(`delete ${key}`);
  }
}

class FakeDecoder implements JobWorker {
  private result: (result: JobResult) => void = () => {};
  private crash: () => void = () => {};
  private readonly matches: (key: string) => boolean;

  constructor(matches: (key: string) => boolean) {
    this.matches = matches;
  }

  post(job: Job): void {
    queueMicrotask(() => {
      if (job.kind === 'verify') {
        this.result({ kind: 'verified', matches: this.matches(job.key) });
      } else if (job.name.endsWith('.txt')) {
        this.result({ kind: 'failed', problem: 'not_audio' });
      } else if (job.name.endsWith('crash.wav')) {
        this.crash();
      } else {
        const hash = String(job.bytes.length).padStart(64, '0');
        this.result({ kind: 'analysed', meta: `meta ${job.name}`, hash, wav: job.bytes });
      }
    });
  }
  onResult(listener: (result: JobResult) => void): void {
    this.result = listener;
  }
  onCrash(listener: () => void): void {
    this.crash = listener;
  }
  terminate(): void {}
}

function rig(
  intact: (key: string) => boolean = () => true,
  estimate: () => Promise<{ usage: number; quota: number } | null> = () => Promise.resolve({ usage: 10, quota: 1_000 }),
) {
  const core = new FakeCore();
  const files = new FakeFiles();
  const posted: FromCore[] = [];
  const journalFile = new FakeJournalFile();
  const deferred: (() => void)[] = [];
  const port = new WorkerPort({
    createCore: () => core,
    files,
    fetchKitFile: (path: string) => {
      if (path.endsWith('missing.wav')) return Promise.reject(new Error('not served'));
      if (path.endsWith('tone.wav')) return Promise.resolve(storedWav(TONE));
      return Promise.resolve(Uint8Array.from(path, (letter) => letter.charCodeAt(0) % 7));
    },
    jobs: new SampleJobs(() => new FakeDecoder(intact), 1_000),
    estimate,
    journal: new Journal(() => Promise.resolve(journalFile)),
    post: (message) => posted.push(message),
    later: (run) => deferred.push(run),
    listRetryMs: 1,
  });
  return { core, files, journalFile, posted, port, deferred };
}

describe('the journal', () => {
  it('holds a change before any file work begins and is recovered before the list is read', async () => {
    const before = rig();
    before.port.list();
    await before.port.settled();
    before.files.log.length = 0;
    before.port.journal('song', Uint8Array.from([7]));
    expect(before.files.log).toEqual([]);

    const after = rig();
    after.journalFile.bytes = before.journalFile.bytes;
    after.port.list();
    await after.port.settled();
    expect(after.files.log.indexOf('replace song.tmp song ends')).toBeGreaterThan(-1);
    expect(after.files.log.indexOf('replace song.tmp song ends')).toBeLessThan(
      after.files.log.indexOf('list begins'),
    );
  });
});

describe('storage requests', () => {
  it('are carried out one at a time in the order asked', async () => {
    const { core, files, port } = rig();
    files.slow = 3;
    port.write('a.tmp', Uint8Array.from([1]));
    port.replace('a.tmp', 'a');
    port.read('a.tmp');
    await port.settled();
    expect(files.log).toEqual([
      'write a.tmp begins',
      'write a.tmp ends',
      'replace a.tmp a begins',
      'replace a.tmp a ends',
      'read a.tmp begins',
      'read a.tmp ends',
    ]);
    expect(core.calls).toEqual(['written a.tmp true', 'replaced a true', 'read a.tmp 1']);
  });

  it('report each kind of failure and go on with the next request', async () => {
    const { core, files, port } = rig();
    files.failures = 4;
    port.write('a', Uint8Array.from([1]));
    port.replace('a', 'b');
    port.read('c');
    port.remove('d');
    port.read('e');
    await port.settled();
    expect(core.calls).toEqual([
      'written a false',
      'replaced b false',
      'read failed c',
      'deleted d false',
      'missing e',
    ]);
  });

  it('keep their own copy of bytes the editor only lends for the call', async () => {
    const before = rig();
    before.port.list();
    await before.port.settled();
    const lent = Uint8Array.from([1, 2, 3]);
    before.port.journal('song', lent);
    before.port.write('song.tmp', lent);
    lent.fill(9);
    before.port.journal('other', Uint8Array.from([4]));
    await before.port.settled();
    expect(before.files.stored.get('song.tmp')).toEqual(Uint8Array.from([1, 2, 3]));

    const after = rig();
    after.journalFile.bytes = before.journalFile.bytes;
    after.port.list();
    await after.port.settled();
    expect(after.files.stored.get('song.tmp')).toEqual(Uint8Array.from([1, 2, 3]));
  });

  it('tell a removed key from one that could not be removed', async () => {
    const { core, port } = rig();
    port.remove('a');
    await port.settled();
    expect(core.calls).toEqual(['deleted a true']);
  });
});

describe('listing the stored songs', () => {
  it('is tried again when it fails', async () => {
    const { core, files, port } = rig();
    files.stored.set('song-1.json', Uint8Array.from([1]));
    files.failures = 2;
    port.list();
    await port.settled();
    expect(core.calls).toEqual(['listed song-1.json']);
  });

  it('is given up after a few tries', async () => {
    const { core, files, port } = rig();
    files.failures = 1000;
    port.list();
    await port.settled();
    expect(core.calls).toEqual(['list failed']);
    expect(files.log.length).toBeLessThan(20);
  });
});

describe('messages from the page', () => {
  it('reach the editor, and its events come back in one message per call', () => {
    const { core, port, posted } = rig();
    core.onDispatch = () => {
      port.event('{"a":1}', false);
      port.event('{"b":2}', false);
    };
    port.receive({ kind: 'action', json: '{"type":"play"}' });
    expect(core.calls).toEqual(['dispatch {"type":"play"}']);
    expect(posted).toEqual([{ kind: 'events', events: ['{"a":1}', '{"b":2}'] }]);
  });

  it('leave a turn the editor holds back to be applied once, after the messages already waiting', () => {
    const { core, port, posted, deferred } = rig();
    core.waits = true;
    core.onSettle = () => {
      port.event('{"turned":3}', false);
    };
    for (const value of [1, 2, 3]) port.receive({ kind: 'action', json: `{"turn":${value}}` });
    expect(posted).toEqual([]);
    expect(deferred.length).toBe(1);
    for (const run of deferred.splice(0)) run();
    expect(core.calls).toEqual(['dispatch {"turn":1}', 'dispatch {"turn":2}', 'dispatch {"turn":3}', 'settle']);
    expect(posted).toEqual([{ kind: 'events', events: ['{"turned":3}'] }]);

    port.receive({ kind: 'action', json: '{"turn":4}' });
    expect(deferred.length).toBe(1);
  });

  it('apply at once whatever the editor does not hold back', () => {
    const { port, deferred } = rig();
    port.receive({ kind: 'action', json: '{"type":"play"}' });
    port.tick(5);
    expect(deferred).toEqual([]);
  });

  it('give an agent only the events its own actions caused', () => {
    const { core, port, posted, deferred } = rig();
    core.waits = true;
    port.receive({ kind: 'action', json: '{"turn":1}' });
    core.waits = false;
    core.onSettle = () => {
      port.event('{"turned":1}', false);
    };
    core.onDispatch = () => {
      port.event('{"played":true}', false);
    };
    port.receive({ kind: 'agent_act', call: 9, actions: ['{"type":"play"}'] });
    expect(posted).toEqual([
      { kind: 'events', events: ['{"turned":1}'] },
      { kind: 'events', events: ['{"played":true}'] },
      { kind: 'agent_acted', call: 9, events: ['{"played":true}'] },
    ]);
    expect(deferred.length).toBe(1);
  });

  it('of a running engine ask the editor for everything, once the link is there', async () => {
    const { core, port } = rig();
    const { port1, port2 } = new MessageChannel();
    const heard = new Promise<number>((resolve) => {
      port1.addEventListener('message', (event: MessageEvent<ArrayBuffer>) => {
        resolve(event.data.byteLength);
      });
      port1.start();
    });
    core.onDispatch = () => {
      port.engine(Uint8Array.from([7, 0, 0, 0]));
    };
    port.receive({ kind: 'engine', port: port2 });
    expect(core.calls).toEqual(['dispatch {"type":"engine_ready"}']);
    expect(await heard).toBeGreaterThan(4);
    port1.close();
  });

  it('pass time on as ticks', () => {
    const { core, port } = rig();
    port.tick(1234.6);
    expect(core.calls).toEqual(['dispatch {"type":"tick","now_ms":1235}']);
  });
});

async function bytesOf(posted: FromCore[]): Promise<number[][]> {
  const files = posted.flatMap((message) => (message.kind === 'save' ? [message.file] : []));
  return Promise.all(files.map(async (file) => Array.from(new Uint8Array(await file.arrayBuffer()))));
}

describe('a file made in pieces', () => {
  it('is saved whole, with its header first, once it is finished', async () => {
    const { port, posted } = rig();
    port.appendFile(Uint8Array.from([1, 2]));
    port.appendFile(Uint8Array.from([3]));
    expect(posted).toEqual([]);
    port.finishFile('song.wav', Uint8Array.from([9]));
    expect(posted[0]).toMatchObject({ kind: 'save', name: 'song.wav' });
    expect(await bytesOf(posted)).toEqual([[9, 1, 2, 3]]);
  });

  it('leaves nothing for the next one after being discarded or finished', async () => {
    const { port, posted } = rig();
    port.appendFile(Uint8Array.from([1]));
    port.discardFile();
    port.appendFile(Uint8Array.from([2]));
    port.finishFile('a.wav', Uint8Array.from([]));
    port.finishFile('b.wav', Uint8Array.from([]));
    expect(await bytesOf(posted)).toEqual([[2], []]);
  });

  it('is rendered between messages, so the editor still answers', async () => {
    const { core, port } = rig();
    port.renderNext(7);
    port.receive({ kind: 'action', json: 'cancel' });
    expect(core.calls).toEqual(['dispatch cancel']);
    await new Promise((resolve) => {
      setTimeout(resolve, 5);
    });
    expect(core.calls).toEqual(['dispatch cancel', 'render 7']);
  });
});

describe('a turn from the agent', () => {
  it('is dispatched in order and answered with exactly the events it caused', () => {
    const { core, port, posted } = rig();
    port.event('{"earlier":1}', false);
    core.onDispatch = (json) => {
      port.event(`{"after":${json}}`, json === '"asks"');
    };
    port.receive({ kind: 'agent_act', call: 7, actions: ['"edits"', '"asks"'] });
    const caused = ['{"after":"edits"}', '{"after":"asks"}'];
    expect(core.calls).toEqual(['dispatch "edits"', 'dispatch "asks"']);
    expect(posted).toEqual([
      { kind: 'events', events: ['{"earlier":1}'] },
      { kind: 'events', events: caused },
      { kind: 'agent_acted', call: 7, events: caused },
    ]);
  });

  it('is answered even when it caused nothing', () => {
    const { port, posted } = rig();
    port.receive({ kind: 'agent_act', call: 2, actions: [] });
    expect(posted).toEqual([{ kind: 'agent_acted', call: 2, events: [] }]);
  });

  it('hears later what became of its request, beside the screen', () => {
    const { core, port, posted } = rig();
    core.onDispatch = () => {
      port.event('{"song_list":1}', false);
      port.event('{"answered":1}', true);
    };
    port.receive({ kind: 'action', json: '"approve"' });
    expect(posted).toEqual([
      { kind: 'events', events: ['{"song_list":1}', '{"answered":1}'] },
      { kind: 'agent_news', events: ['{"answered":1}'] },
    ]);
  });

  it('reads the state without the screen hearing of it', () => {
    const { core, port, posted } = rig();
    core.held = ['{"catalog":1}', '{"song":2}'];
    port.receive({ kind: 'agent_state', call: 4 });
    expect(core.calls).toEqual(['state']);
    expect(posted).toEqual([{ kind: 'agent_state', call: 4, events: core.held }]);
  });
});

function storedWav(values: readonly number[]): Uint8Array {
  const data = values.length * 4;
  const bytes = new Uint8Array(44 + data);
  const view = new DataView(bytes.buffer);
  const word = (at: number, text: string): void => {
    for (let i = 0; i < 4; i++) view.setUint8(at + i, text.charCodeAt(i));
  };
  word(0, 'RIFF');
  view.setUint32(4, 36 + data, true);
  word(8, 'WAVE');
  word(12, 'fmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 3, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, 48_000, true);
  view.setUint32(28, 192_000, true);
  view.setUint16(32, 4, true);
  view.setUint16(34, 32, true);
  word(36, 'data');
  view.setUint32(40, data, true);
  values.forEach((value, index) => {
    view.setFloat32(44 + index * 4, value, true);
  });
  return bytes;
}

describe('samples', () => {
  it('are read from storage and sent to the engine one batch at a time, each after the last came back', async () => {
    const { files, port, posted } = rig();
    const { port1, port2 } = new MessageChannel();
    const arrived: number[] = [];
    port2.addEventListener('message', (event: MessageEvent<ArrayBuffer>) => {
      arrived.push(new DataView(event.data).getUint32(0, true));
      port2.postMessage(event.data, [event.data]);
    });
    port2.start();
    port.receive({ kind: 'engine', port: port1 });
    files.stored.set('blobs/abc', storedWav(Array.from({ length: 2_000 }, (_, i) => i / 2_000)));
    port.uploadSample(3, 'blobs/abc', 2_000, 1);
    await port.settled();
    await expect.poll(() => arrived.length).toBe(3);
    const progress = posted.flatMap((message) => (message.kind === 'upload' ? [message.sentFrames] : []));
    expect(progress).toEqual([960, 1_920, 2_000]);
    port1.close();
  });

  it('asked for before the engine is there, are sent once it connects', async () => {
    const { files, port } = rig();
    files.stored.set('blobs/abc', storedWav(Array.from({ length: 2_000 }, (_, i) => i / 2_000)));
    port.uploadSample(3, 'blobs/abc', 2_000, 1);
    await port.settled();
    const { port1, port2 } = new MessageChannel();
    const arrived: number[] = [];
    port2.addEventListener('message', (event: MessageEvent<ArrayBuffer>) => {
      arrived.push(new DataView(event.data).getUint32(0, true));
      port2.postMessage(event.data, [event.data]);
    });
    port2.start();
    port.receive({ kind: 'engine', port: port1 });
    await expect.poll(() => arrived.length).toBeGreaterThanOrEqual(3);
    port1.close();
  });

  it('are not sent when what storage holds is not the sample asked for, and the person is told', async () => {
    const { files, port, posted } = rig((key) => key !== 'blobs/tampered');
    files.stored.set('blobs/abc', storedWav([0.5, 0.5]));
    files.stored.set('blobs/tampered', storedWav([0.5, 0.5]));
    port.uploadSample(3, 'blobs/abc', 3, 1);
    port.uploadSample(4, 'blobs/none', 2, 1);
    port.uploadSample(5, 'blobs/tampered', 2, 1);
    await port.settled();
    expect(posted.filter((message) => message.kind === 'upload')).toEqual([]);
    const damaged = posted.flatMap((message) => (message.kind === 'sample_damaged' ? [message.sample] : []));
    expect(damaged).toEqual([3, 4, 5]);
  });

  it('a picked file is analysed off the editor and its audio stored only when the editor asks', async () => {
    const { core, files, port } = rig();
    port.receive({ kind: 'sample_file', file: new File([new Uint8Array(12)], 'break.wav') });
    await expect.poll(() => core.calls).toContain('analysed meta break.wav');
    const key = `blobs/${'12'.padStart(64, '0')}`;
    expect(files.stored.has(key)).toBe(false);
    port.keepSample(key);
    await port.settled();
    expect(files.stored.get(key)?.length).toBe(12);
    expect(core.calls).toContain(`written ${key} true`);
  });

  it('an import the editor takes without storing anything, or refuses, ends its progress', async () => {
    const { core, port, posted } = rig();
    port.receive({ kind: 'sample_file', file: new File([new Uint8Array(12)], 'again.wav') });
    await expect.poll(() => core.calls).toContain('analysed meta again.wav');
    const stages = posted.flatMap((message) => (message.kind === 'import' ? [message.stage] : []));
    expect(stages.at(-1)).toBe('finished');
  });

  it('a file past the size any sample needs is refused before it is read', async () => {
    const { core, port } = rig();
    const huge = new File([new Uint8Array(SAMPLE_FILE_MOST_BYTES + 1)], 'huge.wav');
    port.receive({ kind: 'sample_file', file: huge });
    await expect.poll(() => core.calls).toContain('failed file_too_large');
    expect(core.calls.some((call) => call.startsWith('analysed'))).toBe(false);
  });

  it('a file that is not audio, or one that brings the decoder down, is refused with its reason', async () => {
    const { core, port } = rig();
    port.receive({ kind: 'sample_file', file: new File(['words'], 'notes.txt') });
    await expect.poll(() => core.calls).toContain('failed not_audio');
    port.receive({ kind: 'sample_file', file: new File([new Uint8Array(4)], 'crash.wav') });
    await expect.poll(() => core.calls).toContain('failed decoder_failed');
  });

  it('nothing is kept that the editor did not ask for', () => {
    const { core, port } = rig();
    port.keepSample('blobs/never-analysed');
    expect(core.calls).toContain('written blobs/never-analysed false');
  });

  it('a kit is fetched and analysed file by file and handed to the editor whole, or not at all', async () => {
    const { core, port } = rig();
    port.fetchKit('k', ['k/a.wav', 'k/bc.wav']);
    await expect.poll(() => core.calls.find((call) => call.startsWith('kit'))).toBeDefined();
    expect(core.calls.find((call) => call.startsWith('kit'))).toBe('kit k k/a.wav,k/bc.wav meta k/a.wav,meta k/bc.wav');
    const failing = rig();
    failing.port.fetchKit('k', ['k/a.wav', 'k/missing.wav']);
    await expect.poll(() => failing.core.calls).toContain('failed kit_unavailable');
    expect(failing.core.calls.some((call) => call.startsWith('kit'))).toBe(false);
  });

  it('a kit that is only heard reaches the engine from what was fetched, and nothing is stored', async () => {
    const { core, files, port, posted } = rig();
    const { port1, port2 } = new MessageChannel();
    port2.addEventListener('message', (event: MessageEvent<ArrayBuffer>) => {
      port2.postMessage(event.data, [event.data]);
    });
    port2.start();
    port.receive({ kind: 'engine', port: port1 });
    const key = `blobs/${String(storedWav(TONE).length).padStart(64, '0')}`;
    core.onKit = () => {
      port.uploadSample(3, key, TONE.length, 1);
    };
    port.fetchKit('k', ['k/tone.wav']);
    await expect.poll(() => posted.flatMap((message) => (message.kind === 'upload' ? [message.sentFrames] : []))).toEqual([
      TONE.length,
    ]);
    expect(posted.some((message) => message.kind === 'sample_damaged')).toBe(false);
    expect(files.stored.has(key)).toBe(false);
    port1.close();
  });

  it('a kit asked for while another is still being fetched takes its place, and the first says nothing', async () => {
    const { core, port } = rig();
    port.fetchKit('first', ['first/a.wav', 'first/missing.wav']);
    port.fetchKit('second', ['second/bc.wav']);
    await expect.poll(() => core.calls.find((call) => call.startsWith('kit'))).toBe('kit second second/bc.wav meta second/bc.wav');
    await port.settled();
    expect(core.calls.some((call) => call.startsWith('failed'))).toBe(false);
    expect(core.calls.some((call) => call.startsWith('kit first'))).toBe(false);
  });

  it('an estimate the browser cannot give, or that throws, tells the editor nothing and takes nothing down', async () => {
    const rigs = [() => Promise.resolve(null), () => Promise.reject(new Error('no estimate here'))].map((failing) =>
      rig(() => true, failing),
    );
    for (const { port } of rigs) port.estimateStorage();
    await new Promise((resolve) => setTimeout(resolve, 10));
    for (const { core } of rigs) expect(core.calls.some((call) => call.startsWith('estimated'))).toBe(false);
  });

  it('the storage estimate reaches the editor', async () => {
    const { core, port } = rig();
    port.estimateStorage();
    await expect.poll(() => core.calls).toContain('estimated 10 1000');
  });
});
