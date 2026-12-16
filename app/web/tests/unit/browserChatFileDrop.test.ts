import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readDroppedFiles } from '@/features/chat/chatFileDrop';
import {
  browserAttachmentBlob, clearBrowserAttachments, runBrowserAttachmentCommand, storeBrowserAttachment,
} from '../../src/runtime/browserAttachments';

function transfer(files: File[], text: Record<string, string> = {}, items: unknown[] = []) {
  return { files, items, getData: (type: string) => text[type] ?? '' } as unknown as DataTransfer;
}

test('Web drops stage the original image, MP4 and document in the browser until removed', async () => {
  const originals = [
    new File(['image'], 'cover.png', { type: 'image/png' }),
    new File(['video'], 'tour.mp4', { type: 'video/mp4' }),
    new File(['document'], 'brief.pdf', { type: 'application/pdf' }),
  ];
  const files = readDroppedFiles(transfer(originals, { 'text/uri-list': 'https://example.test/other.png' }));
  try {
    const staged = files.map(file => storeBrowserAttachment(file, file.name));
    assert.deepEqual(staged.map(item => item.mimeType), ['image/png', 'video/mp4', 'application/pdf']);
    for (const [index, item] of staged.entries()) {
      assert.equal(browserAttachmentBlob(item.path), originals[index]);
      await runBrowserAttachmentCommand('desktop_chat_discard_attachment', { path: item.path });
      assert.throws(() => browserAttachmentBlob(item.path), /no longer available/);
    }
  } finally {
    clearBrowserAttachments();
  }
});

test('Web drops prefer files, accept file items and ignore remote references', () => {
  const file = new File(['sample'], 'sample.txt');
  const item = { kind: 'file', getAsFile: () => file };
  assert.deepEqual(readDroppedFiles(transfer([], {}, [item])), [file]);
  assert.deepEqual(readDroppedFiles(transfer([file], {}, [item])), [file]);
  const url = 'https://example.test/cover.png';
  assert.deepEqual(readDroppedFiles(transfer([], {
    'text/plain': url, 'text/html': '<img src="' + url + '">', 'text/uri-list': url,
  })), []);
  assert.throws(() => readDroppedFiles(transfer([], {}, [
    { kind: 'file', webkitGetAsEntry: () => ({ isDirectory: true }) },
  ])), /individual files/);
});

test('inline images have stable identities across formats and distinguish equal-sized content', async () => {
  const image = 'data:image/png;base64,QUJD';
  const [plain] = readDroppedFiles(transfer([], { 'text/plain': image }));
  const [link] = readDroppedFiles(transfer([], { 'text/uri-list': '# comment\n' + image }));
  const [html] = readDroppedFiles(transfer([], { 'text/html': '<img src="' + image + '">' }));
  const [other] = readDroppedFiles(transfer([], { 'text/plain': 'data:image/png;base64,REVG' }));
  assert.equal(await plain.text(), 'ABC');
  assert.equal(plain.type, 'image/png');
  assert.equal(plain.lastModified, link.lastModified);
  assert.equal(plain.lastModified, html.lastModified);
  assert.notEqual(plain.lastModified, other.lastModified);
  assert.throws(() => readDroppedFiles(transfer([], { 'text/plain': 'data:image/png;base64,!!' })));
});
