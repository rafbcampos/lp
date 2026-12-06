import type { Page } from '@playwright/test';

export interface TextFault {
  readonly kind: 'overlap' | 'clipped';
  readonly text: string;
  readonly other: string;
}

export function textFaults(page: Page, root: string): Promise<TextFault[]> {
  return page.evaluate((selector) => {
    const scope = document.querySelector(selector);
    if (scope === null) return [];
    const slack = 1;
    interface Seen {
      readonly text: string;
      readonly node: Text;
      readonly layer: Element | null;
      readonly visible: { left: number; top: number; right: number; bottom: number };
    }
    const seen: Seen[] = [];
    const faults: { kind: 'overlap' | 'clipped'; text: string; other: string }[] = [];
    const clipping = new Set(['hidden', 'clip']);
    const scrolling = new Set(['auto', 'scroll']);
    const walker = document.createTreeWalker(scope, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
      if (!(node instanceof Text)) continue;
      const text = (node.textContent ?? '').trim();
      const parent = node.parentElement;
      if (text === '' || parent === null) continue;
      const style = getComputedStyle(parent);
      if (style.visibility === 'hidden' || parent.closest('[aria-hidden="true"]')) continue;
      if (parent.closest('[popover]:not(:popover-open)')) continue;
      const layer = parent.closest('[popover]:popover-open');
      const top = layer?.parentElement ?? document.body;
      const range = document.createRange();
      range.selectNodeContents(node);
      for (const rect of range.getClientRects()) {
        if (rect.width <= 0.5 || rect.height <= 0.5) continue;
        const visible = { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom };
        let reported = false;
        for (let ancestor: Element | null = parent; ancestor !== null && ancestor !== top; ancestor = ancestor.parentElement) {
          const around = getComputedStyle(ancestor);
          const frame = ancestor.getBoundingClientRect();
          const scrolls =
            (scrolling.has(around.overflowY) && ancestor.scrollHeight > ancestor.clientHeight) ||
            (scrolling.has(around.overflowX) && ancestor.scrollWidth > ancestor.clientWidth);
          if (scrolls) {
            visible.left = Math.max(visible.left, frame.left);
            visible.top = Math.max(visible.top, frame.top);
            visible.right = Math.min(visible.right, frame.right);
            visible.bottom = Math.min(visible.bottom, frame.bottom);
            if (visible.right - visible.left <= slack || visible.bottom - visible.top <= slack) break;
            continue;
          }
          if (!clipping.has(around.overflowX) && !clipping.has(around.overflowY)) continue;
          const outside =
            visible.left < frame.left - slack ||
            visible.right > frame.right + slack ||
            visible.top < frame.top - slack ||
            visible.bottom > frame.bottom + slack;
          const ellipsis = around.textOverflow === 'ellipsis';
          if (outside && !ellipsis && !reported) {
            faults.push({ kind: 'clipped', text, other: ancestor.className || ancestor.tagName });
            reported = true;
          }
          visible.left = Math.max(visible.left, frame.left);
          visible.top = Math.max(visible.top, frame.top);
          visible.right = Math.min(visible.right, frame.right);
          visible.bottom = Math.min(visible.bottom, frame.bottom);
        }
        const scrolledAway = visible.right - visible.left <= slack || visible.bottom - visible.top <= slack;
        if (scrolledAway) continue;
        if (visible.right > window.innerWidth + slack || visible.bottom > window.innerHeight + slack) {
          faults.push({ kind: 'clipped', text, other: 'window' });
        }
        if (visible.right - visible.left > slack && visible.bottom - visible.top > slack) {
          seen.push({ text, node, layer, visible });
        }
      }
    }
    seen.forEach((one, index) => {
      for (const other of seen.slice(index + 1)) {
        if (other.node === one.node || other.layer !== one.layer) continue;
        const across =
          Math.min(one.visible.right, other.visible.right) - Math.max(one.visible.left, other.visible.left);
        const down =
          Math.min(one.visible.bottom, other.visible.bottom) - Math.max(one.visible.top, other.visible.top);
        if (across > slack && down > slack) faults.push({ kind: 'overlap', text: one.text, other: other.text });
      }
    });
    return faults;
  }, root);
}
