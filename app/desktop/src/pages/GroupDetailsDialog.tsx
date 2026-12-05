import { filterGroupManagementMembers, normalizedSearch } from './groupManagementMembers';
export { filterGroupManagementMembers } from './groupManagementMembers';
import { useCallback, useEffect, useLayoutEffect, useId, useMemo, useRef, useState } from 'react';
import { Check, ChevronDown, ChevronRight, ChevronUp, LoaderCircle, Plus, Search, Star, UserMinus, X } from 'lucide-react';

import { Button } from '@/components/ui/button';
import { ErrorLine } from '@/components/ui/ErrorLine';
import type {
  CloudGroupInvitation,
  CloudGroupInvitationCreateInput,
  CloudGroupInvitationSummary,
} from '@/features/cloud/authClient';
import type { GroupGroundingPerson } from '@/features/commonGround/groupPeople';
import { GroupAvatarEditor } from '@/kordi-app/components/GroupAvatarEditor';
import { IdentityAvatar } from '@/kordi-app/components/IdentityAvatar';
import {
  buildChatCreateGroupPersonOptions,
  contactCanonicalIdentityRequest,
  participantSpaceCanonicalMembershipSessionIds,
  participantSpaceCanonicalSessionIds,
} from '@/features/chat/chatCreateFlows';
import type { Contact, ConversationParticipant, ParticipantSpaceViewModel } from '@/kordi-app/types';
import { cn } from '@/lib/utils';
import { groupNameIsValid } from '@/features/chat/groupCreateCopy';
import { GroupManagePage, GroupMenuHeading } from '@/pages/GroupManagePage';
import { GroupNameInline } from '@/pages/GroupNameInline';
import { GroupProfileHeader } from '@/pages/GroupProfileHeader';
import { GroupInvitationSharePanel } from '@/pages/GroupInvitationSharePanel';
import { GroupAddPeopleList } from '@/pages/GroupAddPeopleList';
import { useGroupGroundingPeople } from '@/pages/groupGroundingPeople';
import {
  COLLAPSED_MEMBER_GRID_ITEMS,
  GROUP_MANAGEMENT_FOCUSABLE_SELECTOR,
  groupManagementGeometry,
  handleGridArrowNavigation,
  type GroupManagementPopoverAnchor,
  type ViewportSize,
} from '@/pages/groupManagementGeometry';
import { MemberContactProfileContent } from '@/pages/MemberContactProfilePopover';
import {
  isHumanMember,
  isSelfMember,
  groupAdminIds,
  memberStableId,
  memberIsAdmin,
  memberMatchesIdentity,
  contactStableId,
  visibleIdentityLabel,
  duplicateNameCounts,
  hasDuplicateName,
  groupActionErrorMessage,
} from '@/pages/groupManagementIdentity';

export type { GroupManagementPopoverAnchor } from '@/pages/groupManagementGeometry';

export type GroupDetailsDialogProps = {
  isOpen: boolean;
  space: ParticipantSpaceViewModel | null;
  contacts: Contact[];
  currentAccountId?: string | null;
  onClose: () => void;
  onCreateChannel?: (name: string) => Promise<void>;
  onRename: (sessionIds: string[], name: string) => Promise<void> | void;
  onUpdateAvatar?: (sessionIds: string[], dataUrl: string | null) => Promise<void> | void;
  onAddMembers: (sessionIds: string[], contactIds: string[]) => Promise<void> | void;
  onRemoveMember: (sessionIds: string[], identityId: string) => Promise<void> | void;
  onSetAdmin: (sessionIds: string[], identityId: string, isAdmin: boolean) => Promise<void> | void;
  onAddContact?: (accountId: string) => Promise<void> | void;
  onCreateGroupInvitation?: (
    input: CloudGroupInvitationCreateInput,
  ) => Promise<CloudGroupInvitation>;
  onListGroupInvitations?: (groupSpaceId: string) => Promise<CloudGroupInvitationSummary[]>;
  /** Group › Add people's "From Grounding" people (owner or admin); a failure hides the section. */
  onListGroundingPeople?: (groupSpaceId: string) => Promise<GroupGroundingPerson[]>;
  onInviteGroundingPeople?: (groupSpaceId: string, accountIds: string[]) => Promise<void>;
  onMessageContact?: (contact: Contact) => Promise<void> | void;
  onDissolveGroup?: (groupSpaceId: string, sessionIds: string[]) => Promise<void> | void;
  anchorRect?: GroupManagementPopoverAnchor | null;
};

export function GroupDetailsDialog({
  isOpen,
  space,
  contacts,
  currentAccountId,
  onClose,
  onCreateChannel,
  onRename,
  onUpdateAvatar,
  onAddMembers,
  onRemoveMember,
  onSetAdmin,
  onAddContact,
  onCreateGroupInvitation,
  onListGroupInvitations,
  onListGroundingPeople,
  onInviteGroundingPeople,
  onMessageContact,
  onDissolveGroup,
  anchorRect = null,
}: GroupDetailsDialogProps) {
  const memberSearchId = useId();
  const addSearchId = useId();
  const nameInputId = useId();
  const dialogRef = useRef<HTMLDivElement>(null);
  const memberSearchRef = useRef<HTMLInputElement>(null);
  const previouslyFocusedRef = useRef<HTMLElement | null>(null);
  const onCloseRef = useRef(onClose);
  const [viewport, setViewport] = useState<ViewportSize | undefined>(undefined);
  const [nameDraft, setNameDraft] = useState(space?.title ?? '');
  const [memberQuery, setMemberQuery] = useState('');
  const [addQuery, setAddQuery] = useState('');
  const [selectedMemberId, setSelectedMemberId] = useState<string | null>(null);
  const [selectedContactIds, setSelectedContactIds] = useState<string[]>([]);
  const [addPeopleMode, setAddPeopleMode] = useState<'contacts' | 'link'>('contacts');
  const [isEditingName, setIsEditingName] = useState(false);
  const [confirmingRemovalId, setConfirmingRemovalId] = useState<string | null>(null);
  const [pendingAction, setPendingAction] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [gridFocusId, setGridFocusId] = useState<string | null>(null);
  const [showAllMembers, setShowAllMembers] = useState(false);
  // Manage is a second level inside the panel, like the account menu's organization list.
  const [level, setLevel] = useState<{ page: 'main' | 'manage' | 'create-channel' | 'add-people'; direction: 'forward' | 'back' | null }>({ page: 'main', direction: null });
  const [channelDraft, setChannelDraft] = useState('');
  const returnAction = useRef('[data-group-profile-action="manage"]');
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
    if (previous && level.direction && Math.abs(previous - target) > 1 && el.animate && !window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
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
  }, [isOpen, level.page, level.direction, space?.id]);
  const stepBackRef = useRef<() => boolean>(() => false);
  const grounding = useGroupGroundingPeople(onListGroundingPeople);

  const session = space?.sessions[0] ?? null;
  const groupSessionIds = useMemo(
    () => (space ? participantSpaceCanonicalSessionIds(space) : []),
    [space],
  );
  const groupMembershipSessionIds = useMemo(
    () => (space ? participantSpaceCanonicalMembershipSessionIds(space) : []),
    [space],
  );
  const members = useMemo(() => {
    const participants = space?.participants ?? session?.conversation.canonicalParticipants ?? [];
    return participants.filter(isHumanMember);
  }, [session?.conversation.canonicalParticipants, space?.participants]);
  const memberIdentityIds = useMemo(() => new Set(members.flatMap((member) => [
    member.id,
    memberStableId(member),
  ])), [members]);
  const adminIds = useMemo(() => groupAdminIds(space, members), [members, space]);
  const currentMember = members.find(isSelfMember);
  const currentMemberIsAdmin = Boolean(currentMember && memberIsAdmin(currentMember, adminIds, currentAccountId));
  const currentMemberIsCreator = Boolean(currentMember && memberMatchesIdentity(currentMember, space?.groupCreatorIdentityId, currentAccountId));
  const canManageAdmins = currentMemberIsCreator;
  const canManageMembers = currentMemberIsAdmin;
  const canManageGroup = canManageMembers;
  const canInvitePeople = Boolean(currentMember);
  const canShareInvitation = currentMemberIsAdmin && Boolean(onCreateGroupInvitation);
  const adminMembers = members.filter((member) => memberIsAdmin(member, adminIds, currentAccountId));
  const adminCount = adminMembers.length;
  const invitationPermissionHint = adminMembers.length === 1
    ? `Ask ${adminMembers[0].name} to share a link or make you an admin.`
    : 'Ask a group admin to share a link or make you an admin.';
  const addOptions = useMemo(() => (
    buildChatCreateGroupPersonOptions(contacts).filter((option) => {
      const identityId = contactCanonicalIdentityRequest(option.contact).id;
      return !memberIdentityIds.has(option.contact.id)
        && !memberIdentityIds.has(option.id)
        && !memberIdentityIds.has(contactStableId(option.contact))
        && !memberIdentityIds.has(identityId ?? '');
    })
  ), [contacts, memberIdentityIds]);
  const duplicateNames = useMemo(() => duplicateNameCounts([
    ...members.map((member) => member.name),
    ...addOptions.map((option) => option.label),
  ]), [addOptions, members]);
  const filteredMembers = useMemo(
    () => filterGroupManagementMembers(members, memberQuery),
    [memberQuery, members],
  );
  // Keep Add people after the last visible member. When the gallery is
  // collapsed, reserve its final (20th) slot for that action.
  const collapsedVisibleMemberLimit = Math.max(
    1,
    COLLAPSED_MEMBER_GRID_ITEMS - (canInvitePeople ? 1 : 0),
  );
  const memberListCanCollapse = filteredMembers.length > collapsedVisibleMemberLimit;
  const visibleMembers = showAllMembers || !memberListCanCollapse
    ? filteredMembers
    : filteredMembers.slice(0, collapsedVisibleMemberLimit);
  const hiddenMemberCount = Math.max(0, filteredMembers.length - visibleMembers.length);
  const filteredAddOptions = useMemo(() => {
    const needle = normalizedSearch(addQuery);
    if (!needle) return addOptions;
    return addOptions.filter((option) => [
      option.label,
      option.detail,
      option.id,
      contactStableId(option.contact),
    ].some((value) => value?.toLocaleLowerCase().includes(needle)));
  }, [addOptions, addQuery]);
  const selectedMember = members.find((member) => member.id === selectedMemberId) ?? null;
  const selectedAddContactIds = addOptions
    .filter((option) => selectedContactIds.includes(option.id))
    .map((option) => option.id);
  const presenceByContactId = useMemo(
    () => new Map(contacts.map((contact) => [contactStableId(contact), contact.presenceStatus])),
    [contacts],
  );
  const gridItemIds = useMemo(() => [
    ...visibleMembers.map((member) => member.id),
    ...(canInvitePeople ? ['__add_people__'] : []),
  ], [canInvitePeople, visibleMembers]);

  const memberPresence = useCallback((member: ConversationParticipant) => (
    presenceByContactId.get(memberStableId(member)) ?? member.presenceStatus ?? 'offline'
  ), [presenceByContactId]);

  useEffect(() => {
    onCloseRef.current = onClose;
  }, [onClose]);

  useEffect(() => {
    if (!isOpen) return;
    setNameDraft(space?.title ?? '');
    setMemberQuery('');
    setAddQuery('');
    setSelectedMemberId(null);
    setSelectedContactIds([]);
    setAddPeopleMode('contacts');
    setIsEditingName(false);
    setConfirmingRemovalId(null);
    setPendingAction(null);
    setActionError(null);
    setGridFocusId(null);
    setShowAllMembers(false);
    setLevel({ page: 'main', direction: null });
  }, [isOpen, space?.id, space?.title]);

  // Escape cancels a rename, then steps back from Manage, before it closes the panel.
  useEffect(() => {
    stepBackRef.current = () => {
      if (isEditingName) {
        if (pendingAction !== 'rename') { setIsEditingName(false); setActionError(null); }
        return true;
      }
      if (level.page === 'main') return false;
      if (pendingAction) return true;
      if (level.page === 'add-people') {
        setSelectedContactIds([]);
        grounding.reset();
      }
      setActionError(null);
      setLevel({ page: 'main', direction: 'back' });
      return true;
    };
  });

  // The focused control unmounts when the level changes; keep keyboard focus in the panel.
  useEffect(() => {
    if (level.direction === null) return;
    dialogRef.current?.querySelector<HTMLElement>(
      {
        'add-people': '[data-group-manage-back]',
        manage: '[data-group-manage-back]',
        'create-channel': '[data-channel-name]',
        main: returnAction.current,
      }[level.page],
    )?.focus({ preventScroll: true });
  }, [level]);

  useEffect(() => {
    if (!isOpen || typeof window === 'undefined') return undefined;
    const updateViewport = () => setViewport({ width: window.innerWidth, height: window.innerHeight });
    updateViewport();
    window.addEventListener('resize', updateViewport);
    return () => window.removeEventListener('resize', updateViewport);
  }, [isOpen]);

  useEffect(() => {
    if (!isOpen || !space || typeof document === 'undefined' || typeof window === 'undefined') return undefined;
    previouslyFocusedRef.current = document.activeElement instanceof HTMLElement
      ? document.activeElement
      : null;
    memberSearchRef.current?.focus();
    const handleKeyDown = (event: KeyboardEvent) => {
      if (document.querySelector('[data-app-dialog-backdrop]')) return; // A confirmation dialog above owns the keys.
      if (event.key === 'Escape') {
        if (dialogRef.current?.querySelector('[data-group-avatar-menu]')) return;
        event.preventDefault();
        event.stopPropagation();
        if (!stepBackRef.current()) onCloseRef.current();
        return;
      }
      if (event.key !== 'Tab') return;
      const dialog = dialogRef.current;
      if (!dialog) return;
      const focusable = Array.from(dialog.querySelectorAll<HTMLElement>(GROUP_MANAGEMENT_FOCUSABLE_SELECTOR))
        .filter((element) => element.getAttribute('aria-hidden') !== 'true');
      if (focusable.length === 0) {
        event.preventDefault();
        dialog.focus();
        return;
      }
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    document.addEventListener('keydown', handleKeyDown, true);
    return () => {
      document.removeEventListener('keydown', handleKeyDown, true);
      const previous = previouslyFocusedRef.current;
      queueMicrotask(() => previous?.focus());
    };
  }, [isOpen, space?.id]);

  if (!isOpen || !space || groupSessionIds.length === 0) return null;
  const groupSpaceId = space.id.trim().replace(/^group:/, '');

  const { style, arrowStyle, placement } = groupManagementGeometry(anchorRect, viewport, popoverHeight, titlebarBottom);
  const resolvedGridFocusId = gridFocusId && gridItemIds.includes(gridFocusId)
    ? gridFocusId
    : gridItemIds[0] ?? null;

  const runAction = async (
    actionId: string,
    action: () => Promise<void> | void,
    onSuccess?: () => void,
  ) => {
    if (pendingAction) return;
    setPendingAction(actionId);
    setActionError(null);
    try {
      await action();
      onSuccess?.();
    } catch (error) {
      setActionError(groupActionErrorMessage(error));
    } finally {
      setPendingAction(null);
    }
  };

  // Enter, the check button or leaving the field: an empty name is refused, an unchanged one just closes.
  const commitRename = () => {
    const name = nameDraft.trim();
    if (!canManageGroup || !isEditingName || pendingAction) return;
    if (!groupNameIsValid(name)) {
      setActionError('Enter a group name.');
    } else if (name === space.title.trim()) {
      setIsEditingName(false);
    } else {
      void runAction('rename', () => onRename(groupSessionIds, name), () => setIsEditingName(false));
    }
  };

  const toggleAddContact = (contactId: string) => {
    setSelectedContactIds((current) => (
      current.includes(contactId)
        ? current.filter((id) => id !== contactId)
        : [...current, contactId]
    ));
  };

  const openAddPeople = (trigger: string) => {
    if (!canInvitePeople) return;
    setSelectedMemberId(null);
    setConfirmingRemovalId(null);
    setActionError(null);
    setIsEditingName(false);
    returnAction.current = trigger;
    setLevel({ page: 'add-people', direction: 'forward' });
    setAddPeopleMode('contacts');
    grounding.load(currentMemberIsAdmin ? groupSpaceId : null);
    setAddQuery('');
  };

  return (
    <>
      <button
        type="button"
        className="fixed inset-0 z-50 cursor-default bg-transparent"
        aria-label="Close group management"
        onClick={pendingAction ? undefined : onClose}
      />
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label={level.page === 'create-channel' ? 'Create channel' : level.page === 'add-people' ? 'Add people' : 'Group management'}
        aria-busy={pendingAction ? 'true' : undefined}
        tabIndex={-1}
        data-group-management-surface="popover"
        data-popover-placement={placement}
        data-member-count={members.length}
        data-filtered-member-count={filteredMembers.length}
        className="app-transient-surface app-frosted-popover app-group-management-popover app-group-management-popover-enter fixed z-[60] overflow-hidden rounded-[16px]"
        style={style}
        onMouseDown={(event) => event.stopPropagation()}
      >
        {placement !== 'floating' ? (
          <div
            aria-hidden="true"
            className={cn(
              'app-group-management-popover-arrow absolute h-3.5 w-3.5 rotate-45',
              placement === 'right' ? '-left-[0.45rem]' : '-right-[0.45rem]',
            )}
            style={arrowStyle}
          />
        ) : null}

        {level.page === 'create-channel' && onCreateChannel ? (
          <form key="create-channel" className="app-group-management-layout app-group-management-level app-group-manage-page" data-direction={level.direction ?? undefined}
            onSubmit={(event) => {
              event.preventDefault();
              const name = channelDraft.trim();
              if (name) void runAction('create-channel', () => onCreateChannel(name), onClose);
            }}>
            <GroupMenuHeading title="Create channel" disabled={Boolean(pendingAction)} onBack={() => stepBackRef.current()} />
            <div className="app-transient-divider flex items-center gap-2 border-t pt-2">
              <input data-channel-name aria-label="Channel name" placeholder="Channel name" maxLength={200} required
                className="app-input h-8 min-w-0 flex-1 rounded-md border px-2 text-[12px]" value={channelDraft} disabled={Boolean(pendingAction)} onChange={(event) => setChannelDraft(event.target.value)} />
              <button type="submit" className="app-button-primary h-8 rounded-md px-3 text-[12px] font-medium" disabled={!channelDraft.trim() || Boolean(pendingAction)}>{pendingAction ? 'Creating…' : 'Create'}</button>
            </div>
            {actionError ? <ErrorLine className="mt-2">{actionError}</ErrorLine> : null}
          </form>
        ) : level.page === 'add-people' ? (
          <div key="add-people" className="app-group-management-layout app-group-management-level app-group-manage-page app-transient-scroll overflow-y-auto" data-direction={level.direction ?? undefined}>
            <GroupMenuHeading title="Add people" disabled={Boolean(pendingAction)} onBack={() => stepBackRef.current()} />
            <div className="app-transient-divider border-t">
              <div className="app-filter-tabs app-group-management-add-tabs my-2 w-full" role="tablist" aria-label="Ways to add people">
                <button
                  type="button"
                  role="tab"
                  aria-selected={addPeopleMode === 'contacts'}
                  className={addPeopleMode === 'contacts' ? 'app-filter-tab app-filter-tab-active' : 'app-filter-tab'}
                  onClick={() => {
                    setAddPeopleMode('contacts');
                    setActionError(null);
                  }}
                >
                  People
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={addPeopleMode === 'link'}
                  className={addPeopleMode === 'link' ? 'app-filter-tab app-filter-tab-active' : 'app-filter-tab'}
                  onClick={() => {
                    setAddPeopleMode('link');
                    setActionError(null);
                  }}
                >
                  Invite link
                </button>
              </div>

              {addPeopleMode === 'contacts' ? (
                <GroupAddPeopleList
                  searchId={addSearchId}
                  query={addQuery}
                  onQueryChange={setAddQuery}
                  addOptions={addOptions}
                  filteredAddOptions={filteredAddOptions}
                  selectedContactIds={selectedContactIds}
                  selectedAddContactIds={selectedAddContactIds}
                  onToggleContact={toggleAddContact}
                  duplicateNames={duplicateNames}
                  grounding={grounding}
                  disabled={!canInvitePeople}
                  pendingAction={pendingAction}
                  onSubmit={() => {
                    void runAction(
                      'add-members',
                      async () => {
                        if (selectedAddContactIds.length) await onAddMembers(groupMembershipSessionIds, selectedAddContactIds);
                        if (grounding.selected.length && onInviteGroundingPeople) await onInviteGroundingPeople(groupSpaceId, grounding.selected);
                      },
                      () => {
                        setSelectedContactIds([]);
                        grounding.reset();
                        setLevel({ page: 'main', direction: 'back' });
                      },
                    );
                  }}
                />
              ) : (
                <GroupInvitationSharePanel
                  key={groupSpaceId}
                  hidden={false}
                  space={space}
                  canShareInvitation={canShareInvitation}
                  permissionHint={invitationPermissionHint}
                  pendingAction={pendingAction}
                  onCreateGroupInvitation={onCreateGroupInvitation}
                  onListGroupInvitations={onListGroupInvitations}
                  runAction={runAction}
                  onError={setActionError}
                />
              )}
              {actionError ? <ErrorLine className="mt-2">{actionError}</ErrorLine> : null}
            </div>
          </div>
        ) : level.page === 'manage' && onDissolveGroup ? (
          <div key="manage" className="app-group-management-layout app-group-management-level flex min-h-0 w-full flex-col" data-direction={level.direction ?? undefined}>
            <GroupManagePage spaceId={space.id} title={space.title} sessionIds={groupMembershipSessionIds} disabled={Boolean(pendingAction)}
              onBack={() => setLevel({ page: 'main', direction: 'back' })} onDissolveGroup={onDissolveGroup} />
          </div>
        ) : (
        <div key="main" className="app-group-management-layout app-group-management-level flex min-h-0 w-full flex-col" data-direction={level.direction ?? undefined}>
          <GroupProfileHeader
            space={space}
            memberCount={members.length}
            adminCount={adminCount}
            canInvitePeople={canInvitePeople}
            titleSlot={(
              <GroupNameInline title={space.title} canRename={canManageGroup} isEditing={isEditingName} draft={nameDraft}
                saving={pendingAction === 'rename'} inputId={nameInputId} onCommit={commitRename}
                onDraftChange={(value) => { setNameDraft(value); setActionError(null); }}
                onStartEditing={() => { setNameDraft(space.title); setIsEditingName(true); setActionError(null); }} />
            )}
            avatarEditor={onUpdateAvatar && canManageGroup ? (
              <GroupAvatarEditor
                avatars={space.avatarStack}
                name={space.title}
                imageUrl={space.groupAvatar?.imageUrl}
                avatarClassName="h-11 w-11"
                disabled={Boolean(pendingAction)}
                onUpload={(dataUrl) => onUpdateAvatar(groupMembershipSessionIds, dataUrl)}
                onRemove={() => onUpdateAvatar(groupMembershipSessionIds, null)}
              />
            ) : undefined}
            onClose={onClose}
            onCreateChannel={onCreateChannel ? () => {
              returnAction.current = '[data-group-profile-action="create-channel"]';
              setChannelDraft('');
              setActionError(null);
              setLevel({ page: 'create-channel', direction: 'forward' });
            } : undefined}
            onAddPeople={() => openAddPeople('[data-group-profile-action="add-people"]')}
            onManage={canManageGroup && onDissolveGroup ? () => {
              setIsEditingName(false);
              setActionError(null);
              returnAction.current = '[data-group-profile-action="manage"]';
              setLevel({ page: 'manage', direction: 'forward' });
            } : undefined}
          />

          <div
            className="app-transient-scroll min-h-0 flex-1 overflow-y-auto overscroll-contain px-3 pb-4 pt-3"
            onClick={(event) => {
              const target = event.target;
              if (!(target instanceof Element)) return;
              if (target.closest('[data-group-member-grid-item], [data-group-member-actions]')) return;
              setSelectedMemberId(null);
              setConfirmingRemovalId(null);
            }}
          >
            {actionError ? (
              <ErrorLine className="mb-3 mt-0">{actionError}</ErrorLine>
            ) : null}

            <>
              <section aria-label="Group members">
                <label htmlFor={memberSearchId} className="sr-only">Search group members</label>
                <div className="app-group-management-search relative mb-3">
                  <Search aria-hidden="true" className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[color:var(--utility-muted-text)]" />
                  <input
                    ref={memberSearchRef}
                    id={memberSearchId}
                    type="search"
                    value={memberQuery}
                    onChange={(event) => {
                      setMemberQuery(event.target.value);
                      setShowAllMembers(false);
                    }}
                    onKeyDown={(event) => {
                      if (event.key !== 'ArrowDown') return;
                      const firstItem = dialogRef.current?.querySelector<HTMLButtonElement>('[data-group-member-grid-item]');
                      if (!firstItem) return;
                      event.preventDefault();
                      firstItem.focus();
                    }}
                    placeholder="Search members"
                    className="app-input-shell h-9 w-full rounded-[11px] py-2 pl-8 pr-3 text-[12px] outline-none"
                  />
                </div>
                <span className="sr-only" aria-live="polite">
                  {memberQuery ? `${filteredMembers.length} of ${members.length} members` : `${members.length} members`}
                </span>

                <div
                  role="group"
                  aria-label="Group members"
                  data-group-member-grid
                  id={`${memberSearchId}-member-grid`}
                  className="app-group-management-member-grid"
                >
                  {visibleMembers.map((member) => {
                    const admin = memberIsAdmin(member, adminIds, currentAccountId);
                    const selected = selectedMember?.id === member.id;
                    const identityLabel = visibleIdentityLabel(memberStableId(member));
                    const showIdentityLabel = hasDuplicateName(member.name, duplicateNames)
                      && identityLabel
                      && identityLabel !== member.name;
                    // Online people's names take the accent; the description keeps it from being colour-only.
                    const showsOnline = !isSelfMember(member) && memberPresence(member) === 'online';
                    return (
                      <button
                        key={member.id}
                        type="button"
                        data-group-member-grid-item
                        data-member-role={admin ? 'admin' : 'member'}
                        aria-label={`${member.name}, ${admin ? 'admin' : 'member'}${showIdentityLabel ? `, ${identityLabel}` : ''}`}
                        aria-description={showsOnline ? 'online' : undefined}
                        data-member-presence={showsOnline ? 'online' : undefined}
                        aria-expanded={selected}
                        aria-controls={selected ? `${memberSearchId}-member-actions` : undefined}
                        tabIndex={resolvedGridFocusId === member.id ? 0 : -1}
                        className={cn('app-group-management-member-tile min-w-0 rounded-[12px] px-1 py-2 text-center transition', selected && 'app-group-management-member-tile-selected')}
                        onFocus={() => setGridFocusId(member.id)}
                        onKeyDown={handleGridArrowNavigation}
                        onClick={() => {
                          setConfirmingRemovalId(null);
                          setActionError(null);
                          setSelectedMemberId((current) => (current === member.id ? null : member.id));
                        }}
                      >
                        <span className="relative mx-auto block h-9 w-9">
                          <IdentityAvatar
                            kind="human"
                            seed={member.avatarKey ?? memberStableId(member)} isSelf={isSelfMember(member)}
                            name={member.name}
                            imageUrl={member.profileImageUrl}
                            className="h-9 w-9 border border-white/10"
                            presenceStatus={memberPresence(member)}
                            presenceLabel={`${member.name} is ${memberPresence(member) === 'online' ? 'online' : 'offline'}`}
                          />
                          {admin ? (
                            <span className="app-group-management-admin-mark absolute -right-0.5 -top-0.5 grid h-4 w-4 place-items-center rounded-full" aria-hidden="true">
                              <Star className="h-3 w-3 fill-current" strokeWidth={1.75} />
                            </span>
                          ) : null}
                        </span>
                        <span className={cn('mt-1.5 block truncate text-[10.5px] font-medium leading-4', showsOnline && 'app-contacts-presence-online')} title={member.name}>
                          {member.name}
                        </span>
                        {showIdentityLabel ? (
                          <span className="block truncate text-[9.5px] leading-3 text-[color:var(--utility-muted-text)]">
                            {identityLabel}
                          </span>
                        ) : null}
                      </button>
                    );
                  })}

                  {canInvitePeople ? (
                    <button
                      type="button"
                      data-group-member-grid-item
                      aria-label="Add people"
                      tabIndex={resolvedGridFocusId === '__add_people__' ? 0 : -1}
                      className="app-group-management-member-tile app-group-management-add-tile min-w-0 rounded-[12px] px-1 py-2 text-center transition"
                      onFocus={() => setGridFocusId('__add_people__')}
                      onKeyDown={handleGridArrowNavigation}
                      onClick={() => openAddPeople('.app-group-management-add-tile')}
                    >
                      <span className="app-group-management-add-avatar mx-auto grid h-9 w-9 place-items-center rounded-[12px] border border-dashed">
                        <Plus className="h-4 w-4" />
                      </span>
                      <span className="mt-1.5 block truncate text-[10.5px] font-medium leading-4">Add</span>
                    </button>
                  ) : null}
                </div>

                {memberListCanCollapse ? (
                  <button
                    type="button"
                    className="app-button-quiet app-group-management-show-all mt-1 flex w-full items-center justify-center gap-1 rounded-[9px] py-1.5 text-[10px] font-medium"
                    aria-expanded={showAllMembers}
                    aria-controls={`${memberSearchId}-member-grid`}
                    onClick={() => setShowAllMembers((current) => !current)}
                  >
                    {showAllMembers ? 'Show less' : 'Show all'}
                    {showAllMembers
                      ? <ChevronUp className="h-3 w-3" aria-hidden="true" />
                      : <ChevronDown className="h-3 w-3" aria-hidden="true" />}
                    {!showAllMembers && hiddenMemberCount > 0 ? (
                      <span className="sr-only"> ({hiddenMemberCount} more people)</span>
                    ) : null}
                  </button>
                ) : null}

                {filteredMembers.length === 0 ? (
                  <div className="app-group-management-empty mt-2 rounded-[11px] px-2.5 py-3 text-center text-[11px]">
                    No members match “{memberQuery.trim()}”.
                  </div>
                ) : null}
              </section>

              {selectedMember ? (() => {
                const admin = memberIsAdmin(selectedMember, adminIds, currentAccountId);
                const isCreator = memberMatchesIdentity(selectedMember, space.groupCreatorIdentityId, currentAccountId);
                const isSelf = isSelfMember(selectedMember);
                const canChangeAdminRole = canManageAdmins && !isCreator;
                const canRemoveMember = !isCreator && (
                  isSelf || (canManageMembers && !admin)
                );
                const isPending = pendingAction === `admin:${selectedMember.id}`
                  || pendingAction === `remove:${selectedMember.id}`;
                return (
                  <section
                    id={`${memberSearchId}-member-actions`}
                    aria-label={`Manage ${selectedMember.name}`}
                    data-group-member-actions
                    className="app-group-management-member-actions mt-2 border-b pb-2"
                  >
                    <div className="py-1">
                      <MemberContactProfileContent
                        key={selectedMember.id}
                        participant={selectedMember}
                        contacts={contacts}
                        metadataMode="kordi-handle"
                        presenceStatus={memberPresence(selectedMember)}
                        isSelf={isSelf}
                        onAddContact={onAddContact}
                        onMessageContact={onMessageContact}
                      />
                    </div>

                    {canChangeAdminRole ? (
                      <button
                        type="button"
                        className="app-transient-flat-action app-group-management-action-row mt-1 flex w-full items-center justify-between gap-3 rounded-[10px] px-2 py-2 text-left text-[11px]"
                        disabled={Boolean(pendingAction)}
                        onClick={() => {
                          void runAction(
                            `admin:${selectedMember.id}`,
                            () => onSetAdmin(groupMembershipSessionIds, selectedMember.id, !admin),
                          );
                        }}
                      >
                        <span className="flex items-center gap-2">
                          <Star className={cn('h-3.5 w-3.5', admin && 'fill-current')} />
                          {admin ? 'Remove admin role' : 'Make group admin'}
                        </span>
                        {pendingAction === `admin:${selectedMember.id}` ? <LoaderCircle className="h-3.5 w-3.5 animate-spin motion-reduce:animate-none" /> : <ChevronRight className="h-3.5 w-3.5" />}
                      </button>
                    ) : null}

                    {canRemoveMember ? (
                      confirmingRemovalId === selectedMember.id ? (
                        <div className="app-group-management-confirm mt-1 rounded-[10px] px-2 py-2">
                          <p className="text-[10.5px] leading-4">
                            {isSelf ? 'Leave this group?' : `Remove ${selectedMember.name} from this group?`}
                          </p>
                          <div className="mt-2 flex justify-end gap-1.5">
                            <button
                              type="button"
                              className="app-transient-flat-action rounded-[9px] px-2.5 py-1.5 text-[10px]"
                              disabled={isPending}
                              onClick={() => setConfirmingRemovalId(null)}
                            >
                              Cancel
                            </button>
                            <button
                              type="button"
                              className="app-transient-flat-action app-transient-flat-action-danger rounded-[9px] px-2.5 py-1.5 text-[10px]"
                              disabled={isPending}
                              onClick={() => {
                                void runAction(
                                  `remove:${selectedMember.id}`,
                                  () => onRemoveMember(groupMembershipSessionIds, selectedMember.id),
                                  () => {
                                    setSelectedMemberId(null);
                                    setConfirmingRemovalId(null);
                                  },
                                );
                              }}
                            >
                              {pendingAction === `remove:${selectedMember.id}` ? 'Removing…' : isSelf ? 'Leave group' : 'Remove'}
                            </button>
                          </div>
                        </div>
                      ) : (
                        <button
                          type="button"
                          className="app-transient-flat-action app-transient-flat-action-danger app-group-management-action-row mt-1 flex w-full items-center justify-between gap-3 rounded-[10px] px-2 py-2 text-left text-[11px]"
                          disabled={Boolean(pendingAction)}
                          onClick={() => setConfirmingRemovalId(selectedMember.id)}
                        >
                          <span className="flex items-center gap-2">
                            <UserMinus className="h-3.5 w-3.5" />
                            {isSelf ? 'Leave group' : 'Remove from group'}
                          </span>
                          <ChevronRight className="h-3.5 w-3.5" />
                        </button>
                      )
                    ) : null}
                  </section>
                );
              })() : null}

          </>
          </div>
        </div>
        )}
      </div>
    </>
  );
}
