import init, { analyse_sample, stored_sample_matches } from '../../wasm/lp_web_core.js';
import type { SampleProblem } from '../generated/protocol.ts';
import type { Job, JobResult } from './sample-jobs.ts';

const PROBLEMS: readonly SampleProblem[] = [
  'not_audio',
  'too_long',
  'too_many_channels',
  'unusual_rate',
  'silent',
  'file_too_large',
  'out_of_memory',
  'decoder_failed',
  'cancelled',
  'storage_full',
  'kit_unavailable',
];

function problemNamed(name: string | undefined): SampleProblem {
  return PROBLEMS.find((problem) => problem === name) ?? 'decoder_failed';
}

function answer(result: JobResult, transfer: Transferable[] = []): void {
  postMessage(result, { transfer });
}

const ready = init();

async function carryOut(job: Job): Promise<void> {
  await ready;
  if (job.kind === 'verify') {
    answer({ kind: 'verified', matches: stored_sample_matches(job.bytes, job.key, job.frames, job.channels) });
    return;
  }
  const analysis = analyse_sample(job.name, job.bytes);
  const meta = analysis.meta();
  const hash = analysis.hash();
  if (meta === undefined || hash === undefined) {
    answer({ kind: 'failed', problem: problemNamed(analysis.problem()) });
    return;
  }
  const wav = analysis.take_wav();
  answer({ kind: 'analysed', meta, hash, wav }, [wav.buffer]);
}

async function carryOutOrFail(job: Job): Promise<void> {
  try {
    await carryOut(job);
  } catch {
    answer({ kind: 'failed', problem: 'decoder_failed' });
  }
}

addEventListener('message', (event: MessageEvent<Job>) => {
  void carryOutOrFail(event.data);
});
