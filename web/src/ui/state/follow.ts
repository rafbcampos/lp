import { type GridPage, pageOf } from './pages.ts';

export interface Follow {
  readonly following: boolean;
  readonly pressing: boolean;
  readonly first: number;
}

export type FollowEvent =
  | { readonly type: 'played'; readonly step: number; readonly pages: readonly GridPage[] }
  | { readonly type: 'turned'; readonly first: number }
  | { readonly type: 'pressed' }
  | { readonly type: 'released' }
  | { readonly type: 'kept' }
  | { readonly type: 'toggled' }
  | { readonly type: 'patterned' };

export const FOLLOWING: Follow = { following: true, pressing: false, first: 0 };

function samePage(pages: readonly GridPage[], a: number, b: number): boolean {
  return pageOf(pages, a) === pageOf(pages, b);
}

function played(state: Follow, step: number, pages: readonly GridPage[]): Follow {
  if (!state.following || state.pressing || samePage(pages, step, state.first)) return state;
  return { ...state, first: pages[pageOf(pages, step)]?.first ?? 0 };
}

export function follow(state: Follow, event: FollowEvent): Follow {
  switch (event.type) {
    case 'played':
      return played(state, event.step, event.pages);
    case 'turned':
      return { ...state, first: event.first, following: false };
    case 'pressed':
      return { ...state, pressing: true, following: false };
    case 'released':
      return state.pressing ? { ...state, pressing: false } : state;
    case 'kept':
      return state.following ? { ...state, following: false } : state;
    case 'toggled':
      return { ...state, following: !state.following };
    case 'patterned':
      break;
  }
  return { ...FOLLOWING, pressing: state.pressing };
}
