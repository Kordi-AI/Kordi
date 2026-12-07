import type { ReactNode } from 'react';

import { SidebarListSection } from '@/components/SidebarListChrome';
import { cn } from '@/lib/utils';

/** A titled, collapsible block of rows in the Contacts list column, on the shared list grid. */
export function ContactsListSection({
  label,
  count,
  expanded,
  onToggle,
  className,
  children,
}: {
  label: string;
  count?: number;
  expanded: boolean;
  onToggle: () => void;
  className?: string;
  children: ReactNode;
}) {
  return (
    <SidebarListSection
      label={label}
      count={count}
      expanded={expanded}
      onToggle={onToggle}
      className={cn('app-contacts-section', className)}
    >
      {children}
    </SidebarListSection>
  );
}
