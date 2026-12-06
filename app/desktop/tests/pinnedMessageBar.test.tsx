import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Message } from '../src/kordi-app/types';
import { PinnedMessageBar } from '../src/pages/chatsPage.pins';

test('pinned banner keeps its heading and opens the list from one list icon', () => {
  const message: Message = { id: 'msg:pinned', role: 'person', sender: 'Alice', senderType: 'human', text: 'Release notes are ready', time: '10:42' };
  const markup = renderToStaticMarkup(createElement(PinnedMessageBar, {
    items: [{ message, scope: 'shared' }],
    onOpenMessage: () => undefined,
    onRequestUnpin: () => undefined,
  }));
  assert.match(markup, /class="app-pin-stack-heading">Pinned message</);
  const listButton = markup.match(/<button[^>]*class="app-pin-stack-list-button"[^>]*>(.*?)<\/button>/)?.[1] ?? '';
  assert.equal(listButton.match(/<svg/g)?.length, 1);
  assert.match(listButton, /class="lucide lucide-list"/);
  assert.doesNotMatch(listButton, /class="lucide lucide-pin"/);
});
