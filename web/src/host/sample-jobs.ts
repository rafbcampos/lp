import type { SampleProblem } from '../generated/protocol.ts';

export type Job =
  | { readonly kind: 'analyse'; readonly name: string; readonly bytes: Uint8Array }
  | {
      readonly kind: 'verify';
      readonly key: string;
      readonly frames: number;
      readonly channels: number;
      readonly bytes: Uint8Array;
    };

export type JobResult =
  | { readonly kind: 'analysed'; readonly meta: string; readonly hash: string; readonly wav: Uint8Array }
  | { readonly kind: 'verified'; readonly matches: boolean }
  | { readonly kind: 'failed'; readonly problem: SampleProblem };

export interface JobWorker {
  post(job: Job): void;
  onResult(listener: (result: JobResult) => void): void;
  onCrash(listener: () => void): void;
  terminate(): void;
}

export type SpawnJobWorker = () => JobWorker;

interface Running {
  readonly cancellable: boolean;
  readonly worker: JobWorker;
  readonly finish: (result: JobResult) => void;
}

export class SampleJobs {
  private readonly spawn: SpawnJobWorker;
  private readonly timeoutMs: number;
  private readonly running = new Set<Running>();

  constructor(spawn: SpawnJobWorker, timeoutMs: number) {
    this.spawn = spawn;
    this.timeoutMs = timeoutMs;
  }

  run(job: Job): Promise<JobResult> {
    return new Promise((resolve) => {
      const worker = this.spawn();
      let finished = false;
      const timer = setTimeout(() => {
        running.finish({ kind: 'failed', problem: 'decoder_failed' });
      }, this.timeoutMs);
      const running: Running = {
        cancellable: job.kind === 'analyse',
        worker,
        finish: (result) => {
          if (finished) return;
          finished = true;
          clearTimeout(timer);
          worker.terminate();
          this.running.delete(running);
          resolve(result);
        },
      };
      this.running.add(running);
      worker.onResult(running.finish);
      worker.onCrash(() => {
        running.finish({ kind: 'failed', problem: 'decoder_failed' });
      });
      worker.post(job);
    });
  }

  cancel(): void {
    for (const running of this.running) {
      if (running.cancellable) running.finish({ kind: 'failed', problem: 'cancelled' });
    }
  }
}
