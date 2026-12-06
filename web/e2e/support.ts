import {
  type BrowserContext,
  type BrowserContextOptions,
  type CDPSession,
  type Locator,
  type Page,
  test as base,
  expect,
} from '@playwright/test';

export { expect };

export interface Point {
  readonly x: number;
  readonly y: number;
}

export interface ProvokedError {
  readonly provokedBy: string;
  readonly message: RegExp;
}

export interface ProvokedErrors {
  readonly allowed: readonly ProvokedError[];
}

interface ErrorFixtures {
  readonly provokedErrors: ProvokedErrors;
  readonly pageErrors: string[];
  readonly freshContext: (options?: BrowserContextOptions) => Promise<BrowserContext>;
}

function watchErrors(context: BrowserContext, seen: string[]): void {
  context.on('weberror', (error) => {
    seen.push(`thrown: ${error.error().message}`);
  });
  context.on('console', (message) => {
    if (message.type() === 'error') seen.push(`logged: ${message.text()}`);
  });
}

function unprovoked(seen: readonly string[], provoked: ProvokedErrors): string[] {
  return seen.filter((error) => provoked.allowed.every(({ message }) => !message.test(error)));
}

export const test = base.extend<ErrorFixtures>({
  provokedErrors: [{ allowed: [] }, { option: true }],
  pageErrors: [
    async ({ context, provokedErrors }, use) => {
      const seen: string[] = [];
      watchErrors(context, seen);
      await use(seen);
      expect(unprovoked(seen, provokedErrors), 'errors the page logged or threw').toEqual([]);
    },
    { auto: true },
  ],
  freshContext: async ({ browser, pageErrors }, use) => {
    const opened: BrowserContext[] = [];
    await use(async (options) => {
      const context = await browser.newContext(options);
      watchErrors(context, pageErrors);
      opened.push(context);
      return context;
    });
    await Promise.all(opened.map((context) => context.close()));
  },
});

export async function centre(locator: Locator): Promise<Point> {
  const box = await locator.boundingBox();
  if (box === null) throw new Error('the element is not on screen');
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

export async function peak(page: Page): Promise<number> {
  return Number(await page.getByTestId('peak').getAttribute('data-peak'));
}

export function loudestOver(page: Page, milliseconds: number): Promise<number> {
  return page.evaluate(
    (span) =>
      new Promise<number>((resolve) => {
        const meter = document.querySelector('[data-testid="peak"]');
        const until = performance.now() + span;
        let loudest = 0;
        const look = (now: number): void => {
          loudest = Math.max(loudest, Number(meter?.getAttribute('data-peak') ?? 0));
          if (now < until) requestAnimationFrame(look);
          else resolve(loudest);
        };
        requestAnimationFrame(look);
      }),
    milliseconds,
  );
}

export async function startBlank(page: Page): Promise<void> {
  await page.goto('/');
  await page.getByTestId('new-song').click();
  await expect(page.getByTestId('engine-status')).toHaveAttribute('data-running', 'true');
  await expect(page.getByTestId('track-0')).toHaveAttribute('data-on', 'true');
}

export const startKit = startBlank;

export async function tryChip(page: Page, testid: string): Promise<Locator> {
  const chip = page.getByTestId(testid);
  await chip.click();
  await expect(chip).toHaveAttribute('data-state', 'trying');
  return chip;
}

export async function takeChip(page: Page, testid: string): Promise<void> {
  const chip = await tryChip(page, testid);
  await chip.click();
  await expect(page.getByTestId('undo')).toBeEnabled();
  await expect(chip).not.toHaveAttribute('data-state', 'trying');
}

export async function lanesAtRest(page: Page): Promise<void> {
  const lanes = page.locator('.chord-lane');
  await expect
    .poll(() => lanes.evaluateAll((all) => all.reduce((moving, lane) => moving + lane.getAnimations().length, 0)))
    .toBe(0);
}

export async function editTrack(page: Page): Promise<void> {
  const edit = page.getByTestId('edit-track');
  await edit.click();
  await expect(edit).toHaveAttribute('data-on', 'true');
  await lanesAtRest(page);
}

export async function openLoops(page: Page): Promise<void> {
  await editTrack(page);
  await page.getByTestId('drum-loops').click();
  await expect(page.locator('.loop-list')).toBeVisible();
}

export async function chooseLoop(page: Page, template: string): Promise<void> {
  await openLoops(page);
  await takeChip(page, `loop-${template}`);
  await page.keyboard.press('Escape');
  await expect(page.locator('.loop-list')).toBeHidden();
}

export async function startSong(page: Page): Promise<void> {
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await expect(page.getByTestId('track-1')).toHaveAttribute('data-on', 'true');
  await page.getByTestId('track-0').click();
  await chooseLoop(page, 'house/four-and-open');
  await page.getByTestId('overview').click();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('chord-lane')).toHaveAttribute('data-shown', 'true');
  await lanesAtRest(page);
}

export async function closeShelf(page: Page): Promise<void> {
  await page.getByTestId('shelf-close').click();
  await expect(page.getByTestId('shelf')).toHaveCount(0);
}

export async function putChord(page: Page): Promise<void> {
  await page.locator('.chord.opening').first().click();
  await expect(page.getByTestId('shelf')).toBeVisible();
  await takeChip(page, 'palette-0');
  await expect(page.locator('[data-testid="board-lane"] .board-chord').first()).toBeVisible();
  await closeShelf(page);
}

export async function expectAll(locators: Locator[], name: string, value: string): Promise<void> {
  await Promise.all(locators.map((locator) => expect(locator).toHaveAttribute(name, value)));
}

export async function stopAndWait(page: Page): Promise<void> {
  await page.getByTestId('stop').click();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'false');
}

export async function drag(page: Page, from: Point, to: Point): Promise<void> {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 6 });
  await page.mouse.up();
}

export async function longPress(page: Page, target: Locator): Promise<void> {
  const { x, y } = await centre(target);
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.waitForTimeout(400);
  await page.mouse.up();
}

export async function pressAcross(page: Page, from: Locator, to: Locator): Promise<void> {
  const start = await centre(from);
  const end = await centre(to);
  await page.mouse.move(start.x, start.y);
  await page.mouse.down();
  await page.waitForTimeout(400);
  await page.mouse.move(end.x, end.y, { steps: 6 });
  await page.mouse.up();
}

export async function turn(page: Page, knob: Locator, up: number): Promise<void> {
  const at = await centre(knob);
  await drag(page, at, { x: at.x, y: at.y - up });
}

export function inTurn<Item>(
  items: readonly Item[],
  act: (item: Item) => Promise<void>,
): Promise<void> {
  return items.reduce((before, item) => before.then(() => act(item)), Promise.resolve());
}

export async function turnAll(page: Page, knobs: Locator, up: number): Promise<void> {
  await inTurn(await knobs.all(), (knob) => turn(page, knob, up));
}

export async function pictures(
  page: Page,
  canvas: Locator,
  takes: number,
  seen = new Set<string>(),
): Promise<Set<string>> {
  if (takes === 0) return seen;
  seen.add(
    await canvas.evaluate((element) => (element instanceof HTMLCanvasElement ? element.toDataURL() : '')),
  );
  await page.waitForTimeout(70);
  return pictures(page, canvas, takes - 1, seen);
}

export function inkedPixels(canvas: Locator): Promise<number> {
  return canvas.evaluate((element) => {
    if (!(element instanceof HTMLCanvasElement)) return 0;
    const pixels = element.getContext('2d')?.getImageData(0, 0, element.width, element.height).data;
    if (pixels === undefined) return 0;
    let inked = 0;
    for (let at = 3; at < pixels.length; at += 4) if ((pixels[at] ?? 0) > 0) inked += 1;
    return inked;
  });
}

export interface Finger extends Point {
  readonly id: number;
}

export interface Fingers {
  press(...fingers: Finger[]): Promise<void>;
  move(...fingers: Finger[]): Promise<void>;
  lift(...fingers: Finger[]): Promise<void>;
  cancelAll(): Promise<void>;
}

class DevToolsFingers implements Fingers {
  private readonly session: CDPSession;
  private down: Finger[] = [];

  constructor(session: CDPSession) {
    this.session = session;
  }

  async press(...fingers: Finger[]): Promise<void> {
    this.down.push(...fingers);
    await this.send('touchStart', this.down);
  }

  async move(...fingers: Finger[]): Promise<void> {
    this.down = this.down.map(
      (finger) => fingers.find((moved) => moved.id === finger.id) ?? finger,
    );
    await this.send('touchMove', this.down);
  }

  async lift(...fingers: Finger[]): Promise<void> {
    this.down = this.down.filter((finger) => fingers.every((lifted) => lifted.id !== finger.id));
    await this.send('touchEnd', this.down.length === 0 ? [] : fingers);
  }

  async cancelAll(): Promise<void> {
    this.down = [];
    await this.send('touchCancel', []);
  }

  private async send(
    type: 'touchStart' | 'touchMove' | 'touchEnd' | 'touchCancel',
    touchPoints: Finger[],
  ): Promise<void> {
    await this.session.send('Input.dispatchTouchEvent', { type, touchPoints });
  }
}

class PointerEventFingers implements Fingers {
  private readonly page: Page;
  private readonly landedOn = new Map<number, Point>();

  constructor(page: Page) {
    this.page = page;
  }

  async press(...fingers: Finger[]): Promise<void> {
    for (const finger of fingers) this.landedOn.set(finger.id, finger);
    await this.dispatch('pointerdown', fingers);
  }

  async move(...fingers: Finger[]): Promise<void> {
    await this.dispatch('pointermove', fingers);
  }

  async lift(...fingers: Finger[]): Promise<void> {
    await this.dispatch('pointerup', fingers);
  }

  async cancelAll(): Promise<void> {
    await this.dispatch(
      'pointercancel',
      [...this.landedOn].map(([id, { x, y }]) => ({ id, x, y })),
    );
    this.landedOn.clear();
  }

  private async dispatch(type: string, fingers: Finger[]): Promise<void> {
    const events = fingers.map((finger) => ({
      finger,
      landedOn: this.landedOn.get(finger.id) ?? finger,
    }));
    await this.page.evaluate(
      ({ type: name, events: list }) => {
        for (const { finger, landedOn } of list) {
          const captured = document.elementFromPoint(landedOn.x, landedOn.y);
          captured?.dispatchEvent(
            new PointerEvent(name, {
              bubbles: true,
              cancelable: true,
              composed: true,
              pointerId: 100 + finger.id,
              pointerType: 'touch',
              button: name === 'pointermove' ? -1 : 0,
              buttons: name === 'pointerup' ? 0 : 1,
              clientX: finger.x,
              clientY: finger.y,
            }),
          );
        }
      },
      { type, events },
    );
  }
}

export async function fingersOn(page: Page, browserName: string): Promise<Fingers> {
  if (browserName !== 'chromium') return new PointerEventFingers(page);
  return new DevToolsFingers(await page.context().newCDPSession(page));
}

export function follow(fingers: Fingers, path: readonly Finger[][]): Promise<void> {
  return path.reduce(
    (before, points) => before.then(() => fingers.move(...points)),
    Promise.resolve(),
  );
}
