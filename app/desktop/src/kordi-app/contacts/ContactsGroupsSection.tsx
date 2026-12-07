import { useMemo, useState } from 'react';

import { SidebarListRow } from '@/components/SidebarListChrome';
import { CommonGroundHugIcon } from '@/features/commonGround/CommonGroundHugIcon';
import type { ParticipantSpaceViewModel } from '../types';
import { ContactsListSection } from './ContactsListSection';
import { GroupAvatar } from '../components/GroupAvatar';
import { GROUP_ROWS_PREVIEW, contactsGroupRows, visibleGroupRows } from './contactsGroupRows';
import { isGroundingGroupSpace } from './groundingGroup';

function peopleLabel(space: ParticipantSpaceViewModel) {
  const count = space.participants.filter((participant) => participant.kind === 'human').length;
  return `${count} ${count === 1 ? 'person' : 'people'}`;
}

/** The group's own picture, else its human members' avatars (agents left out). */
function GroupTile({ space }: { space: ParticipantSpaceViewModel }) {
  const humans = space.avatarStack.filter((avatar) => avatar.kind === 'human');
  return <GroupAvatar avatars={humans.length ? humans : space.avatarStack} imageUrl={space.groupAvatar?.imageUrl} name={space.title} />;
}

/** A group on the Chats row grid: the people count under the name and the last activity in the time column. */
function ContactsGroupRow({ space, onOpen }: { space: ParticipantSpaceViewModel; onOpen: () => void }) {
  return (
    <SidebarListRow
      onClick={onOpen}
      className="app-contact-row app-group-row"
      avatar={<GroupTile space={space} />}
      title={space.title}
      subtitle={(
        <span className="app-group-people">
          {isGroundingGroupSpace(space) ? (
            <span className="inline-flex shrink-0" role="img" aria-label="Grounding">
              <CommonGroundHugIcon className="h-[11px] w-[11px]" />
            </span>
          ) : null}
          <span className="min-w-0 truncate">{peopleLabel(space)}</span>
        </span>
      )}
      subtitleClassName="app-contact-row-meta"
      meta={space.updatedAtLabel || undefined}
    />
  );
}

/** Collapsible Groups block in the Contacts list; hidden when no group matches. */
export function ContactsGroupsSection({
  spaces,
  search,
  onOpenGroup,
}: {
  spaces: readonly ParticipantSpaceViewModel[];
  search: string;
  onOpenGroup: (space: ParticipantSpaceViewModel) => void;
}) {
  const [expanded, setExpanded] = useState(true);
  const [showAll, setShowAll] = useState(false);
  const rows = useMemo(() => contactsGroupRows(spaces, search), [spaces, search]);
  if (rows.length === 0) return null;
  const visible = visibleGroupRows(rows, search, showAll);
  const canToggle = !search.trim() && rows.length > GROUP_ROWS_PREVIEW;
  return (
    <ContactsListSection label="Groups" count={rows.length} expanded={expanded} onToggle={() => setExpanded((open) => !open)}>
      {visible.map((space) => (
        <ContactsGroupRow key={space.id} space={space} onOpen={() => onOpenGroup(space)} />
      ))}
      {canToggle ? (
        <button type="button" className="app-group-show-all app-sidebar-list-more" onClick={() => setShowAll((all) => !all)}>
          {showAll ? 'Show less' : `Show all ${rows.length}`}
        </button>
      ) : null}
    </ContactsListSection>
  );
}
