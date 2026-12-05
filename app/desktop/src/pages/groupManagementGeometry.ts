import type { CSSProperties, KeyboardEvent as ReactKeyboardEvent } from 'react';

export const GROUP_MANAGEMENT_FOCUSABLE_SELECTOR = [
  'button:not([disabled])',
  'input:not([disabled])',
  'textarea:not([disabled])',
  'select:not([disabled])',
  'a[href]',
  '[tabindex]:not([tabindex="-1"])',
].join(',');
export const GROUP_MEMBER_GRID_COLUMNS = 4;
const COLLAPSED_MEMBER_GRID_ROWS = 5;
export const COLLAPSED_MEMBER_GRID_ITEMS = GROUP_MEMBER_GRID_COLUMNS * COLLAPSED_MEMBER_GRID_ROWS;

export type GroupManagementPopoverAnchor = {
  left: number;
  top: number;
  width: number;
  height: number;
};

type PopoverPlacement = 'right' | 'left' | 'floating';
type GroupPopoverStyle = CSSProperties & {
  '--app-group-management-enter-x'?: string;
  '--app-group-management-origin'?: string;
};

type GroupPopoverGeometry = {
  style: GroupPopoverStyle;
  arrowStyle: CSSProperties;
  placement: PopoverPlacement;
};

export type ViewportSize = {
  width: number;
  height: number;
};

function clamp(value: number, min: number, max: number) {
  return Math.min(Math.max(value, min), Math.max(min, max));
}

export function groupManagementGeometry(
  anchorRect?: GroupManagementPopoverAnchor | null,
  viewport?: ViewportSize,
  measuredHeight = 300,
  titlebarBottom = 32,
): GroupPopoverGeometry {
  const margin = 12;
  const gap = 10;
  const viewportWidth = viewport?.width
    ?? (typeof window === 'undefined' ? 1280 : window.innerWidth);
  const viewportHeight = viewport?.height
    ?? (typeof window === 'undefined' ? 800 : window.innerHeight);
  const width = Math.min(248, Math.max(0, viewportWidth - margin * 2));
  const minTop = Math.max(margin, titlebarBottom + 6);
  const maxHeight = Math.min(760, Math.max(0, viewportHeight - minTop - margin));
  const height = Math.min(maxHeight, measuredHeight);
  let placement: PopoverPlacement = 'floating';
  let left = (viewportWidth - width) / 2;
  let top = (viewportHeight - height) / 2;
  if (anchorRect) {
    const right = anchorRect.left + anchorRect.width + gap;
    const leftOfAnchor = anchorRect.left - width - gap;
    if (right + width <= viewportWidth - margin) {
      placement = 'right';
      left = right;
    } else if (leftOfAnchor >= margin) {
      placement = 'left';
      left = leftOfAnchor;
    }
    top = placement === 'floating' ? anchorRect.top + anchorRect.height + gap : anchorRect.top - 18;
  }
  top = clamp(top, minTop, viewportHeight - height - margin);
  const arrowTop = anchorRect && placement !== 'floating'
    ? clamp(anchorRect.top + anchorRect.height / 2 - top - 6, 22, height - 34)
    : 22;
  return {
    placement,
    arrowStyle: { top: arrowTop },
    style: {
      left: clamp(left, margin, viewportWidth - width - margin),
      top,
      width,
      maxHeight,
      '--app-group-management-enter-x': { right: '-8px', left: '8px', floating: '0px' }[placement],
      '--app-group-management-origin': { right: 'left 26px', left: 'right 26px', floating: 'center' }[placement],
    },
  };
}

function gridColumnCount(grid: HTMLElement) {
  if (typeof window === 'undefined') return GROUP_MEMBER_GRID_COLUMNS;
  const columns = window.getComputedStyle(grid).gridTemplateColumns
    .split(' ')
    .filter(Boolean).length;
  return Math.max(1, columns || GROUP_MEMBER_GRID_COLUMNS);
}

export function handleGridArrowNavigation(event: ReactKeyboardEvent<HTMLButtonElement>) {
  if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'].includes(event.key)) return;
  const grid = event.currentTarget.closest<HTMLElement>('[data-group-member-grid]');
  if (!grid) return;
  const items = Array.from(grid.querySelectorAll<HTMLButtonElement>('[data-group-member-grid-item]'));
  const currentIndex = items.indexOf(event.currentTarget);
  if (currentIndex < 0 || items.length === 0) return;
  const columns = gridColumnCount(grid);
  let nextIndex = currentIndex;
  if (event.key === 'ArrowLeft') nextIndex -= 1;
  if (event.key === 'ArrowRight') nextIndex += 1;
  if (event.key === 'ArrowUp') nextIndex -= columns;
  if (event.key === 'ArrowDown') nextIndex += columns;
  if (event.key === 'Home') nextIndex = 0;
  if (event.key === 'End') nextIndex = items.length - 1;
  nextIndex = clamp(nextIndex, 0, items.length - 1);
  if (nextIndex === currentIndex) return;
  event.preventDefault();
  items[nextIndex]?.focus();
}
