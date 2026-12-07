import { useEffect, useLayoutEffect, useState, type RefObject } from 'react';

import { groupManagementGeometry, type GroupManagementPopoverAnchor, type ViewportSize } from './groupManagementGeometry';

export function useGroupMenuGeometry(
  dialogRef: RefObject<HTMLDivElement | null>,
  isOpen: boolean,
  spaceId: string | undefined,
  page: string,
  anchor: GroupManagementPopoverAnchor | null,
  fixedHeight?: number,
) {
  const [viewport, setViewport] = useState<ViewportSize>();
  const [popoverHeight, setPopoverHeight] = useState(300);
  const [titlebarBottom, setTitlebarBottom] = useState(32);
  useLayoutEffect(() => {
    const el = dialogRef.current;
    if (!el || !isOpen) return;
    const measure = () => {
      if (fixedHeight === undefined) setPopoverHeight(el.offsetHeight);
      setTitlebarBottom(document.querySelector('.app-native-titlebar')?.getBoundingClientRect().bottom ?? 0);
    };
    measure();
    const observer = window.ResizeObserver && new window.ResizeObserver(measure);
    observer?.observe(el);
    return () => observer?.disconnect();
  }, [dialogRef, isOpen, page, spaceId, fixedHeight]);

  useEffect(() => {
    if (!isOpen || typeof window === 'undefined') return undefined;
    const updateViewport = () => setViewport({ width: window.innerWidth, height: window.innerHeight });
    updateViewport();
    window.addEventListener('resize', updateViewport);
    return () => window.removeEventListener('resize', updateViewport);
  }, [isOpen]);

  return groupManagementGeometry(anchor, viewport, popoverHeight, titlebarBottom, fixedHeight);
}
