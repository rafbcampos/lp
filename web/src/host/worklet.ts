import { BATCH_HEADER_BYTES, batchLength, setBatchLength } from './batch.ts';
import type { EngineLink } from './links.ts';
import { WasmEngine } from './engine-wasm.ts';
import { LoadMeter, workletClock } from './load.ts';
import { ReplyBatches } from './reply-batches.ts';

const PROCESSOR_NAME = 'lp-engine';
const INITIAL_POOL = 12;

class EngineProcessor extends AudioWorkletProcessor {
  private readonly engine: WasmEngine;
  private readonly replies: ReplyBatches;
  private readonly meter = new LoadMeter(workletClock());

  constructor(options: EngineProcessorOptions) {
    super();
    this.engine = new WasmEngine(options.processorOptions.wasm);
    this.replies = new ReplyBatches(this.engine, INITIAL_POOL, (buffer, transfer) => {
      this.port.postMessage(buffer, transfer);
    });
    this.port.addEventListener('message', (event: MessageEvent<EngineLink | ArrayBuffer>) => {
      if (event.data instanceof ArrayBuffer) this.receiveFromPage(event.data);
      else this.linkEditor(event.data.editor);
    });
    this.port.start();
  }

  private linkEditor(editor: MessagePort): void {
    editor.addEventListener('message', (event: MessageEvent<ArrayBuffer>) => {
      this.apply(event.data);
      editor.postMessage(event.data, [event.data]);
    });
    editor.start();
  }

  private receiveFromPage(buffer: ArrayBuffer): void {
    const carriedCommands = this.apply(buffer);
    if (carriedCommands) this.port.postMessage(buffer, [buffer]);
    else this.replies.give(buffer);
  }

  private apply(buffer: ArrayBuffer): boolean {
    const view = new DataView(buffer);
    const length = batchLength(view);
    if (length === 0) return false;
    this.engine.push(new Uint8Array(buffer, BATCH_HEADER_BYTES, length));
    setBatchLength(view, 0);
    return true;
  }

  override process(_inputs: Float32Array[][], outputs: Float32Array[][]): boolean {
    const output = outputs[0];
    const left = output?.[0];
    if (left === undefined) return true;
    const right = output?.[1];

    const engine = this.engine;
    this.meter.begin();
    let done = 0;
    while (done < left.length) {
      const count = engine.process(left.length - done);
      if (count === 0) break;
      if (count === engine.maxFrames) {
        left.set(engine.left, done);
        right?.set(engine.right, done);
      } else {
        for (let i = 0; i < count; i++) {
          left[done + i] = engine.left[i] ?? 0;
          if (right !== undefined) right[done + i] = engine.right[i] ?? 0;
        }
      }
      done += count;
    }
    const load = this.meter.end((left.length * 1000) / sampleRate);
    if (load !== null) engine.setLoad(load);

    this.replies.send();
    return true;
  }
}

registerProcessor(PROCESSOR_NAME, EngineProcessor);
