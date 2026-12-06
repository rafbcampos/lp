export interface Turned {
  begin(): void;
  end(): void;
}

export class KeyTurn {
  private readonly keys = new Set<string>();
  private readonly turned: Turned;

  constructor(turned: Turned) {
    this.turned = turned;
  }

  press(key: string): void {
    if (this.keys.size === 0) this.turned.begin();
    this.keys.add(key);
  }

  release(key: string): void {
    if (this.keys.delete(key) && this.keys.size === 0) this.turned.end();
  }

  releaseAll(): void {
    if (this.keys.size === 0) return;
    this.keys.clear();
    this.turned.end();
  }
}
