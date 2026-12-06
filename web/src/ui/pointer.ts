export function capture(
  element: Pick<Element, 'isConnected' | 'setPointerCapture'>,
  pointer: number,
): void {
  if (!element.isConnected) return;
  try {
    element.setPointerCapture(pointer);
  } catch (error) {
    if (!(error instanceof DOMException && error.name === 'NotFoundError')) throw error;
  }
}

export function focusIsLost(): boolean {
  const at = document.activeElement;
  return at === null || at === document.body;
}

export function isTyping(target: EventTarget | null): boolean {
  return target instanceof HTMLInputElement;
}
