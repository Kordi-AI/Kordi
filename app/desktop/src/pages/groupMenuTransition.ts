import type { MouseEvent } from 'react';
import { flushSync } from 'react-dom';

let active: ViewTransition | undefined;

/** Only pointer navigation crossfades. Keyboard navigation and reduced motion update immediately. */
export function navigateGroupMenu(event: MouseEvent<HTMLButtonElement>, update: () => void) {
  const button = event.currentTarget;
  if (active) {
    active.skipTransition();
    active = undefined;
    document.documentElement.classList.remove('group-menu-transition');
    update();
    return;
  }
  if (!event.detail || !document.startViewTransition || window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
    update();
    return;
  }

  const root = document.documentElement;
  root.classList.add('group-menu-transition');
  const next = document.startViewTransition(() => {
    if (active === next && button.isConnected) flushSync(update);
  });
  active = next;
  void next.finished.finally(() => {
    if (active !== next) return;
    active = undefined;
    root.classList.remove('group-menu-transition');
  });
}
