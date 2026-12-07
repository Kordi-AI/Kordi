import type { ButtonHTMLAttributes, ComponentType, ReactNode } from 'react';
import { ChevronDown, ChevronRight, Search } from 'lucide-react';

import { cn } from '@/lib/utils';

/**
 * Header and search shared by every list in the sidebar session panel (Chats, Contacts, Factory),
 * so the lists line up when switching pages.
 */
export function SidebarListHeader({ title, after, children }: {
  title: ReactNode;
  /** Shown right after the title, such as a sync indicator. */
  after?: ReactNode;
  /** Actions on the right. */
  children?: ReactNode;
}) {
  return (
    <div className="app-chat-sidebar-header mb-2 flex items-center justify-between gap-2.5">
      <div className="flex min-w-0 items-center gap-1">
        <h2 className="m-0 shrink-0 truncate text-[15px] font-semibold text-white">{title}</h2>
        {after}
      </div>
      {children ? <div className="app-chat-sidebar-actions flex shrink-0 items-center gap-2">{children}</div> : null}
    </div>
  );
}

export function SidebarListAction({ icon: Icon, label, onClick, disabled, expanded }: {
  icon: ComponentType<{ className?: string; 'aria-hidden'?: boolean | 'true' }>;
  label: string;
  onClick: (event: React.MouseEvent<HTMLButtonElement>) => void;
  disabled?: boolean;
  expanded?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      aria-expanded={expanded}
      className="app-icon-button app-utility-button grid h-8 w-8 place-items-center rounded-[10px] p-0 transition disabled:pointer-events-none disabled:opacity-50"
      title={label}
      aria-label={label}
    >
      <Icon className="h-4 w-4 stroke-[2.2]" aria-hidden="true" />
    </button>
  );
}

export function SidebarSearchField({ value, onChange, placeholder, label, className, autoFocus, onEnter, trailing }: {
  value: string;
  onChange: (value: string) => void;
  placeholder: string;
  label?: string;
  className?: string;
  autoFocus?: boolean;
  /** Runs on Enter, for fields that search on demand instead of as you type. */
  onEnter?: () => void;
  /** A control at the right edge of the field, such as a filter menu. It sits outside the label. */
  trailing?: ReactNode;
}) {
  const field = (
    <label className={cn(trailing ? 'flex min-w-0 flex-1 items-center gap-2' : 'app-input-shell app-workspace-search mb-2 flex items-center gap-2 rounded-lg px-2.5 py-1.5', !trailing && className)}>
      <Search className="h-3.5 w-3.5 shrink-0 text-slate-400" aria-hidden="true" />
      <input
        value={value}
        onChange={(event) => onChange(event.target.value)}
        placeholder={placeholder}
        aria-label={label ?? placeholder}
        autoFocus={autoFocus}
        onKeyDown={onEnter ? (event) => {
          if (event.key !== 'Enter' || event.nativeEvent.isComposing) return;
          event.preventDefault();
          onEnter();
        } : undefined}
        className="w-full min-w-0 bg-transparent text-[13px] text-white outline-none placeholder:text-slate-400"
      />
    </label>
  );
  if (!trailing) return field;
  return (
    <div className={cn('app-input-shell app-workspace-search app-sidebar-search-with-trailing mb-2 flex items-center gap-2 rounded-lg py-1.5 pl-2.5 pr-1', className)}>
      {field}
      {trailing}
    </div>
  );
}

/**
 * A two-line row on the shared list grid (sidebar-list.css), as in Chats: avatar, title over a
 * second line, and a time or state beside the second line. Selection colors the title.
 */
export function SidebarListRow({ avatar, title, subtitle, meta, selected = false, className, subtitleClassName, ...props }: Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'title'> & {
  avatar: ReactNode;
  title: ReactNode;
  subtitle?: ReactNode;
  meta?: ReactNode;
  selected?: boolean;
  subtitleClassName?: string;
}) {
  return (
    <button type="button" aria-current={selected ? 'true' : undefined} className={cn('app-sidebar-list-row', className)} {...props}>
      <span className="app-sidebar-list-row-avatar">{avatar}</span>
      <span className="app-sidebar-list-row-text">
        <span className="app-sidebar-list-row-title">{title}</span>
        {subtitle ? <span className={cn('app-sidebar-list-row-subtitle', subtitleClassName)}>{subtitle}</span> : null}
      </span>
      {meta ? <span className="app-sidebar-list-row-meta">{meta}</span> : null}
    </button>
  );
}

/** A collapsible section of list rows with a heading on the list edge and an optional count. */
export function SidebarListSection({ label, count, expanded, onToggle, className, children }: {
  label: string;
  count?: number;
  expanded: boolean;
  onToggle: () => void;
  className?: string;
  children: ReactNode;
}) {
  const Chevron = expanded ? ChevronDown : ChevronRight;
  return (
    <section aria-label={label} className={cn('app-sidebar-list-section', className)}>
      <button type="button" onClick={onToggle} aria-expanded={expanded} className="app-sidebar-list-heading">
        <span className="min-w-0 truncate">{label}</span>
        <Chevron className="app-sidebar-list-heading-chevron" aria-hidden="true" />
        {count !== undefined ? <span className="app-sidebar-list-heading-count">{count}</span> : null}
      </button>
      {expanded ? <div className="app-sidebar-list-rows grid">{children}</div> : null}
    </section>
  );
}
