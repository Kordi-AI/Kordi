import {
  alreadyInGroupMessage,
  GroupMemberAddError,
  notAdminAddMessage,
  type GroupMemberAddResult,
} from '@/features/cloud/groupMemberAddFailure';

export type GroupAddPeopleSubmit = {
  sessionIds: string[];
  contactIds: string[];
  groupSpaceId: string;
  groundingAccountIds: string[];
  onAddMembers: (sessionIds: string[], contactIds: string[]) => Promise<GroupMemberAddResult | void> | void;
  onInviteGroundingPeople?: (groupSpaceId: string, accountIds: string[]) => Promise<void>;
  /** The group's admins, named in the refusal when there is exactly one. */
  adminNames?: string[];
};

/**
 * Adds the picked contacts and invites the picked Grounding people. Returns the status line
 * the sheet stays open with when everyone picked was already in the group, else null.
 */
export async function submitGroupAddPeople(input: GroupAddPeopleSubmit): Promise<string | null> {
  let added: GroupMemberAddResult | void = undefined;
  try {
    added = input.contactIds.length ? await input.onAddMembers(input.sessionIds, input.contactIds) : undefined;
  } catch (error) {
    if (error instanceof GroupMemberAddError && error.kind === 'not-admin') throw new Error(notAdminAddMessage(input.adminNames ?? []));
    throw error;
  }
  if (input.groundingAccountIds.length && input.onInviteGroundingPeople) {
    await input.onInviteGroundingPeople(input.groupSpaceId, input.groundingAccountIds);
  }
  return added && input.groundingAccountIds.length === 0 ? alreadyInGroupMessage(added.alreadyInGroupNames) : null;
}
