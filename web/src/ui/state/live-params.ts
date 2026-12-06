import type { ParamValue } from '../../generated/protocol.ts';

const MAX_PARAMS = 64;

export class LiveParams {
  readonly values = new Float32Array(MAX_PARAMS);
  private readonly mirrored = new Float32Array(MAX_PARAMS);
  private readonly held = new Set<number>();

  mirror(values: readonly ParamValue[]): void {
    for (const { param, value } of values) this.put(param, value);
  }

  put(param: number, value: number): void {
    this.mirrored[param] = value;
    if (!this.held.has(param)) this.values[param] = value;
  }

  hold(param: number, value: number): void {
    this.held.add(param);
    this.values[param] = value;
  }

  release(param: number): void {
    this.held.delete(param);
    this.values[param] = this.mirrored[param] ?? 0;
  }
}
