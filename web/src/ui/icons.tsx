export type IconName =
  | 'home'
  | 'play'
  | 'stop'
  | 'record'
  | 'undo'
  | 'redo'
  | 'theme'
  | 'plus'
  | 'more'
  | 'left'
  | 'right'
  | 'up'
  | 'down'
  | 'open'
  | 'song'
  | 'close'
  | 'copy'
  | 'remove'
  | 'minus'
  | 'effects'
  | 'wave'
  | 'bypass'
  | 'follow';

const PATHS: Record<IconName, string> = {
  home: 'M4 11.5L12 5l8 6.5M6.5 10v9h11v-9',
  play: 'M8 5.5v13l10.5-6.5z',
  stop: 'M6.5 6.5h11v11h-11z',
  record: 'M12 6a6 6 0 1 1 0 12a6 6 0 1 1 0-12z',
  undo: 'M9 6L5 10l4 4M5 10h9a5 5 0 0 1 0 10h-3',
  redo: 'M15 6l4 4l-4 4M19 10h-9a5 5 0 0 0 0 10h3',
  theme: 'M12 5a7 7 0 1 1 0 14a7 7 0 1 1 0-14zM12 5v14M14.5 7v10M17 9v6',
  plus: 'M12 5v14M5 12h14',
  more: 'M6 12h.01M12 12h.01M18 12h.01',
  left: 'M14 6l-6 6l6 6',
  right: 'M10 6l6 6l-6 6',
  up: 'M6 14l6-6l6 6',
  down: 'M6 10l6 6l6-6',
  song: 'M4 6h4v4H4zM10 6h10v4H10zM9 14.2v5.6l5-2.8z',
  close: 'M6.5 6.5l11 11M17.5 6.5l-11 11',
  copy: 'M9 9h10v10H9zM15 9V5H5v10h4',
  remove: 'M5 7h14M10 7V4.5h4V7M7 7l1 12.5h8L17 7',
  minus: 'M5 12h14',
  effects: 'M3 7h4M11 7h10M3 17h10M17 17h4M9 5a2 2 0 1 1 0 4a2 2 0 1 1 0-4zM15 15a2 2 0 1 1 0 4a2 2 0 1 1 0-4z',
  wave: 'M4 10v4M8 6v12M12 9v6M16 4v16M20 10v4',
  bypass: 'M8.5 7a6.5 6.5 0 1 0 7 0M12 4v7',
  open: 'M7 17L17 7M9 7h8v8',
  follow: 'M7 5v14M11 12h8M16 9l3 3l-3 3',
};

export function Icon(props: { name: IconName }) {
  return (
    <svg class="icon" data-icon={props.name} viewBox="0 0 24 24" aria-hidden="true">
      <path d={PATHS[props.name]} />
    </svg>
  );
}
