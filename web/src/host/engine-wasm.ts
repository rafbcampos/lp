interface EngineExports extends WebAssembly.Exports {
  readonly memory: WebAssembly.Memory;
  lp_start(): void;
  lp_max_frames(): number;
  lp_left_ptr(): number;
  lp_right_ptr(): number;
  lp_command_ptr(): number;
  lp_command_capacity(): number;
  lp_reply_ptr(): number;
  lp_reply_capacity(): number;
  lp_push(length: number): void;
  lp_process(frames: number): number;
  lp_drain(): number;
  lp_set_load(shareOfRealTime: number): void;
}

const FUNCTION_EXPORTS = [
  'lp_start',
  'lp_max_frames',
  'lp_left_ptr',
  'lp_right_ptr',
  'lp_command_ptr',
  'lp_command_capacity',
  'lp_reply_ptr',
  'lp_reply_capacity',
  'lp_push',
  'lp_process',
  'lp_drain',
  'lp_set_load',
];

function isEngine(exports: WebAssembly.Exports): exports is EngineExports {
  return (
    exports['memory'] instanceof WebAssembly.Memory &&
    FUNCTION_EXPORTS.every((name) => typeof exports[name] === 'function')
  );
}

export class WasmEngine {
  readonly maxFrames: number;
  readonly left: Float32Array;
  readonly right: Float32Array;
  readonly replies: Uint8Array;

  private readonly commands: Uint8Array;
  private readonly exports: EngineExports;

  constructor(wasm: BufferSource) {
    const { exports } = new WebAssembly.Instance(new WebAssembly.Module(wasm), {});
    if (!isEngine(exports)) throw new Error('the engine module lacks an export');
    exports.lp_start();
    const buffer = exports.memory.buffer;
    this.exports = exports;
    this.maxFrames = exports.lp_max_frames();
    this.left = new Float32Array(buffer, exports.lp_left_ptr(), this.maxFrames);
    this.right = new Float32Array(buffer, exports.lp_right_ptr(), this.maxFrames);
    this.commands = new Uint8Array(
      buffer,
      exports.lp_command_ptr(),
      exports.lp_command_capacity(),
    );
    this.replies = new Uint8Array(buffer, exports.lp_reply_ptr(), exports.lp_reply_capacity());
  }

  get commandCapacity(): number {
    return this.commands.length;
  }

  push(records: Uint8Array): boolean {
    const fits = records.length <= this.commands.length;
    if (fits) this.commands.set(records);
    this.exports.lp_push(records.length);
    return fits;
  }

  process(frames: number): number {
    return this.exports.lp_process(frames);
  }

  drain(): number {
    return this.exports.lp_drain();
  }

  setLoad(shareOfRealTime: number): void {
    this.exports.lp_set_load(shareOfRealTime);
  }
}
