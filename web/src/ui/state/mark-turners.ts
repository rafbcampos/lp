import type { TurnGesture } from './turn-gesture.ts';

export type Parting = () => void;

export interface MarkTurner {
  readonly gesture: TurnGesture;
  readonly key: (event: KeyboardEvent) => boolean;
  readonly shown: () => number;
}

export class MarkTurners<Turner> {
  private readonly turners = new Map<number, Turner>();
  private readonly grips = new Map<number, (turner: Turner) => Parting>();
  private readonly partings = new Map<number, Parting>();

  turn(param: number, turner: Turner): Parting {
    this.turners.set(param, turner);
    this.join(param);
    return () => {
      if (this.turners.get(param) !== turner) return;
      this.turners.delete(param);
      this.part(param);
    };
  }

  grip(param: number, grip: (turner: Turner) => Parting): Parting {
    this.grips.set(param, grip);
    this.join(param);
    return () => {
      if (this.grips.get(param) !== grip) return;
      this.grips.delete(param);
      this.part(param);
    };
  }

  private join(param: number): void {
    this.part(param);
    const turner = this.turners.get(param);
    const grip = this.grips.get(param);
    if (turner !== undefined && grip !== undefined) this.partings.set(param, grip(turner));
  }

  private part(param: number): void {
    this.partings.get(param)?.();
    this.partings.delete(param);
  }
}
