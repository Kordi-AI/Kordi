import { useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';

import { soleGroupChannel } from '@/features/chat/groupChatPresentation';
import { useSessionPanelSlot } from '@/app/sessionPanelSlot';

import { useRoomInvitations } from '@/features/commonGround/roomInvitations';
import { cn } from '@/lib/utils';
import type { ParticipantSpaceViewModel } from '../types';
import { ContactDetailDialog, ContactDetailEmpty, ContactDetailPane } from './ContactDetailPane';
import { ContactsRoomInvitationDetail } from './ContactsRoomInvitationDetail';
import { ContactsGroupChannelsDialog } from './ContactsGroupChannelsDialog';
import { ContactsListColumn } from './ContactsListColumn';
import type { ContactsPageProps } from './contactsPageTypes';
import {
  useContactRequestActions,
  useEscapeToDeselect,
  useIsNarrowContainer,
  usePartitionedContactRequests,
  useSelectedContactRequest,
} from './useContactsPageState';

/** Below this page width the detail falls back to a modal over the full-width list. */
const CONTACTS_SPLIT_MIN_WIDTH = 720;

export function ContactsPage(props: ContactsPageProps) {
  const {
    contactOverlayMode,
    activeContact,
    activeContactRequest,
    onCloseOverlay,
    onMessageContact,
    onRemoveContact,
    contactProfileHost,
    contactMute,
    onOpenAgentSettings,
    sharedConversationFor,
    leadingDetail,
  } = props;
  const [selectedGroupId, setSelectedGroupId] = useState<string | null>(null);
  const selectedGroup = props.groupSpaces?.find((space) => space.id === selectedGroupId);
  const rootRef = useRef<HTMLDivElement>(null);
  const slot = useSessionPanelSlot();
  // With the list in the sidebar the detail always has the page to itself.
  const isNarrow = useIsNarrowContainer(rootRef, CONTACTS_SPLIT_MIN_WIDTH) && !slot;
  const requests = usePartitionedContactRequests(props.contactRequests);
  const requestActions = useContactRequestActions(props.onAcceptRequest, props.onRejectRequest);
  const selectedRequest = useSelectedContactRequest(props.contactRequests, props.activeContactRequestId, activeContactRequest);
  const detailMode = contactOverlayMode === 'request' && !selectedRequest ? null : contactOverlayMode;
  const hasLeadingDetail = leadingDetail !== undefined && leadingDetail !== null && leadingDetail !== false;
  // A group invitation opened from Requests shows while no contact, request or Grounding is open.
  const rooms = useRoomInvitations();
  const invitation = !detailMode && !hasLeadingDetail ? rooms.selected : null;
  const { store: roomStore } = rooms;
  useEffect(() => {
    // Opening a contact, a request or Grounding closes the invitation.
    if (detailMode || hasLeadingDetail) roomStore.select(null);
  }, [detailMode, hasLeadingDetail, roomStore]);
  useEscapeToDeselect(
    hasLeadingDetail || Boolean(invitation) || (Boolean(detailMode) && !(detailMode === 'request' && requestActions.busy)),
    invitation ? () => roomStore.select(null) : onCloseOverlay,
  );

  const detailProps = detailMode && !hasLeadingDetail ? {
    mode: detailMode,
    activeContact,
    activeContactRequest: selectedRequest,
    onCloseOverlay,
    onMessageContact,
    onRemoveContact,
    contactProfileHost,
    contactMute,
    onOpenAgentSettings,
    sharedConversationFor,
    groupSpaces: props.groupSpaces,
    requestActions,
  } : null;

  const listProps = { ...props, requests, requestActions, fullWidth: isNarrow,
    onOpenGroup: props.onOpenGroup ? (space: ParticipantSpaceViewModel) => {
      const channel = soleGroupChannel(space);
      if (!channel) return setSelectedGroupId(space.id);
      onCloseOverlay();
      props.onOpenGroup?.(space, channel.id);
    } : undefined,
  };

  return (
    <div ref={rootRef} className={cn('app-contacts-page relative flex h-full min-h-0 min-w-0 flex-1', isNarrow && 'is-narrow')}>
      {slot
        ? createPortal(<ContactsListColumn {...listProps} inSidebar />, slot)
        : isNarrow && (hasLeadingDetail || invitation) ? null : <ContactsListColumn {...listProps} inSidebar={false} />}
      {hasLeadingDetail ? (
        <div className="app-contacts-detail-pane app-contacts-leading-detail relative flex min-h-0 min-w-0 flex-1 flex-col">
          {leadingDetail}
        </div>
      ) : null}
      {invitation ? <ContactsRoomInvitationDetail invitation={invitation} state={rooms} store={roomStore} /> : null}
      {!isNarrow && !hasLeadingDetail && !invitation && (detailProps ? <ContactDetailPane {...detailProps} /> : <ContactDetailEmpty />)}
      {isNarrow && detailProps ? <ContactDetailDialog {...detailProps} /> : null}
      {selectedGroup ? (
        <ContactsGroupChannelsDialog space={selectedGroup} onDismiss={() => setSelectedGroupId(null)}
          onSelectChannel={(sessionId) => {
            setSelectedGroupId(null);
            onCloseOverlay();
            props.onOpenGroup?.(selectedGroup, sessionId);
          }} />
      ) : null}
    </div>
  );
}
