import type { DragDropEvent, Window as TauriWindow } from '@tauri-apps/api/window';
import { readAppliedInterfaceZoom } from '@/app/interfaceZoom';
import { isMacPlatform } from '@/features/connectors/connectorsClient';
import { MAX_IN_MEMORY_ATTACHMENT_BYTES } from './composerAttachments';

type ChatDropTarget = {
  signal: AbortSignal;
  highlight: (active: boolean) => void;
  files: (files: File[]) => void;
  paths: (paths: string[]) => void;
  error: (message: string) => void;
};

const paneSelector = '[data-chat-destination-page="messages"], .app-thread-panel';
const targets = new WeakMap<Element, ChatDropTarget>();

export function registerChatDropTarget(pane: Element, target: ChatDropTarget) {
  targets.set(pane, target);
  target.signal.addEventListener('abort', () => {
    if (targets.get(pane) === target) targets.delete(pane);
  }, { once: true });
}

export function chatDropPane(element: Element) {
  return element.closest<HTMLElement>(paneSelector);
}

function targetAt(element: EventTarget | null) {
  if (!(element instanceof Element) || element.closest('[hidden], [inert], [role="dialog"]')) return;
  const pane = chatDropPane(element);
  if (!pane || pane.closest('[aria-hidden="true"]')) return;
  if (document.querySelector('dialog[open], [aria-modal="true"]:not([aria-hidden="true"])')) return;
  return targets.get(pane);
}

const imageHeader = /^data:image\/(png|jpeg|gif|webp);base64,/i;

function inlineImage(data: DataTransfer) {
  const uri = data.getData('text/uri-list').split(/\r?\n/).find(line => imageHeader.test(line));
  if (uri) return uri;
  const plain = data.getData('text/plain');
  if (imageHeader.test(plain)) return plain;
  // Never mount foreign HTML or resolve a remote src.
  const src = data.getData('text/html').match(/<img\b[^>]*?\ssrc=["'](data:image\/[^"']+)["']/i)?.[1];
  return src && imageHeader.test(src) ? src : undefined;
}

export function readDroppedFiles(data: DataTransfer): File[] {
  const items = Array.from(data.items ?? []);
  if (items.some(item => item.kind === 'file' && item.webkitGetAsEntry?.()?.isDirectory)) {
    throw new Error('Drop individual files instead of folders.');
  }
  if (data.files.length) return Array.from(data.files);
  const files = items.flatMap(item => item.kind === 'file' ? item.getAsFile() ?? [] : []);
  if (files.length) return files;
  const image = inlineImage(data);
  const header = image?.match(imageHeader);
  if (!image || !header) return [];
  const encoded = image.slice(header[0].length);
  if (encoded.length > Math.ceil(MAX_IN_MEMORY_ATTACHMENT_BYTES / 3) * 4) {
    throw new Error('Use Files and folders to attach images larger than 64 MiB.');
  }
  const binary = atob(encoded);
  if (!binary.length) throw new Error('Unable to attach image.');
  // Inline images have no file metadata. Give equal-sized images distinct,
  // repeatable identities without retaining the data URL in the draft.
  const bytes = new Uint8Array(binary.length);
  let hash = 0;
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i);
    hash = (Math.imul(hash, 31) + bytes[i]) | 0;
  }
  const format = header[1].toLowerCase();
  return [new File([bytes], `image.${format}`, { type: `image/${format}`, lastModified: hash >>> 0 })];
}

// Wry 0.54 reads AppKit draggingLocation in window points (despite Tauri's
// PhysicalPosition type). Backing scale cancels out on every Mac display.
// WebKit page zoom still changes how many CSS pixels those points represent.
export function dropPoint(position: { x: number; y: number }, mac = isMacPlatform()) {
  const scale = mac ? readAppliedInterfaceZoom() : window.devicePixelRatio || 1;
  return { x: position.x / scale, y: position.y / scale };
}

export function installChatFileDrops(native?: Pick<TauriWindow, 'label' | 'onDragDropEvent'>) {
  let active: ChatDropTarget | undefined;
  let internal = false;
  let lastHit: EventTarget | null = null;
  let nativeFiles = false;
  let disposed = false;
  let unlisten: (() => void) | undefined;
  function highlight(next?: ChatDropTarget) {
    if (next === active) return;
    if (!next) lastHit = null;
    active?.signal.removeEventListener('abort', reset);
    active?.highlight(false);
    active = next;
    active?.signal.addEventListener('abort', reset);
    active?.highlight(true);
  }
  function reset() {
    nativeFiles = false;
    internal = false;
    highlight();
  }
  function startInternal(event: DragEvent) {
    reset();
    internal = true;
    // Cancelled dragstarts never receive a matching dragend.
    queueMicrotask(() => { if (event.defaultPrevented) internal = false; });
  }
  function cancel(event: KeyboardEvent) { if (event.key === 'Escape') reset(); }

  function drag(event: DragEvent) {
    const data = event.dataTransfer;
    if (internal || !data) return;
    if (event.defaultPrevented) { highlight(); return; }
    const target = targetAt(event.target);
    if (event.type === 'dragleave') {
      // A new child can receive dragenter before its sibling's dragleave.
      if (!nativeFiles && lastHit === event.target && targetAt(event.relatedTarget) !== active) highlight();
      return;
    }
    const files = data.types.includes('Files') || data.files.length > 0;
    // Finder drops belong exclusively to the native listener.
    if (native && (nativeFiles || files)) return;
    if (!target) { highlight(); return; }
    if (!files && !inlineImage(data)) {
      highlight();
      // Protected mode hides URI contents until drop. Permit inspection
      // without highlighting ordinary links or changing editable text drops.
      if (event.type === 'dragover'
        && ['text/uri-list', 'text/html'].some(type => data.types.includes(type) && !data.getData(type))
        && event.target instanceof Element && !event.target.closest('textarea, input, [contenteditable]')) {
        event.preventDefault();
      }
      return;
    }
    event.preventDefault();
    if (event.type !== 'drop') {
      lastHit = event.target;
      data.dropEffect = 'copy';
      highlight(target);
      return;
    }
    highlight();
    try {
      const dropped = readDroppedFiles(data);
      if (dropped.length) target.files(dropped);
      else target.error('Unable to attach file.');
    } catch (error) {
      target.error(error instanceof Error && !(error instanceof DOMException) ? error.message : 'Unable to attach image.');
    }
  }

  function handleNative({ payload }: { payload: DragDropEvent }) {
    if (disposed || internal) return;
    if (payload.type === 'leave') { reset(); return; }
    if (payload.type !== 'over') nativeFiles = payload.paths.some(path => path.trim());
    if (!nativeFiles) { highlight(); return; }
    const { x, y } = dropPoint(payload.position);
    const target = targetAt(document.elementFromPoint(x, y));
    if (payload.type !== 'drop') { highlight(target); return; }
    reset();
    target?.paths([...new Set(payload.paths.filter(path => path.trim()))]);
  }

  if (native?.label === 'main') {
    void native.onDragDropEvent(handleNative).then(stop => {
      if (disposed) stop();
      else unlisten = stop;
    }).catch(() => { /* The picker remains available if the window is closing. */ });
  }
  const phases = ['dragenter', 'dragover', 'dragleave', 'drop'] as const;
  for (const phase of phases) document.addEventListener(phase, drag);
  document.addEventListener('dragstart', startInternal, true);
  document.addEventListener('dragend', reset, true);
  document.addEventListener('keydown', cancel, true);
  window.addEventListener('blur', reset);
  return () => {
    disposed = true;
    reset();
    unlisten?.();
    for (const phase of phases) document.removeEventListener(phase, drag);
    document.removeEventListener('dragstart', startInternal, true);
    document.removeEventListener('dragend', reset, true);
    document.removeEventListener('keydown', cancel, true);
    window.removeEventListener('blur', reset);
  };
}
