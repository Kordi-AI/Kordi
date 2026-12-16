import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test, { type TestContext } from 'node:test';
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';

import { uploadNativeCloudAttachment } from '../src/features/cloud/cloudAttachmentUpload';
import { __setSessionBackendForTests } from '../src/features/cloud/session';
import { AttachmentVideoCard } from '../src/kordi-app/components/transcriptVideoAttachment';
import type { MessageAttachment } from '../src/kordi-app/types';
import { flushReactUpdates, installDom } from './helpers/transcriptAttachmentDom';

const movie = {
  kind: 'file', name: 'clip.mp4', attachmentId: 'clip', mimeType: 'video/mp4',
  previewUrl: 'data:image/jpeg;base64,cG9zdGVy', widthPixels: 3840, heightPixels: 2160,
} as const;

async function setup(t: TestContext, attachment: MessageAttachment = movie, deliveryStatus?: string) {
  await Promise.all([import('@tauri-apps/api/core'), import('@tauri-apps/api/event')]);
  const installed = installDom();
  const { window } = installed.dom;
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  const requests: string[] = [];
  const reply = { playbackPath: '/stream', expiresAt: '2099-01-01T00:00:00Z', status: 200 };
  const originalFetch = globalThis.fetch;
  t.after(async () => {
    await act(async () => root.unmount());
    globalThis.fetch = originalFetch;
    __setSessionBackendForTests(null);
    installed.restore();
  });
  window.HTMLMediaElement.prototype.pause = () => {};
  window.HTMLMediaElement.prototype.load = () => {};
  __setSessionBackendForTests({
    async load() { return { token: 'fixture', accountId: 'test', expiresAt: '2099-01-01T00:00:00Z' }; },
    async save() {},
    async clear() {},
  });
  globalThis.fetch = async (url) => {
    const path = new URL(String(url)).pathname;
    requests.push(path.split('/').at(-1)!);
    return path.endsWith('/playback')
      ? Response.json(reply, { status: reply.status })
      : new Response(null, { status: 404 });
  };
  const button = () => host.querySelector<HTMLButtonElement>('.app-video-poster-button')!;
  const video = () => host.querySelector('video')!;
  async function fire(target: Element, type: string, x = 0, detail = 1) {
    await act(async () => {
      target.dispatchEvent(new window.MouseEvent(type, { bubbles: true, clientX: x, detail }));
    });
  }
  const click = (x = 232) => fire(button(), 'click', x);
  await act(async () => root.render(createElement(AttachmentVideoCard, { attachment, deliveryStatus })));
  await flushReactUpdates();
  return { host, button, video, fire, click, reply, requests };
}

test('the whole poster is one native button with theme-independent controls and drag suppression', async t => {
  const { host, button, video, fire, requests } = await setup(t);
  const style = document.createElement('style');
  style.textContent = ['transcript-video', 'theme-shell-controls'].map(name =>
    readFileSync(new URL(`../src/styles/${name}.css`, import.meta.url), 'utf8')).join('\n');
  document.head.append(style);
  assert.equal(host.querySelectorAll('button').length, 1);
  assert.equal(button().type, 'button');
  assert.equal(button().ariaLabel, 'Play clip.mp4');
  assert.equal(button().tabIndex, 0);
  for (const theme of ['theme-light', 'theme-dark']) {
    host.className = `kordi-app ${theme}`;
    const control = window.getComputedStyle(button());
    assert.equal(control.position, 'absolute');
    assert.equal(control.inset, '0px');
    const disk = window.getComputedStyle(button().querySelector('.app-video-disk')!);
    assert.equal(disk.color, 'rgb(255, 255, 255)');
    assert.equal(disk.width, '56px');
    assert.equal(disk.backgroundColor, 'rgba(0, 0, 0, 0.6)');
  }
  await fire(button(), 'pointerdown', 12);
  await fire(button(), 'pointermove', 50);
  await fire(button(), 'pointerup', 50);
  await fire(button(), 'click', 50);
  assert.equal(requests.length, 0);
  // Keyboard-generated clicks have zero detail, including right after a drag.
  button().focus();
  assert.equal(document.activeElement, button());
  await fire(button(), 'click', 0, 0);
  assert.ok(video().controls);
  assert.equal(button(), null);
});

test('a center click plays inline, preserves seeks and reuses a valid grant only until expiry', async t => {
  const { click, video, fire, reply, requests } = await setup(t);
  const now = Date.now();
  t.mock.method(Date, 'now', () => now);
  reply.expiresAt = new Date(now + 60000).toISOString();
  await click();
  const first = video();
  assert.equal(new URL(first.src).pathname, '/stream');
  first.currentTime = 12;
  await fire(first, 'seeked');
  assert.equal(video().currentTime, 12);
  await fire(first, 'ended');
  await click(8);
  await fire(video(), 'loadedmetadata');
  assert.equal(video().currentTime, 0);
  assert.deepEqual(requests, ['playback']);
  await fire(video(), 'ended');
  t.mock.method(Date, 'now', () => now + 60001);
  reply.playbackPath = '/renewed';
  await click(450);
  assert.match(video().src, /\/renewed$/);
  assert.deepEqual(requests, ['playback', 'playback']);
});

test('a failed local source stays excluded across remote failure and identical signed URL retry', async t => {
  const local = { ...movie, playbackUrl: 'blob:local-clip' };
  const { click, video, button, host, fire, requests } = await setup(t, local);
  await click(10);
  assert.equal(video().src, local.playbackUrl);
  await fire(video(), 'error');
  const remote = video().src;
  assert.match(remote, /\/stream$/);
  await fire(video(), 'error');
  assert.equal(video(), null);
  assert.equal(host.querySelector('[role=alert]')?.textContent, 'Could not play this video.');
  assert.match(button().textContent!, /Retry/);
  assert.equal(host.querySelector('.app-video-error button')?.textContent, 'Download');
  assert.deepEqual(requests, ['playback']);
  await click(460);
  assert.equal(video().src, remote);
  assert.deepEqual(requests, ['playback', 'playback']);
  assert.equal(host.querySelector('[role=alert]'), null);
});

test('missing poster and dimensions allow playback without a full-file preview fetch', async t => {
  const { host, click, requests, video, fire } = await setup(t, {
    ...movie, attachmentId: 'legacy', previewUrl: null, widthPixels: null, heightPixels: null,
  });
  assert.deepEqual(requests, ['preview-content']);
  await click(5);
  assert.ok(video());
  Object.defineProperties(video(), { videoWidth: { value: 1920 }, videoHeight: { value: 1080 } });
  await fire(video(), 'loadedmetadata');
  assert.equal(host.querySelector('[data-attachment-video-sizing]'), null);
  assert.deepEqual(requests, ['preview-content', 'playback']);
});

test('grant failure offers a working download and retries only on request', async t => {
  const { host, click, reply, requests, fire } = await setup(t);
  reply.status = 503;
  await click();
  assert.deepEqual(requests, ['playback']);
  const calls: string[] = [];
  Object.assign(window, { __TAURI_INTERNALS__: {
    async invoke(command: string) { calls.push(command); return 'clip.mp4'; },
  } });
  await fire(host.querySelector('.app-video-error button')!, 'click');
  await flushReactUpdates();
  assert.deepEqual(calls, ['desktop_chat_download_cloud_attachment', 'desktop_save_attachment_as']);
  assert.deepEqual(requests, ['playback']);
});

test('pending uploads retain the cancel action without a competing play button', async t => {
  const path = 'pending-clip.mp4';
  const { host, button, fire } = await setup(t, { ...movie, localPath: path }, 'sending');
  assert.equal(button(), null);
  const calls: string[] = [];
  const upload = Promise.withResolvers<void>();
  const started = Promise.withResolvers<void>();
  Object.assign(window, {
    __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener() {} },
    __TAURI_INTERNALS__: {
      transformCallback: () => 1,
      convertFileSrc: () => 'asset://localhost/clip.mp4',
      async invoke(command: string) {
        calls.push(command);
        if (command === 'desktop_cloud_attachment_upload') { started.resolve(); return upload.promise; }
        if (command === 'desktop_cloud_attachment_cancel') upload.reject(new Error('Cancelled'));
        return 1;
      },
    },
  });
  let done: Promise<void>;
  await act(async () => {
    done = assert.rejects(uploadNativeCloudAttachment({ path }), /Cancelled/);
    await started.promise;
  });
  await flushReactUpdates();
  assert.equal(button(), null);
  await fire(host.querySelector('button[aria-label="Cancel video upload"]')!, 'click');
  await done!;
  assert.ok(calls.includes('desktop_cloud_attachment_cancel'));
});
