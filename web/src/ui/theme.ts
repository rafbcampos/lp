import type { Theme } from '../generated/protocol.ts';

const DARK_QUERY = '(prefers-color-scheme: dark)';

export type ShownTheme = 'light' | 'dark';

function systemTheme(): ShownTheme {
  return window.matchMedia(DARK_QUERY).matches ? 'dark' : 'light';
}

export function shownTheme(theme: Theme): ShownTheme {
  return theme === 'system' ? systemTheme() : theme;
}

export function otherTheme(theme: Theme): Theme {
  const next = shownTheme(theme) === 'dark' ? 'light' : 'dark';
  return next === systemTheme() ? 'system' : next;
}

export function applyTheme(theme: Theme): void {
  if (theme === 'system') delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
}

export function watchSystemTheme(listener: () => void): () => void {
  const query = window.matchMedia(DARK_QUERY);
  query.addEventListener('change', listener);
  return () => {
    query.removeEventListener('change', listener);
  };
}
