export class Swipe {
  private pointer: number | null = null;
  private startX = 0;
  private readonly distance: number;

  constructor(distance: number) {
    this.distance = distance;
  }

  press(pointer: number, x: number): void {
    this.pointer = pointer;
    this.startX = x;
  }

  drag(pointer: number, x: number): -1 | 0 | 1 {
    if (pointer !== this.pointer) return 0;
    const moved = x - this.startX;
    if (Math.abs(moved) < this.distance) return 0;
    this.pointer = null;
    return moved < 0 ? 1 : -1;
  }

  release(pointer: number): void {
    if (pointer === this.pointer) this.pointer = null;
  }
}
