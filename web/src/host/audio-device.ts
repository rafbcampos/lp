import { SAMPLE_RATE } from '../generated/records.ts';
import wasmUrl from '../../wasm/lp_web_engine.wasm?url';
import type { AudioDevice } from './audio.ts';
import workletUrl from './worklet.ts?worker&url';

const PROCESSOR_NAME = 'lp-engine';

async function loadEngine(): Promise<ArrayBuffer> {
  const response = await fetch(wasmUrl);
  if (!response.ok) throw new Error(`could not load the engine: ${response.status}`);
  return response.arrayBuffer();
}

class WebAudioDevice implements AudioDevice {
  readonly port: MessagePort;
  private readonly context: AudioContext;
  private readonly node: AudioWorkletNode;

  constructor(context: AudioContext, wasm: ArrayBuffer) {
    const options: EngineProcessorOptions = {
      numberOfInputs: 0,
      numberOfOutputs: 1,
      outputChannelCount: [2],
      processorOptions: { wasm },
    };
    this.context = context;
    this.node = new AudioWorkletNode(context, PROCESSOR_NAME, options);
    this.port = this.node.port;
    this.node.connect(context.destination);
    context.addEventListener('statechange', () => {
      this.wake();
    });
    void context.resume();
  }

  link(editor: MessagePort): void {
    this.port.postMessage({ editor }, [editor]);
  }

  latencySeconds(): number {
    return this.context.baseLatency + this.context.outputLatency;
  }

  currentSeconds(): number {
    return this.context.currentTime;
  }

  wake(): void {
    if (this.context.state === 'suspended') void this.context.resume();
  }

  close(): void {
    void this.context.close();
  }

  onFailure(listener: () => void): void {
    this.node.addEventListener('processorerror', listener);
  }
}

export async function openWebAudio(): Promise<AudioDevice> {
  if (navigator.audioSession !== undefined) navigator.audioSession.type = 'playback';
  const context = new AudioContext({ sampleRate: SAMPLE_RATE, latencyHint: 'interactive' });
  let opened = false;
  try {
    const [wasm] = await Promise.all([loadEngine(), context.audioWorklet.addModule(workletUrl)]);
    const device = new WebAudioDevice(context, wasm);
    opened = true;
    return device;
  } finally {
    if (!opened) void context.close();
  }
}
