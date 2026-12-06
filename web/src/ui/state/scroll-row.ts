export interface Reach {
  readonly before: boolean;
  readonly after: boolean;
}

export interface Wheel {
  readonly deltaX: number;
  readonly deltaY: number;
  readonly deltaMode: number;
}

const SLACK_PX = 1;
const LINE_PX = 16;
const PIXELS = 0;

export function reachOf(scrolled: number, shown: number, whole: number): Reach {
  return {
    before: scrolled > SLACK_PX,
    after: scrolled + shown < whole - SLACK_PX,
  };
}

export function wheelTravel(wheel: Wheel, reach: Reach): number {
  if (Math.abs(wheel.deltaY) <= Math.abs(wheel.deltaX)) return 0;
  const travel = wheel.deltaMode === PIXELS ? wheel.deltaY : wheel.deltaY * LINE_PX;
  if (travel > 0 ? !reach.after : !reach.before) return 0;
  return travel;
}
