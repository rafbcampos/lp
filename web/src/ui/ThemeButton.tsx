import { useContext } from 'solid-js';
import { Icon } from './icons.tsx';
import { SessionContext } from './state/session.ts';
import { otherTheme } from './theme.ts';

export function ThemeButton() {
  const session = useContext(SessionContext);
  return (
    <button
      type="button"
      class="cell icon-cell"
      data-testid="theme"
      aria-label="Switch between light and dark"
      onClick={() => {
        session.dispatch({ type: 'set_theme', theme: otherTheme(session.mirror.theme()) });
      }}
    >
      <Icon name="theme" />
    </button>
  );
}
