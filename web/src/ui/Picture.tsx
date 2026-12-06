import { onSettled, untrack } from 'solid-js';
import type { Size } from './illustration/design.ts';
import type { Illustration } from './illustration/illustration.ts';
import type { FrameLoop, Hears, TracedMarks } from './loop.ts';

export interface PictureProps<Params> {
  loop: FrameLoop;
  illustration: Illustration<Params>;
  params: Params;
  label: string;
  hears?: Hears | undefined;
  testid?: string | undefined;
  design?: Size | undefined;
  marks?: TracedMarks<Params> | undefined;
}

export function Picture<Params>(props: PictureProps<Params>) {
  let canvas: HTMLCanvasElement | null = null;
  const mounted = untrack(() => ({
    loop: props.loop,
    illustration: props.illustration,
    params: props.params,
    hears: props.hears,
    design: props.design,
    marks: props.marks,
  }));
  onSettled(() => {
    if (canvas === null) throw new Error('the picture settled before it was attached');
    return mounted.loop.mount(canvas, mounted.illustration, mounted.params, mounted.hears, mounted.design, mounted.marks);
  });
  return (
    <canvas
      class="picture"
      data-design={props.design === undefined ? undefined : `${props.design.width}x${props.design.height}`}
      data-testid={props.testid ?? 'illustration'}
      role="img"
      aria-label={props.label}
      ref={(element) => {
        canvas = element;
      }}
    />
  );
}
