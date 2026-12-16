import type { Conversation, ParticipantSpaceViewModel } from '@/kordi-app/types';

export function participantSpaceSessionRowTitle(title: string) {
  const trimmed = title.trim();
  if (!trimmed) return '# Untitled session';
  return trimmed.startsWith('#') ? trimmed : `# ${trimmed}`;
}

// Use the unfiltered group, including readable closed channels. A fork still
// needs a row of its own, even if its parent lives in another space.
export function soleGroupChannel(space: ParticipantSpaceViewModel) {
  if (space.kind !== 'group' || space.sessions.length !== 1) return null;
  const [session] = space.sessions;
  return session.forkedFromSessionId || session.conversation.transientDraft ? null : session;
}

export function groupChatTitle(conversation: Conversation, spaces: readonly ParticipantSpaceViewModel[]) {
  const id = conversation.canonicalSessionId ?? conversation.id;
  const group = spaces.find(space => space.kind === 'group' && space.sessions.some(
    session => session.id === conversation.id || (session.canonicalSessionId ?? session.id) === id,
  ));
  if (!group) return undefined;
  return soleGroupChannel(group)
    ? { group: group.title }
    : { group: group.title, channel: participantSpaceSessionRowTitle(conversation.name) };
}

export function chatDisplayTitle(conversation: Conversation) {
  const title = conversation.groupChatTitle;
  if (!title) return conversation.name;
  return title.channel ? `${title.group} / ${title.channel}` : title.group;
}
