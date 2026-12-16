import { useState } from 'react';
import { Download } from 'lucide-react';

import { saveDesktopAttachmentAs } from '@/features/chat/attachmentDesktopActions';
import { loadSession } from '@/features/cloud/session';
import { downloadDesktopCloudAttachment } from '@/lib/desktopCloudAttachmentCache';

export function VideoPlaybackError({ attachmentId, name, localPath }: {
  attachmentId: string;
  name: string;
  localPath: string | null;
}) {
  const [status, setStatus] = useState<'idle' | 'downloading' | 'failed'>('idle');

  async function download() {
    setStatus('downloading');
    try {
      let path = localPath;
      if (attachmentId) {
        const session = await loadSession();
        if (!session?.token) throw new Error('Sign in to download this video.');
        path = await downloadDesktopCloudAttachment(session.token, attachmentId, name);
      }
      if (!path) throw new Error('Video unavailable.');
      await saveDesktopAttachmentAs(path, name);
      setStatus('idle');
    } catch {
      setStatus('failed');
    }
  }

  return (
    <div className="app-video-error flex flex-wrap items-center justify-center gap-x-3 px-3 py-2 text-xs">
      <span role="alert">{status === 'failed' ? 'Download failed. Try again.' : 'Could not play this video.'}</span>
      {attachmentId || localPath ? (
        <button type="button" disabled={status === 'downloading'} onClick={() => void download()}
          className="inline-flex items-center gap-1 py-1 font-semibold underline">
          <Download className="h-4 w-4" aria-hidden="true" />
          {status === 'downloading' ? 'Downloading…' : 'Download'}
        </button>
      ) : null}
    </div>
  );
}
