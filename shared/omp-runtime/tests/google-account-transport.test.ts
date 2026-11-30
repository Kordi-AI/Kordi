import { expect, test } from 'bun:test';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { runTurn } from '../src/runtime';

test.each([
  ['google-gemini-cli', 'gemini-2.5-flash'],
  ['google-antigravity', 'gemini-3.1-pro'],
])('a saved %s account follows its original transport policy', async (provider, id) => {
  const cwd = await mkdtemp(join(tmpdir(), 'kordi-google-account-'));
  const calls: Array<{ path: string; bearer: string | null; project: string; model: string }> = [];
  const server = Bun.serve({ hostname: '127.0.0.1', port: 0, async fetch(request) {
    const body = await request.json();
    calls.push({ path: new URL(request.url).pathname, bearer: request.headers.get('authorization'), project: body.project, model: body.model });
    const chunk = { response: { candidates: [{ content: { role: 'model', parts: [{ text: 'Google reply.' }] }, finishReason: 'STOP' }] } };
    return new Response(`data: ${JSON.stringify(chunk)}\n\n`, { headers: { 'content-type': 'text/event-stream' } });
  } });
  try {
    const turn = runTurn({
      schemaVersion: 1, type: 'run', requestId: 'r', runId: 'r', attemptId: 'a', sessionId: 's', cwd,
      model: { provider, id, baseUrl: server.url.origin },
      auth: { kind: 'oauth', credential: JSON.stringify({ token: 'synthetic-google-token', projectId: 'synthetic-project' }) },
      systemPrompt: 'Synthetic transport test.', messages: [], prompt: { text: 'Hello.' }, tools: [],
      limits: { timeoutMs: 10000, maxOutputBytes: 1048576 },
    }, { event() {}, tool: async () => { throw new Error('Unexpected tool'); } }, new AbortController().signal);
    if (provider === 'google-antigravity') {
      await expect(turn).rejects.toMatchObject({ code: 'provider_error', providerReason: expect.stringContaining('suspended accounts') });
      expect(calls).toHaveLength(0);
      return;
    }
    expect((await turn).text).toBe('Google reply.');
    expect(calls).toEqual([{ path: '/v1internal:streamGenerateContent', bearer: 'Bearer synthetic-google-token', project: 'synthetic-project', model: 'gemini-2.5-flash-thinking' }]);
  } finally {
    server.stop(true);
    await rm(cwd, { recursive: true, force: true });
  }
}, 15000);
