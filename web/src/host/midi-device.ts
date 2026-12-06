import type { MidiAccessPort, MidiDevice, MidiMessageListener } from './midi.ts';

class WebMidiDevice implements MidiDevice {
  readonly id: string;
  readonly name: string;
  private readonly input: MIDIInput;

  constructor(input: MIDIInput) {
    this.id = input.id;
    this.name = input.name ?? 'MIDI device';
    this.input = input;
  }

  onMessage(listener: MidiMessageListener): () => void {
    const hear = (event: MIDIMessageEvent): void => {
      if (event.data !== null) listener(event.data, event.timeStamp);
    };
    this.input.addEventListener('midimessage', hear);
    return () => {
      this.input.removeEventListener('midimessage', hear);
    };
  }
}

class WebMidiAccess implements MidiAccessPort {
  private readonly access: MIDIAccess;

  constructor(access: MIDIAccess) {
    this.access = access;
  }

  devices(): readonly MidiDevice[] {
    return Array.from(this.access.inputs.values())
      .filter((input) => input.state === 'connected')
      .map((input) => new WebMidiDevice(input));
  }

  onChange(listener: () => void): void {
    this.access.addEventListener('statechange', listener);
  }
}

export async function openWebMidi(): Promise<MidiAccessPort> {
  if (!('requestMIDIAccess' in navigator)) throw new Error('this browser has no MIDI');
  return new WebMidiAccess(await navigator.requestMIDIAccess({ sysex: false }));
}
