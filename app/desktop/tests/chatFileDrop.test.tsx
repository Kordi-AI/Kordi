import assert from 'node:assert/strict';
import { test } from 'node:test';
import React, { act, useState } from 'react';
import type { DragDropEvent, Window as TauriWindow } from '@tauri-apps/api/window';
import { dropPoint, installChatFileDrops } from '../src/features/chat/chatFileDrop';
import { composerAttachmentItemFromStoredPath } from '../src/features/chat/composerAttachments';
import { ComposerDropSurface } from '../src/pages/chatsPage.composerDropSurface';
import { useComposerAttachmentStaging } from '../src/features/chat/useComposerAttachmentStaging';
import type { AttachmentItem } from '../src/features/chat/composerController.types';
import { useAttachedVideoReviews } from '../src/pages/chatsPage.videoAttachmentReviews';
import { withJsdomRoot } from './helpers/mountWithJsdom';

function transfer(files: File[], strings: Record<string, string> = {}, items: unknown[] = []) {
  return {
    files, items, types: [...(files.length ? ['Files'] : []), ...Object.keys(strings)],
    getData: (type: string) => strings[type] ?? '', dropEffect: 'none',
  };
}

function drag(element: Element, type: string, data: ReturnType<typeof transfer>, relatedTarget?: Element) {
  const event = new window.Event(type, { bubbles: true, cancelable: true });
  Object.assign(event, { dataTransfer: data, relatedTarget });
  act(() => { element.dispatchEvent(event); });
  return event.defaultPrevented;
}

const file = new File(['hello'], 'brief.txt', { type: 'text/plain', lastModified: 1 });

function panes(saved: string[], disabled = false, session = 'main') {
  function composer(id: string) {
    return <ComposerDropSurface sessionId={id} disabled={disabled}
      saveDesktopAttachments={async files => saved.push(id + ':' + files.map(f => f.name).join(','))}
      saveDesktopAttachmentPaths={async paths => saved.push(id + ':' + paths.join(','))}>
      <textarea defaultValue="Keep my draft" />
    </ComposerDropSurface>;
  }
  return <div>
    <header>Header</header><nav>Sidebar</nav><section data-chat-destination-page="info" />
    <section id="main" data-chat-destination-page="messages">
      <article><b>One</b><i>Two</i></article>{composer(session)}
    </section>
    <section id="side" data-chat-destination-page="messages">{composer('side')}</section>
    <aside className="app-thread-panel">{composer('thread')}</aside>
  </div>;
}

test('file drag covers transcript and composer, tolerates child transitions and clears on exit, blur, cancel and switch', async () => {
  await withJsdomRoot(async mount => {
    const saved: string[] = [];
    const host = await mount(panes(saved));
    const stop = installChatFileDrops();
    const data = transfer([file, new File(['{}'], 'notes.json')]);
    const first = host.querySelector('b')!;
    const second = host.querySelector('i')!;
    const overlay = () => host.querySelector('[role=status]');
    assert.equal(drag(first, 'dragenter', data), true);
    assert.match(overlay()!.textContent!, /Drop files to attachReview before sending/);
    assert.equal(drag(second, 'dragover', data), true);
    assert.equal(data.dropEffect, 'copy');
    drag(first, 'dragleave', data);
    assert.ok(overlay());
    drag(first, 'dragleave', data, second);
    assert.ok(overlay());
    drag(second, 'dragleave', data);
    assert.equal(overlay(), null);
    for (const event of [new window.Event('blur'), new window.KeyboardEvent('keydown', { key: 'Escape' }), new window.Event('dragend')]) {
      drag(first, 'dragenter', data);
      act(() => { (event.type === 'blur' ? window : document).dispatchEvent(event); });
      assert.equal(overlay(), null);
    }
    drag(first, 'dragenter', data);
    await mount(panes(saved, false, 'new'));
    assert.equal(overlay(), null);
    drag(first, 'dragover', data);
    assert.equal(drag(second, 'drop', data), true);
    assert.equal(overlay(), null);
    assert.deepEqual(saved, ['new:brief.txt,notes.json']);
    assert.equal(host.querySelector('textarea')!.value, 'Keep my draft');
    drag(first, 'dragenter', data);
    await mount(<div />);
    assert.equal(overlay(), null);
    stop();
  });
});

test('only writable panes accept files and inline images, never internal movement, selected text, URLs or IME events', async () => {
  await withJsdomRoot(async mount => {
    const saved: string[] = [];
    const host = await mount(panes(saved));
    const stop = installChatFileDrops();
    const files = transfer([file]);
    const main = host.querySelector('#main textarea')!;
    for (const el of host.querySelectorAll('header, nav, [data-chat-destination-page=info]')) {
      assert.equal(drag(el, 'drop', files), false);
    }
    for (const strings of [{ 'text/plain': 'selected' }, { 'text/uri-list': 'https://example.test/image.png' }]) {
      for (const phase of ['dragenter', 'dragover', 'dragleave', 'drop']) {
        assert.equal(drag(main, phase, transfer([], strings)), false);
      }
    }
    for (const phase of ['compositionstart', 'compositionend']) {
      assert.equal(main.dispatchEvent(new window.CompositionEvent(phase, { bubbles: true, cancelable: true })), true);
    }
    drag(main, 'dragstart', files);
    assert.equal(drag(main, 'drop', files), false);
    drag(main, 'dragend', files);
    const modal = document.createElement('div');
    modal.setAttribute('aria-modal', 'true');
    document.body.append(modal);
    assert.equal(drag(main, 'drop', files), false);
    modal.remove();
    const side = host.querySelector('#side')!;
    side.setAttribute('inert', '');
    assert.equal(drag(side, 'drop', files), false);
    side.removeAttribute('inert');
    assert.equal(drag(side, 'drop', files), true);
    const thread = host.querySelector('aside textarea')!;
    assert.equal(drag(thread, 'drop', transfer([], { 'text/uri-list': 'data:image/png;base64,aGk=' })), true);
    assert.equal(drag(main, 'drop', transfer([], { 'text/html': '<img src="data:image/webp;base64,aGk=">' })), true);
    drag(main, 'drop', transfer([], { 'text/plain': 'data:image/png;base64,!!' }));
    assert.match(host.textContent!, /Unable to attach image/);
    drag(main, 'drop', transfer([file], {}, [{ kind: 'file', webkitGetAsEntry: () => ({ isDirectory: true }) }]));
    assert.match(host.textContent!, /individual files/);
    await mount(panes(saved, false, 'empty:chat-selection'));
    assert.equal(drag(main, 'dragover', files), false);
    assert.equal(drag(main, 'drop', files), false);
    await mount(panes(saved, true));
    assert.equal(drag(main, 'drop', files), false);
    assert.deepEqual(saved, ['side:brief.txt', 'thread:image.png', 'main:image.webp']);
    stop();
  });
});

test('one Tauri subscription hit-tests the final pane, ignores empty and DOM paths, and cleans up', async () => {
  await withJsdomRoot(async mount => {
    const saved: string[] = [];
    const host = await mount(panes(saved));
    let subscriptions = 0;
    let releases = 0;
    let emit!: (payload: DragDropEvent) => void;
    const native = {
      label: 'main',
      onDragDropEvent: (listener: (event: { payload: DragDropEvent }) => void) => {
        subscriptions++;
        emit = payload => act(() => { listener({ payload }); });
        return Promise.resolve(() => { releases++; });
      },
    } as Pick<TauriWindow, 'label' | 'onDragDropEvent'>;
    const stop = installChatFileDrops(native);
    const position = { x: 230, y: 330 } as Extract<DragDropEvent, { type: 'over' }>['position'];
    const paths = ['/sample/photo.png', '', '/sample/brief.pdf', '/sample/photo.png'];
    let hit = host.querySelector('article')!;
    document.elementFromPoint = () => hit;
    const overlay = () => host.querySelector('[role=status]');
    emit({ type: 'enter', position, paths: [] });
    emit({ type: 'over', position });
    assert.equal(overlay(), null);
    emit({ type: 'enter', position, paths });
    assert.ok(overlay());
    emit({ type: 'leave' });
    assert.equal(overlay(), null);
    emit({ type: 'enter', position, paths });
    hit = host.querySelector('nav')!;
    emit({ type: 'over', position });
    assert.equal(overlay(), null);
    emit({ type: 'drop', position, paths });
    hit = host.querySelector('#side textarea')!;
    emit({ type: 'enter', position, paths });
    assert.equal(overlay()?.parentElement?.id, 'side');
    hit = host.querySelector('aside')!;
    emit({ type: 'drop', position, paths });
    drag(hit, 'drop', transfer([file]));
    emit({ type: 'drop', position, paths: [] });
    assert.equal(overlay(), null);
    assert.deepEqual(saved, ['thread:/sample/photo.png,/sample/brief.pdf']);
    assert.equal(subscriptions, 1);
    stop();
    await Promise.resolve();
    assert.equal(releases, 1);
    emit({ type: 'drop', position, paths });
    assert.equal(saved.length, 1);
    for (const scale of [1, 2]) {
      Object.defineProperty(window, 'devicePixelRatio', { configurable: true, value: scale });
      document.documentElement.dataset.kordiInterfaceZoom = '1.25';
      assert.deepEqual(dropPoint(position, true), { x: 184, y: 264 });
      assert.deepEqual(dropPoint(position, false), { x: 230 / scale, y: 330 / scale });
    }
  });
});

test('staging deduplicates paths and files across batches, rejects directories and oversized images and drops late saves', async () => {
  await withJsdomRoot(async mount => {
    let finish!: () => void;
    let ready!: () => void;
    const started = new Promise<void>(resolve => { ready = resolve; });
    let streams = 0;
    Object.assign(window, { __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { path: string }) => {
        if (command === 'desktop_chat_attachment_stream_start') return String(++streams);
        if (command === 'desktop_chat_attachment_stream_append') return;
        if (command === 'desktop_chat_attachment_stream_finish') return { path: 'stored-' + streams };
        if (command === 'desktop_chat_prepare_live_photos') {
          return [{ sourcePhotoPath: 'a.heic', sourceVideoPath: 'a.mov', path: 'pair', kind: 'image', name: 'Live' }];
        }
        assert.equal(command, 'desktop_chat_store_attachment_path');
        if (args.path === 'slow') {
          ready();
          await new Promise<void>(resolve => { finish = resolve; });
        }
        return { path: args.path, name: args.path, kind: 'file', sizeBytes: args.path === 'folder' ? null : 12 };
      },
    } });
    let actions!: ReturnType<typeof useComposerAttachmentStaging>;
    let staged!: AttachmentItem[];
    let error: string | null = null;
    function Probe({ session }: { session: string }) {
      const [attachments, set] = useState<AttachmentItem[]>([]);
      staged = attachments;
      actions = useComposerAttachmentStaging({ sessionId: session, attachments, isNativeShell: true, append: set, setError: value => { error = value; } });
      return null;
    }
    await mount(<Probe session="one" />);
    const drop = new AbortController();
    await act(async () => {
      await Promise.all([actions.saveDesktopAttachments([file, file]), actions.saveDesktopAttachments([file])]);
      await actions.saveDesktopAttachmentPaths(['a', 'a', 'b'], drop.signal);
    });
    await act(async () => {
      await actions.saveDesktopAttachments([new File(['hello'], file.name, { type: file.type, lastModified: 1 })]);
      await actions.saveDesktopAttachmentPaths(['b', 'a'], drop.signal);
    });
    assert.deepEqual(staged.map(item => item.name), ['brief.txt', 'a', 'b']);
    assert.equal(streams, 1);
    await act(async () => { await actions.saveDesktopAttachmentPaths(['a.heic', 'a.mov'], drop.signal); });
    assert.deepEqual(await actions.saveDesktopAttachmentPaths(['a.mov', 'a.heic'], drop.signal), []);
    assert.equal(staged[3].formatLabel, 'LIVE');
    await actions.saveDesktopAttachmentPaths(['folder'], drop.signal);
    assert.match(error!, /individual files/);
    await actions.saveDesktopAttachments([{ size: 65 * 1024 * 1024, type: 'image/png' } as File]);
    assert.match(error!, /64 MiB/);
    await actions.saveDesktopAttachments([{ size: 3 * 1024 ** 3 } as File]);
    assert.match(error!, /2 GiB/);
    const pending = actions.saveDesktopAttachmentPaths(['slow'], drop.signal);
    await started;
    await mount(<Probe session="two" />);
    finish();
    assert.deepEqual(await pending, []);
    assert.equal(staged.length, 4);
  });
});

test('mixed image and MP4 staging keeps the image preview and opens video review without sending', async () => {
  await withJsdomRoot(async mount => {
    let reviews!: ReturnType<typeof useAttachedVideoReviews>;
    const removed: string[] = [];
    function Probe() {
      reviews = useAttachedVideoReviews({ onSend: () => assert.fail('unexpected send'), onRemoveAttachment: id => removed.push(id) });
      return null;
    }
    await mount(<Probe />);
    const image = await composerAttachmentItemFromStoredPath({
      sourcePath: 'photo.png', stored: { path: 'photo', kind: 'image', mimeType: 'image/png', sizeBytes: 20 },
      createPreviewUrl: async () => 'blob:photo',
    });
    Object.assign(window, { __TAURI_INTERNALS__: {
      convertFileSrc: (path: string) => 'asset://localhost/' + path,
      invoke: async () => undefined,
    } });
    Object.defineProperties(window.HTMLVideoElement.prototype, {
      src: { set() { queueMicrotask(() => this.dispatchEvent(new window.Event('loadedmetadata'))); } },
      readyState: { value: 4 }, videoWidth: { value: 640 }, videoHeight: { value: 360 },
      load: { value: () => undefined },
    });
    Object.assign(window.HTMLCanvasElement.prototype, {
      getContext: () => ({ drawImage: () => undefined }),
      toDataURL: () => 'data:image/jpeg;base64,aGk=',
    });
    const previous = Object.getOwnPropertyDescriptor(globalThis, 'HTMLMediaElement');
    Object.defineProperty(globalThis, 'HTMLMediaElement', { configurable: true, value: window.HTMLMediaElement });
    const video = await composerAttachmentItemFromStoredPath({
      sourcePath: 'video.mp4', stored: { path: 'video', kind: 'file', mimeType: 'video/mp4', sizeBytes: 42 },
    }).finally(() => {
      if (previous) Object.defineProperty(globalThis, 'HTMLMediaElement', previous);
      else Reflect.deleteProperty(globalThis, 'HTMLMediaElement');
    });
    assert.equal(video.localPath, 'video');
    assert.equal(video.previewUrl, 'data:image/jpeg;base64,aGk=');
    assert.equal(video.widthPixels, 640);
    await act(async () => { await reviews.stage(Promise.resolve([image, video])); });
    assert.deepEqual(removed, [video.id]);
    assert.equal(reviews.current?.previewUrl, video.previewUrl);
    assert.equal(image.previewUrl, 'blob:photo');
    act(() => reviews.cancel());
    assert.equal(reviews.current, null);
  });
});
