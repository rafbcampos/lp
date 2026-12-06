const TAP = 6;

export class SlotDrag {
  private readonly from: number;
  private readonly centres: readonly number[];
  private readonly start: number;
  private at: number;
  private dragging = false;

  constructor(from: number, centres: readonly number[], start: number) {
    this.from = from;
    this.centres = centres;
    this.start = start;
    this.at = start;
  }

  to(at: number): void {
    this.at = at;
    if (Math.abs(at - this.start) >= TAP) this.dragging = true;
  }

  moved(): boolean {
    return this.dragging;
  }

  target(): number {
    const here = this.centre(this.from) + this.at - this.start;
    let nearest = this.from;
    for (const [index, centre] of this.centres.entries()) {
      if (Math.abs(centre - here) < Math.abs(this.centre(nearest) - here)) nearest = index;
    }
    return nearest;
  }

  shiftOf(slot: number): number {
    return slot === this.from ? this.at - this.start : this.restOf(slot);
  }

  restOf(slot: number): number {
    const target = this.target();
    if (slot === this.from) return this.centre(target) - this.centre(slot);
    if (this.from < slot && slot <= target) return this.centre(slot - 1) - this.centre(slot);
    if (target <= slot && slot < this.from) return this.centre(slot + 1) - this.centre(slot);
    return 0;
  }

  private centre(slot: number): number {
    return this.centres[slot] ?? 0;
  }
}
