import { describe, expect, it } from 'vitest';

import {
  type Job,
  type JobResult,
  type JobWorker,
  SampleJobs,
} from '../src/host/sample-jobs.ts';

class FakeWorker implements JobWorker {
  readonly jobs: Job[] = [];
  terminated = false;
  private result: (result: JobResult) => void = () => {};
  private crash: () => void = () => {};

  post(job: Job): void {
    this.jobs.push(job);
  }
  onResult(listener: (result: JobResult) => void): void {
    this.result = listener;
  }
  onCrash(listener: () => void): void {
    this.crash = listener;
  }
  terminate(): void {
    this.terminated = true;
  }
  answer(result: JobResult): void {
    this.result(result);
  }
  fall(): void {
    this.crash();
  }
}

function rig(timeoutMs = 1_000) {
  const workers: FakeWorker[] = [];
  const jobs = new SampleJobs(() => {
    const worker = new FakeWorker();
    workers.push(worker);
    return worker;
  }, timeoutMs);
  return { jobs, workers };
}

const analyse: Job = { kind: 'analyse', name: 'a.wav', bytes: new Uint8Array(4) };

describe('sample jobs', () => {
  it('run each job in a worker of its own that is let go once it answers', async () => {
    const { jobs, workers } = rig();
    const done = jobs.run(analyse);
    expect(workers).toHaveLength(1);
    workers[0]?.answer({ kind: 'analysed', meta: '{}', hash: 'ab', wav: new Uint8Array(2) });
    await expect(done).resolves.toEqual({ kind: 'analysed', meta: '{}', hash: 'ab', wav: new Uint8Array(2) });
    expect(workers[0]?.terminated).toBe(true);
  });

  it('turn a decoder that falls over into a refusal without touching anything else', async () => {
    const { jobs, workers } = rig();
    const done = jobs.run(analyse);
    workers[0]?.fall();
    await expect(done).resolves.toEqual({ kind: 'failed', problem: 'decoder_failed' });
    expect(workers[0]?.terminated).toBe(true);
  });

  it('stop a job that runs past its time', async () => {
    const { jobs, workers } = rig(5);
    const done = jobs.run(analyse);
    await expect(done).resolves.toEqual({ kind: 'failed', problem: 'decoder_failed' });
    expect(workers[0]?.terminated).toBe(true);
  });

  it('cancel every job that is running and answer each as cancelled', async () => {
    const { jobs, workers } = rig();
    const first = jobs.run(analyse);
    const second = jobs.run(analyse);
    jobs.cancel();
    await expect(first).resolves.toEqual({ kind: 'failed', problem: 'cancelled' });
    await expect(second).resolves.toEqual({ kind: 'failed', problem: 'cancelled' });
    expect(workers.every((worker) => worker.terminated)).toBe(true);
    workers[0]?.answer({ kind: 'analysed', meta: '{}', hash: 'ab', wav: new Uint8Array(2) });
    await expect(first).resolves.toEqual({ kind: 'failed', problem: 'cancelled' });
  });

  it('leave the check of a stored sample on its way to the engine running when an import is cancelled', async () => {
    const { jobs, workers } = rig();
    const check = jobs.run({ kind: 'verify', key: 'blobs/ab', frames: 1, channels: 1, bytes: new Uint8Array(4) });
    jobs.cancel();
    workers[0]?.answer({ kind: 'verified', matches: true });
    await expect(check).resolves.toEqual({ kind: 'verified', matches: true });
  });
});
