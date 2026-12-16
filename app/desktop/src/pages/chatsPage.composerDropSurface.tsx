import { useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { Upload } from 'lucide-react';
import { ErrorLine } from '@/components/ui/ErrorLine';
import { isEmptyChatSelectionId } from '@/features/chat/draftSessions';
import { chatDropPane, registerChatDropTarget } from '@/features/chat/chatFileDrop';

export function ComposerDropSurface({
  children,
  sessionId,
  saveDesktopAttachments,
  saveDesktopAttachmentPaths,
  disabled = false,
  'data-companion-composer-footer': companion,
}: {
  children: ReactNode;
  sessionId?: string;
  saveDesktopAttachments: (files: File[], signal: AbortSignal) => Promise<unknown>;
  saveDesktopAttachmentPaths?: (paths: string[], signal: AbortSignal) => Promise<unknown>;
  disabled?: boolean;
  'data-companion-composer-footer'?: 'true';
}) {
  const shell = useRef<HTMLDivElement>(null);
  const [activePane, setActivePane] = useState<HTMLElement | null>(null);
  const [error, setError] = useState<string | null>(null);
  const handlers = useRef({ saveDesktopAttachments, saveDesktopAttachmentPaths });
  useLayoutEffect(() => {
    handlers.current = { saveDesktopAttachments, saveDesktopAttachmentPaths };
  });
  useLayoutEffect(() => {
    const pane = shell.current && chatDropPane(shell.current);
    if (!pane || disabled || !sessionId || isEmptyChatSelectionId(sessionId)) return;
    const controller = new AbortController();
    registerChatDropTarget(pane, {
      signal: controller.signal,
      highlight: active => setActivePane(active ? pane : null),
      files: files => {
        setError(null);
        void handlers.current.saveDesktopAttachments(files, controller.signal);
      },
      paths: paths => {
        setError(null);
        void handlers.current.saveDesktopAttachmentPaths?.(paths, controller.signal);
      },
      error: setError,
    });
    return () => controller.abort();
  }, [disabled, sessionId]);

  return (
    <div ref={shell} className="app-composer-shell relative rounded-[26px] p-3" data-companion-composer-footer={companion}>
      {activePane && createPortal(
        <div role="status" className="pointer-events-none absolute inset-2.5 z-30 grid place-items-center rounded-[18px] border-[1.5px] border-dashed border-[color:color-mix(in_srgb,var(--utility-muted-text)_70%,transparent)] bg-[color:color-mix(in_srgb,var(--app-main-bg)_60%,transparent)]">
          <div className="flex items-center gap-4 rounded-[17px] border border-[color:var(--app-control-border)] bg-[color:var(--app-main-bg)] px-6 py-[18px] text-[color:var(--utility-foreground)] shadow-sm">
            <Upload size={29} strokeWidth={1.55} aria-hidden="true" />
            <div>
              <div className="text-base font-semibold tracking-tight">Drop files to attach</div>
              <div className="text-[13px] leading-5 text-[color:var(--utility-muted-text)]">Review before sending</div>
            </div>
          </div>
        </div>, activePane,
      )}
      {error && <ErrorLine action={{ label: 'Dismiss', onClick: () => setError(null) }}>{error}</ErrorLine>}
      {children}
    </div>
  );
}
