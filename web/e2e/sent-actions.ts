import type { Page } from '@playwright/test';

export interface Sent {
  readonly frame: number;
  readonly at: number;
  readonly json: string;
}

declare global {
  interface Window {
    sentActions: Sent[];
    frameNumber: number;
  }
}

const RECORDER = `
  window.sentActions = [];
  window.frameNumber = 0;
  const count = () => {
    window.frameNumber += 1;
    requestAnimationFrame(count);
  };
  requestAnimationFrame(count);
  const post = Worker.prototype.postMessage;
  Worker.prototype.postMessage = function (message, ...rest) {
    if (message && message.kind === 'action' && typeof message.json === 'string') {
      window.sentActions.push({
        frame: window.frameNumber,
        at: performance.now(),
        json: message.json,
      });
    }
    return post.call(this, message, ...rest);
  };
`;

export async function recordActions(page: Page): Promise<void> {
  await page.addInitScript({ content: RECORDER });
}

export async function sent(page: Page): Promise<Sent[]> {
  return page.evaluate(() => window.sentActions);
}

export async function clearSent(page: Page): Promise<void> {
  await page.evaluate(() => {
    window.sentActions = [];
  });
}
