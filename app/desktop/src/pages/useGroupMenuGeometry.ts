import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react';

import { groupManagementGeometry, type GroupManagementPopoverAnchor, type ViewportSize } from './groupManagementGeometry';

export function useGroupMenuGeometry(
  dialogRef: RefObject<HTMLDivElement | null>,
  isOpen: boolean,
  spaceId: string | undefined,
  page: string,
  direction: 'forward' | 'back' | null,
  anchor: GroupManagementPopoverAnchor | null,
) {
  const [viewport, setViewport] = useState<ViewportSize>();
  const lastNaturalHeight = useRef(0);
  const [popoverHeight, setPopoverHeight] = useState(300);
  const [titlebarBottom, setTitlebarBottom] = useState(32);
  useLayoutEffect(() => {
    const el = dialogRef.current;
    if (!isOpen || !el) {
      lastNaturalHeight.current = 0;
      return;
    }
    const previous = lastNaturalHeight.current;
    const target = el.offsetHeight;
    let motion: Animation | undefined;
    const update = () => {
      if (motion?.playState === 'running' || motion?.pending) return;
      lastNaturalHeight.current = el.offsetHeight;
      setPopoverHeight(el.offsetHeight);
      setTitlebarBottom(document.querySelector('.app-native-titlebar')?.getBoundingClientRect().bottom ?? 0);
    };
    update();
    if (previous && direction && Math.abs(previous - target) > 1 && el.animate && !window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
      motion = el.animate([{ height: previous + 'px' }, { height: target + 'px' }], {
        duration: 160, easing: 'cubic-bezier(.22,1,.36,1)',
      });
      motion.onfinish = update;
    }
    const observer = window.ResizeObserver && new window.ResizeObserver(update);
    observer?.observe(el);
    return () => {
      observer?.disconnect();
      motion?.cancel();
    };
  }, [dialogRef, isOpen, page, direction, spaceId]);

  useEffect(() => {
    if (!isOpen || typeof window === 'undefined') return undefined;
    const updateViewport = () => setViewport({ width: window.innerWidth, height: window.innerHeight });
    updateViewport();
    window.addEventListener('resize', updateViewport);
    return () => window.removeEventListener('resize', updateViewport);
  }, [isOpen]);

  return groupManagementGeometry(anchor, viewport, popoverHeight, titlebarBottom);
}
