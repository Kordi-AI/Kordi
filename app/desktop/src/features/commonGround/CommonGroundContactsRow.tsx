import { CommonGroundHugIcon } from './CommonGroundHugIcon';

import { SidebarListRow } from '@/components/SidebarListChrome';
import { cn } from '@/lib/utils';

export type CommonGroundContactsRowProps = {
  selected: boolean;
  hasInvitation?: boolean;
  onSelect: () => void;
};

/** Pinned row at the top of the Contacts list that opens Common ground in the detail area. */
export function CommonGroundContactsRow({ selected, hasInvitation = false, onSelect }: CommonGroundContactsRowProps) {
  return (
    <SidebarListRow
      data-help-target="grounding"
      onClick={onSelect}
      selected={selected}
      className={cn('app-contact-row app-common-ground-row', selected && 'app-contact-row-selected')}
      avatar={(
        <span className="app-common-ground-tile relative inline-flex items-center justify-center">
          <CommonGroundHugIcon className="h-5 w-5" />
          {hasInvitation ? <span className="app-common-ground-dot absolute" role="status" aria-label="Room invitation waiting" /> : null}
        </span>
      )}
      title="Grounding"
      subtitle="Match. Meet. Build."
      subtitleClassName="app-contact-row-meta"
    />
  );
}
