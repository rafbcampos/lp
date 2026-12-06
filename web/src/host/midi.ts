import type { MidiKey, PlaySurface } from '../generated/protocol.ts';
import type { TrackNote } from './records.ts';

const STATUS_MASK = 0xf0;
const CHANNEL_MASK = 0x0f;
const NOTE_OFF = 0x80;
const NOTE_ON = 0x90;
const CONTROLLER = 0xb0;
const ALL_SOUND_OFF = 120;
const ALL_NOTES_OFF = 123;

export type MidiMessageListener = (bytes: Uint8Array, atMs: number) => void;
export type MidiState = 'off' | 'starting' | 'on' | 'refused';

export interface MidiDevice {
  readonly id: string;
  readonly name: string;
  onMessage(listener: MidiMessageListener): () => void;
}

export interface MidiAccessPort {
  devices(): readonly MidiDevice[];
  onChange(listener: () => void): void;
}

export interface MidiParts {
  readonly open: () => Promise<MidiAccessPort>;
  readonly nextFrame: (run: () => void) => void;
}

export interface MidiNote extends TrackNote {
  readonly velocity: number;
}

export interface MidiListener {
  pressed(holder: string, note: MidiNote): void;
  released(holder: string): void;
  turned(controller: number, value: number, atMs: number): void;
  devicesChanged(): void;
}

interface Turn {
  readonly value: number;
  readonly atMs: number;
}

interface Connection {
  readonly name: string;
  readonly disconnect: () => void;
}

export class MidiPort {
  state: MidiState = 'off';
  private readonly listener: MidiListener;
  private readonly parts: MidiParts;
  private readonly connections = new Map<string, Connection>();
  private readonly held = new Set<string>();
  private readonly turns = new Map<number, Turn>();
  private track: number | null = null;
  private keys = new Map<number, MidiKey>();

  constructor(listener: MidiListener, parts: MidiParts) {
    this.listener = listener;
    this.parts = parts;
  }

  async start(): Promise<void> {
    if (this.state === 'on' || this.state === 'starting') return;
    this.state = 'starting';
    try {
      const access = await this.parts.open();
      this.state = 'on';
      access.onChange(() => {
        this.connect(access);
      });
      this.connect(access);
    } catch {
      this.state = 'refused';
      this.listener.devicesChanged();
    }
  }

  devices(): readonly string[] {
    return Array.from(this.connections.values(), (connection) => connection.name);
  }

  setSurface(surface: PlaySurface): void {
    this.track = surface.track;
    this.keys = new Map(surface.midi.map((key) => [key.note, key]));
  }

  private connect(access: MidiAccessPort): void {
    const present = access.devices();
    const ids = new Set(present.map((device) => device.id));
    for (const [id, connection] of this.connections) {
      if (ids.has(id)) continue;
      connection.disconnect();
      this.connections.delete(id);
      this.releaseAll(`midi:${id}:`);
    }
    for (const device of present) {
      if (this.connections.has(device.id)) continue;
      const disconnect = device.onMessage((bytes, atMs) => {
        this.receive(device.id, bytes, atMs);
      });
      this.connections.set(device.id, { name: device.name, disconnect });
    }
    this.listener.devicesChanged();
  }

  private receive(device: string, bytes: Uint8Array, atMs: number): void {
    const [status, first, second] = bytes;
    if (status === undefined || first === undefined || second === undefined) return;
    const channel = status & CHANNEL_MASK;
    const holder = `midi:${device}:${channel}:${first}`;
    switch (status & STATUS_MASK) {
      case NOTE_ON:
        if (second === 0) this.release(holder);
        else this.press(holder, first, second);
        return;
      case NOTE_OFF:
        this.release(holder);
        return;
      case CONTROLLER:
        if (first === ALL_SOUND_OFF || first === ALL_NOTES_OFF) {
          this.releaseAll(`midi:${device}:${channel}:`);
        } else if (first < ALL_SOUND_OFF) {
          this.turn(first, { value: second, atMs });
        }
    }
  }

  private press(holder: string, note: number, velocity: number): void {
    const key = this.keys.get(note);
    if (key === undefined || this.track === null) return;
    this.release(holder);
    this.held.add(holder);
    this.listener.pressed(holder, { track: this.track, row: key.row, pitch: key.pitch, velocity });
  }

  private release(holder: string): void {
    if (this.held.delete(holder)) this.listener.released(holder);
  }

  private releaseAll(prefix: string): void {
    for (const holder of this.held) {
      if (holder.startsWith(prefix)) this.release(holder);
    }
  }

  private turn(controller: number, turn: Turn): void {
    const waiting = this.turns.size > 0;
    this.turns.set(controller, turn);
    if (waiting) return;
    this.parts.nextFrame(() => {
      const turns = [...this.turns];
      this.turns.clear();
      for (const [turned, { value, atMs }] of turns) this.listener.turned(turned, value, atMs);
    });
  }
}
