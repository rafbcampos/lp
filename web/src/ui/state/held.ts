import type { TrackNote } from '../../host/records.ts';

function nameOf(note: TrackNote): string {
  return `${note.track}/${note.row}/${note.pitch}`;
}

export class HeldNotes<Note extends TrackNote = TrackNote> {
  private readonly bySource = new Map<string, Note>();
  private readonly counts = new Map<string, number>();

  press(source: string, note: Note): boolean {
    if (this.bySource.has(source)) return false;
    this.bySource.set(source, note);
    const count = (this.counts.get(nameOf(note)) ?? 0) + 1;
    this.counts.set(nameOf(note), count);
    return count === 1;
  }

  release(source: string): Note | null {
    const note = this.bySource.get(source);
    if (note === undefined) return null;
    this.bySource.delete(source);
    const count = (this.counts.get(nameOf(note)) ?? 1) - 1;
    if (count > 0) {
      this.counts.set(nameOf(note), count);
      return null;
    }
    this.counts.delete(nameOf(note));
    return note;
  }

  notes(): Note[] {
    const distinct = new Map<string, Note>();
    for (const note of this.bySource.values()) distinct.set(nameOf(note), note);
    return [...distinct.values()];
  }

  sourcesOf(kinds: readonly string[]): string[] {
    return this.sources().filter((source) => kinds.some((kind) => source.startsWith(kind)));
  }

  sources(): string[] {
    return [...this.bySource.keys()];
  }
}
