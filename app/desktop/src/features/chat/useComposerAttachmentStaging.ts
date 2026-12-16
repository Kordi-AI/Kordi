import { useCallback, useLayoutEffect, useRef } from 'react';
import { isBrowserAppRuntime } from '@web/auth/browserAppRuntime';
import { pickDesktopChatAttachmentPaths } from '@/lib/cloudAttachmentUpload';
import { storeDesktopChatAttachmentPath } from '@/lib/desktop';
import { discardDesktopChatAttachment } from '@/lib/desktopAttachmentStream';
import {
  composerAttachmentItemFromFile, composerAttachmentItemFromStoredPath,
  composerAttachmentKindFromName, composerAttachmentNameFromPath, friendlyAttachmentName,
} from './composerAttachments';
import type { AttachmentItem } from './composerController.types';
import { importLivePhotos } from './importLivePhotos';

// A fresh blob URL is allocated on every import. Keep source identity local to
// the draft, never in a serialized attachment or outbound message.
const sources = new WeakMap<AttachmentItem, string[]>();

function fileKey(file: File) {
  return JSON.stringify([file.name, file.size, file.type, file.lastModified]);
}

async function preparePath(path: string, drop: boolean) {
  const name = composerAttachmentNameFromPath(path);
  const displayName = friendlyAttachmentName(name, composerAttachmentKindFromName(name));
  const stored = await storeDesktopChatAttachmentPath(path, displayName);
  // Native metadata has no byte count for a folder. Zero-byte files are valid.
  if (drop && stored.sizeBytes == null) throw new Error('Drop individual files instead of folders.');
  return composerAttachmentItemFromStoredPath({ sourcePath: path, stored, displayName });
}

export function releaseComposerPreview(item: AttachmentItem) {
  for (const url of [item.previewUrl, item.playbackUrl]) {
    if (url?.startsWith('blob:')) URL.revokeObjectURL(url);
  }
}

function discardImport(item: AttachmentItem) {
  releaseComposerPreview(item);
  // Only File imports create owned temporary copies. Never discard a Finder source.
  if (sources.has(item) && !item.livePhotoFiles) {
    void discardDesktopChatAttachment(item.path).catch(() => undefined);
  }
}

type StagingOptions = {
  sessionId: string;
  isNativeShell: boolean;
  textOnly?: boolean;
  attachments: AttachmentItem[];
  append: (update: (current: AttachmentItem[]) => AttachmentItem[]) => void;
  setError: (error: string | null) => void;
};

export function useComposerAttachmentStaging({
  sessionId, isNativeShell, textOnly, attachments, append, setError,
}: StagingOptions) {
  const pending = useRef(new Set<string>());
  useLayoutEffect(() => {
    pending.current = new Set();
    return () => { pending.current = new Set(); };
  }, [sessionId]);

  const stage = useCallback(async (input: File[] | string[] | undefined, signal?: AbortSignal) => {
    if (textOnly) { setError('This session supports text messages.'); return []; }
    const batch = pending.current;
    const stale = () => signal?.aborted || pending.current !== batch;
    const reserved: string[] = [];
    const known = new Set(attachments.flatMap(item => [item.path, ...(sources.get(item) ?? [])]));
    function reserve(key: string) {
      if (known.has(key) || batch.has(key)) return false;
      batch.add(key);
      reserved.push(key);
      return true;
    }
    try {
      setError(null);
      const selected = input ?? await pickDesktopChatAttachmentPaths();
      if (stale()) return [];
      const files: File[] = [];
      const paths: string[] = [];
      for (const entry of selected) {
        if (typeof entry === 'string') {
          if (entry && reserve(entry)) paths.push(entry);
        } else if (reserve(fileKey(entry))) files.push(entry);
      }
      if (!reserved.length) return [];
      const { photos, remaining } = await importLivePhotos(paths, (item, keys) => sources.set(item, keys));
      const results = await Promise.allSettled([
        ...files.map(async file => {
          const item = await composerAttachmentItemFromFile(file);
          sources.set(item, [fileKey(file)]);
          return item;
        }),
        ...remaining.map(path => preparePath(path, Boolean(signal))),
      ]);
      const saved = [...photos, ...results.flatMap(r => r.status === 'fulfilled' ? [r.value] : [])];
      const failure = results.find(r => r.status === 'rejected');
      if (failure || stale()) {
        saved.forEach(discardImport);
        if (failure) throw failure.reason instanceof Error ? failure.reason : new Error(String(failure.reason));
        return [];
      }
      append(current => {
        const seen = new Set(current.map(item => item.path));
        return [...current, ...saved.filter(item => !seen.has(item.path))];
      });
      return saved;
    } catch (error) {
      if (!stale()) setError(error instanceof Error ? error.message : 'Unable to attach file');
      return [];
    } finally {
      reserved.forEach(key => batch.delete(key));
    }
  }, [attachments, append, setError, textOnly]);

  const saveDesktopAttachments = useCallback((files: File[], signal?: AbortSignal) =>
    (isNativeShell || isBrowserAppRuntime()) && files.length ? stage(files, signal) : Promise.resolve([]),
  [isNativeShell, stage]);
  const saveDesktopAttachmentPaths = useCallback((paths?: string[], signal?: AbortSignal) =>
    isNativeShell ? stage(paths, signal) : Promise.resolve([]), [isNativeShell, stage]);

  return { saveDesktopAttachments, saveDesktopAttachmentPaths };
}
