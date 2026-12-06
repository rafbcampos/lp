import type { Page } from '@playwright/test';
import { expect, peak, startBlank, test } from './support.ts';

async function plugIn(page: Page): Promise<void> {
  await page.addInitScript(() => {
    class FakeInput extends EventTarget {
      readonly id = 'keys-1';
      readonly name = 'Little keys';
      readonly state = 'connected';
    }
    const input = new FakeInput();
    class FakeAccess extends EventTarget {
      readonly inputs = new Map([[input.id, input]]);
    }
    const access = new FakeAccess();
    Object.defineProperty(navigator, 'requestMIDIAccess', {
      configurable: true,
      value: () => Promise.resolve(access),
    });
    window.addEventListener('message', (event: MessageEvent<{ midi: number[] }>) => {
      const data = new Uint8Array(event.data.midi);
      input.dispatchEvent(Object.assign(new Event('midimessage'), { data }));
    });
  });
}

function send(page: Page, ...bytes: number[]): Promise<void> {
  return page.evaluate((midi) => {
    window.postMessage({ midi }, window.location.origin);
  }, bytes);
}

async function openMidi(page: Page): Promise<void> {
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await page.getByTestId('dock-play').click();
  await page.getByTestId('midi').click();
}

test('a connected keyboard is named and plays the engine', async ({ page }) => {
  await plugIn(page);
  await openMidi(page);
  await page.getByTestId('midi-connect').click();
  await expect(page.getByTestId('midi-device')).toHaveText('Little keys');
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('midi-menu')).toBeHidden();
  const voices = page.getByTestId('voices');
  await expect(voices).toHaveText('0');
  await send(page, 0x90, 60, 100);
  await expect(voices).toHaveText('1');
  await expect.poll(() => peak(page)).toBeGreaterThan(0.01);
  await send(page, 0x80, 60, 0);
  await expect(voices).toHaveText('0');
});

test('a refused connection says what to do and can be tried again', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'requestMIDIAccess', {
      configurable: true,
      value: () => Promise.reject(new DOMException('no', 'NotAllowedError')),
    });
  });
  await openMidi(page);
  await page.getByTestId('midi-connect').click();
  await expect(page.getByTestId('midi-menu')).toHaveAttribute('data-state', 'refused');
  await expect(page.getByText('This browser did not allow MIDI')).toBeVisible();
  await expect(page.getByTestId('midi-connect')).toHaveText('Try again');
});

test('a note held on a device keeps sounding while another window has the focus', async ({ page }) => {
  await plugIn(page);
  await openMidi(page);
  await page.getByTestId('midi-connect').click();
  await page.keyboard.press('Escape');
  await send(page, 0x90, 60, 100);
  await expect(page.getByTestId('voices')).toHaveText('1');
  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  await page.waitForTimeout(800);
  await expect(page.getByTestId('voices')).toHaveText('1');
  await send(page, 0x80, 60, 0);
  await expect(page.getByTestId('voices')).toHaveText('0');
});

test('a controller turned on the song list asks the core for nothing', async ({ page }) => {
  await page.addInitScript(() => {
    const sent: string[] = [];
    window.Worker = class extends Worker {
      override postMessage(message: { kind: string }, options?: StructuredSerializeOptions | Transferable[]) {
        sent.push(JSON.stringify(message));
        document.documentElement.dataset['controllers'] = String(
          sent.filter((text) => text.includes('midi_controller')).length,
        );
        if (Array.isArray(options)) super.postMessage(message, options);
        else super.postMessage(message, options);
      }
    };
  });
  await plugIn(page);
  await openMidi(page);
  await page.getByTestId('midi-connect').click();
  await page.keyboard.press('Escape');
  await send(page, 0xb0, 74, 60);
  await expect(page.locator('html')).toHaveAttribute('data-controllers', '1');
  await page.getByTestId('home').click();
  await expect(page.getByTestId('new-song')).toBeVisible();
  await send(page, 0xb0, 74, 90);
  await page.waitForTimeout(200);
  await expect(page.locator('html')).toHaveAttribute('data-controllers', '1');
});
