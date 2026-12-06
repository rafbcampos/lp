import { describe, expect, it } from 'vitest';

import type { PlaySurface } from '../src/generated/protocol.ts';
import { type MidiAccessPort, type MidiDevice, MidiPort, type MidiMessageListener } from '../src/host/midi.ts';

class FakeDevice implements MidiDevice {
  readonly id: string;
  readonly name: string;
  private readonly listeners = new Set<MidiMessageListener>();

  constructor(id: string, name = id) {
    this.id = id;
    this.name = name;
  }

  onMessage(listener: MidiMessageListener): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  send(...bytes: number[]): void {
    for (const listener of this.listeners) listener(Uint8Array.from(bytes), 100);
  }

  get heardBy(): number {
    return this.listeners.size;
  }
}

class FakeAccess implements MidiAccessPort {
  private plugged: readonly FakeDevice[];
  private changed: () => void = () => {};

  constructor(present: readonly FakeDevice[]) {
    this.plugged = present;
  }

  devices(): readonly MidiDevice[] {
    return this.plugged;
  }

  onChange(listener: () => void): void {
    this.changed = listener;
  }

  plug(devices: readonly FakeDevice[]): void {
    this.plugged = devices;
    this.changed();
  }
}

function surface(track: number, midi: PlaySurface['midi']): PlaySurface {
  return {
    track,
    kind: 'keys',
    bank: null,
    pads: [],
    velocity: 100,
    scale_lock: true,
    octave: 0,
    can_shift_down: true,
    can_shift_up: true,
    midi,
  };
}

const KEYS = surface(1, [
  { note: 60, row: 0, pitch: 60 },
  { note: 61, row: 0, pitch: 60 },
  { note: 62, row: 0, pitch: 62 },
]);
const PADS = surface(0, [{ note: 36, row: 0, pitch: 36 }, { note: 37, row: 1, pitch: 36 }]);

async function plugged(...devices: FakeDevice[]) {
  const heard: string[] = [];
  const frames: (() => void)[] = [];
  const access = new FakeAccess(devices);
  const port = new MidiPort(
    {
      pressed: (holder, note) => {
        heard.push(`+${holder} ${note.track}/${note.row}/${note.pitch} v${note.velocity}`);
      },
      released: (holder) => {
        heard.push(`-${holder}`);
      },
      turned: (controller, value, atMs) => {
        heard.push(`cc${controller}=${value}@${atMs}`);
      },
      devicesChanged: () => {},
    },
    { open: () => Promise.resolve(access), nextFrame: (run) => frames.push(run) },
  );
  port.setSurface(KEYS);
  await port.start();
  const frame = (): void => {
    for (const run of frames.splice(0)) run();
  };
  return { port, access, heard, frame };
}

describe('MIDI notes', () => {
  it('plays the key the surface gives each note, with its velocity', async () => {
    const keyboard = new FakeDevice('k');
    const { heard } = await plugged(keyboard);
    keyboard.send(0x90, 61, 88);
    keyboard.send(0x80, 61, 0);
    expect(heard).toEqual(['+midi:k:0:61 1/0/60 v88', '-midi:k:0:61']);
  });

  it('treats a note-on without velocity as a note-off', async () => {
    const keyboard = new FakeDevice('k');
    const { heard } = await plugged(keyboard);
    keyboard.send(0x91, 60, 1);
    keyboard.send(0x91, 60, 0);
    expect(heard).toEqual(['+midi:k:1:60 1/0/60 v1', '-midi:k:1:60']);
  });

  it('ignores notes the surface does not offer and messages it does not know', async () => {
    const keyboard = new FakeDevice('k');
    const { heard, frame } = await plugged(keyboard);
    keyboard.send(0x90, 99, 100);
    keyboard.send(0x80, 99, 0);
    keyboard.send(0xe0, 0, 64);
    keyboard.send(0xf8);
    keyboard.send();
    keyboard.send(0x90, 60);
    frame();
    expect(heard).toEqual([]);
  });

  it('releases a held note after the surface has changed', async () => {
    const keyboard = new FakeDevice('k');
    const { port, heard } = await plugged(keyboard);
    keyboard.send(0x90, 60, 70);
    port.setSurface(PADS);
    keyboard.send(0x90, 37, 70);
    keyboard.send(0x80, 60, 0);
    expect(heard).toEqual(['+midi:k:0:60 1/0/60 v70', '+midi:k:0:37 0/1/36 v70', '-midi:k:0:60']);
  });

  it('releases everything on all-notes-off and when the device goes away', async () => {
    const one = new FakeDevice('a');
    const two = new FakeDevice('b');
    const { access, heard } = await plugged(one, two);
    one.send(0x90, 60, 70);
    two.send(0x90, 62, 70);
    one.send(0xb0, 123, 0);
    access.plug([one]);
    expect(heard.slice(2)).toEqual(['-midi:a:0:60', '-midi:b:0:62']);
    expect(two.heardBy).toBe(0);
  });
});

describe('MIDI controllers', () => {
  it('sends the newest value of each controller once per frame', async () => {
    const knobs = new FakeDevice('k');
    const { heard, frame } = await plugged(knobs);
    knobs.send(0xb0, 74, 10);
    knobs.send(0xb0, 74, 12);
    knobs.send(0xb0, 7, 90);
    expect(heard).toEqual([]);
    frame();
    expect(heard).toEqual(['cc74=12@100', 'cc7=90@100']);
    frame();
    knobs.send(0xb0, 74, 13);
    frame();
    expect(heard).toEqual(['cc74=12@100', 'cc7=90@100', 'cc74=13@100']);
  });
});

describe('MIDI devices', () => {
  it('lists devices and listens to each once however often they change', async () => {
    const keyboard = new FakeDevice('k', 'Little keys');
    const { port, access, heard } = await plugged(keyboard);
    access.plug([keyboard]);
    await port.start();
    keyboard.send(0x90, 60, 70);
    expect(port.devices()).toEqual(['Little keys']);
    expect(heard).toHaveLength(1);
  });

  it('says when the browser has no MIDI or refuses it, and can be asked again', async () => {
    let refusals = 1;
    const port = new MidiPort(
      { pressed: () => {}, released: () => {}, turned: () => {}, devicesChanged: () => {} },
      {
        open: () => {
          refusals -= 1;
          return refusals >= 0 ? Promise.reject(new Error('denied')) : Promise.resolve(new FakeAccess([]));
        },
        nextFrame: () => {},
      },
    );
    expect(port.state).toBe('off');
    await port.start();
    expect(port.state).toBe('refused');
    await port.start();
    expect(port.state).toBe('on');
  });
});
