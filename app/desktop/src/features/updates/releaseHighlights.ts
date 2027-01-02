export type WhatsNewHighlight = {
  category: string;
  title: string;
  detail?: string;
  kind: 'sign-in' | 'collaboration' | 'general';
};

export const CURATED_RELEASE_HIGHLIGHTS: Readonly<Record<string, readonly WhatsNewHighlight[]>> = {
  '0.0.2-beta.16': [
    {
      category: 'Models',
      title: 'Try Claude Sonnet 5.6 and Opus 5.6',
      detail: 'Choose either model with Anthropic. Sonnet 5.5 stays the default.',
      kind: 'general',
    },
    {
      category: 'Invites',
      title: 'Join a group in your browser',
      detail: 'Sign in or sign up from the invite to see the join prompt. No download needed.',
      kind: 'collaboration',
    },
  ],
  '0.0.2-beta.15': [
    {
      category: 'Chats',
      title: 'Drop files into a chat',
      detail: 'Drag files onto a conversation or the message box. Review attachments before you send, without losing your draft.',
      kind: 'general',
    },
    {
      category: 'Groups',
      title: 'Share admin duties',
      detail: 'Group admins can give another member admin access or remove it. Everyone sees the same roles across devices.',
      kind: 'collaboration',
    },
    {
      category: 'Models',
      title: 'Try GPT-6.3 Astra',
      detail: 'Choose Astra with your ChatGPT account or OpenAI API key. GPT-6.2 Sol stays the default.',
      kind: 'general',
    },
    {
      category: 'Video',
      title: 'Play videos from the preview',
      detail: 'Click anywhere on the preview to start playback. If it fails, retry or download the video.',
      kind: 'general',
    },
  ],
  '0.0.2-beta.14': [
    {
      category: 'Workspace',
      title: 'Every page matches Chats',
      detail: 'Contacts, Agent Chats, Factory, Digest, Grounding and Settings now share the same sidebar alignment, search and headers.',
      kind: 'general',
    },
    {
      category: 'Invites',
      title: 'Clearer invite links on every device',
      detail: 'Invite pages offer Kordi for Mac, iPhone or the web and explain expired or full links. On iPhone, kordi.ai links open right in the app.',
      kind: 'collaboration',
    },
    {
      category: 'Chats',
      title: 'Steadier chats and faster restores',
      detail: 'Opening the keyboard on iPhone keeps your place in a chat. On Mac, large personal agent histories reopen faster and menus keep steady focus.',
      kind: 'general',
    },
  ],
  '0.0.2-beta.13': [
    {
      category: 'Chats',
      title: 'A tidier chat list',
      detail: 'Each chat shows its latest message and time. Names, avatars and search line up.',
      kind: 'general',
    },
    {
      category: 'Groups',
      title: 'Run a group from one menu',
      detail: 'Add people, create a channel or copy the invite link without leaving the group menu.',
      kind: 'collaboration',
    },
    {
      category: 'Chats',
      title: 'Fewer timestamps',
      detail: 'A time appears when a new day starts or after 30 quiet minutes, on Mac and iPhone. Pins and joins no longer add their own.',
      kind: 'general',
    },
  ],
  '0.0.2-beta.12': [
    {
      category: 'Privacy',
      title: 'Choose what your agent shares',
      detail: 'When someone asks your agent for personal details, you see who will get the answer and why. Edit the reply before you approve it.',
      kind: 'collaboration',
    },
    {
      category: 'Grounding',
      title: 'Build a Grounding card from one sentence',
      detail: 'Starting a second profile? Write what you want to work on, save it, and build your card. You can add sources later.',
      kind: 'general',
    },
    {
      category: 'Chats',
      title: 'See more channels at a glance',
      detail: 'Expand a group to see one line per channel. The latest message and its time stay beside the group name.',
      kind: 'collaboration',
    },
  ],
  '0.0.2-beta.11': [
    {
      category: 'Models',
      title: 'GPT-6.2 Astra and Claude Fable 5.2',
      detail: 'Choose Astra with ChatGPT or an OpenAI key, or Fable with Anthropic.',
      kind: 'general',
    },
    {
      category: 'Web',
      title: 'Work with your agent in the browser',
      detail: 'Send a message, choose a project, or connect another account.',
      kind: 'collaboration',
    },
    {
      category: 'Grounding',
      title: 'Build a card from your focus',
      detail: 'Start with the focus you wrote for your profile. Each profile has its own build allowance.',
      kind: 'general',
    },
  ],
  '0.0.2-beta.10': [
    {
      category: 'Grounding',
      title: 'Rooms for big events',
      detail: 'Everyone shows at once. Ask to join groups and share work in the Gallery.',
      kind: 'collaboration',
    },
    {
      category: 'Groups',
      title: 'Meet the Facilitator',
      detail: 'Mention it in a group for a poll, a time to meet, or a task handoff.',
      kind: 'collaboration',
    },
    {
      category: 'Chats',
      title: 'Artifacts and Export',
      detail: 'Browse files as cards, open any type, and save a whole session.',
      kind: 'general',
    },
    {
      category: 'Help',
      title: 'A guided tour and KordiSpot',
      detail: 'Walk through Kordi step by step, and ask KordiSpot when you are stuck.',
      kind: 'general',
    },
  ],
  '0.0.2-beta.9': [
    {
      category: 'Agents',
      title: 'Agents work things out together',
      detail: 'They ask people, keep talking until there is a result, and make plan cards.',
      kind: 'collaboration',
    },
    {
      category: 'Calendar',
      title: 'Add events with +',
      detail: 'Click a day or use + to add an event, and RSVP from plan cards.',
      kind: 'general',
    },
    {
      category: 'Chats',
      title: 'Seen by',
      detail: 'See who has read a message, right from the chat.',
      kind: 'collaboration',
    },
    {
      category: 'Profile',
      title: 'Location and time zone',
      detail: 'They update on their own unless you set them yourself.',
      kind: 'general',
    },
  ],
  '0.0.2-beta.8': [
    {
      category: 'Agents',
      title: 'Agents reply reliably',
      detail: 'Replies and long turns keep going when the server is slow.',
      kind: 'general',
    },
    {
      category: 'Agents',
      title: 'Background sessions finish their work',
      detail: 'A slow connection no longer stops a session on your Mac.',
      kind: 'general',
    },
    {
      category: 'Grounding',
      title: 'Cards that read your links',
      detail: 'Builds read pages like Google Scholar and say why they failed.',
      kind: 'collaboration',
    },
    {
      category: 'Grounding',
      title: 'References and Interests',
      detail: 'Topics show their references, and contacts see your Interests.',
      kind: 'collaboration',
    },
  ],
  '0.0.2-beta.7': [
    {
      category: 'Web',
      title: 'Use Kordi in your browser',
      detail: 'Sign in at kordi.ai to chat, use Grounding, and import memories.',
      kind: 'sign-in',
    },
    {
      category: 'Agents',
      title: 'See your Personal agent at a glance',
      detail: 'Resume background sessions right in the chat.',
      kind: 'general',
    },
    {
      category: 'Groups',
      title: 'Start groups and invite with a link',
      detail: 'Rename in place, leave, or close groups and channels.',
      kind: 'collaboration',
    },
    {
      category: 'Polish',
      title: 'Clearer errors and smoother Grounding',
      detail: 'One error style everywhere, and memory imports from files.',
      kind: 'general',
    },
  ],
  '0.0.2-beta.6': [
    {
      category: 'Grounding',
      title: 'Build cards and find common ground',
      detail: 'Choose sources and share cards in rooms or Nearby.',
      kind: 'collaboration',
    },
    {
      category: 'People',
      title: 'Explore profiles and group channels',
      detail: 'See shared media and choose channels from Contacts.',
      kind: 'collaboration',
    },
    {
      category: 'Memory',
      title: 'Organize memories by source and card',
      detail: 'Import instruction files on Mac.',
      kind: 'general',
    },
    {
      category: 'Chats',
      title: 'Share videos and personalize chats',
      detail: 'Try Classic and keep avatars consistent.',
      kind: 'general',
    },
  ],
  '0.0.2-beta.5.2': [
    {
      category: 'Shared documents',
      title: 'Read, edit, and share documents together',
      detail: 'Markdown and HTML documents open beside the chat with live co-editing on Mac and iPhone, renaming, comments, reactions, and public links.',
      kind: 'collaboration',
    },
    {
      category: 'Agents',
      title: 'Connect your tools and ask agents in place',
      detail: 'Connectors bring Google Calendar, Gmail, GitHub, and Slack to your agents, and a mention in a document comment gets a reply or an edit.',
      kind: 'general',
    },
    {
      category: 'Memory',
      title: 'Review what Kordi remembers',
      detail: 'Account memory can be reviewed, added by hand, edited, deleted, or switched off, and groups can keep shared memories.',
      kind: 'general',
    },
    {
      category: 'Organization',
      title: 'Projects, Threads layout, and stacked pins',
      detail: 'Group chats into projects, switch to a compact Threads layout, and keep several pinned messages in view.',
      kind: 'collaboration',
    },
  ],
  '0.0.2-beta.3': [
    {
      category: 'Group planning',
      title: 'Turn conversations into shared plans',
      detail: 'Kordi creates current, confirmable plan cards from group context and keeps participants and status in sync.',
      kind: 'collaboration',
    },
    {
      category: 'Voice messages',
      title: 'Send voice messages without waiting for transcription',
      detail: 'Mac and iPhone send recordings immediately while transcription completes, and iPhone hold-to-talk starts faster.',
      kind: 'general',
    },
    {
      category: 'Discussions and replies',
      title: 'Quote messages or open a focused discussion',
      detail: 'Clearer reply actions, steadier message layout, and refined bubble tails make conversation threads easier to follow.',
      kind: 'collaboration',
    },
    {
      category: 'Reliable agents',
      title: 'Use an available provider automatically',
      detail: 'Agent and group sessions recover stale routes by selecting a configured provider and compatible model without showing a false no-provider error.',
      kind: 'general',
    },
  ],
  '0.0.2-beta.2': [
    {
      category: 'Desktop chats',
      title: 'Keep your place in longer conversations',
      detail: 'Older history loads more steadily, media previews reuse loaded images, and unread replies stay in order.',
      kind: 'general',
    },
    {
      category: 'Local agents',
      title: 'Continue working in the folder you chose',
      detail: 'Workspace selection survives follow-ups and resumed sessions. Owner-only macOS application automation is now available.',
      kind: 'general',
    },
    {
      category: 'iPhone messages',
      title: 'React to individual photos',
      detail: 'Each photo has its own reaction and deletion controls, with steadier message menus and chat scrolling.',
      kind: 'general',
    },
    {
      category: 'History and notifications',
      title: 'Pick up conversations with less clutter',
      detail: 'History recovery avoids repeat uploads and preserves original dates on iPhone. Read messages clear their delivered iPhone notifications.',
      kind: 'general',
    },
  ],
  '0.0.1-beta.14': [
    {
      category: 'Large attachments',
      title: 'Large files upload without freezing the composer',
      detail: 'Resumable uploads support files up to 2 GiB with progress, cancellation, retry, and restart recovery.',
      kind: 'general',
    },
    {
      category: 'Shared identity',
      title: 'People and agents keep the same avatar everywhere',
      detail: 'Canonical avatars now stay consistent across Factory, conversations, mentions, profiles, calls, macOS, and iOS.',
      kind: 'collaboration',
    },
    {
      category: 'iPhone navigation',
      title: 'Agents and Account are now first-class destinations',
      detail: 'Root tabs, full-page destinations, and compact floating menus make frequent iPhone workflows easier to reach.',
      kind: 'general',
    },
    {
      category: 'Reliable agents and calls',
      title: 'Factory sessions, Support, and calls converge cleanly',
      detail: 'Agent identity and routing persist correctly, while call state resists delayed events and reports clearer media diagnostics.',
      kind: 'collaboration',
    },
  ],
  '0.0.1-beta.13': [
    {
      category: 'iPhone companion',
      title: 'Your chats, agents, calls, and media now travel with you',
      detail: 'The native iPhone app now includes Contact and Agent conversations, Digest, Ask Agent, calls, session details, expressive media, profiles, and presence.',
      kind: 'general',
    },
    {
      category: 'Reliable collaboration',
      title: 'Chats and agent work converge cleanly across devices',
      detail: 'Reliable sync v2 keeps messages, group handoffs, agent replies, read state, and runtime routes consistent without duplicate execution.',
      kind: 'collaboration',
    },
    {
      category: 'Calls and devices',
      title: 'Review active devices and start native calls',
      detail: 'Manage signed-in installations and use synchronized audio, video, and group-call history across macOS and iOS.',
      kind: 'collaboration',
    },
    {
      category: 'Chat polish',
      title: 'Messages stay compact, readable, and correctly delivered',
      detail: 'Refined composer behavior, mentions, partial agent output, receipts, media previews, scrolling, timestamps, and expandable tool activity.',
      kind: 'general',
    },
  ],
  '0.0.1-beta.12': [
    {
      category: 'Sign in',
      title: 'Social sign-in stays available in packaged Cloud builds',
      detail: 'Google and GitHub sign-in remain available when capability discovery is unavailable. Debug-only server guidance no longer leaks into the user build.',
      kind: 'sign-in',
    },
    {
      category: 'Group collaboration',
      title: 'Group agents can mention people and their Kordi agents',
      detail: 'Mentions now carry authorization, attribution, and reply-history handling across the shared conversation.',
      kind: 'collaboration',
    },
  ],
};
