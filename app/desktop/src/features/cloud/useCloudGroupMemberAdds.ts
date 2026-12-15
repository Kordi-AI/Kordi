import { useCallback } from 'react';

import type { CloudAccount, CloudAuthClient } from './authClient';
import type { ChatSyncGroupMemberAdd, ChatSyncGroupMemberAddInput } from './chatSyncTypes';
import { GroupMemberAddError } from './groupMemberAddFailure';
import { loadSession } from './session';

/** Adds people to a group's server conversation as the signed-in account. */
export function useCloudGroupMemberAdds(
  account: CloudAccount | null,
  client: Pick<CloudAuthClient, 'chat'>,
) {
  return useCallback(async (input: ChatSyncGroupMemberAddInput): Promise<ChatSyncGroupMemberAdd> => {
    const session = account ? await loadSession() : null;
    if (!account || !session?.token) throw new GroupMemberAddError('signed-out');
    return client.chat.addGroupMembers(session.token, { ...input, accountId: account.accountId });
  }, [account, client]);
}
