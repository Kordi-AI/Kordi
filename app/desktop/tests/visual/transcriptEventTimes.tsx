import { useRef } from 'react';
import { createRoot } from 'react-dom/client';
import { setMessageLayout } from '../../src/app/messageLayoutPreference';
import { useChatTranscriptViewport } from '../../src/pages/chatsPage.transcriptViewport';
import type { PinActivity } from '../../src/pages/chatsPage.pinActivity';
import type { Message } from '../../src/kordi-app/types';
import '../../src/index.css';

// Synthetic group conversation: runs of pin, unpin and join events in one
// period, events a few minutes apart, events between messages, and a new day
// that opens with an event.
const params = new URLSearchParams(location.search);
const theme = params.get('theme') === 'dark' ? 'dark' : 'light';
setMessageLayout(params.get('layout') === 'threads' ? 'threads' : 'chat');
document.body.className = `kordi-app theme-${theme}`;
document.documentElement.classList.toggle('dark', theme === 'dark');
document.documentElement.style.colorScheme = theme;

const at = (iso: string) => Date.parse(iso);
const person = (id: string, sender: string, text: string, iso: string): Message => ({
  id, role: 'person', senderType: 'human', showSenderMeta: true, sender, text, time: iso.slice(11, 16), timestampMs: at(iso),
});
const own = (id: string, text: string, iso: string): Message => ({
  id, role: 'user', senderType: 'human', isOwnMessage: true, sender: 'You', text, time: iso.slice(11, 16), timestampMs: at(iso),
});
const messages: Message[] = [
  person('first', 'Maya Chen', 'The release checklist is ready for review.', '2026-11-08T18:10:00Z'),
  own('reply', 'Thanks, I will go through it tonight.', '2026-11-08T18:12:00Z'),
  { id: 'join', role: 'system', messageKind: 'system-notice', text: 'Alex Rivera joined the group', time: '18:50', timestampMs: at('2026-11-08T18:50:15Z') },
  person('question', 'Alex Rivera', 'Hi all. Which checklist item should I take first?', '2026-11-08T19:41:00Z'),
  person('answer', 'Maya Chen', 'Start with the device checks. I pinned them.', '2026-11-08T19:43:00Z'),
  own('thanks', 'Great, that keeps it on top for everyone.', '2026-11-08T19:46:00Z'),
  person('next-day', 'Alex Rivera', 'Device checks are done. Notes are in the doc.', '2026-11-10T08:32:00Z'),
];
const pin = (id: string, label: string, iso: string, sequence: number): PinActivity => ({ id, label, timestampMs: at(iso), sequence });
const pinActivities = [
  pin('pin', 'You pinned a message', '2026-11-08T18:50:00Z', 1),
  pin('unpin', 'You unpinned a message', '2026-11-08T18:50:00Z', 2),
  pin('repin', 'You pinned a message', '2026-11-08T18:50:30Z', 3),
  pin('few-minutes-later', 'Maya Chen unpinned a message', '2026-11-08T18:53:00Z', 4),
  pin('same-period', 'Maya Chen pinned a message', '2026-11-08T18:57:00Z', 5),
  pin('new-period', 'Maya Chen pinned a message', '2026-11-08T19:40:00Z', 6),
  pin('between-messages', 'You unpinned a message', '2026-11-08T19:44:00Z', 7),
  pin('opens-day', 'Maya Chen pinned a message', '2026-11-10T08:30:00Z', 8),
];
const entries = messages.map((message, originalIndex) => ({ message, originalIndex }));

function Preview() {
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const transcript = useChatTranscriptViewport({
    viewport: { sessionKey: 'event-times-preview', messages, scrollRef, scrollClassName: 'flex-1 min-h-0', composer: null },
    presentation: { liveTurnSender: 'Agent', shouldRenderLiveTurn: false, densityMode: 'group-compact', pinActivities }, selection: {},
    actions: { onOpenSource: () => {}, onOpenArtifact: () => {}, onOpenAuthSettings: () => {}, onStopCollaborationAgentRequest: () => {} },
    transcriptEntries: entries, transcriptMessages: messages, transcriptTailKey: 'next-day',
  });
  return <main style={{ maxWidth: 960, margin: '0 auto', height: '100dvh', display: 'flex', flexDirection: 'column', background: 'var(--app-main-bg)', color: 'var(--utility-foreground)' }}>
    {transcript}
  </main>;
}
createRoot(document.getElementById('root')!).render(<Preview />);
