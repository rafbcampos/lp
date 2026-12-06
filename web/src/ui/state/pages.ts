export interface GridShape {
  readonly steps: number;
  readonly bar_starts: readonly number[];
  readonly group_starts: readonly number[];
}

export interface GridPage {
  readonly first: number;
  readonly count: number;
}

function pagesFrom(starts: readonly number[], steps: number, fit: number): GridPage[] {
  const pages: GridPage[] = [];
  let first = 0;
  starts.forEach((start, index) => {
    const end = starts[index + 1] ?? steps;
    if (end - first > fit && start > first) {
      pages.push({ first, count: start - first });
      first = start;
    }
  });
  pages.push({ first, count: steps - first });
  return pages;
}

export function gridPages(shape: GridShape, fit: number): GridPage[] {
  if (shape.steps <= fit) return [{ first: 0, count: shape.steps }];
  const longestBar = shape.bar_starts.reduce(
    (longest, start, index) =>
      Math.max(longest, (shape.bar_starts[index + 1] ?? shape.steps) - start),
    0,
  );
  const starts = longestBar <= fit ? shape.bar_starts : shape.group_starts;
  return pagesFrom(starts, shape.steps, fit);
}

export function pageOf(pages: readonly GridPage[], step: number): number {
  const found = pages.findIndex((page) => step >= page.first && step < page.first + page.count);
  return Math.max(0, found);
}
