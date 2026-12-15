import { alreadyInGroupMessage, type GroupMemberAddResult } from '@/features/cloud/groupMemberAddFailure';

export type GroupAddPeopleSubmit = {
  sessionIds: string[];
  contactIds: string[];
  groupSpaceId: string;
  groundingAccountIds: string[];
  onAddMembers: (sessionIds: string[], contactIds: string[]) => Promise<GroupMemberAddResult | void> | void;
  onInviteGroundingPeople?: (groupSpaceId: string, accountIds: string[]) => Promise<void>;
};

/**
 * Adds the picked contacts and invites the picked Grounding people. Returns the status line
 * the sheet stays open with when everyone picked was already in the group, else null.
 */
export async function submitGroupAddPeople(input: GroupAddPeopleSubmit): Promise<string | null> {
  const added = input.contactIds.length ? await input.onAddMembers(input.sessionIds, input.contactIds) : undefined;
  if (input.groundingAccountIds.length && input.onInviteGroundingPeople) {
    await input.onInviteGroundingPeople(input.groupSpaceId, input.groundingAccountIds);
  }
  return added && input.groundingAccountIds.length === 0 ? alreadyInGroupMessage(added.alreadyInGroupNames) : null;
}
