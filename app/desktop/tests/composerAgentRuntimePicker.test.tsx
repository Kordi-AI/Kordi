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

// Each step loads through an async import, which takes longer under load, so
// a step waits for what it expects rather than for a fixed number of ticks.
async function waitFor(check: () => boolean, what: string) {
  for (let waited = 0; waited < 5_000 && !check(); waited += 10) {
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 10)); });
  }
  assert.ok(check(), `timed out waiting for ${what}`);
}

function lookupButton(name: string) {
  return Array.from(document.querySelectorAll('button'))
    .find((candidate) => candidate.textContent?.trim().startsWith(name));
}

async function buttonNamed(name: string) {
  await waitFor(() => Boolean(lookupButton(name)), `button ${name}`);
  return lookupButton(name)!;
}

function pillLabel() {
  return document.querySelector('[data-composer-agent-runtime] button')?.getAttribute('aria-label');
}

test('reported limits read as what is left, in one short line', () => {
  const now = Date.UTC(2026, 11, 14, 18, 0);
  assert.equal(agentRuntimeLimitsText({ ...claude, limitsObservedAtMs: now - 5 * 60_000 }, now), '5-hour 88% left · Weekly 59% left');
  assert.equal(agentRuntimeLimitsText({ ...claude, limits: [] }, now), null);
  assert.equal(agentRuntimeLimitsText(runtimes[0], now), null);

  const resetsAt = Math.floor(Date.UTC(2026, 11, 17, 15, 0) / 1000);
  const used = (usedPercent: number, reset: number | null = null) => ({
    ...claude, limitsObservedAtMs: now, limits: [{ label: 'Weekly', usedPercent, resetsAt: reset }],
  });
  assert.match(agentRuntimeLimitsText(used(100, resetsAt), now) ?? '', /^Weekly limit reached · resets \S+ \d{1,2}:00/);
  assert.equal(agentRuntimeLimitsText(used(100), now), 'Weekly limit reached');
  assert.equal(agentRuntimeLimitsText(used(99.6), now), 'Weekly <1% left');

  // A reading older than an hour says when it was taken.
  const stale = agentRuntimeLimitsText({ ...used(83), limitsObservedAtMs: now - 3 * 60 * 60_000 }, now) ?? '';
  assert.match(stale, /^Weekly 17% left · as of (?:\S+ )?\d{1,2}:00/);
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
    await waitFor(() => pillLabel() === 'Agent runtime, Claude Code', 'the chat runtime');
    assert.doesNotMatch(document.body.textContent ?? '', /Kordi model controls/);

    const pill = await buttonNamed('Claude Code');
    await act(async () => { pill.click(); });
    await waitFor(() => Boolean(lookupButton('Sonnet')), 'the model list');
    assert.ok(calls.some((call) => call.command === 'desktop_agent_runtime_models' && call.args?.runtime === 'claude'));
    assert.match(document.body.textContent ?? '', /Claude Code model/);
    assert.match(document.body.textContent ?? '', /Ready · 2\.1\.332 · 5-hour 88% left · Weekly 59% left/);

    const sonnet = await buttonNamed('Sonnet');
    await act(async () => { sonnet.click(); });
    await waitFor(() => pillLabel() === 'Agent runtime, Claude Code · Sonnet', 'the chosen model');
    const saved = calls.findLast((call) => call.command === 'desktop_set_chat_agent_runtime');
    assert.deepEqual(saved?.args, { sessionId: 'session:a', runtime: 'claude', model: 'sonnet' });

    // A runtime that cannot list its models offers no model section.
    const reopened = await buttonNamed('Claude Code');
    await act(async () => { reopened.click(); });
    const gemini = await buttonNamed('Gemini CLI');
    await act(async () => { gemini.click(); });
    await waitFor(() => pillLabel() === 'Agent runtime, Gemini CLI', 'the switch to Gemini CLI');
    assert.deepEqual(calls.findLast((call) => call.command === 'desktop_set_chat_agent_runtime')?.args,
      { sessionId: 'session:a', runtime: 'gemini', model: null });
    const geminiPill = await buttonNamed('Gemini CLI');
    await act(async () => { geminiPill.click(); });
    await waitFor(() => Boolean(document.querySelector('[role="dialog"]')), 'the menu');
    await settle();
    assert.doesNotMatch(document.body.textContent ?? '', /Gemini CLI model/);
  } finally {
    await act(async () => { root.unmount(); });
    restore();
  }
});

test('with no agent ready, the composer shows how to install one instead of a runtime', async () => {
  const installOptions = [
    { runtime: 'claude', label: 'Claude Code', command: 'curl -fsSL https://claude.ai/install.sh | bash', url: 'https://code.claude.com/docs/en/setup', signIn: 'claude' },
    { runtime: 'codex', label: 'Codex', command: 'npm install -g @openai/codex', url: 'https://github.com/openai/codex', signIn: 'codex' },
  ];
  const missing = [
    { id: 'claude', label: 'Claude Code', installed: false, path: null, version: null, signedIn: null },
    { id: 'codex', label: 'Codex', installed: false, path: null, version: null, signedIn: null },
  ];
  const restore = installDom(async (command) => {
    if (command === 'desktop_chat_agent_runtime') {
      return { chatChoice: null, chatModel: null, effective: 'none', notice: 'No agent CLI is ready on this Mac.', runtimes: missing, builtInAvailable: false, installOptions };
    }
    throw new Error(`unexpected ${command}`);
  });
  const root = createRoot(document.getElementById('root')!);
  try {
    await act(async () => {
      root.render(createElement(ComposerAgentRuntimePicker, { sessionId: 'session:b', running: false },
        createElement('span', null, 'Kordi model controls')));
    });
    await waitFor(() => pillLabel() === 'Agent runtime, No agent', 'the no-agent state');
    assert.doesNotMatch(document.body.textContent ?? '', /Kordi model controls/);

    const pill = document.querySelector<HTMLButtonElement>('[data-composer-agent-runtime] button')!;
    await act(async () => { pill.click(); });
    await waitFor(() => Boolean(document.querySelector('[data-agent-runtime-install]')), 'the install steps');
    const steps = document.querySelector('[data-agent-runtime-install]');
    assert.ok(steps, 'install steps are shown');
    assert.match(steps.textContent ?? '', /curl -fsSL https:\/\/claude\.ai\/install\.sh \| bash/);
    assert.match(steps.textContent ?? '', /npm install -g @openai\/codex/);
    assert.match(document.body.textContent ?? '', /No agent is ready on this Mac\. Install one:/);
    assert.ok(Array.from(steps.querySelectorAll('a')).some((link) => link.getAttribute('href') === 'https://code.claude.com/docs/en/setup'));
  } finally {
    await act(async () => { root.unmount(); });
    restore();
  }
});
