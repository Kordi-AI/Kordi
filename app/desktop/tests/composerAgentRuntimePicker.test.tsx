import assert from 'node:assert/strict';
import { test } from 'node:test';

import { JSDOM } from 'jsdom';
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';

import { ComposerAgentRuntimePicker } from '../src/kordi-app/components/ComposerAgentRuntimePicker';
import { agentRuntimeLimitsText } from '../src/kordi-app/components/agentRuntimeStatus';

const claude = {
  id: 'claude', label: 'Claude Code', installed: true, path: '/usr/local/bin/claude', version: '2.1.332', signedIn: true,
  limits: [{ label: '5-hour', usedPercent: 12.4, resetsAt: null }, { label: 'Weekly', usedPercent: 41, resetsAt: null }],
};
const runtimes = [
  { id: 'kordi', label: 'Kordi', installed: true, path: null, version: null, signedIn: null },
  claude,
  { id: 'gemini', label: 'Gemini CLI', installed: true, path: '/usr/local/bin/gemini', version: '0.72.1', signedIn: true },
];

function installDom(invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown>) {
  const dom = new JSDOM('<!doctype html><html><body><div id="root"></div></body></html>', { pretendToBeVisual: true });
  Object.assign(dom.window, { __TAURI_INTERNALS__: { invoke, transformCallback: () => 0 } });
  const globals: Record<string, unknown> = {
    window: dom.window, document: dom.window.document, navigator: dom.window.navigator,
    HTMLElement: dom.window.HTMLElement, Element: dom.window.Element, Node: dom.window.Node,
    PointerEvent: dom.window.MouseEvent, KeyboardEvent: dom.window.KeyboardEvent, IS_REACT_ACT_ENVIRONMENT: true,
  };
  const previous = new Map(Object.keys(globals).map((key) => [key, Object.getOwnPropertyDescriptor(globalThis, key)]));
  for (const [key, value] of Object.entries(globals)) Object.defineProperty(globalThis, key, { value, configurable: true, writable: true });
  return () => {
    for (const [key, descriptor] of previous) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor);
      else Reflect.deleteProperty(globalThis, key);
    }
    dom.window.close();
  };
}

async function settle() {
  for (let round = 0; round < 5; round += 1) {
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 0)); });
  }
}

function buttonNamed(name: string) {
  const button = Array.from(document.querySelectorAll('button'))
    .find((candidate) => candidate.textContent?.trim().startsWith(name));
  assert.ok(button, `missing button ${name}`);
  return button;
}

test('reported limits read as one short line', () => {
  assert.equal(agentRuntimeLimitsText(claude), '5-hour 12% · Weekly 41%');
  assert.equal(agentRuntimeLimitsText({ ...claude, limits: [] }), null);
  assert.equal(agentRuntimeLimitsText(runtimes[0]), null);
});

test('the composer offers the runtime’s own models and saves the chosen one with the chat', async () => {
  let chat = { chatChoice: null as string | null, chatModel: null as string | null };
  const calls: { command: string; args?: Record<string, unknown> }[] = [];
  const restore = installDom(async (command, args) => {
    calls.push({ command, args });
    if (command === 'desktop_set_chat_agent_runtime') {
      chat = { chatChoice: (args?.runtime as string | null) ?? null, chatModel: (args?.model as string | null) ?? null };
    }
    if (command === 'desktop_chat_agent_runtime' || command === 'desktop_set_chat_agent_runtime') {
      return { ...chat, effective: chat.chatChoice ?? 'claude', notice: null, runtimes };
    }
    if (command === 'desktop_agent_runtime_models') {
      return args?.runtime === 'claude'
        ? [{ id: 'opus', label: 'Opus', description: null }, { id: 'sonnet', label: 'Sonnet', description: null }]
        : [];
    }
    throw new Error(`unexpected ${command}`);
  });
  const root = createRoot(document.getElementById('root')!);
  try {
    await act(async () => {
      root.render(createElement(ComposerAgentRuntimePicker, { sessionId: 'session:a', running: false },
        createElement('span', null, 'Kordi model controls')));
    });
    await settle();
    assert.doesNotMatch(document.body.textContent ?? '', /Kordi model controls/);

    await act(async () => { buttonNamed('Claude Code').click(); });
    await settle();
    assert.ok(calls.some((call) => call.command === 'desktop_agent_runtime_models' && call.args?.runtime === 'claude'));
    assert.match(document.body.textContent ?? '', /Claude Code model/);
    assert.match(document.body.textContent ?? '', /Ready · 2\.1\.332 · 5-hour 12% · Weekly 41%/);

    await act(async () => { buttonNamed('Sonnet').click(); });
    await settle();
    const saved = calls.findLast((call) => call.command === 'desktop_set_chat_agent_runtime');
    assert.deepEqual(saved?.args, { sessionId: 'session:a', runtime: 'claude', model: 'sonnet' });
    const pill = document.querySelector('[data-composer-agent-runtime] button');
    assert.equal(pill?.getAttribute('aria-label'), 'Agent runtime, Claude Code · Sonnet');

    // A runtime that cannot list its models offers no model section.
    await act(async () => { buttonNamed('Claude Code').click(); });
    await settle();
    await act(async () => { buttonNamed('Gemini CLI').click(); });
    await settle();
    assert.deepEqual(calls.findLast((call) => call.command === 'desktop_set_chat_agent_runtime')?.args,
      { sessionId: 'session:a', runtime: 'gemini', model: null });
    await act(async () => { buttonNamed('Gemini CLI').click(); });
    await settle();
    assert.doesNotMatch(document.body.textContent ?? '', /Gemini CLI model/);
  } finally {
    await act(async () => { root.unmount(); });
    restore();
  }
});
