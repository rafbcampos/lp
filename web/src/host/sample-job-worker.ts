import type { Job, JobResult, JobWorker } from './sample-jobs.ts';

export const SAMPLE_JOB_MS = 60_000;

export function spawnSampleWorker(): JobWorker {
  const worker = new Worker(new URL('sample-worker.ts', import.meta.url), { type: 'module' });
  return {
    post: (job: Job) => {
      worker.postMessage(job, [job.bytes.buffer]);
    },
    onResult: (listener: (result: JobResult) => void) => {
      worker.addEventListener('message', (event: MessageEvent<JobResult>) => {
        listener(event.data);
      });
    },
    onCrash: (listener: () => void) => {
      worker.addEventListener('error', (event) => {
        event.preventDefault();
        listener();
      });
      worker.addEventListener('messageerror', listener);
    },
    terminate: () => {
      worker.terminate();
    },
  };
}
