import { isBrowserAppRuntime } from '@web/auth/browserAppRuntime';
import {
  useCallback,
  type Dispatch,
  type SetStateAction,
} from 'react';

import type { CloudAccount } from '@/features/cloud/authClient';
import type { ChatSyncGroupMemberAdd, ChatSyncGroupMemberAddInput } from '@/features/cloud/chatSyncTypes';
import type { SendCloudGroupControlInput } from '@/features/cloud/cloudGroupControl.types';
import type { GroupMemberAddResult } from '@/features/cloud/groupMemberAddFailure';
import { reportCloudAgentAvailabilityWarning } from '@/features/cloud/useCloudCollaborationState';
import type {
  CanonicalSessionState,
  Contact,
} from '@/kordi-app/types';
import {
  addCanonicalGroupMembersFast,
  upsertCanonicalIdentityFast,
} from '@/lib/desktop';

import { mergeCanonicalIdentity } from './canonicalSessionStateMutations';
import { addPeopleToGroup } from './groupMemberAdds';
import { mergeCanonicalGroupMembershipDelta } from './groupMembershipState';

type UseKordiGroupMemberInvitesArgs = {
  account: CloudAccount | null;
  canonicalState: CanonicalSessionState | null;
  contactById: ReadonlyMap<string, Contact>;
  isNativeShell: boolean;
  addCloudGroupMembers: (input: ChatSyncGroupMemberAddInput) => Promise<ChatSyncGroupMemberAdd>;
  sendCloudGroupControl: (
    input: SendCloudGroupControlInput,
  ) => Promise<void>;
  setCanonicalState: Dispatch<
    SetStateAction<CanonicalSessionState | null>
  >;
  setDesktopError: Dispatch<SetStateAction<string | null>>;
};

export function useKordiGroupMemberInvites({
  account,
  canonicalState,
  contactById,
  isNativeShell,
  addCloudGroupMembers,
  sendCloudGroupControl,
  setCanonicalState,
  setDesktopError,
}: UseKordiGroupMemberInvitesArgs) {
  return useCallback(async (
    sessionIds: string[],
    contactIds: string[],
  ): Promise<GroupMemberAddResult | void> => {
    if (!isNativeShell && !isBrowserAppRuntime()) return;
    return addPeopleToGroup({
      account,
      canonicalState,
      contactById,
      addCloudGroupMembers,
      sendCloudGroupControl,
      upsertIdentity: upsertCanonicalIdentityFast,
      saveMembership: addCanonicalGroupMembersFast,
      commit: (identities, delta, fallback) => setCanonicalState((current) => mergeCanonicalGroupMembershipDelta(
        identities.reduce(mergeCanonicalIdentity, current ?? fallback),
        delta,
      )),
      showError: setDesktopError,
      reportWarning: reportCloudAgentAvailabilityWarning,
    }, sessionIds, contactIds);
  }, [
    account,
    addCloudGroupMembers,
    canonicalState,
    contactById,
    isNativeShell,
    sendCloudGroupControl,
    setCanonicalState,
    setDesktopError,
  ]);
}
