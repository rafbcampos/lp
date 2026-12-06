import { describe, expect, it } from 'vitest';

import { type AudioDevice, AudioHost, type EngineListener } from '../src/host/audio.ts';
import { BATCH_BYTES, BATCH_HEADER_BYTES, batchLength } from '../src/host/batch.ts';
import {
  LOST_BYTES,
  LOST_COMMAND_BATCHES_OFFSET,
  LOST_KIND,
  LOST_STAMPS_OFFSET,
  RECORD_HEADER_BYTES,
} from '../src/generated/records.ts';

class FakeDevice implements AudioDevice {
  readonly channel = new MessageChannel();
  readonly port = this.channel.port1;
  readonly links: MessagePort[] = [];
  closed = false;
  private fail: () => void = () => {};

  link(editor: MessagePort): void {
    this.links.push(editor);
  }

  latencySeconds(): number {
    return 0.02;
  }

  currentSeconds(): number {
    return 1;
  }

  wake(): void {}

  close(): void {
    this.closed = true;
    this.channel.port1.close();
  }

  onFailure(listener: () => void): void {
    this.fail = listener;
  }

  breakDown(): void {
    this.fail();
  }
}

class Listener implements EngineListener {
  starts = 0;
  engineStarted(): void {
    this.starts += 1;
  }
  replied(): void {}
  outputLatencyChanged(): void {}
}

function hostOpening(...outcomes: (FakeDevice | 'fails' | 'throws')[]) {
  const listener = new Listener();
  let attempts = 0;
  const host = new AudioHost(listener, () => {
    const outcome = outcomes[attempts];
    attempts += 1;
    if (outcome === 'throws') throw new Error('no audio at all');
    return outcome instanceof FakeDevice
      ? Promise.resolve(outcome)
      : Promise.reject(new Error('no audio'));
  });
  return { host, listener, attempts: () => attempts };
}

describe('starting audio', () => {
  it('opens one device however often it is asked', async () => {
    const { host, listener, attempts } = hostOpening(new FakeDevice());
    await Promise.all([host.start(), host.start()]);
    await host.start();
    expect(attempts()).toBe(1);
    expect(listener.starts).toBe(1);
    expect(host.running).toBe(true);
  });

  it.each(['fails', 'throws'] satisfies ('fails' | 'throws')[])(
    'can be tried again when opening %s',
    async (outcome) => {
      const { host, listener } = hostOpening(outcome, new FakeDevice());
      await expect(host.start()).rejects.toThrow('no audio');
      expect(host.running).toBe(false);
      await host.start();
      expect(listener.starts).toBe(1);
      expect(host.running).toBe(true);
    },
  );

  it('reports an engine that broke down and starts a new one when asked', async () => {
    const broken = new FakeDevice();
    const { host, listener } = hostOpening(broken, new FakeDevice());
    let failures = 0;
    host.onFailure(() => {
      failures += 1;
    });
    await host.start();
    broken.breakDown();
    expect(failures).toBe(1);
    expect(host.running).toBe(false);
    expect(broken.closed).toBe(true);
    await host.start();
    expect(listener.starts).toBe(2);
  });
});

describe('live notes', () => {
  it('reach the engine as one record in a batch', async () => {
    const device = new FakeDevice();
    const { host } = hostOpening(device);
    host.noteOn({ track: 1, row: 0, pitch: 60 }, 90);
    await host.start();
    const heard = new Promise<ArrayBuffer>((resolve) => {
      device.channel.port2.addEventListener('message', (event: MessageEvent<ArrayBuffer>) => {
        resolve(event.data);
      });
      device.channel.port2.start();
    });
    host.noteOn({ track: 2, row: 0, pitch: 64 }, 90);
    const batch = await heard;
    expect(batch.byteLength).toBe(BATCH_BYTES);
    const view = new DataView(batch);
    const record = new Uint8Array(batch, BATCH_HEADER_BYTES, batchLength(view));
    expect(Array.from(record)).toEqual([3, 0, 4, 0, 2, 0, 64, 90]);
    device.close();
  });
});

describe('what the engine could not keep', () => {
  it('is told to whoever asked, and the batch goes back to the engine', async () => {
    const device = new FakeDevice();
    const { host } = hostOpening(device);
    await host.start();
    const losses: { stamps: number; commandBatches: number }[] = [];
    host.onLoss((loss) => losses.push(loss));
    const returned = new Promise<number>((resolve) => {
      device.channel.port2.addEventListener('message', (event: MessageEvent<ArrayBuffer>) => {
        resolve(batchLength(new DataView(event.data)));
      });
      device.channel.port2.start();
    });
    const batch = new ArrayBuffer(BATCH_BYTES);
    const view = new DataView(batch);
    view.setUint32(0, RECORD_HEADER_BYTES + LOST_BYTES, true);
    view.setUint16(BATCH_HEADER_BYTES, LOST_KIND, true);
    view.setUint16(BATCH_HEADER_BYTES + 2, LOST_BYTES, true);
    view.setUint32(BATCH_HEADER_BYTES + RECORD_HEADER_BYTES + LOST_STAMPS_OFFSET, 7, true);
    view.setUint32(BATCH_HEADER_BYTES + RECORD_HEADER_BYTES + LOST_COMMAND_BATCHES_OFFSET, 2, true);
    device.channel.port2.postMessage(batch, [batch]);
    expect(await returned).toBe(0);
    expect(losses).toEqual([{ stamps: 7, commandBatches: 2 }]);
  });
});

describe('shutting down', () => {
  it('silences the engine for good without reporting a broken one', async () => {
    const device = new FakeDevice();
    const { host, attempts } = hostOpening(device, new FakeDevice());
    let failures = 0;
    host.onFailure(() => {
      failures += 1;
    });
    await host.start();
    host.shutDown();
    expect(device.closed).toBe(true);
    expect(host.running).toBe(false);
    await host.start();
    expect(attempts()).toBe(1);
    expect(failures).toBe(0);
  });

  it('closes a device that was still opening', async () => {
    const device = new FakeDevice();
    const { host, listener } = hostOpening(device);
    const starting = host.start();
    host.shutDown();
    await starting;
    expect(device.closed).toBe(true);
    expect(host.running).toBe(false);
    expect(listener.starts).toBe(0);
  });
});
