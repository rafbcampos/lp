import init, { Core } from '../../wasm/lp_web_core.js';
import type { FromCore, ToCore } from './links.ts';
import { Journal } from './journal.ts';
import { SAMPLE_JOB_MS, spawnSampleWorker } from './sample-job-worker.ts';
import { SampleJobs } from './sample-jobs.ts';
import { Storage, openPrivateDirectory, openPrivateJournal } from './storage.ts';
import { tickOnceOpen } from './ticks.ts';
import { WorkerPort } from './worker-port.ts';

const TICK_MS = 100;
const LIST_RETRY_MS = 1000;
const APP_LOCK = 'learn-and-play';
const LOCK_WAIT_MS = 2000;
const ENTROPY_WORDS = 2;

function post(message: FromCore, transfer: Transferable[] = []): void {
  postMessage(message, { transfer });
}

function holdAppLock(): Promise<void> {
  return new Promise((acquired) => {
    const notice = setTimeout(() => {
      post({ kind: 'unavailable', reason: 'other_tab' });
    }, LOCK_WAIT_MS);
    void navigator.locks.request(APP_LOCK, () => {
      clearTimeout(notice);
      acquired();
      return new Promise<never>(() => {});
    });
  });
}

async function open(): Promise<WorkerPort> {
  await init();
  await holdAppLock();
  return new WorkerPort({
    createCore: (port) => new Core(port, crypto.getRandomValues(new Uint32Array(ENTROPY_WORDS))),
    files: new Storage(openPrivateDirectory),
    fetchKitFile: async (path) => {
      const response = await fetch(new URL(`${import.meta.env.BASE_URL}kits/${path}`, location.origin));
      if (!response.ok) throw new Error(`kit file ${path}: ${response.status}`);
      return new Uint8Array(await response.arrayBuffer());
    },
    jobs: new SampleJobs(spawnSampleWorker, SAMPLE_JOB_MS),
    estimate: async () => {
      const estimate = await navigator.storage.estimate().catch(() => null);
      const usage = estimate?.usage;
      const quota = estimate?.quota;
      return usage === undefined || quota === undefined ? null : { usage, quota };
    },
    journal: new Journal(openPrivateJournal),
    post,
    later: (run) => {
      setTimeout(run);
    },
    listRetryMs: LIST_RETRY_MS,
  });
}

addEventListener('unhandledrejection', () => {
  post({ kind: 'unavailable', reason: 'failed' });
});

const ready = open();

async function receive(message: ToCore): Promise<void> {
  const port = await ready;
  port.receive(message);
}

addEventListener('message', (event: MessageEvent<ToCore>) => {
  void receive(event.data);
});

void tickOnceOpen(
  ready,
  (run) => setInterval(run, TICK_MS),
  (port) => {
    port.tick(performance.timeOrigin + performance.now());
  },
);
