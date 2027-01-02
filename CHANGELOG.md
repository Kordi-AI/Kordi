# Changelog

This file records notable user-facing changes to Kordi for macOS and iOS.

## [Unreleased]

## [0.0.2-beta.16] - 2027-01-01

### Added

- Choose Claude Sonnet 5.6 or Opus 5.6 with Anthropic on Mac, web and
  iPhone. Sonnet 5.5 remains the default ([#2722]).

### Changed

- Group invites now highlight the option to join in your browser. Sign in
  or sign up to go straight to the join prompt. You can still open the
  invite in the Mac or iPhone app ([#2720]).

## [0.0.2-beta.15] - 2026-12-15

### Added

- On Mac and web, drop files into a chat or onto the message box. Review or
  remove attachments before sending. Your draft stays intact ([#2712]).
- Group admins can give other members admin access or remove it on Mac and
  web. Changes sync across devices ([#2705]).
- Choose GPT-6.3 Astra with ChatGPT or an OpenAI API key on Mac, web and
  iPhone. GPT-6.2 Sol remains the default ([#2702]).

### Changed

- Mac, web and iPhone now share a model list that can update without an
  app release. Kordi checks which models each hosted account can use and
  shows remaining usage when the provider reports it ([#2715]).
- Chats with a single channel now show the group name on Mac, web and
  iPhone. Invite previews and join prompts also use the current group name
  ([#2714], [#2698]).
- With previews enabled, iPhone notifications for group messages show the
  group and who sent the message ([#2696]).

### Fixed

- On Mac and web, click anywhere on a video preview to play it. If playback
  fails, retry or download the video ([#2713]).
- Adding someone to a group on Mac and web no longer looks like it failed
  when only the join notice was delayed. If you need an admin, Kordi tells
  you whom to ask ([#2704], [#2705]).
- Agent threads stay visible when you return to the Tasks tab on Mac and
  web ([#2694]).
- On iPhone, canceling a profile save or changing your photo selection no
  longer triggers a misleading error ([#2693]).
- On Mac and web, retrying an edited Support report submits the revised
  details ([#2695]).

## [0.0.2-beta.14] - 2026-12-07

### Changed

- Contacts, Agent Chats, Factory, Digest, Grounding and Settings on Mac and
  web now match the Chats layout, with aligned sidebar rows, search, header
  bars and section titles ([#2674]).
- Group and app invite pages now offer the right Kordi for each visitor's
  device (Mac download, iPhone or iPad TestFlight beta, or the web) and
  explain when a link has expired, been reset, or belongs to a full group
  ([#2669]).
- On iPhone, tapping a kordi.ai group invite or shared document link opens
  the Kordi app directly. If you tap an invite before signing in, Kordi
  completes it once you sign in ([#2666]).
- Reopening your personal agent's chats with large message histories is
  faster on Mac ([#2686]).

### Fixed

- On iPhone, opening the keyboard keeps the latest messages visible above it
  instead of leaving them behind the keyboard or failing to position the chat
  ([#2670]).
- On iPhone, opening or closing the keyboard while reading older messages
  keeps your place on the same message ([#2673]).
- On Mac, pressing Escape in the Start a chat menu returns focus to +, and
  clicking Back focuses the first menu option ([#2680]).
- In Group Details on Mac and web, the Add people panel, Search field and Add
  button stay in place as From Grounding suggestions load ([#2682]).
- On Mac, pressing Escape in the pinned messages dialog returns focus to
  View all, and renaming a group in Group Info no longer shifts the members
  line ([#2684]).

## [0.0.2-beta.13] - 2026-12-06

### Changed

- The chat list on Mac and web lines up search, avatars and names. Each chat
  shows its latest message with the time beside it, and the open chat is
  highlighted ([#2651]).
- Add people, create a channel and manage a group without leaving the group
  menu in the chat list ([#2652], [#2653]).
- Chats show one time for each stretch of conversation, at the start of a new
  day or after 30 quiet minutes. Pin, unpin and join notices no longer show
  their own time on Mac, web and iPhone ([#2655]).
- On iPhone, messages from the same person within 30 minutes appear under one
  name and avatar, as on Mac ([#2655]).
- The chat header has plain tabs and a lighter pinned message banner. The side
  panel's header matches the main chat; close the panel with Hide panel
  ([#2654], [#2658]).

### Fixed

- In Threads, an event that starts a new day appears under that day's date
  instead of the day before ([#2655]).
- When a group's invite link cannot be loaded, the Invite link tab says the
  link is unavailable and offers Retry ([#2652]).
- The group menu stays inside the window, and messages scrolled under the
  header fade out instead of being cut off ([#2653], [#2658]).
- On iPhone, Go to latest and opening a chat whose latest message is very long
  now show the newest messages instead of an empty chat or “Couldn’t display
  messages” ([#2662]).

## [0.0.2-beta.12] - 2026-12-03

### Added

- When an agent asks to use personal information for a shared task, review
  who will receive it and why. Edit the exact wording before sharing it with
  a person, a group, or another agent ([#2646]).

### Changed

- Group channels take up one row each in the chat sidebar. The group header
  still shows the latest message and its time ([#2645]).
- Provider settings and sign-in on Mac and iPhone show a short explanation
  when sign-in is unavailable ([#2103]).

### Fixed

- Build a second Grounding profile from its saved focus alone, or delete an
  unbuilt profile from its build screen ([#2642]).
- Long chat drafts wrap without a horizontal scrollbar and still scroll
  vertically ([#2643]).
- On iPhone, the confirmation for deleting a closed chat appears beside the
  row you selected ([#2641]).

## [0.0.2-beta.11] - 2026-11-28

### Added

- Choose GPT-6.2 Astra with ChatGPT or an OpenAI API key, or Claude Fable 5.2
  with Anthropic, on Mac, web and iPhone. New chats default to GPT-6.2 Sol or
  Claude Sonnet 5.5 for those accounts ([#2617]).
- Send messages to your own agent and choose a project in the web app. Connect
  external accounts and finish authorization in the browser ([#2610], [#2628]).
- Delete your account from profile settings on Mac and web. When an operator
  removes an account, the other person keeps a read-only direct chat ([#2632]).

### Changed

- Sign in through the browser from Mac and web. If sign-in cannot start, the
  welcome screen offers a retry ([#2634]).
- Build a Grounding card from your written focus, even without another source.
  Each profile has its own hourly build allowance ([#2591]).
- Read recent messages and manage watched connectors from the personal agent
  page ([#2637]).

### Fixed

- Changing your model in a group keeps other members on their own accounts.
  Shared chats explain why an agent could not reply, and provider usage-limit
  errors show a reset time when available ([#2613], [#2615], [#2622]).
- Chat sync recovers when a conversation is missing locally. Agent avatars
  stay consistent, and streamed replies can be selected and copied on Mac
  ([#2621], [#2623], [#2626]).
- Grounding reopens existing suggested groups. Shared Gallery documents
  hide internal block identifiers ([#2635], [#2624]).

## [0.0.2-beta.10] - 2026-11-16

### Added

- Added a Gallery to Grounding rooms: share your own documents and files with
  the room, and others open them, comment, and add or message you ([#2574],
  [#2582]).
- Added large Grounding rooms: everyone appears in one ranked list right away,
  quick estimates fill in as matches finish, and the person you open is matched
  first ([#2546], [#2554]).
- Added Ask to join for groups listed in a Grounding room, which the group's
  owners and admins approve or decline ([#2540]).
- Added inviting people you met in Grounding into your groups; they join after
  they accept in Contacts › Requests ([#2558]).
- Added Facilitator actions in groups: it can turn a discussion into a poll, a
  time to meet, a Memory draft, a task handoff, or a group document ([#2498]).
- Added Facilitator to the group @ menu, including room groups, and a direct
  request to it always gets a reply ([#2535]).
- Added Export to the chat menus in the sidebar, which saves a session's full
  history, including its background sessions, as one file ([#2564]).
- Added cards with previews, search, and a list view to the Artifacts tab, and
  a side panel viewer for every file type ([#2522]).
- Added a Slack channel picker to connector settings on Mac and iPhone
  ([#2517]).
- Added up to three categories for each memory ([#2473]).
- Added mentioning another group member's agent when that person is not a
  contact ([#2538]).

### Changed

- The System agent is now the Facilitator, with a new bird avatar, and room
  intros and joined lines come from it too ([#2535], [#2491]).
- Group intros no longer introduce invited people before they join, and never
  guess anyone's pronouns ([#2535], [#2575]).
- Kordi Support is now KordiSpot, with a new avatar ([#2553]).
- The help tour is one gradual 30-step walkthrough that ends with rooms, the
  Gallery, and session export ([#2580]).
- Grounding rooms open on their people and match by themselves, results reach
  both people, and matches update after a card is rebuilt ([#2524]).
- Closing a group keeps its history for everyone, read-only, instead of
  deleting it ([#2561]).
- The Factory page has one filter menu beside search for your library and
  Community skills ([#2563]).
- The Factory composer buttons now match chat, and the context tooltip no
  longer shows a cache hit rate ([#2572]).
- A request to an agent you may not use now ends with a reply that the agent
  isn't available instead of waiting forever, and such agents are no longer
  offered in the mention list ([#2575]).
- Agents now wait at most two hours for an answer to a question, then continue
  with what they know ([#2496]).
- A background session on Mac now stops only when someone stops it, and its row
  says why it stopped ([#2549]).
- The iPhone composer is a compact glass input, and the microphone turns into
  Send while you type ([#2489]).
- The iPhone has a Warm Ivory theme, native chat search, and smoother pull to
  refresh ([#2499]).
- Provider sign-in follows your workspace colors, and the browser page after
  sign-in or Connect matches kordi.ai and names the connector ([#2494],
  [#2534]).
- "Notifications are off" in Digest now offers Allow or Open System Settings
  ([#2556]).
- The web app loads group history in pages and jumps to old pinned messages
  ([#2502]).

### Fixed

- Fixed restarting after an update opening a second Kordi in the Dock
  ([#2479]).
- Fixed apps not reconnecting and catching up after the live connection dropped
  ([#2480]).
- Fixed group messages that could fail to send, and slow chats, when many
  people were active at once ([#2485], [#2490], [#2493], [#2495]).
- Fixed the iPhone showing Account unavailable for an AI account managed on the
  Mac, and chats stuck on a removed account ([#2486]).
- Fixed uploaded profile photos missing from document People cards and from
  your own entries in Grounding ([#2487], [#2505]).
- Fixed connectors that needed a new sign-in not asking for one ([#2501]).
- Fixed agent replies losing earlier text from the same turn ([#2517]).
- Fixed duplicate or vanishing "Waiting for" rows when an agent asks someone in
  a group ([#2547]).
- Fixed background sessions started from a group being unable to save a
  document to it ([#2550]).
- Fixed Grounding card builds that stayed in progress forever ([#2539]).
- Fixed Grounding link builds failing without saying why, for example when
  LinkedIn needs sign-in ([#2532]).
- Fixed an Agent Chats unread badge that never cleared ([#2526]).
- Fixed repeated files and old titles in a contact's shared files ([#2529]).
- Fixed Daily calendars flashing between syncing and access off ([#2543]).
- Fixed Factory Build asking for a provider when your account is saved in your
  Kordi account ([#2567]).
- Fixed Factory drafts picking up instruction files from your home folder, and
  new drafts now start from your installed skills ([#2570]).

## [0.0.2-beta.9] - 2026-11-10

### Added

- Added agent collaboration in shared chats: agents keep talking until there is
  a result, can ask people in the chat, and a person's agent creates vote and
  plan cards ([#2470]).
- Added busy and free times shared through each person's own agent, with a
  "Share busy/free with people in my chats" setting ([#2470]).
- Added Seen by in chats on Mac and iPhone, with read ticks that follow each
  person's read position ([#2465], [#2469]).
- Added plan card events with People (Going, Can't make it, No reply) and RSVP
  actions in calendar events ([#2449]).
- Added automatic profile location and time zone, which a value you set
  yourself replaces ([#2443]).
- Added adding calendar events with + or by clicking a day or time slot
  ([#2452]).
- Added an automatic Rebuild setting for Grounding cards, which keeps a card up
  to date as your memory changes ([#2445]).
- Added Claude Fable 5.2, and the current Claude models now come first in the
  model list ([#2459]).

### Changed

- Reconnecting an expired hosted sign-in now renews the same sign-in instead of
  adding another ([#2449]).
- A model that a sign-in cannot use is marked in the model picker, and a failed
  reply offers a switch and retry ([#2449]).
- The System agent now steps in only on silence, loops, conflicts, or stalls,
  and stays out while a person's agent owns the task ([#2470], [#2449]).
- The Mac send button is now an up arrow, like on iPhone ([#2466]).
- Rebuild from memory is now Rebuild on Grounding cards ([#2445]).
- The What's new view in the Help menu is a plain, dense list ([#2437]).

### Fixed

- Fixed a finished agent reply moving away from the place where its waiting
  row was ([#2416]).
- Fixed shared document edits being lost when two people edit at once or after
  a reconnect ([#2435], [#2444]).
- Fixed repeated processing rows for agent replies ([#2470]).
- Fixed group members showing their agent's bird instead of their own photo
  ([#2399]).
- Fixed background session rows shifting on hover, and stopped sessions now show
  a dash ([#2418]).
- Fixed the selection highlight painting over the text in messages ([#2442]).
- Fixed Calendar and Reminders in Grounding showing nothing after Kordi had been
  open for a while ([#2458]).
- Fixed Connect for a connector being canceled by pressing Escape, and added
  guidance on what shared runs can use ([#2457]).
- Fixed slow chats and groups caused by read and delivery updates ([#2456],
  [#2465]).

## [0.0.2-beta.8] - 2026-11-08

### Added

- Added automatic updates on Mac: Kordi downloads updates in the background,
  installs them on restart or quit, and updates itself in place in
  Applications, with an update card and Settings › Updates ([#2409]).
- Added reference chips in Grounding topics, contact profile Interests, and the
  default-profile card for accepted contacts who have card access ([#2402]).
- Added Grounding card builds that read the links you give, including Google
  Scholar profiles, and show why a build failed with a retry ([#2396],
  [#2402]).
- Added automatic location for Nearby on Mac while the app is open, with a
  quiet refusal when another device has a fresh location ([#2402]).

### Changed

- Agent replies in groups and chats now run on the owner's Mac whenever it is
  online, and fall back to the cloud only when it is not ([#2386]).
- A finished agent reply that was stopped or interrupted keeps its text and
  shows how long it worked ([#2398]).
- Clicking a list row, message, or panel no longer draws a gray focus frame
  ([#2394]).

### Fixed

- Fixed agent replies that never arrived or showed "couldn't reply" when the
  server was slow, in groups and in chats ([#2386], [#2390]).
- Fixed long agent turns on Mac ending as "Interrupted" when the server was
  slow to renew them ([#2398]).
- Fixed background sessions on Mac stopping without a result when the cloud
  was slow ([#2406]).
- Fixed slow chat loading caused by unread checks on large conversations
  ([#2388]).
- Fixed the message fork chip wrapping in narrow panels ([#2391]), duplicate
  projects, and missing Personal agent rows ([#2386]).
- Fixed agent memory files showing their file header in Grounding ([#2402]).
- Fixed the tour highlight sitting off-center on sidebar icons.

## [0.0.2-beta.7] - 2026-11-06

### Added

- Added the Kordi web app: sign in at kordi.ai in a browser to chat, use
  Grounding, and import memories without installing the Mac app ([#2361],
  [#2369], [#2380]).
- Added browser sign-in for the Mac and iPhone apps, Sign in with Apple on the
  web sign-in page, and stronger password requirements for new accounts
  ([#2245], [#2255], [#2279], [#2352]).
- Added organizations: every account has a personal organization, new content
  goes to the selected organization, and people can find and join theirs
  ([#2241], [#2287], [#2313]).
- Added memory import from chosen files on Mac, iPhone, and the web, with a
  report of saved, duplicate, and failed entries ([#2220], [#2380]).
- Added group invitation links, one-person groups, pending invitations kept on
  the account, and announcements when a group is created ([#2342], [#2371],
  [#2374]).
- Added account deletion, AI consent and Privacy settings on Mac and iPhone,
  blocking and abuse reports, and per-person controls for agent and card
  access ([#2350], [#2351], [#2353], [#2354], [#2355], [#2367], [#2368]).
- Added usage and limit information instead of silent caps for hosted model
  work ([#2296]).

### Changed

- Licensed Kordi first-party code and future contributions under MIT ([#2172]).
- Showed Personal agent as its own entry with clear connector status, kept its
  rows in sync with the chat, and enforced agent Access for every agent,
  including the default agent ([#2208], [#2221], [#2380]).
- Kept background sessions in the parent conversation, let owners resume them,
  and folded long groups of background session rows ([#2380]).
- Redesigned group Info with inline rename and a Manage level, reused one live
  invitation link per group, and let members leave groups and admins dissolve
  groups and channels on Mac and iPhone ([#2374], [#2380]).
- Used one consistent error line and color across chats, settings, sign-in,
  and calls, and asked for microphone and camera access instead of showing an
  error ([#2380]).
- Showed tool activity inline with one conversation scrollbar, folded finished
  turn details by default, and moved Stop to the status line ([#2215], [#2380]).
- Showed completed agent work as Done in Tasks and offered a full rebuild when
  Digest output is rejected ([#2218], [#2219]).
- Refined the compact Mac layout, companion tabs, pop-up menus, the Help menu,
  and the onboarding tour, and removed blue focus rings ([#2233], [#2237],
  [#2316], [#2320], [#2348], [#2380]).

### Fixed

- Fixed Grounding refresh, withdrawn cards, room-code paste, group channel
  access, source dates, narrow web layouts, and opening an unbuilt card
  ([#2225], [#2228], [#2302], [#2309], [#2380]).
- Fixed document edits lost when folding or switching companion tabs, forwarded
  content, quote names, and image preview gestures on Mac ([#2224], [#2227],
  [#2263]).
- Fixed call, Calendar, search, and agent failure states found in Mac testing,
  and made desktop turns fall back or fail visibly without hosted credentials
  ([#2229], [#2370]).
- Fixed discussion replies staying unread after reading them in their thread,
  and a flashing unread badge after browser sign-in ([#2380]).
- Reduced idle CPU use from polling loops on Mac ([#2380]).
- Fixed the sign-in window's white flash and dark theme ([#2301], [#2314]).

## [0.0.2-beta.6] - 2026-10-26

### Added

- Added Grounding on Mac and iPhone: build a wallet of profile cards from
  selected sources, including Kordi documents, review references and timelines,
  find shared interests, and join rooms through short codes, QR codes, or phone
  pairing ([#1930], [#1936], [#1983], [#1997], [#2005]).
- Added opt-in Nearby discovery in Grounding, with a chosen shared card,
  distance and compatibility filters, and requests with optional time windows
  and matching alerts ([#2124]).
- Added richer contact profiles with Kordi IDs, About lines, shared photos,
  files and links, and Grounding matches. Groups are listed in Contacts on
  both platforms ([#1960], [#1963], [#1964], [#1999], [#2000]).
- Added Cooperative and Personal agent controls for approved group assistance
  and owner updates from granted connectors ([#2065], [#2078], [#2120]).
- Added memory categories, sources and card assignments, instruction-file
  imports on Mac, and conversation memories for Grounding cards ([#2071]).
- Added resumable workspace tours and permission recovery guidance on Mac,
  and project creation with a chosen local save location ([#2108], [#2110]).
- Added video sharing from the iPhone photo picker, full-screen playback, and
  drag-to-close ([#2122], [#2126]).

### Changed

- Kordi Desktop now requires macOS 13 or later, matching the bundled agent
  runtime. Automatic updates check the Mac version; older clients should
  download the new version manually after checking compatibility.

- Gave Kordi a paper-cut bird icon and an app-icon picker, consistent bird
  avatars for agents, and marble avatars for people ([#1932], [#2063],
  [#2086], [#2149]).
- Prefer a ready owner's Mac for agent requests, digests and scheduled tasks,
  with cloud fallback. Digest refreshes incrementally and responds to urgent
  changes ([#1861], [#1862], [#1863], [#1879], [#1882], [#1884]).
- Simplified model and reasoning controls and improved fallback when a saved
  provider account or model is unavailable ([#1839], [#1897], [#2067]).
- Renamed PiP to System, clarified system notices, and moved Kordi Support and
  Grounding to the hosted Google Cloud model service ([#1976], [#2112],
  [#2136]).
- Added the Classic chat theme, coordinated iPhone colors with the selected
  theme, and moved Mac update controls into Help with an availability badge
  ([#1948], [#2048], [#2056], [#2144]).

### Fixed

- Matched Grounding group avatars to the square collages used in Chats and
  Contacts, and kept iPhone Grounding pages on the selected Classic background
  ([#2151]).
- Refreshed saved avatars in iPhone contact profiles and chat lists even when
  an older refresh was still running or a request failed. Cancelled or delayed
  profile requests no longer replace newer saved details ([#2153]).
- Opening a group from Contacts now presents its channels, and selecting one
  switches immediately. Grounding stays discoverable on iPhone, with retry
  and foreground refresh. Mac source errors are distinguished from empty
  Calendar or Reminders results ([#2138]).
- Kept Grounding card selection, meeting activities, pairing pages and room
  membership current, and corrected sharing-off behavior in both directions
  ([#2115], [#2150]).
- Kept queued requests and replies in stable rows, prevented duplicate
  processing rows, and made forks follow copied replies until completion
  ([#2090]).
- Improved long-running and background agent requests, recovery after a Mac
  webview reload, and handoff when a Mac cannot start a run ([#1813], [#1872],
  [#1881], [#1904], [#1914]).
- Preserved provider accounts across device refreshes, kept hosted sign-ins
  current, and allowed people chats to send when an agent's provider route
  is unavailable ([#1803], [#1805], [#2021]).
- Attached agent-created documents to replies and Artifacts, preserved
  document access in owner background sessions, and stopped opening a
  document from saving it unnecessarily ([#1822], [#1827], [#1891], [#1900],
  [#1916]).
- Stabilized iPhone photo viewers, sheets and pinned-message bars during chat
  updates, corrected quoted-message avatars, and fixed Mac resize and sign-in
  transition rendering ([#2092], [#2105], [#2106], [#2118], [#2077], [#2133]).
- Restored hosted service-model authentication for Support and Grounding
  ([#2145]).

## [0.0.2-beta.5.2] - 2026-10-14

This release replaces `0.0.2-beta.4`, `0.0.2-beta.5`, and `0.0.2-beta.5.1`,
which were built but never released.

### Added

- Added shared documents. Markdown and HTML documents open in a native reader
  on Mac and iPhone, with an author card, a selection menu, reactions, and
  comments. On Mac, documents open in tabs beside the chat with a rich editor
  and live co-editing with named cursors. Owners can share a public
  `kordi.ai/d/` link, and a mention in a comment asks an agent to reply or,
  when delegated, edit the document ([#1741]).
- Added connectors for Google Calendar, Gmail, GitHub, and Slack, with consent
  and approval prompts before an agent acts ([#1712]).
- Added account memory with review, edit, delete, and switch-off controls, and
  shared group memories on Mac, iPhone, and cloud ([#1742]).
- Added chat projects and a separate Agent Chats area ([#1638], [#1698]).
- Added a compact Threads message layout, stacked message pins, square avatars,
  and custom group images on iOS and macOS ([#1669], [#1660], [#1667]).
- Added provider accounts and sign-in flows for agent model providers on Mac
  and iPhone, and a current-time line in Digest calendar views.
- Added GPT-6 Sol and GPT-6 Luna to the model picker for OpenAI accounts
  ([#1763]).
- Added New document and Add file to a chat's Artifacts tab on Mac, and listed
  the chat's Markdown and HTML attachments there ([#1767]).
- Added provider sign-in, key verification, and route tests on Kordi's hosted
  service ([#1768]).
- Added email verification at signup and for existing accounts, and grouped
  active sessions by device ([#1672], [#1708]).
- Added document editing on iPhone with the same rich editor as Mac, a
  formatting toolbar above the keyboard, and live co-editing with Mac
  ([#1789]).
- Added document renaming: double-click the title on Mac, or use the reader
  menu on iPhone. Renamed titles show in the Artifacts list, attachment cards,
  and chat previews on both ([#1777], [#1779], [#1783], [#1787], [#1792]).
- Added Add memory on the Memory pages on Mac and iPhone, so a memory can be
  typed by hand ([#1786]).

### Changed

- Simplified message forwarding on macOS and iOS with searchable people, groups,
  and agents, recent activity ordering, visible group context, compact layouts,
  and brief translucent success confirmations.
- Rendered links in messages as contextual chips with file references beside
  compact attachments on desktop and iOS.
- Unified agent execution on one runtime so routing, stop, queueing, and
  background sessions behave the same on Mac, iPhone, and cloud ([#1724]).
- Showed queued messages as pending bubbles and refreshed the macOS workspace
  with a flat native frame, unified theme colors, and refined iOS headers
  ([#1745], [#1754]).
- Redesigned the iPhone connector screens: connect from the list with service
  logos, and open each connector with its logo and a clear Connect action
  ([#1766]).
- Combined chat theme, message display, and color mode into one Appearance
  screen with small previews on iPhone.
- Removed the presence dot from sidebar chat avatars on Mac; status and last
  seen stay in the chat header ([#1765]).
- Showed sender names larger than message text in the iPhone Threads layout
  ([#1773]).
- Redesigned the iPhone conversation info page in the native iOS style, with
  glass actions, a segmented tab control, and compact file rows that open on
  tap ([#1791]).
- Matched the conversation title bar on Mac to the sidebar, and summarized a
  chat's Info overview in one line ([#1788], [#1790]).
- Named the person who added a memory by hand instead of "Added by hand"
  ([#1781]).

### Fixed

- Made batch forwarding report delivery progress and resume failed sends without
  resending completed messages. macOS forwarding no longer waits for a full
  local-state reload or background group synchronization after delivery.

- Preserved the reading position when older history removes date and sender
  headers, and when partially visible messages grow. Transcript anchors now
  account for pane padding and avoid duplicate browser scroll compensation.
  Older pin notices now load with their surrounding message history, preventing
  later pages from inserting messages among already visible notices.
  Newly mounted image and quote rows are measured before paint during scrolling,
  avoiding overlap and flashes while waiting for asynchronous resize delivery.
  Above-screen height changes now preserve the reading point through the list's
  layout origin during wheel gestures, with one scroll correction after settling.
  Improved height estimates for grouped messages, emoji, and wrapped text.

- Released network resources after every cloud request on Mac, reducing memory
  growth during long sessions ([#1752]).
- Fixed large calendar synchronization, desktop sync of groups without a shared
  title or decodable history, and timezone refresh.
- Fixed desktop OAuth cancellation, unread state for visible agent replies in
  the companion panel, and Markdown emphasis around links.
- Retried failed requests in owned-agent sessions and fixed self-agent history,
  first sends, and selector stability.
- Ran agents on this Mac again for accounts saved by earlier versions, and
  reported agent failures by cause, asking to sign in again when a provider
  sign-in has expired ([#1765]).
- Let a group that is no longer listed for you be archived on Mac ([#1765]).
- Gave agents the transcript of a voice message before their turn starts
  ([#1769]).
- Named chats from their first message instead of a dated fallback title
  ([#1770]).
- Opened a new document in the editor and listed documents created in group
  channels in the Artifacts tab on Mac ([#1775]).
- Marked agent replies cut off by an app restart as interrupted instead of
  leaving them processing ([#1778]).
- Let Stop in the Ask Agent panel stop the panel's own turn ([#1780]).
- Showed each agent's own name and avatar on its replies on Mac and iPhone
  ([#1782], [#1785]).
- Aligned emoji with text in the Threads layout on Mac ([#1784]).

## [0.0.2-beta.3] - 2026-09-20

### Added

- Added PiP, a built-in group planning agent that turns conversation context
  into shared, confirmable plan cards with participant avatars and current
  status.
- Added automatic calendar synchronization for Digest and richer file actions
  for desktop attachment chips.

### Changed

- Replaced reply modes with clearer Quote and Open discussion actions on macOS
  and iOS, and refined message-run tails and discussion layout.
- Made voice messaging feel immediate: Mac and iPhone send recordings before
  transcription finishes, while iPhone hold-to-talk starts instantly.
- Improved motion and rendering across desktop and iPhone, kept pending sends
  stable during acknowledgement, and made plan cards stay current and
  confirmable.

### Fixed

- Preserved pin and unpin actions as separate timestamped history entries synced
  across macOS and iOS, with account-private and shared visibility.
- Fixed sending saved stickers in Cloud chats on Mac, which the server rejected
  as an unsupported attachment subtype. Mac now keeps stickers off the wire the
  same way iPhone does, carrying the identity in the message kind, and keeps
  synced stickers at their compact size instead of re-rendering them as
  full-size images.
- Fixed image and sticker attachments flashing when a send completes; the
  decoded preview now stays on screen while its uploaded replacement loads.
- Removed the retired meme attachment feature, including its alt text and rights
  confirmation fields, along with the unreachable public sticker, meme, and GIF
  discovery code left behind when those grids were removed.
- Kept Cloud traffic usable when automatic proxy configuration is unreachable.
- Restored native iPhone voice transcription and corrected failed-message
  ordering and removal.
- Kept discussion indicators aligned without reserving an empty message row.
- Made Agent and group routes fall back to an available configured provider and
  compatible model when a saved route points at an unavailable provider, while
  preserving ChatGPT OAuth aliases.

## [0.0.2-beta.2] - 2026-09-14

### Added

- Let agents retrieve authorized historical chat images across local and Cloud
  conversations, including later follow-ups.
  ([#1532](https://github.com/Kordi-AI/Kordi/pull/1532))
- Added independent reactions and deletion for individual photos in iPhone
  messages. ([#1507])
- Added owner-only macOS application automation for local agents. ([#1500])

### Changed

- Made the desktop Chats unread badge easier to read while preserving the full
  count for assistive technology. ([#1547](https://github.com/Kordi-AI/Kordi/pull/1547))
- Reduced repeated local database setup during desktop history synchronization.
  ([#1550](https://github.com/Kordi-AI/Kordi/pull/1550))
- Improved mention, link, reply, and receipt contrast in chat themes on Mac and
  iPhone, including the Sand palette and link cards.
  ([#1543](https://github.com/Kordi-AI/Kordi/pull/1543))
- Reduced retained desktop chat and media state, reused loaded previews, and
  kept reading position steadier while loading older messages. ([#1496])
- Refined iPhone message menus to preserve Markdown, emoji, expanded text, and
  individual photo targets, with smoother dismissal and reaction feedback.
  ([#1507])

### Fixed

- Made Noto emoji picker artwork available immediately on Mac, including offline
  and when reopening, without switching from a smaller system-glyph placeholder.
  ([#1553](https://github.com/Kordi-AI/Kordi/pull/1553))
- Stopped attributing unknown runtime cancellations to the agent owner; explicit
  sender and owner cancellations remain identified.
  ([#1553](https://github.com/Kordi-AI/Kordi/pull/1553))
- Hid redundant automatic reply references from the first render of direct Agent
  conversations, while preserving shared-chat context and manually quoted messages.
- Kept desktop session entry immediate and prevented late message measurements
  from briefly shifting Agent and Human conversations before scroll correction.
- Kept earlier Agent replies visible during follow-up tool calls and prevented
  failed or cancelled replies from appearing again during history synchronization.
  ([#1541](https://github.com/Kordi-AI/Kordi/pull/1541))
- Preserved locally generated group-Agent reasoning for its owner on Mac
  through completion and synchronization, while keeping it hidden from peers.
- Kept cross-device Agent requests, replies, and cancellation notices from appearing twice,
  preserved selected-Agent names and delivery states, and restored iPhone processing feedback.
- Kept ready Macs responsive to incoming Agent requests and prevented blank iPhone timelines
  when sending after a long reply. ([#1533](https://github.com/Kordi-AI/Kordi/issues/1533))
- Preserved images in direct model requests and image-reading tool results for
  local and Cloud agents, with explicit errors for unsupported or oversized files.
  ([#1520](https://github.com/Kordi-AI/Kordi/pull/1520),
  [#1522](https://github.com/Kordi-AI/Kordi/pull/1522))
- Preserved synchronized attachment identity and deletion state, recovered eligible
  historical images, and kept acknowledged Agent preparation visible across devices.
  ([#1532](https://github.com/Kordi-AI/Kordi/pull/1532))
- Prevented the first group Agent request from rebuilding the desktop transcript,
  and kept Processing motion steady in production builds.
  ([#1541](https://github.com/Kordi-AI/Kordi/pull/1541))
- Kept desktop reading position stable during initial history loading.
  ([#1531](https://github.com/Kordi-AI/Kordi/pull/1531))
- Improved macOS link-preview titles and thumbnails, and excluded archived chats
  from global unread badges and message notifications.
  ([#1527](https://github.com/Kordi-AI/Kordi/pull/1527))
- Aligned inline desktop emoji with adjacent text.
  ([#1525](https://github.com/Kordi-AI/Kordi/pull/1525))
- Improved light-mode session selection contrast.
  ([#1538](https://github.com/Kordi-AI/Kordi/pull/1538))
- Coordinated desktop sign-in transitions with native window resizing and workspace
  layout. Further native flicker work remains tracked separately.
  ([#1536](https://github.com/Kordi-AI/Kordi/pull/1536))
- Kept iPhone agent trajectories anchored throughout expansion, including short
  conversations, prevented details from overlapping their header, and stabilized
  short chats above the composer.
  Trajectory controls also preserve the keyboard instead of dismissing it and
  moving the conversation. ([#1528])
- Kept pending iPhone messages after confirmed history during rapid sends and
  retries, while preserving original dates and related agent progress. ([#1521])
- Prevented repeated uploads of existing conversation history and preserved
  original message dates on iPhone. ([#1497])
- Kept local agents in the selected workspace across follow-ups and resumed
  sessions, enabled tools by default for local model providers, and dismissed
  reference suggestions after a separating space. ([#1500])
- Kept pending desktop thread replies in order and visible when their original
  message is outside the loaded history; separated navigation buttons and
  cleared New replies after confirmed reads. ([#1502])
- Prevented stale desktop history from appearing after switching chats and
  reduced flicker when first opening media previews. ([#1496])
- Restored iPhone chat position on re-entry, prevented backward jumps during
  scrolling and keyboard changes, and kept long messages below the header.
  ([#1503])
- Removed stale cached photos and recovered eligible own-message deletions
  after message identity reconciliation on iPhone. ([#1503])
- Fixed blank Agent subsessions after navigation or a cold launch and kept
  incoming replies aligned above the iPhone composer. ([#1507])
- Cleared delivered iPhone notifications for read messages while preserving
  unread messages and threads, and improved positioning when opening a
  notification or message reference. ([#1509])

## [0.0.2-beta.1] - 2026-09-10

### Added

- Added Stop controls for shared background tasks on macOS and iOS. ([#1482])
- Let agents read the owner's saved Kordi calendar when disclosure is permitted.
  ([#1481])

### Changed

- Smoothed group channel expansion and collapse on macOS and iOS. ([#1469])
- Kept consecutive sends responsive with steadier message and avatar motion.
  ([#1467])
- Reused animated emoji across messages to avoid repeated loading. ([#1465])

### Fixed

- Preserved iPhone chat position during keyboard transitions, scrolling, and
  horizontal row actions. ([#1460], [#1471])
- Kept iPhone text selection, keyboard corrections, and composed input intact
  during composer updates. ([#1490])
- Updated unread badges promptly and cleared the latest-message button and
  read state after viewing messages. ([#1474], [#1490])
- Kept iOS reaction menus aligned with their messages and prevented overlapping
  or stuttering message-deletion particles. ([#1462], [#1473])
- Prevented blank first agent sends, premature Processing indicators, and gaps
  between group agent replies on iOS. ([#1486], [#1488])
- Corrected group agent targeting across macOS, iOS, and Cloud. ([#1480])
- Kept deleted desktop messages removed after synchronization and restored
  cleanup of stale group conversations. ([#1479], [#1483])

## [0.0.1] - 2026-09-08

### Added

- Added a private rolling Digest and personal calendar across macOS and iOS,
  with source-message links, calendar imports, reviewed event proposals, and
  reminders. ([#1421], [#1429])
- Added Agent execution subsessions, message discussions, and private forks,
  with shared progress and follow-up messages across devices. ([#1391])
- Added unread-thread shortcuts on macOS and iOS. ([#1431])
- Added unified composer references and mentions. ([#1398])
- Added Noto animated emoji. ([#1404])
- Added Live Photo sending, review, and playback on macOS and iOS. ([#1433])
- Added camera-photo review before sending on iOS. ([#1437])
- Added support for GPT-6 Astra and Fable 5.1. ([#1417])

### Changed

- Made Digest updates incremental and calendar changes explicitly reviewable,
  including recurring events and cancellation proposals. ([#1429])
- Improved Digest loading, cached source navigation, event feedback, and compact
  source titles. ([#1444], [#1442])
- Added particle-dissolve feedback when deleting messages. ([#1390])
- Improved iOS hold-to-talk press feedback and circular chat swipe actions.
  ([#1443], [#1440])
- Request iOS calendar access after login and keep model initialization quiet.
  ([#1436], [#1417])

### Fixed

- Stabilized cross-device conversation identity, shared titles, ordering,
  reactions, archive, mute, pin, unread state, and Agent reply progress.
  ([#1391])
- Preserved legacy conversation and execution history during database upgrades
  and improved iOS navigation, history reuse, cancellation, and avatar recovery.
  ([#1444])
- Require a channel name before creation and preserve the shared group identity
  on macOS and iOS. ([#1451])
- Corrected participant-profile chat routing and composer mention highlighting.
  ([#1449], [#1409])
- Fixed macOS link-preview metadata and artwork loading. ([#1412])
- Fixed emoji loading and reaction rendering. ([#1445])
- Excluded development endpoints from production iOS builds and preserved shared
  Keychain configuration during project generation. ([#1389], [#1454])

## [0.0.1-beta.19.3] - 2026-09-02

### Added

- Added threaded replies across macOS and iOS with synchronized drafts, agent
  progress, failures, cancellations, and hosted responses. ([#1323])
- Added native macOS and iOS call experiences with incoming-call handling,
  device switching, minimized controls, and improved video presentation.
  ([#1321])
- Added a macOS menu-bar unread count that restores and focuses Kordi when
  selected. ([#1300])

### Changed

- Gave each default agent a stable editable identity across devices and made
  agent availability reflect its owner Mac runtime without changing human
  presence. ([#1297], [#1329])
- Made message editing, deletion, archiving, and pinning respond immediately
  while retaining rollback and server reconciliation. ([#1310], [#1354])
- Refined media presentation with a navigable iOS gallery and correctly shaped,
  aligned standalone images. ([#1307], [#1315])
- Added CDN-backed range delivery and verification for more reliable desktop
  update downloads. ([#1306])

### Fixed

- Reconciled unread totals across macOS and iOS and cleared visible-chat badges
  immediately without allowing stale snapshots to restore them. ([#1318],
  [#1338])
- Restored group membership, titles, catalogs, and active history across fresh
  profiles and multiple channels. ([#1298], [#1324], [#1344], [#1348],
  [#1350])
- Restored Blob Emoji in the iOS catalog and rendered them consistently in
  composers, previews, messages, reactions, and notification fallbacks.
  ([#1301], [#1309])
- Kept agent replies in stable order and made synchronized Agent sessions
  archive through the correct Cloud path. ([#1340], [#1341])
- Stabilized iOS conversation entry, refresh, archive, restore, pin, and delete
  flows while keeping contacts and archived groups navigable. ([#1345],
  [#1355], [#1358])
- Corrected sidebar activity timestamps, Support classification, and expanded
  row measurement. ([#1312], [#1352])
- Preserved sidebar position when group activity reorders chats and kept newer
  incoming messages unread after an earlier message is read. ([#1363])
- Kept unread badges aligned beside sidebar timestamps. ([#1365])
- Prevented iOS chat rows from leaving placeholders or overlapping during pin
  changes, and made Contacts open conversations with native navigation.
  ([#1372])

## [0.0.1-beta.18] - 2026-08-31

### Added

- Added version-checked editing for your own messages plus **Delete for me**
  and **Delete for everyone** across macOS and iOS, including direct and group
  conversations, confirmation flows, and edited markers. ([#1289])
- Added saved sticker and GIF deletion from the macOS context menu and iOS
  long-press menu while preserving synchronized media types. ([#1275])

### Changed

- Improved chat contrast across themes and aligned iOS reaction chips with
  their sender avatars. ([#1273], [#1278], [#1280])
- Refined outgoing desktop message feedback and transcript motion while
  preserving reduced-motion behavior and stable scroll position. ([#1288],
  [#1290])
- Moved Blob Emoji delivery out of the desktop bundle and into immutable hosted
  assets with durable native caching, substantially reducing download size
  while preserving previously used emoji offline. ([#1287])
- Removed meme-creation shortcuts from the macOS and iOS composer menus while
  preserving existing meme messages, forwarding, and synchronization.
  ([#1284])

### Fixed

- Rendered human message Markdown consistently on macOS without losing safe
  links, structured mentions, link previews, or theme-aware colors. ([#1272])
- Restored cache-first iOS avatars without refresh flicker and made
  attachment-only reply previews identify photos, videos, stickers, and GIFs
  on both platforms. ([#1276], [#1283])
- Improved video capture and playback previews across macOS and iOS with
  higher-quality iPhone recording, stable posters, native full-screen iOS
  playback, and resizable macOS playback. ([#1286])
- Kept captioned multi-image groups outside message bubbles on macOS and iOS
  while preserving borderless image-only messages and sender alignment.
  ([#1292])

## [0.0.1-beta.17] - 2026-08-29

### Added

- Added file-backed inline video recording, sending, playback, retry, and
  forwarding across macOS and iOS. ([#1241])
- Added bounded rich-link previews on macOS and iOS, plus native iPhone sharing
  into and out of Kordi. ([#1255])
- Opened contact cards from human avatars and structured person mentions in
  group conversations. ([#1228])

### Changed

- Refined voice recording with a deliberate hold-to-record interaction,
  release-to-send, cancellation, transcription, and sub-second discard across
  iOS and macOS. ([#1217])
- Improved chat hierarchy and interactions with clearer grouped-session rows,
  readable expressive-media previews, reliable message gestures and text
  selection, simpler group previews, and visible grouped sender names.
  ([#1213], [#1219], [#1224], [#1231], [#1239], [#1256])

### Fixed

- Restored synchronized private and shared pins and stabilized cached, cold-start,
  and paged conversation history across macOS and iOS without transcript flashes,
  duplicate shells, input loss, or scroll instability. ([#1216], [#1226],
  [#1230], [#1237], [#1258])
- Isolated side-panel attachment drafts, repaired sticker and GIF upload and
  synchronization, preserved media geometry while loading, and made every iOS
  photo tile reliably tappable. ([#1212], [#1236], [#1244], [#1254])
- Kept failed tool calls available as diagnostics rather than treating them as
  fatal, recovered stopped turns, and prevented late activity from reviving
  cancelled iOS responses. ([#1215])
- Made agent authentication routes portable across devices and cleared stale
  provider, model, and thinking selections after disconnecting. ([#1235])
- Repaired malformed and legacy Kordi Support conversations while preserving
  valid history and merging newly delivered Support messages. ([#1240],
  [#1243], [#1245])
- Kept Seen receipts and reactions monotonic across stale snapshots, cached
  messages, retries, and transcript updates on macOS and iOS. ([#1224],
  [#1251], [#1258])
- Restored the native macOS notification permission flow and made installed
  updates relaunch reliably through LaunchServices. ([#1220], [#1221])

## [0.0.1-beta.16] - 2026-08-22

### Fixed

- Completed desktop OAuth loopback request bodies before parsing the returned
  session and preserved hydrated Kordi Support routing when legacy history is
  selected.
- Moved uploaded person and Agent avatars to bounded reference-backed assets,
  restored group sends that previously exceeded the message limit, and kept
  group avatar stacks pinned to the first three human members. ([#1179],
  [#1181])

## [0.0.1-beta.15] - 2026-08-22

### Changed

- Restored support for macOS 12 and later while keeping the iPhone companion
  on iOS 17 and later.

## [0.0.1-beta.14] - 2026-08-21

### Added

- Added resumable attachment uploads up to 2 GiB with bounded memory, visible
  progress, cancellation, retry, and restart recovery across macOS and iOS.
  ([#1068])
- Added canonical synchronized avatars for people and agents across Factory,
  conversations, mentions, profiles, calls, macOS, and iOS. ([#1076])

### Changed

- Raised the Kordi Desktop minimum system requirement to macOS 15. ([#1102])
- Promoted Agents and Account to root iPhone destinations, moved secondary
  destinations into full-page navigation, and refined compact floating menus
  and agent model selection. ([#1080], [#1081])
- Reworked grouped-image messaging with bounded macOS stacks, native iOS photo
  review, real image layers, accessible browsing, and attached delivery and
  retry feedback. ([#1079])
- Replaced the hosted edge port-forward with a loopback-only NodePort so
  healthy Cloud pods remain reachable without a stale userspace tunnel.
  ([#1075])

### Fixed

- Restored Kordi Support and hosted call media, then made call lifecycle state
  monotonic across delayed polls, events, joins, and media callbacks with
  clearer connection diagnostics. ([#1057], [#1060], [#1082])
- Fixed Factory publishing, avatar controls, custom-agent identity and routing,
  owner-Mac execution, and cross-device session repair without replaying
  completed local work. ([#1074])
- Isolated cached iPhone timelines by account, preserved history and composer
  positioning, and aligned durable group-member join notices with macOS.
  ([#1077], [#1084])

## [0.0.1-beta.13] - 2026-08-18

### Added

- Added the native iPhone companion with Contact and Agent chats, Digest,
  Ask Agent, session details, calls, expressive media, participant profiles,
  and synchronized presence. ([#957], [#1018], [#1021], [#1025], [#1034],
  [#1041], [#1043])
- Added public Kordi IDs, app invitations, and secure group invitation links
  with explicit membership and authorization handling. ([#923], [#927],
  [#945])
- Added active-device review and revocation, plus native macOS and iOS audio,
  video, and group-call history. ([#1015], [#1025], [#1032])
- Added version-aware What’s New presentation and native media gallery
  previews. ([#937], [#1017])

### Changed

- Completed the reliable chat sync v2 cutover and made it the canonical
  session/message foundation while isolating development OAuth, data, and
  branding from production. ([#980], [#989], [#991], [#995])
- Refined desktop chat hierarchy, transcript disclosure, message width and
  timestamps, split-pane geometry, sidebar status, media previews, selection,
  focus, transient surfaces, and avatar identity. ([#901], [#903], [#920],
  [#935], [#939], [#942], [#952], [#955], [#956], [#1013], [#1014], [#1038])
- Simplified contact requests and aligned contact/group profiles and last-seen
  status across macOS and iOS. ([#1010], [#1012], [#1034], [#1041])
- Unified product branding across OAuth, invitation, and hosted entry
  surfaces. ([#927], [#951])

### Fixed

- Made group handoffs, self-agent replies, terminal state, and selected runtime
  routes converge across devices without duplicate execution. ([#924], [#936],
  [#940], [#985], [#1044])
- Stabilized iOS session history, blank Agent sessions, calls, model controls,
  mentions, partial streaming, reasoning/tool presentation, composer input,
  scrolling, delivery receipts, and long-content containment. ([#1016],
  [#1028], [#1029], [#1033], [#1045], [#1050], [#1051])
- Made message attention, read state, and sent/read indicators trustworthy
  across macOS and iOS. ([#1036], [#1050])
- Restored Kordi Support visibility and consistent support-chat presentation.
  ([#941])

## [0.0.1-beta.12] - 2026-08-06

### Added

- Enabled group agents to `@mention` conversation participants and their Kordi
  agents while preserving authorization, attribution, and relevant reply
  history across Cloud runs. ([#896])

### Fixed

- Kept Google and GitHub sign-in available in packaged Cloud builds without
  depending on the development-only capability probe, and limited server
  capability diagnostics to debug previews. ([#894])

## [0.0.1-beta.11] - 2026-08-05

### Added

- Added the built-in Kordi Support contact with explicit, draft-scoped consent
  before report submission, durable ticket intake, and restored terminal ticket
  references across navigation and relaunch. ([#868], [#883], [#891])
- Made Factory Build a chat-first agent creation surface with clearer creation
  state and consistent 24-hour message timestamps. ([#879], [#880])

### Changed

- Improved attachment handling and linked URLs across desktop sessions, with
  clearer previews, forwarding, and interaction behavior. ([#866], [#875])
- Simplified contacts, settings, chat headers, secondary controls, and avatar
  presentation while preserving the shared desktop visual system.
  ([#856], [#859], [#863], [#890])

### Fixed

- Stabilized Cloud and local session reconciliation, unread state, Ask Agent
  sessions, and group-agent terminal delivery so remounts and delayed snapshots
  cannot revive stale UI state. ([#853], [#858], [#864], [#873], [#882])
- Locked Kordi Support routing and kept report processing, consent, and submitted
  approval cards terminal and idempotent across session reopen and app relaunch.
  ([#884], [#889], [#891])
- Restored reply-source navigation highlighting and reliable outside dismissal
  for side-chat menus. ([#869], [#870])

## [0.0.1-beta.10] - 2026-07-31

### Changed

- Consolidated the desktop, Cloud API, OAuth, updater, and immutable release
  artifacts on `https://kordi.ai`. ([#753], [#840])
- Decoupled the Cloud desktop from the legacy Bridges runtime and consolidated
  collaboration state around the canonical Cloud/session model. This removes
  duplicate transport work while preserving direct chats, groups, agents,
  forks, drafts, and synchronized activity. ([#754], [#693])
- Completed the repository maintainability program: large desktop, Cloud,
  runtime, installer, provider, and TUI units now have focused ownership
  boundaries; warning-free Rust, typed linting, hotspot ratchets, and
  partitioned regression suites prevent the same debt from returning.
  ([#693], [#759])

### Fixed

- Preserved fork context and manual session titles across local and Cloud
  reconciliation, preventing older or incomplete snapshots from replacing
  the active conversation. ([#751])
- Converted provider HTTP failures into concise, actionable errors instead of
  displaying raw HTML, retry wrappers, infrastructure details, or unbounded
  upstream response bodies. ([#752])
- Kept newly active sessions sorted first and restored runtime-only Cloud
  direct chats even when an initial backend snapshot is incomplete.
  ([#755], [#757])
- Made release publication fail closed unless both the canonical and legacy
  updater origins return the exact expected manifests, sizes, and checksums;
  failed promotion now restores the previous channel pointer. ([#840])

## [0.0.1-beta.9] - 2026-07-22

### Added

- Rebuilt the Agent workspace as **Factory**, with persistent conversational
  agent and skill building, reviewable drafts, safe publishing, and a Skill
  Library for inspecting, editing, enabling, removing, and discovering
  reusable capabilities. ([#724])
- Added full-page **Messages**, **Info**, **Artifacts**, and **Tasks**
  destinations beneath each session title. Ask Agent keeps an independent set
  of destinations, and changing sessions returns each pane to Messages.
  ([#716])
- Redesigned Group management as a searchable, scalable member popover with
  member profiles, contact actions, creator-owned administration, synchronized
  roles and names, deterministic join notices, and reliable invited-agent
  routing. ([#731])
- Added a loopback-only Docker development backend, safe endpoint guards,
  contributor onboarding, and an allowlisted operator mode without exposing
  production credentials. ([#702], [#712])

### Changed

- Unified macOS navigation, dialogs, menus, provider setup, account settings,
  and agent surfaces around shared light/dark tokens, native frosted glass,
  accessible focus behavior, and flatter visual hierarchy. ([#714], [#721])
- Reworked the light workspace into a consistent near-white surface family and
  preserved opaque fallbacks when Reduce Transparency is enabled. ([#730])
- Flattened ordinary message context-menu actions while preserving hover,
  focus, and destructive states. ([#733])
- Aligned the Chats update and new-chat controls and gave updater states a
  quieter, theme-aware presentation with accessible progress semantics.
  ([#708], [#727])
- Made Factory's selected agent highlight span the rail and kept its creation
  menu inside the narrow sidebar with outside-click and Escape dismissal.
  ([#739], [#740])

### Fixed

- Direct agent requests now start locally without waiting for Cloud preflight
  checks. Provider and execution failures become terminal immediately, and a
  later publication failure cannot rerun the model or restore Processing.
  ([#741])
- New group sessions remain genuinely blank until their first send, cannot be
  duplicated, and no longer borrow the previous session's transcript. ([#728])
- New agent sessions retain their temporary identity while starting, show one
  neutral progress state, and coalesce repeated first sends. ([#719])
- Cloud profile avatars no longer flash generated initials during startup;
  validated images now use shared renderer state and a bounded native cache.
  ([#736])
- Placeholder Cloud title backfills no longer create fake rename notices,
  affect activity timestamps, or keep blank group continuations visible.
  ([#737])

## [0.0.1-beta.8] - 2026-07-17

### Added

- Added an in-app **Check for updates** control with clear checking,
  up-to-date, failure, download, install, and retry states. Kordi no longer
  needs to be restarted to check again. ([#700])
- Added inline renaming for persisted self-agent sessions. Renamed sessions
  keep their stable identity and synchronize through the canonical session
  store. ([#705])

### Changed

- Unified session naming across local runtime, canonical, Cloud, project, and
  fork paths. Low-information prompts such as greetings no longer become
  permanent titles, manual names are protected, and internal session IDs are
  replaced by clear chat-type labels. ([#703])
- Forwarded images and files now remain attached across canonical, direct
  Cloud, and Cloud group conversations. ([#703])

### Fixed

- Made Cloud image delivery durable across upload failures, partial recipient
  delivery, app restarts, and manual retries. Successful recipients are not
  sent duplicates when retrying the remaining delivery. ([#704])
- Replaced the persistent generic sending overlay with image-aware delivery
  feedback, including progress, delivered/read checks, and actionable
  **Failed · Retry** and **Partial · Retry** states. ([#704])

## [0.0.1-beta.7] - 2026-07-16

This release is the comparison baseline for beta.8. See the
[beta.7 release notes] for its packaged artifacts and release details.

[Unreleased]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta16...HEAD
[0.0.2-beta.16]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta15...V0.0.2.beta16
[0.0.2-beta.15]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta14...V0.0.2.beta15
[0.0.2-beta.14]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta13...V0.0.2.beta14
[0.0.2-beta.13]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta12...V0.0.2.beta13
[0.0.2-beta.12]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta11...V0.0.2.beta12
[0.0.2-beta.11]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta10...V0.0.2.beta11
[0.0.2-beta.10]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta9...V0.0.2.beta10
[0.0.2-beta.9]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta8...V0.0.2.beta9
[0.0.2-beta.8]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta7...V0.0.2.beta8
[0.0.2-beta.7]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta6...V0.0.2.beta7
[0.0.2-beta.6]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta5.2...V0.0.2.beta6
[0.0.2-beta.5.2]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta3...V0.0.2.beta5.2
[0.0.2-beta.3]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta2...V0.0.2.beta3
[0.0.2-beta.2]: https://github.com/Kordi-AI/Kordi/compare/V0.0.2.beta1...V0.0.2.beta2
[0.0.2-beta.1]: https://github.com/Kordi-AI/Kordi/compare/V0.0.1...V0.0.2.beta1
[0.0.1]: https://github.com/Kordi-AI/Kordi/compare/V0.0.1.beta19.3...V0.0.1
[0.0.1-beta.19.3]: https://github.com/Kordi-AI/Kordi/compare/V0.0.1.beta18...V0.0.1.beta19.3
[0.0.1-beta.18]: https://github.com/Kordi-AI/Kordi/compare/V0.0.1.beta17...V0.0.1.beta18
[0.0.1-beta.17]: https://github.com/Kordi-AI/Kordi/compare/V0.0.1.beta16...V0.0.1.beta17
[0.0.1-beta.16]: https://github.com/Kordi-AI/Kordi/compare/V0.0.1.beta15...V0.0.1.beta16
[0.0.1-beta.15]: https://github.com/Kordi-AI/Kordi/compare/V0.0.1.beta14...V0.0.1.beta15
[0.0.1-beta.14]: https://github.com/Kordi-AI/Kordi/compare/V0.0.1.beta13...V0.0.1.beta14
[0.0.1-beta.13]: https://github.com/Kordi-AI/Kordi/compare/V0.0.1.beta12...V0.0.1.beta13
[0.0.1-beta.12]: https://github.com/Kordi-AI/Kordi/compare/V0.0.1.beta11...V0.0.1.beta12
[0.0.1-beta.11]: https://github.com/Kordi-AI/Kordi/compare/V0.0.1.beta10...V0.0.1.beta11
[0.0.1-beta.10]: https://github.com/Kordi-AI/Kordi/compare/V0.0.1.beta9...V0.0.1.beta10
[0.0.1-beta.9]: https://github.com/Kordi-AI/Kordi/compare/V0.0.1.beta8...V0.0.1.beta9
[0.0.1-beta.8]: https://github.com/Kordi-AI/Kordi/compare/V0.0.1.beta7...V0.0.1.beta8
[0.0.1-beta.7]: https://github.com/Kordi-AI/Kordi/releases/tag/V0.0.1.beta7
[beta.7 release notes]: https://github.com/Kordi-AI/Kordi/releases/tag/V0.0.1.beta7
[#700]: https://github.com/Kordi-AI/Kordi/pull/700
[#702]: https://github.com/Kordi-AI/Kordi/pull/702
[#703]: https://github.com/Kordi-AI/Kordi/pull/703
[#704]: https://github.com/Kordi-AI/Kordi/pull/704
[#705]: https://github.com/Kordi-AI/Kordi/pull/705
[#708]: https://github.com/Kordi-AI/Kordi/pull/708
[#712]: https://github.com/Kordi-AI/Kordi/pull/712
[#714]: https://github.com/Kordi-AI/Kordi/pull/714
[#716]: https://github.com/Kordi-AI/Kordi/pull/716
[#719]: https://github.com/Kordi-AI/Kordi/pull/719
[#721]: https://github.com/Kordi-AI/Kordi/pull/721
[#724]: https://github.com/Kordi-AI/Kordi/pull/724
[#727]: https://github.com/Kordi-AI/Kordi/pull/727
[#728]: https://github.com/Kordi-AI/Kordi/pull/728
[#730]: https://github.com/Kordi-AI/Kordi/pull/730
[#731]: https://github.com/Kordi-AI/Kordi/pull/731
[#733]: https://github.com/Kordi-AI/Kordi/pull/733
[#736]: https://github.com/Kordi-AI/Kordi/pull/736
[#737]: https://github.com/Kordi-AI/Kordi/pull/737
[#739]: https://github.com/Kordi-AI/Kordi/pull/739
[#740]: https://github.com/Kordi-AI/Kordi/pull/740
[#741]: https://github.com/Kordi-AI/Kordi/pull/741
[#693]: https://github.com/Kordi-AI/Kordi/issues/693
[#751]: https://github.com/Kordi-AI/Kordi/pull/751
[#752]: https://github.com/Kordi-AI/Kordi/pull/752
[#753]: https://github.com/Kordi-AI/Kordi/pull/753
[#754]: https://github.com/Kordi-AI/Kordi/pull/754
[#755]: https://github.com/Kordi-AI/Kordi/pull/755
[#757]: https://github.com/Kordi-AI/Kordi/pull/757
[#759]: https://github.com/Kordi-AI/Kordi/pull/759
[#840]: https://github.com/Kordi-AI/Kordi/pull/840
[#853]: https://github.com/Kordi-AI/Kordi/pull/853
[#856]: https://github.com/Kordi-AI/Kordi/pull/856
[#858]: https://github.com/Kordi-AI/Kordi/pull/858
[#859]: https://github.com/Kordi-AI/Kordi/pull/859
[#863]: https://github.com/Kordi-AI/Kordi/pull/863
[#864]: https://github.com/Kordi-AI/Kordi/pull/864
[#866]: https://github.com/Kordi-AI/Kordi/pull/866
[#868]: https://github.com/Kordi-AI/Kordi/pull/868
[#869]: https://github.com/Kordi-AI/Kordi/pull/869
[#870]: https://github.com/Kordi-AI/Kordi/pull/870
[#873]: https://github.com/Kordi-AI/Kordi/pull/873
[#875]: https://github.com/Kordi-AI/Kordi/pull/875
[#879]: https://github.com/Kordi-AI/Kordi/pull/879
[#880]: https://github.com/Kordi-AI/Kordi/pull/880
[#882]: https://github.com/Kordi-AI/Kordi/pull/882
[#883]: https://github.com/Kordi-AI/Kordi/pull/883
[#884]: https://github.com/Kordi-AI/Kordi/pull/884
[#889]: https://github.com/Kordi-AI/Kordi/pull/889
[#890]: https://github.com/Kordi-AI/Kordi/pull/890
[#891]: https://github.com/Kordi-AI/Kordi/pull/891
[#894]: https://github.com/Kordi-AI/Kordi/pull/894
[#896]: https://github.com/Kordi-AI/Kordi/pull/896
[#901]: https://github.com/Kordi-AI/Kordi/pull/901
[#903]: https://github.com/Kordi-AI/Kordi/pull/903
[#920]: https://github.com/Kordi-AI/Kordi/pull/920
[#923]: https://github.com/Kordi-AI/Kordi/pull/923
[#924]: https://github.com/Kordi-AI/Kordi/pull/924
[#927]: https://github.com/Kordi-AI/Kordi/pull/927
[#935]: https://github.com/Kordi-AI/Kordi/pull/935
[#936]: https://github.com/Kordi-AI/Kordi/pull/936
[#937]: https://github.com/Kordi-AI/Kordi/pull/937
[#939]: https://github.com/Kordi-AI/Kordi/pull/939
[#940]: https://github.com/Kordi-AI/Kordi/pull/940
[#941]: https://github.com/Kordi-AI/Kordi/pull/941
[#942]: https://github.com/Kordi-AI/Kordi/pull/942
[#945]: https://github.com/Kordi-AI/Kordi/pull/945
[#951]: https://github.com/Kordi-AI/Kordi/pull/951
[#952]: https://github.com/Kordi-AI/Kordi/pull/952
[#955]: https://github.com/Kordi-AI/Kordi/pull/955
[#956]: https://github.com/Kordi-AI/Kordi/pull/956
[#957]: https://github.com/Kordi-AI/Kordi/pull/957
[#980]: https://github.com/Kordi-AI/Kordi/pull/980
[#985]: https://github.com/Kordi-AI/Kordi/pull/985
[#989]: https://github.com/Kordi-AI/Kordi/pull/989
[#991]: https://github.com/Kordi-AI/Kordi/pull/991
[#995]: https://github.com/Kordi-AI/Kordi/pull/995
[#1010]: https://github.com/Kordi-AI/Kordi/pull/1010
[#1012]: https://github.com/Kordi-AI/Kordi/pull/1012
[#1013]: https://github.com/Kordi-AI/Kordi/pull/1013
[#1014]: https://github.com/Kordi-AI/Kordi/pull/1014
[#1015]: https://github.com/Kordi-AI/Kordi/pull/1015
[#1016]: https://github.com/Kordi-AI/Kordi/pull/1016
[#1017]: https://github.com/Kordi-AI/Kordi/pull/1017
[#1018]: https://github.com/Kordi-AI/Kordi/pull/1018
[#1021]: https://github.com/Kordi-AI/Kordi/pull/1021
[#1025]: https://github.com/Kordi-AI/Kordi/pull/1025
[#1028]: https://github.com/Kordi-AI/Kordi/pull/1028
[#1029]: https://github.com/Kordi-AI/Kordi/pull/1029
[#1032]: https://github.com/Kordi-AI/Kordi/pull/1032
[#1033]: https://github.com/Kordi-AI/Kordi/pull/1033
[#1034]: https://github.com/Kordi-AI/Kordi/pull/1034
[#1036]: https://github.com/Kordi-AI/Kordi/pull/1036
[#1038]: https://github.com/Kordi-AI/Kordi/pull/1038
[#1041]: https://github.com/Kordi-AI/Kordi/pull/1041
[#1043]: https://github.com/Kordi-AI/Kordi/pull/1043
[#1044]: https://github.com/Kordi-AI/Kordi/pull/1044
[#1045]: https://github.com/Kordi-AI/Kordi/pull/1045
[#1050]: https://github.com/Kordi-AI/Kordi/pull/1050
[#1051]: https://github.com/Kordi-AI/Kordi/pull/1051
[#1057]: https://github.com/Kordi-AI/Kordi/pull/1057
[#1060]: https://github.com/Kordi-AI/Kordi/pull/1060
[#1068]: https://github.com/Kordi-AI/Kordi/pull/1068
[#1074]: https://github.com/Kordi-AI/Kordi/pull/1074
[#1075]: https://github.com/Kordi-AI/Kordi/pull/1075
[#1076]: https://github.com/Kordi-AI/Kordi/pull/1076
[#1077]: https://github.com/Kordi-AI/Kordi/pull/1077
[#1079]: https://github.com/Kordi-AI/Kordi/pull/1079
[#1080]: https://github.com/Kordi-AI/Kordi/pull/1080
[#1081]: https://github.com/Kordi-AI/Kordi/pull/1081
[#1082]: https://github.com/Kordi-AI/Kordi/pull/1082
[#1084]: https://github.com/Kordi-AI/Kordi/pull/1084
[#1102]: https://github.com/Kordi-AI/Kordi/issues/1102
[#1179]: https://github.com/Kordi-AI/Kordi/issues/1179
[#1181]: https://github.com/Kordi-AI/Kordi/pull/1181
[#1212]: https://github.com/Kordi-AI/Kordi/pull/1212
[#1213]: https://github.com/Kordi-AI/Kordi/pull/1213
[#1215]: https://github.com/Kordi-AI/Kordi/pull/1215
[#1216]: https://github.com/Kordi-AI/Kordi/pull/1216
[#1217]: https://github.com/Kordi-AI/Kordi/pull/1217
[#1219]: https://github.com/Kordi-AI/Kordi/pull/1219
[#1220]: https://github.com/Kordi-AI/Kordi/pull/1220
[#1221]: https://github.com/Kordi-AI/Kordi/pull/1221
[#1224]: https://github.com/Kordi-AI/Kordi/pull/1224
[#1226]: https://github.com/Kordi-AI/Kordi/pull/1226
[#1228]: https://github.com/Kordi-AI/Kordi/pull/1228
[#1230]: https://github.com/Kordi-AI/Kordi/pull/1230
[#1231]: https://github.com/Kordi-AI/Kordi/pull/1231
[#1235]: https://github.com/Kordi-AI/Kordi/pull/1235
[#1236]: https://github.com/Kordi-AI/Kordi/pull/1236
[#1237]: https://github.com/Kordi-AI/Kordi/pull/1237
[#1239]: https://github.com/Kordi-AI/Kordi/pull/1239
[#1240]: https://github.com/Kordi-AI/Kordi/pull/1240
[#1241]: https://github.com/Kordi-AI/Kordi/pull/1241
[#1243]: https://github.com/Kordi-AI/Kordi/pull/1243
[#1244]: https://github.com/Kordi-AI/Kordi/pull/1244
[#1245]: https://github.com/Kordi-AI/Kordi/pull/1245
[#1251]: https://github.com/Kordi-AI/Kordi/pull/1251
[#1254]: https://github.com/Kordi-AI/Kordi/pull/1254
[#1255]: https://github.com/Kordi-AI/Kordi/pull/1255
[#1256]: https://github.com/Kordi-AI/Kordi/pull/1256
[#1258]: https://github.com/Kordi-AI/Kordi/pull/1258
[#1272]: https://github.com/Kordi-AI/Kordi/pull/1272
[#1273]: https://github.com/Kordi-AI/Kordi/pull/1273
[#1275]: https://github.com/Kordi-AI/Kordi/pull/1275
[#1276]: https://github.com/Kordi-AI/Kordi/pull/1276
[#1278]: https://github.com/Kordi-AI/Kordi/pull/1278
[#1280]: https://github.com/Kordi-AI/Kordi/pull/1280
[#1283]: https://github.com/Kordi-AI/Kordi/pull/1283
[#1284]: https://github.com/Kordi-AI/Kordi/pull/1284
[#1286]: https://github.com/Kordi-AI/Kordi/pull/1286
[#1287]: https://github.com/Kordi-AI/Kordi/pull/1287
[#1288]: https://github.com/Kordi-AI/Kordi/pull/1288
[#1289]: https://github.com/Kordi-AI/Kordi/pull/1289
[#1290]: https://github.com/Kordi-AI/Kordi/pull/1290
[#1292]: https://github.com/Kordi-AI/Kordi/pull/1292
[#1297]: https://github.com/Kordi-AI/Kordi/pull/1297
[#1298]: https://github.com/Kordi-AI/Kordi/pull/1298
[#1300]: https://github.com/Kordi-AI/Kordi/pull/1300
[#1301]: https://github.com/Kordi-AI/Kordi/pull/1301
[#1306]: https://github.com/Kordi-AI/Kordi/pull/1306
[#1307]: https://github.com/Kordi-AI/Kordi/pull/1307
[#1309]: https://github.com/Kordi-AI/Kordi/pull/1309
[#1310]: https://github.com/Kordi-AI/Kordi/pull/1310
[#1312]: https://github.com/Kordi-AI/Kordi/pull/1312
[#1315]: https://github.com/Kordi-AI/Kordi/pull/1315
[#1318]: https://github.com/Kordi-AI/Kordi/pull/1318
[#1321]: https://github.com/Kordi-AI/Kordi/pull/1321
[#1323]: https://github.com/Kordi-AI/Kordi/pull/1323
[#1324]: https://github.com/Kordi-AI/Kordi/pull/1324
[#1329]: https://github.com/Kordi-AI/Kordi/pull/1329
[#1338]: https://github.com/Kordi-AI/Kordi/pull/1338
[#1340]: https://github.com/Kordi-AI/Kordi/pull/1340
[#1341]: https://github.com/Kordi-AI/Kordi/pull/1341
[#1344]: https://github.com/Kordi-AI/Kordi/pull/1344
[#1345]: https://github.com/Kordi-AI/Kordi/pull/1345
[#1348]: https://github.com/Kordi-AI/Kordi/pull/1348
[#1350]: https://github.com/Kordi-AI/Kordi/pull/1350
[#1352]: https://github.com/Kordi-AI/Kordi/pull/1352
[#1354]: https://github.com/Kordi-AI/Kordi/pull/1354
[#1355]: https://github.com/Kordi-AI/Kordi/pull/1355
[#1358]: https://github.com/Kordi-AI/Kordi/pull/1358
[#1363]: https://github.com/Kordi-AI/Kordi/pull/1363
[#1365]: https://github.com/Kordi-AI/Kordi/issues/1365
[#1372]: https://github.com/Kordi-AI/Kordi/pull/1372
[#1389]: https://github.com/Kordi-AI/Kordi/pull/1389
[#1390]: https://github.com/Kordi-AI/Kordi/pull/1390
[#1391]: https://github.com/Kordi-AI/Kordi/pull/1391
[#1398]: https://github.com/Kordi-AI/Kordi/pull/1398
[#1404]: https://github.com/Kordi-AI/Kordi/pull/1404
[#1409]: https://github.com/Kordi-AI/Kordi/pull/1409
[#1412]: https://github.com/Kordi-AI/Kordi/pull/1412
[#1417]: https://github.com/Kordi-AI/Kordi/pull/1417
[#1421]: https://github.com/Kordi-AI/Kordi/pull/1421
[#1429]: https://github.com/Kordi-AI/Kordi/pull/1429
[#1431]: https://github.com/Kordi-AI/Kordi/pull/1431
[#1433]: https://github.com/Kordi-AI/Kordi/pull/1433
[#1436]: https://github.com/Kordi-AI/Kordi/pull/1436
[#1437]: https://github.com/Kordi-AI/Kordi/pull/1437
[#1440]: https://github.com/Kordi-AI/Kordi/pull/1440
[#1442]: https://github.com/Kordi-AI/Kordi/pull/1442
[#1443]: https://github.com/Kordi-AI/Kordi/pull/1443
[#1444]: https://github.com/Kordi-AI/Kordi/pull/1444
[#1445]: https://github.com/Kordi-AI/Kordi/pull/1445
[#1449]: https://github.com/Kordi-AI/Kordi/pull/1449
[#1451]: https://github.com/Kordi-AI/Kordi/pull/1451
[#1454]: https://github.com/Kordi-AI/Kordi/pull/1454
[#1460]: https://github.com/Kordi-AI/Kordi/pull/1460
[#1462]: https://github.com/Kordi-AI/Kordi/pull/1462
[#1465]: https://github.com/Kordi-AI/Kordi/pull/1465
[#1467]: https://github.com/Kordi-AI/Kordi/pull/1467
[#1469]: https://github.com/Kordi-AI/Kordi/pull/1469
[#1471]: https://github.com/Kordi-AI/Kordi/pull/1471
[#1473]: https://github.com/Kordi-AI/Kordi/pull/1473
[#1474]: https://github.com/Kordi-AI/Kordi/issues/1474
[#1479]: https://github.com/Kordi-AI/Kordi/pull/1479
[#1480]: https://github.com/Kordi-AI/Kordi/pull/1480
[#1481]: https://github.com/Kordi-AI/Kordi/pull/1481
[#1482]: https://github.com/Kordi-AI/Kordi/pull/1482
[#1483]: https://github.com/Kordi-AI/Kordi/pull/1483
[#1486]: https://github.com/Kordi-AI/Kordi/pull/1486
[#1488]: https://github.com/Kordi-AI/Kordi/pull/1488
[#1490]: https://github.com/Kordi-AI/Kordi/pull/1490
[#1496]: https://github.com/Kordi-AI/Kordi/pull/1496
[#1497]: https://github.com/Kordi-AI/Kordi/pull/1497
[#1500]: https://github.com/Kordi-AI/Kordi/pull/1500
[#1502]: https://github.com/Kordi-AI/Kordi/pull/1502
[#1503]: https://github.com/Kordi-AI/Kordi/pull/1503
[#1507]: https://github.com/Kordi-AI/Kordi/pull/1507
[#1509]: https://github.com/Kordi-AI/Kordi/pull/1509
[#1521]: https://github.com/Kordi-AI/Kordi/issues/1521
[#1528]: https://github.com/Kordi-AI/Kordi/issues/1528
[#1638]: https://github.com/Kordi-AI/Kordi/pull/1638
[#1660]: https://github.com/Kordi-AI/Kordi/pull/1660
[#1667]: https://github.com/Kordi-AI/Kordi/pull/1667
[#1669]: https://github.com/Kordi-AI/Kordi/pull/1669
[#1672]: https://github.com/Kordi-AI/Kordi/pull/1672
[#1698]: https://github.com/Kordi-AI/Kordi/pull/1698
[#1708]: https://github.com/Kordi-AI/Kordi/pull/1708
[#1712]: https://github.com/Kordi-AI/Kordi/issues/1712
[#1724]: https://github.com/Kordi-AI/Kordi/pull/1724
[#1741]: https://github.com/Kordi-AI/Kordi/issues/1741
[#1742]: https://github.com/Kordi-AI/Kordi/pull/1742
[#1745]: https://github.com/Kordi-AI/Kordi/pull/1745
[#1752]: https://github.com/Kordi-AI/Kordi/pull/1752
[#1754]: https://github.com/Kordi-AI/Kordi/pull/1754
[#1763]: https://github.com/Kordi-AI/Kordi/pull/1763
[#1765]: https://github.com/Kordi-AI/Kordi/pull/1765
[#1766]: https://github.com/Kordi-AI/Kordi/pull/1766
[#1767]: https://github.com/Kordi-AI/Kordi/pull/1767
[#1768]: https://github.com/Kordi-AI/Kordi/pull/1768
[#1769]: https://github.com/Kordi-AI/Kordi/pull/1769
[#1770]: https://github.com/Kordi-AI/Kordi/pull/1770
[#1773]: https://github.com/Kordi-AI/Kordi/pull/1773
[#1775]: https://github.com/Kordi-AI/Kordi/pull/1775
[#1777]: https://github.com/Kordi-AI/Kordi/pull/1777
[#1778]: https://github.com/Kordi-AI/Kordi/pull/1778
[#1779]: https://github.com/Kordi-AI/Kordi/pull/1779
[#1780]: https://github.com/Kordi-AI/Kordi/pull/1780
[#1781]: https://github.com/Kordi-AI/Kordi/pull/1781
[#1782]: https://github.com/Kordi-AI/Kordi/pull/1782
[#1783]: https://github.com/Kordi-AI/Kordi/pull/1783
[#1784]: https://github.com/Kordi-AI/Kordi/pull/1784
[#1785]: https://github.com/Kordi-AI/Kordi/pull/1785
[#1786]: https://github.com/Kordi-AI/Kordi/pull/1786
[#1787]: https://github.com/Kordi-AI/Kordi/pull/1787
[#1788]: https://github.com/Kordi-AI/Kordi/pull/1788
[#1789]: https://github.com/Kordi-AI/Kordi/pull/1789
[#1790]: https://github.com/Kordi-AI/Kordi/pull/1790
[#1791]: https://github.com/Kordi-AI/Kordi/pull/1791
[#1792]: https://github.com/Kordi-AI/Kordi/pull/1792
[#1803]: https://github.com/Kordi-AI/Kordi/pull/1803
[#1805]: https://github.com/Kordi-AI/Kordi/pull/1805
[#1813]: https://github.com/Kordi-AI/Kordi/pull/1813
[#1822]: https://github.com/Kordi-AI/Kordi/pull/1822
[#1827]: https://github.com/Kordi-AI/Kordi/pull/1827
[#1839]: https://github.com/Kordi-AI/Kordi/pull/1839
[#1861]: https://github.com/Kordi-AI/Kordi/pull/1861
[#1862]: https://github.com/Kordi-AI/Kordi/pull/1862
[#1863]: https://github.com/Kordi-AI/Kordi/pull/1863
[#1872]: https://github.com/Kordi-AI/Kordi/pull/1872
[#1879]: https://github.com/Kordi-AI/Kordi/pull/1879
[#1881]: https://github.com/Kordi-AI/Kordi/pull/1881
[#1882]: https://github.com/Kordi-AI/Kordi/pull/1882
[#1884]: https://github.com/Kordi-AI/Kordi/pull/1884
[#1891]: https://github.com/Kordi-AI/Kordi/pull/1891
[#1897]: https://github.com/Kordi-AI/Kordi/pull/1897
[#1900]: https://github.com/Kordi-AI/Kordi/pull/1900
[#1904]: https://github.com/Kordi-AI/Kordi/pull/1904
[#1914]: https://github.com/Kordi-AI/Kordi/pull/1914
[#1916]: https://github.com/Kordi-AI/Kordi/pull/1916
[#1930]: https://github.com/Kordi-AI/Kordi/pull/1930
[#1932]: https://github.com/Kordi-AI/Kordi/pull/1932
[#1936]: https://github.com/Kordi-AI/Kordi/pull/1936
[#1948]: https://github.com/Kordi-AI/Kordi/pull/1948
[#1960]: https://github.com/Kordi-AI/Kordi/pull/1960
[#1963]: https://github.com/Kordi-AI/Kordi/pull/1963
[#1964]: https://github.com/Kordi-AI/Kordi/pull/1964
[#1976]: https://github.com/Kordi-AI/Kordi/pull/1976
[#1983]: https://github.com/Kordi-AI/Kordi/pull/1983
[#1997]: https://github.com/Kordi-AI/Kordi/pull/1997
[#1999]: https://github.com/Kordi-AI/Kordi/pull/1999
[#2000]: https://github.com/Kordi-AI/Kordi/pull/2000
[#2005]: https://github.com/Kordi-AI/Kordi/pull/2005
[#2021]: https://github.com/Kordi-AI/Kordi/pull/2021
[#2048]: https://github.com/Kordi-AI/Kordi/pull/2048
[#2056]: https://github.com/Kordi-AI/Kordi/pull/2056
[#2063]: https://github.com/Kordi-AI/Kordi/pull/2063
[#2065]: https://github.com/Kordi-AI/Kordi/pull/2065
[#2067]: https://github.com/Kordi-AI/Kordi/pull/2067
[#2071]: https://github.com/Kordi-AI/Kordi/pull/2071
[#2077]: https://github.com/Kordi-AI/Kordi/pull/2077
[#2078]: https://github.com/Kordi-AI/Kordi/pull/2078
[#2086]: https://github.com/Kordi-AI/Kordi/pull/2086
[#2090]: https://github.com/Kordi-AI/Kordi/pull/2090
[#2092]: https://github.com/Kordi-AI/Kordi/pull/2092
[#2103]: https://github.com/Kordi-AI/Kordi/pull/2103
[#2105]: https://github.com/Kordi-AI/Kordi/pull/2105
[#2106]: https://github.com/Kordi-AI/Kordi/pull/2106
[#2108]: https://github.com/Kordi-AI/Kordi/pull/2108
[#2110]: https://github.com/Kordi-AI/Kordi/pull/2110
[#2112]: https://github.com/Kordi-AI/Kordi/pull/2112
[#2115]: https://github.com/Kordi-AI/Kordi/pull/2115
[#2118]: https://github.com/Kordi-AI/Kordi/pull/2118
[#2120]: https://github.com/Kordi-AI/Kordi/pull/2120
[#2122]: https://github.com/Kordi-AI/Kordi/pull/2122
[#2124]: https://github.com/Kordi-AI/Kordi/pull/2124
[#2126]: https://github.com/Kordi-AI/Kordi/pull/2126
[#2172]: https://github.com/Kordi-AI/Kordi/pull/2172
[#2133]: https://github.com/Kordi-AI/Kordi/pull/2133
[#2136]: https://github.com/Kordi-AI/Kordi/pull/2136
[#2138]: https://github.com/Kordi-AI/Kordi/pull/2138
[#2144]: https://github.com/Kordi-AI/Kordi/pull/2144
[#2145]: https://github.com/Kordi-AI/Kordi/pull/2145
[#2149]: https://github.com/Kordi-AI/Kordi/pull/2149
[#2150]: https://github.com/Kordi-AI/Kordi/pull/2150
[#2153]: https://github.com/Kordi-AI/Kordi/pull/2153
[#2151]: https://github.com/Kordi-AI/Kordi/pull/2151
[#2208]: https://github.com/Kordi-AI/Kordi/pull/2208
[#2215]: https://github.com/Kordi-AI/Kordi/pull/2215
[#2218]: https://github.com/Kordi-AI/Kordi/pull/2218
[#2219]: https://github.com/Kordi-AI/Kordi/pull/2219
[#2220]: https://github.com/Kordi-AI/Kordi/pull/2220
[#2221]: https://github.com/Kordi-AI/Kordi/pull/2221
[#2224]: https://github.com/Kordi-AI/Kordi/pull/2224
[#2225]: https://github.com/Kordi-AI/Kordi/pull/2225
[#2227]: https://github.com/Kordi-AI/Kordi/pull/2227
[#2228]: https://github.com/Kordi-AI/Kordi/pull/2228
[#2229]: https://github.com/Kordi-AI/Kordi/pull/2229
[#2233]: https://github.com/Kordi-AI/Kordi/pull/2233
[#2237]: https://github.com/Kordi-AI/Kordi/pull/2237
[#2241]: https://github.com/Kordi-AI/Kordi/pull/2241
[#2245]: https://github.com/Kordi-AI/Kordi/pull/2245
[#2255]: https://github.com/Kordi-AI/Kordi/pull/2255
[#2263]: https://github.com/Kordi-AI/Kordi/pull/2263
[#2279]: https://github.com/Kordi-AI/Kordi/pull/2279
[#2287]: https://github.com/Kordi-AI/Kordi/pull/2287
[#2296]: https://github.com/Kordi-AI/Kordi/pull/2296
[#2301]: https://github.com/Kordi-AI/Kordi/pull/2301
[#2302]: https://github.com/Kordi-AI/Kordi/pull/2302
[#2309]: https://github.com/Kordi-AI/Kordi/pull/2309
[#2313]: https://github.com/Kordi-AI/Kordi/pull/2313
[#2314]: https://github.com/Kordi-AI/Kordi/pull/2314
[#2316]: https://github.com/Kordi-AI/Kordi/pull/2316
[#2320]: https://github.com/Kordi-AI/Kordi/pull/2320
[#2342]: https://github.com/Kordi-AI/Kordi/pull/2342
[#2348]: https://github.com/Kordi-AI/Kordi/pull/2348
[#2350]: https://github.com/Kordi-AI/Kordi/pull/2350
[#2351]: https://github.com/Kordi-AI/Kordi/pull/2351
[#2352]: https://github.com/Kordi-AI/Kordi/pull/2352
[#2353]: https://github.com/Kordi-AI/Kordi/pull/2353
[#2354]: https://github.com/Kordi-AI/Kordi/pull/2354
[#2355]: https://github.com/Kordi-AI/Kordi/pull/2355
[#2361]: https://github.com/Kordi-AI/Kordi/pull/2361
[#2367]: https://github.com/Kordi-AI/Kordi/pull/2367
[#2368]: https://github.com/Kordi-AI/Kordi/pull/2368
[#2369]: https://github.com/Kordi-AI/Kordi/pull/2369
[#2370]: https://github.com/Kordi-AI/Kordi/pull/2370
[#2371]: https://github.com/Kordi-AI/Kordi/pull/2371
[#2374]: https://github.com/Kordi-AI/Kordi/pull/2374
[#2380]: https://github.com/Kordi-AI/Kordi/pull/2380
[#2386]: https://github.com/Kordi-AI/Kordi/pull/2386
[#2388]: https://github.com/Kordi-AI/Kordi/pull/2388
[#2390]: https://github.com/Kordi-AI/Kordi/pull/2390
[#2391]: https://github.com/Kordi-AI/Kordi/pull/2391
[#2394]: https://github.com/Kordi-AI/Kordi/pull/2394
[#2396]: https://github.com/Kordi-AI/Kordi/pull/2396
[#2398]: https://github.com/Kordi-AI/Kordi/pull/2398
[#2402]: https://github.com/Kordi-AI/Kordi/pull/2402
[#2406]: https://github.com/Kordi-AI/Kordi/pull/2406
[#2409]: https://github.com/Kordi-AI/Kordi/pull/2409
[#2399]: https://github.com/Kordi-AI/Kordi/pull/2399
[#2416]: https://github.com/Kordi-AI/Kordi/pull/2416
[#2418]: https://github.com/Kordi-AI/Kordi/pull/2418
[#2435]: https://github.com/Kordi-AI/Kordi/pull/2435
[#2437]: https://github.com/Kordi-AI/Kordi/pull/2437
[#2442]: https://github.com/Kordi-AI/Kordi/pull/2442
[#2443]: https://github.com/Kordi-AI/Kordi/pull/2443
[#2444]: https://github.com/Kordi-AI/Kordi/pull/2444
[#2445]: https://github.com/Kordi-AI/Kordi/pull/2445
[#2449]: https://github.com/Kordi-AI/Kordi/pull/2449
[#2452]: https://github.com/Kordi-AI/Kordi/pull/2452
[#2456]: https://github.com/Kordi-AI/Kordi/pull/2456
[#2457]: https://github.com/Kordi-AI/Kordi/pull/2457
[#2458]: https://github.com/Kordi-AI/Kordi/pull/2458
[#2459]: https://github.com/Kordi-AI/Kordi/pull/2459
[#2465]: https://github.com/Kordi-AI/Kordi/pull/2465
[#2466]: https://github.com/Kordi-AI/Kordi/pull/2466
[#2469]: https://github.com/Kordi-AI/Kordi/pull/2469
[#2470]: https://github.com/Kordi-AI/Kordi/pull/2470
[#2473]: https://github.com/Kordi-AI/Kordi/pull/2473
[#2479]: https://github.com/Kordi-AI/Kordi/pull/2479
[#2480]: https://github.com/Kordi-AI/Kordi/pull/2480
[#2485]: https://github.com/Kordi-AI/Kordi/pull/2485
[#2486]: https://github.com/Kordi-AI/Kordi/pull/2486
[#2487]: https://github.com/Kordi-AI/Kordi/pull/2487
[#2489]: https://github.com/Kordi-AI/Kordi/pull/2489
[#2490]: https://github.com/Kordi-AI/Kordi/pull/2490
[#2491]: https://github.com/Kordi-AI/Kordi/pull/2491
[#2493]: https://github.com/Kordi-AI/Kordi/pull/2493
[#2494]: https://github.com/Kordi-AI/Kordi/pull/2494
[#2495]: https://github.com/Kordi-AI/Kordi/pull/2495
[#2496]: https://github.com/Kordi-AI/Kordi/pull/2496
[#2498]: https://github.com/Kordi-AI/Kordi/pull/2498
[#2499]: https://github.com/Kordi-AI/Kordi/pull/2499
[#2501]: https://github.com/Kordi-AI/Kordi/pull/2501
[#2502]: https://github.com/Kordi-AI/Kordi/pull/2502
[#2505]: https://github.com/Kordi-AI/Kordi/pull/2505
[#2517]: https://github.com/Kordi-AI/Kordi/pull/2517
[#2522]: https://github.com/Kordi-AI/Kordi/pull/2522
[#2524]: https://github.com/Kordi-AI/Kordi/pull/2524
[#2526]: https://github.com/Kordi-AI/Kordi/pull/2526
[#2529]: https://github.com/Kordi-AI/Kordi/pull/2529
[#2532]: https://github.com/Kordi-AI/Kordi/pull/2532
[#2534]: https://github.com/Kordi-AI/Kordi/pull/2534
[#2535]: https://github.com/Kordi-AI/Kordi/pull/2535
[#2538]: https://github.com/Kordi-AI/Kordi/pull/2538
[#2539]: https://github.com/Kordi-AI/Kordi/pull/2539
[#2540]: https://github.com/Kordi-AI/Kordi/pull/2540
[#2543]: https://github.com/Kordi-AI/Kordi/pull/2543
[#2546]: https://github.com/Kordi-AI/Kordi/pull/2546
[#2547]: https://github.com/Kordi-AI/Kordi/pull/2547
[#2549]: https://github.com/Kordi-AI/Kordi/pull/2549
[#2550]: https://github.com/Kordi-AI/Kordi/pull/2550
[#2553]: https://github.com/Kordi-AI/Kordi/pull/2553
[#2554]: https://github.com/Kordi-AI/Kordi/pull/2554
[#2556]: https://github.com/Kordi-AI/Kordi/pull/2556
[#2558]: https://github.com/Kordi-AI/Kordi/pull/2558
[#2561]: https://github.com/Kordi-AI/Kordi/pull/2561
[#2563]: https://github.com/Kordi-AI/Kordi/pull/2563
[#2564]: https://github.com/Kordi-AI/Kordi/pull/2564
[#2567]: https://github.com/Kordi-AI/Kordi/pull/2567
[#2570]: https://github.com/Kordi-AI/Kordi/pull/2570
[#2572]: https://github.com/Kordi-AI/Kordi/pull/2572
[#2574]: https://github.com/Kordi-AI/Kordi/pull/2574
[#2575]: https://github.com/Kordi-AI/Kordi/pull/2575
[#2580]: https://github.com/Kordi-AI/Kordi/pull/2580
[#2582]: https://github.com/Kordi-AI/Kordi/pull/2582
[#2591]: https://github.com/Kordi-AI/Kordi/pull/2591
[#2610]: https://github.com/Kordi-AI/Kordi/pull/2610
[#2613]: https://github.com/Kordi-AI/Kordi/pull/2613
[#2615]: https://github.com/Kordi-AI/Kordi/pull/2615
[#2617]: https://github.com/Kordi-AI/Kordi/pull/2617
[#2621]: https://github.com/Kordi-AI/Kordi/pull/2621
[#2622]: https://github.com/Kordi-AI/Kordi/pull/2622
[#2623]: https://github.com/Kordi-AI/Kordi/pull/2623
[#2624]: https://github.com/Kordi-AI/Kordi/pull/2624
[#2626]: https://github.com/Kordi-AI/Kordi/pull/2626
[#2628]: https://github.com/Kordi-AI/Kordi/pull/2628
[#2632]: https://github.com/Kordi-AI/Kordi/pull/2632
[#2634]: https://github.com/Kordi-AI/Kordi/pull/2634
[#2635]: https://github.com/Kordi-AI/Kordi/pull/2635
[#2637]: https://github.com/Kordi-AI/Kordi/pull/2637
[#2641]: https://github.com/Kordi-AI/Kordi/pull/2641
[#2642]: https://github.com/Kordi-AI/Kordi/pull/2642
[#2643]: https://github.com/Kordi-AI/Kordi/pull/2643
[#2645]: https://github.com/Kordi-AI/Kordi/pull/2645
[#2646]: https://github.com/Kordi-AI/Kordi/pull/2646
[#2651]: https://github.com/Kordi-AI/Kordi/pull/2651
[#2652]: https://github.com/Kordi-AI/Kordi/pull/2652
[#2653]: https://github.com/Kordi-AI/Kordi/pull/2653
[#2654]: https://github.com/Kordi-AI/Kordi/pull/2654
[#2655]: https://github.com/Kordi-AI/Kordi/pull/2655
[#2658]: https://github.com/Kordi-AI/Kordi/pull/2658
[#2662]: https://github.com/Kordi-AI/Kordi/pull/2662
[#2666]: https://github.com/Kordi-AI/Kordi/pull/2666
[#2669]: https://github.com/Kordi-AI/Kordi/pull/2669
[#2670]: https://github.com/Kordi-AI/Kordi/pull/2670
[#2673]: https://github.com/Kordi-AI/Kordi/pull/2673
[#2674]: https://github.com/Kordi-AI/Kordi/pull/2674
[#2680]: https://github.com/Kordi-AI/Kordi/pull/2680
[#2682]: https://github.com/Kordi-AI/Kordi/pull/2682
[#2684]: https://github.com/Kordi-AI/Kordi/pull/2684
[#2686]: https://github.com/Kordi-AI/Kordi/pull/2686
[#2693]: https://github.com/Kordi-AI/Kordi/pull/2693
[#2694]: https://github.com/Kordi-AI/Kordi/pull/2694
[#2695]: https://github.com/Kordi-AI/Kordi/pull/2695
[#2696]: https://github.com/Kordi-AI/Kordi/pull/2696
[#2697]: https://github.com/Kordi-AI/Kordi/pull/2697
[#2698]: https://github.com/Kordi-AI/Kordi/pull/2698
[#2702]: https://github.com/Kordi-AI/Kordi/pull/2702
[#2704]: https://github.com/Kordi-AI/Kordi/pull/2704
[#2705]: https://github.com/Kordi-AI/Kordi/pull/2705
[#2712]: https://github.com/Kordi-AI/Kordi/pull/2712
[#2713]: https://github.com/Kordi-AI/Kordi/pull/2713
[#2714]: https://github.com/Kordi-AI/Kordi/pull/2714
[#2715]: https://github.com/Kordi-AI/Kordi/pull/2715
[#2720]: https://github.com/Kordi-AI/Kordi/pull/2720
[#2722]: https://github.com/Kordi-AI/Kordi/pull/2722
