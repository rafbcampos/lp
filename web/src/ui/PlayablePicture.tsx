import { For, flush, onSettled, untrack, useContext } from 'solid-js';
import type { ParamView } from '../generated/protocol.ts';
import type { Size } from './illustration/design.ts';
import type { ModuleGraphic, ModuleParams } from './illustration/illustration.ts';
import {
  BlankPen,
  MarkPath,
  MarkTrace,
  NO_MARK,
  PATH_SAMPLES,
  nearestMark,
  traceMarks,
} from './illustration/marks.ts';
import type { Hears, Redraw, TracedMarks } from './loop.ts';
import type { PictureHandle } from './ParamKnob.tsx';
import { Picture } from './Picture.tsx';
import { wordsOf } from './state/explanations.ts';
import type { MarkTurner, MarkTurners } from './state/mark-turners.ts';
import { type Session, SessionContext } from './state/session.ts';
import type { DragWay } from './state/turn-gesture.ts';
import { formatValue } from './state/values.ts';
import { type TurnBinding, turnBinding } from './turn-binding.ts';

const REACH_PX = 24;
const MOVED_PX = 0.25;
const MOUSE = 'mouse';

interface Grabbed {
  readonly turner: MarkTurner;
  readonly binding: TurnBinding;
}

class Handle {
  readonly path = new MarkPath();
  readonly way: DragWay = {
    share: (across, down, at) => this.path.share(across / this.scale, down / this.scale, at),
  };
  readonly element: HTMLElement;
  readonly param: ParamView;
  readonly marker: number;
  grabbed: Grabbed | null = null;
  occurrence = 0;
  private scale = 1;
  private x = Number.NaN;
  private y = Number.NaN;
  private value = Number.NaN;
  private shown = false;

  constructor(element: HTMLElement, param: ParamView, marker: number) {
    this.element = element;
    this.param = param;
    this.marker = marker;
  }

  follow(trace: MarkTrace): void {
    const { grabbed } = this;
    const at = grabbed === null ? NO_MARK : this.drawnAt(trace);
    if (grabbed === null || at === NO_MARK) {
      this.show(false);
      return;
    }
    this.scale = trace.scale;
    const x = trace.pageX(at);
    const y = trace.pageY(at);
    if (!(Math.abs(x - this.x) < MOVED_PX && Math.abs(y - this.y) < MOVED_PX)) {
      this.x = x;
      this.y = y;
      this.element.style.setProperty('translate', `${x}px ${y}px`);
    }
    const value = grabbed.turner.shown();
    if (value !== this.value) {
      this.value = value;
      this.element.setAttribute('data-value', value.toFixed(4));
      this.element.setAttribute('aria-valuenow', String(value));
      this.element.setAttribute('aria-valuetext', formatValue(this.param, value));
    }
    this.show(true);
  }

  hover(on: boolean): void {
    if (on) this.element.setAttribute('data-hover', 'true');
    else this.element.removeAttribute('data-hover');
  }

  private drawnAt(trace: MarkTrace): number {
    const at = trace.find(this.marker, this.occurrence);
    return at === NO_MARK ? trace.find(this.marker, 0) : at;
  }

  private show(shown: boolean): void {
    if (shown === this.shown) return;
    this.shown = shown;
    this.element.setAttribute('data-shown', shown ? 'true' : 'false');
  }
}

class Handles {
  readonly trace = new MarkTrace();
  private readonly all: Handle[] = [];
  private readonly probed = new MarkTrace();
  private readonly pen = new BlankPen();
  private readonly tried: ModuleParams;
  private readonly params: ModuleParams;
  private readonly session: Session;
  private redraw: Redraw<ModuleParams> | null = null;
  private hovered: Handle | null = null;

  constructor(session: Session, params: ModuleParams) {
    this.session = session;
    this.params = params;
    this.tried = { values: new Float32Array(params.values.length) };
    traceMarks(this.pen, this.probed);
  }

  readonly redrawWith = (redraw: Redraw<ModuleParams>): void => {
    this.redraw = redraw;
  };

  readonly follow = (): void => {
    for (let at = 0; at < this.all.length; at++) this.all[at]?.follow(this.trace);
  };

  add(handle: Handle): () => void {
    this.all.push(handle);
    return () => {
      const at = this.all.indexOf(handle);
      if (at !== -1) this.all.splice(at, 1);
      if (this.hovered === handle) this.hovered = null;
    };
  }

  press(layer: HTMLElement, event: PointerEvent): void {
    if (event.button !== 0) return;
    const handle = this.under(layer, event);
    if (handle === null || handle.grabbed === null) return;
    event.preventDefault();
    this.point(layer, handle);
    this.explain(handle.element);
    this.samplePath(handle);
    handle.grabbed.binding.press(event, handle.path.moves() ? handle.way : null);
    handle.element.setAttribute('data-path', handle.path.moves() ? 'along' : 'upright');
  }

  move(layer: HTMLElement, event: PointerEvent): void {
    if (event.buttons !== 0 || event.pointerType !== MOUSE) return;
    this.point(layer, this.under(layer, event));
  }

  leave(layer: HTMLElement, event: PointerEvent): void {
    if (event.buttons === 0) this.point(layer, null);
  }

  wheel(event: WheelEvent): void {
    this.hovered?.grabbed?.binding.wheel(event);
  }

  private under(layer: HTMLElement, event: PointerEvent): Handle | null {
    const box = layer.getBoundingClientRect();
    const at = nearestMark(this.trace, event.clientX - box.left, event.clientY - box.top, REACH_PX, (marker) =>
      this.all.some((handle) => handle.marker === marker && handle.grabbed !== null),
    );
    if (at === NO_MARK) return null;
    const marker = this.trace.marker[at];
    const handle = this.all.find((known) => known.marker === marker && known.grabbed !== null) ?? null;
    if (handle !== null) handle.occurrence = this.trace.occurrence(at);
    return handle;
  }

  private point(layer: HTMLElement, handle: Handle | null): void {
    if (handle === this.hovered) return;
    this.hovered?.hover(false);
    this.hovered = handle;
    handle?.hover(true);
    if (handle === null) layer.removeAttribute('data-grab');
    else layer.setAttribute('data-grab', 'true');
    if (!this.session.holdsSaid()) this.explain(handle?.element ?? layer);
  }

  private explain(touched: HTMLElement): void {
    this.session.explanations.reach(touched);
    flush();
  }

  private samplePath(handle: Handle): void {
    const { redraw, tried, probed } = this;
    handle.path.begin();
    if (redraw !== null) {
      for (let sample = 0; sample <= PATH_SAMPLES; sample++) {
        tried.values.set(this.params.values);
        tried.values[handle.param.param] = sample / PATH_SAMPLES;
        probed.begin(1, 0, 0);
        redraw(tried, this.pen);
        const at = probed.find(handle.marker, handle.occurrence);
        if (at !== NO_MARK) handle.path.put(sample, probed.x[at] ?? 0, probed.y[at] ?? 0);
      }
    }
    handle.path.settle();
  }
}

interface MarkHandleProps {
  handles: Handles;
  turners: MarkTurners<MarkTurner>;
  handle: PictureHandle;
}

function MarkHandle(props: MarkHandleProps) {
  const session = useContext(SessionContext);
  let element: HTMLDivElement | null = null;
  const mounted = untrack(() => ({ handles: props.handles, turners: props.turners, handle: props.handle }));
  onSettled(() => {
    if (element === null) throw new Error('the mark settled before it was attached');
    const { param, marker } = mounted.handle;
    const handle = new Handle(element, param, marker);
    const drop = mounted.handles.add(handle);
    const part = mounted.turners.grip(param.param, (turner) => {
      const binding = turnBinding(handle.element, turner.gesture, { value: () => null, key: turner.key });
      handle.grabbed = { turner, binding };
      return () => {
        binding.dispose();
        handle.grabbed = null;
      };
    });
    return () => {
      part();
      drop();
    };
  });
  return (
    <div
      ref={(attached) => {
        element = attached;
        session.explanations.explain(
          attached,
          () => wordsOf(props.handle.param.help),
          () => session.mirror.catalog()?.control_hints.turn ?? null,
        );
      }}
      class="picture-mark"
      role="slider"
      tabindex={0}
      data-testid={`mark-${props.handle.param.param}`}
      data-hue={props.handle.hue}
      data-shown="false"
      aria-label={props.handle.param.name}
      aria-valuemin="0"
      aria-valuemax="1"
    />
  );
}

export interface PlayablePictureProps {
  illustration: ModuleGraphic;
  params: ModuleParams;
  label: string;
  hears?: Hears | undefined;
  testid?: string | undefined;
  design?: Size | undefined;
  handles: readonly PictureHandle[];
  turners: MarkTurners<MarkTurner>;
}

export function PlayablePicture(props: PlayablePictureProps) {
  const session = useContext(SessionContext);
  let layer: HTMLDivElement | null = null;
  const handles = new Handles(
    session,
    untrack(() => props.params),
  );
  const marks: TracedMarks<ModuleParams> = { trace: handles.trace, redrawWith: handles.redrawWith };
  onSettled(() => {
    const element = layer;
    if (element === null) throw new Error('the picture settled before it was attached');
    const press = (event: PointerEvent): void => {
      handles.press(element, event);
    };
    const move = (event: PointerEvent): void => {
      handles.move(element, event);
    };
    const leave = (event: PointerEvent): void => {
      handles.leave(element, event);
    };
    const wheel = (event: WheelEvent): void => {
      handles.wheel(event);
    };
    element.addEventListener('pointerdown', press);
    element.addEventListener('pointermove', move);
    element.addEventListener('pointerleave', leave);
    element.addEventListener('wheel', wheel, { passive: false });
    const unwatch = session.loop.watch(handles.follow);
    return () => {
      unwatch();
      element.removeEventListener('pointerdown', press);
      element.removeEventListener('pointermove', move);
      element.removeEventListener('pointerleave', leave);
      element.removeEventListener('wheel', wheel);
    };
  });
  return (
    <div
      class="picture-play"
      data-testid="picture-play"
      ref={(element) => {
        layer = element;
      }}
    >
      <Picture
        loop={session.loop}
        illustration={props.illustration}
        params={props.params}
        label={props.label}
        hears={props.hears}
        testid={props.testid}
        design={props.design}
        marks={marks}
      />
      <For each={props.handles} keyed={(handle) => `${handle.param.param}/${handle.marker}`}>
        {(handle) => <MarkHandle handles={handles} turners={props.turners} handle={handle()} />}
      </For>
    </div>
  );
}
