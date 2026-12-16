import { acquireCloudAttachmentPreviewLease, cachedCloudAttachmentPreviewResource, type CloudAttachmentPreviewLease } from '@/features/cloud/cloudAttachmentPreviewCache';
import { LoaderCircle, Maximize2, Play, RotateCcw } from 'lucide-react';
import { useCallback, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from 'react';
import { useTranscriptMediaActive } from './transcriptMediaActivity';
import { usePointerClickWithoutDrag } from './usePointerClickWithoutDrag';
import { VideoPlaybackError } from './VideoPlaybackError';
import { useInlineVideoLifecycle } from './useInlineVideoLifecycle';
import { cacheVideoPresentation, videoPresentationCache } from './videoPresentationCache';

import {
  attachmentVideoDisplaySize,
  attachmentVideoUrl,
  playableVideoSource,
} from '@/features/chat/attachmentMediaGallery';
import { openAttachmentMediaWindow } from '@/features/chat/attachmentMediaWindow';
import { displayAttachmentName } from '@/features/chat/composerAttachments';
import { videoPreviewFromSource } from '@/features/chat/composerVideoPreview';
import { defaultCloudAuthClient } from '@/features/cloud/authClient';
import {
  cacheCloudAttachmentLocalPath,
  loadCachedCloudAttachmentLocalPath,
} from '@/features/cloud/cloudAttachmentLocalPathCache';
import { cloudAttachmentPlaybackGrant } from '@/features/cloud/cloudAttachmentPlayback';
import { loadVisibleCloudAttachmentPreview } from '@/features/cloud/cloudAttachments';
import {
  cancelCloudAttachmentUpload,
  cloudAttachmentUploadSnapshot,
  resolveCloudAttachmentUploadProgress,
  subscribeCloudAttachmentUpload,
} from '@/features/cloud/cloudAttachmentUpload';
import { loadSession } from '@/features/cloud/session';
import { isNativeDesktopShell } from '@/lib/desktop';
import { downloadDesktopCloudAttachment } from '@/lib/desktopCloudAttachmentCache';
import {
  imagePixelDimensionsFromUrl,
  normalizedImagePixelDimensions,
} from '@/lib/imageDimensions';
import type { MessageAttachment } from '../types';
import { AttachmentImageLoadingSurface } from './transcriptAttachmentImageSurfaces';
import { TranscriptImageDeliveryOverlay } from './transcriptImageDeliveryOverlay';
import { attachmentImageDeliveryVisual } from './transcriptImageDeliveryVisual';

export function AttachmentVideoCard({
  attachment,
  deliveryStatus,
  time,
  onRetry,
}: {
  attachment: MessageAttachment;
  deliveryStatus?: string | null;
  time?: string | null;
  onRetry?: () => void;
}) {
  const mediaActive = useTranscriptMediaActive();
  const attachmentId = attachment.attachmentId?.trim() ?? '';
  const resourceId = attachment.previewAttachmentId?.trim() || attachmentId;
  const presentationCacheKey = attachmentId
    || attachment.localPath?.trim()
    || `${attachment.name}:${attachment.sizeBytes ?? ''}`;
  const cachedPresentation = videoPresentationCache.get(presentationCacheKey) ?? null;
  const [localPath, setLocalPath] = useState<string | null>(attachment.localPath?.trim() || null);
  const [phase, setPhase] = useState<'idle' | 'loading' | 'error'>('idle');
  const [grant, setGrant] = useState<Awaited<ReturnType<typeof cloudAttachmentPlaybackGrant>> | null>(null);
  const directPosterUrl = attachment.previewUrl?.startsWith('data:image/')
    ? attachment.previewUrl
    : null;
  const [remotePosterUrl, setRemotePosterUrl] = useState<string | null>(() =>
    cachedCloudAttachmentPreviewResource(resourceId)?.previewUrl
      ?? cachedCloudAttachmentPreviewResource(`video-poster:${presentationCacheKey}`)?.previewUrl ?? null,
  );
  const [localPosterUrl, setLocalPosterUrl] = useState<string | null>(null);
  const [localVideoDimensions, setLocalVideoDimensions] = useState<{
    widthPixels: number;
    heightPixels: number;
  } | null>(cachedPresentation ? {
    widthPixels: cachedPresentation.widthPixels,
    heightPixels: cachedPresentation.heightPixels,
  } : null);
  const [failedLocalSource, setFailedLocalSource] = useState<string | null>(null);
  const [playbackRequested, setPlaybackRequested] = useState(false);
  const [controlsVisible, setControlsVisible] = useState(true);
  const controlsTimer = useRef<number | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const posterLeaseRef = useRef<CloudAttachmentPreviewLease | null>(null);
  useLayoutEffect(() => {
    if (!remotePosterUrl || posterLeaseRef.current) return;
    const resource = cachedCloudAttachmentPreviewResource(resourceId);
    if (resource?.previewUrl === remotePosterUrl) posterLeaseRef.current = acquireCloudAttachmentPreviewLease(resource);
  }, [remotePosterUrl, resourceId]);
  useEffect(() => () => { posterLeaseRef.current?.release(); posterLeaseRef.current = null; }, []);
  const downloadedLocalPath = useRef<string | null>(null);
  const { playbackEndedRef, resumeTimeRef } = useInlineVideoLifecycle(videoRef, mediaActive, playbackRequested);
  const localSource = attachmentVideoUrl(localPath ? { ...attachment, localPath } : attachment);
  const posterUrl = directPosterUrl ?? remotePosterUrl ?? localPosterUrl;
  const declaredVideoDimensions = normalizedImagePixelDimensions(
    attachment.widthPixels,
    attachment.heightPixels,
  );
  const videoDimensions = localVideoDimensions ?? declaredVideoDimensions;
  const displaySize = videoDimensions ? attachmentVideoDisplaySize(videoDimensions) : { width: 244, height: 154 };
  const source = playableVideoSource(localSource, grant?.url, failedLocalSource);
  const posterGenerationSource = localSource === failedLocalSource ? null : localSource;
  const uploadPath = attachment.localPath?.trim() ?? '';
  const upload = useSyncExternalStore(
    (listener) => subscribeCloudAttachmentUpload(uploadPath, listener),
    () => cloudAttachmentUploadSnapshot(uploadPath),
    () => null,
  );
  const resolvedUpload = resolveCloudAttachmentUploadProgress(upload, attachment.sizeBytes);
  const uploadIsActive = upload
    && ['preparing', 'uploading', 'finishing'].includes(upload.phase);
  const uploadFailure = upload?.phase === 'failed'
    ? upload.error ?? 'Sending failed'
    : upload?.phase === 'cancelled' ? 'Sending cancelled' : null;
  const deliveryVisual = attachmentImageDeliveryVisual(deliveryStatus, uploadFailure);
  const uploadComplete = upload?.phase === 'complete';
  const videoDeliveryVisual = deliveryVisual?.kind === 'uploading' && uploadComplete
    ? null
    : deliveryVisual ? {
        ...deliveryVisual,
        label: deliveryVisual.label.replace('image', 'video'),
      } : null;
  const transferPending = !uploadComplete && (
    deliveryVisual?.kind === 'uploading' || deliveryVisual?.kind === 'delivering'
  );

  const rememberPresentation = useCallback((
    nextPosterUrl: string,
    dimensions: { widthPixels: number; heightPixels: number },
    source: 'local' | 'remote',
  ) => {
    setLocalVideoDimensions(dimensions);
    if (source === 'remote') setRemotePosterUrl(nextPosterUrl);
    else setLocalPosterUrl(nextPosterUrl);
    cacheVideoPresentation(presentationCacheKey, {
      posterUrl: nextPosterUrl,
      ...dimensions,
    });
  }, [presentationCacheKey]);

  const clearControlsTimer = useCallback(() => {
    if (controlsTimer.current !== null) {
      window.clearTimeout(controlsTimer.current);
      controlsTimer.current = null;
    }
  }, []);

  const showControlsBriefly = useCallback(() => {
    clearControlsTimer();
    setControlsVisible(true);
    controlsTimer.current = window.setTimeout(() => {
      controlsTimer.current = null;
      setControlsVisible(false);
    }, 1_000);
  }, [clearControlsTimer]);

  const keepControlsVisible = useCallback(() => {
    clearControlsTimer();
    setControlsVisible(true);
  }, [clearControlsTimer]);

  useEffect(() => clearControlsTimer, [clearControlsTimer]);

  useEffect(() => {
    if (localSource || !attachmentId || playbackRequested) return;
    let cancelled = false;
    void loadCachedCloudAttachmentLocalPath(attachmentId, attachment.name).then((cached) => {
      if (!cancelled && cached) {
        setLocalPath(cached);
      }
    });
    return () => { cancelled = true; };
  }, [attachment.name, attachmentId, localSource, playbackRequested]);

  useEffect(() => {
    if (videoDimensions || !directPosterUrl) return;
    let cancelled = false;
    void imagePixelDimensionsFromUrl(directPosterUrl).then((dimensions) => {
      if (!cancelled && dimensions) {
        rememberPresentation(directPosterUrl, dimensions, 'local');
      }
    });
    return () => { cancelled = true; };
  }, [directPosterUrl, rememberPresentation, videoDimensions]);

  useEffect(() => {
    if (!mediaActive || directPosterUrl || remotePosterUrl || !attachmentId) return;
    const controller = new AbortController();
    let previewLease: Awaited<ReturnType<typeof loadVisibleCloudAttachmentPreview>> = null;
    let published = false;
    void loadSession().then(async (session) => {
      if (!session?.token || controller.signal.aborted) return;
      const loaded = await loadVisibleCloudAttachmentPreview({
        token: session.token,
        client: defaultCloudAuthClient(),
        attachment: {
          attachmentId,
          previewAttachmentId: attachment.previewAttachmentId ?? null,
          name: attachment.name,
          kind: attachment.kind,
          mimeType: attachment.mimeType ?? null, sizeBytes: attachment.sizeBytes, widthPixels: attachment.widthPixels, heightPixels: attachment.heightPixels,
        },
        signal: controller.signal,
      })
        .catch(() => null);
      if (!loaded) return;
      if (controller.signal.aborted) { loaded.release(); return; }
      previewLease = loaded;
      const dimensions = await imagePixelDimensionsFromUrl(loaded.previewUrl);
      if (controller.signal.aborted || !dimensions) return;
      posterLeaseRef.current?.release();
      posterLeaseRef.current = loaded;
      published = true;
      rememberPresentation(loaded.previewUrl, dimensions, 'remote');
    });
    return () => {
      controller.abort();
      if (!published) previewLease?.release();
    };
  }, [
    mediaActive,
    attachment.kind,
    attachment.mimeType,
    attachment.name,
    attachment.previewAttachmentId,
    attachment.sizeBytes, attachment.widthPixels, attachment.heightPixels,
    attachmentId,
    directPosterUrl,
    rememberPresentation,
    remotePosterUrl,
  ]);

  useEffect(() => {
    if (!mediaActive || directPosterUrl || remotePosterUrl || localPosterUrl || !posterGenerationSource) return;
    let cancelled = false;
    const controller = new AbortController();
    void videoPreviewFromSource(posterGenerationSource, controller.signal).then((preview) => {
      if (!cancelled && preview) {
        rememberPresentation(preview.previewUrl, {
          widthPixels: preview.widthPixels,
          heightPixels: preview.heightPixels,
        }, 'local');
      }
    });
    return () => { cancelled = true; controller.abort(); };
  }, [
    mediaActive,
    directPosterUrl,
    localPosterUrl,
    posterGenerationSource,
    rememberPresentation,
    remotePosterUrl,
  ]);

  const requestCloudPlayback = useCallback(async () => {
    if (!attachmentId) return;
    setPhase('loading');
    try {
      const session = await loadSession();
      if (!session?.token) throw new Error('Sign in to play this video.');
      const nextGrant = await cloudAttachmentPlaybackGrant(
        defaultCloudAuthClient(),
        session.token,
        attachmentId,
      );
      setGrant(nextGrant);
      setPhase('idle');
      playbackEndedRef.current = false;
      setPlaybackRequested(true);
      if (isNativeDesktopShell()) {
        // ponytail: playback and durable caching use separate transfers until
        // the native downloader can expose a growing range-readable file.
        void downloadDesktopCloudAttachment(
          session.token,
          attachmentId,
          attachment.name,
        ).then((path) => {
          cacheCloudAttachmentLocalPath(attachmentId, path);
          downloadedLocalPath.current = path;
          if (playbackEndedRef.current) {
            setLocalPath(path);
          }
        }).catch(() => undefined);
      }
    } catch {
      setPhase('error');
    }
  }, [attachment.name, attachmentId, playbackEndedRef]);

  const playButton = usePointerClickWithoutDrag(() => {
    if (phase === 'loading') return;
    // Check at activation, never interrupt a stream already playing.
    if (source && (source === localSource || (grant && grant.expiresAt > Date.now()))) {
      playbackEndedRef.current = false;
      setPhase('idle');
      setPlaybackRequested(true);
    } else if (attachmentId) {
      void requestCloudPlayback();
    } else if (localSource) {
      setFailedLocalSource(null);
      setPhase('idle');
      setPlaybackRequested(true);
    }
  });

  const openVideoWindow = useCallback(() => {
    const video = videoRef.current;
    if (!source || !video) return;
    const wasPlaying = !video.paused;
    if (wasPlaying) video.pause();
    const posterLease = posterLeaseRef.current?.retain();
    void openAttachmentMediaWindow({
      attachments: [attachment],
      selectedIndex: 0,
      initialPreviewUrl: posterUrl,
      initialMediaUrl: source,
      initialMediaTime: video.currentTime,
    }, { onClosed: () => posterLease?.release() }).catch(() => {
      posterLease?.release();
      if (wasPlaying) void video.play().catch(() => undefined);
    });
  }, [attachment, posterUrl, source]);

  return (
    <div
      data-attachment-video-card="true"
      data-attachment-video-sizing={videoDimensions ? undefined : 'resolving'}
      className="max-w-full overflow-hidden rounded-[16px] bg-[color:var(--app-control-bg)]"
      style={{ width: displaySize.width, maxWidth: 'min(100%, 70vw)' }}
    >
      <div
        className="relative w-full overflow-hidden bg-[color:var(--app-control-bg)]"
        style={{ aspectRatio: `${displaySize.width} / ${displaySize.height}` }}
        onPointerMove={showControlsBriefly}
      >
        {source && playbackRequested && mediaActive && !transferPending ? (
          <>
            <video
              ref={videoRef}
              src={source}
              controls={controlsVisible}
              controlsList="nofullscreen"
              autoPlay
              playsInline
              preload="metadata"
              poster={posterUrl ?? undefined}
              className="app-attachment-inline-video block h-full w-full object-contain"
              aria-label={`Play ${displayAttachmentName(attachment.name, attachment.kind)}`}
              onLoadedMetadata={(event) => {
                if (resumeTimeRef.current > 0) event.currentTarget.currentTime = resumeTimeRef.current;
                const { videoWidth, videoHeight } = event.currentTarget;
                if (videoWidth > 0 && videoHeight > 0) {
                  const dimensions = { widthPixels: videoWidth, heightPixels: videoHeight };
                  if (posterUrl) rememberPresentation(posterUrl, dimensions, 'local');
                  else setLocalVideoDimensions(dimensions);
                }
              }}
              onClick={showControlsBriefly}
              onPlay={showControlsBriefly}
              onPause={keepControlsVisible}
              onEnded={() => {
                keepControlsVisible();
                playbackEndedRef.current = true;
                resumeTimeRef.current = 0;
                setPlaybackRequested(false);
                if (downloadedLocalPath.current) {
                  setLocalPath(downloadedLocalPath.current);
                }
              }}
              onError={() => {
                setPlaybackRequested(false);
                if (source === localSource) {
                  setFailedLocalSource(source);
                  if (attachmentId) {
                    void requestCloudPlayback();
                    return;
                  }
                } else {
                  // A fresh grant can reuse the same URL if issued
                  // within one second. Only invalidate this attempt.
                  setGrant(null);
                }
                setPhase('error');
              }}
            />
            <button
              type="button"
              data-attachment-video-window-trigger="true"
              onClick={openVideoWindow}
              className={`absolute right-2 top-2 z-10 grid h-10 w-10 place-items-center app-video-window-button rounded-full shadow-sm transition ${controlsVisible ? 'opacity-100' : 'pointer-events-none opacity-0'}`}
              aria-label={`Open ${displayAttachmentName(attachment.name, attachment.kind)} in a separate window`}
              title="Open in separate window"
            >
              <Maximize2 className="h-4.5 w-4.5" aria-hidden="true" />
            </button>
          </>
        ) : (
          <div className="relative grid h-full place-items-center overflow-hidden">
            {!videoDimensions ? (
              <AttachmentImageLoadingSurface className="absolute inset-0 w-full" style={{ width: '100%', height: '100%' }} />
            ) : null}
            {posterUrl ? (
              <img
                src={posterUrl}
                alt=""
                className="absolute inset-0 h-full w-full object-cover"
                aria-hidden="true"
                onLoad={(event) => {
                  const { naturalWidth, naturalHeight } = event.currentTarget;
                  if (naturalWidth > 0 && naturalHeight > 0) {
                    rememberPresentation(posterUrl, {
                      widthPixels: naturalWidth,
                      heightPixels: naturalHeight,
                    }, posterUrl === remotePosterUrl ? 'remote' : 'local');
                  }
                }}
              />
            ) : null}
            <div className={`absolute inset-0 ${posterUrl ? 'bg-black/30' : 'bg-transparent'}`} aria-hidden="true" />
            {!transferPending && phase === 'loading' ? (
              <span
                className="app-video-disk relative"
                role="status"
                aria-label={`Loading ${attachment.name}`}
              >
                <LoaderCircle className="h-6 w-6 animate-spin motion-reduce:animate-none" aria-hidden="true" />
              </span>
            ) : !transferPending && (localSource || attachmentId) ? (
              <button
                type="button"
                {...playButton}
                className="app-video-poster-button"
                aria-label={phase === 'error' ? `Retry loading ${attachment.name}` : `Play ${attachment.name}`}
              >
                <span className="app-video-disk">
                  {phase === 'error'
                    ? <RotateCcw className="h-6 w-6" aria-hidden="true" />
                    : <Play className="h-6 w-6 translate-x-px fill-current" aria-hidden="true" />}
                </span>
                {phase === 'error' ? <span className="app-video-retry-label">Retry</span> : null}
              </button>
            ) : null}
          </div>
        )}
        <TranscriptImageDeliveryOverlay
          visual={videoDeliveryVisual}
          time={time}
          foregroundTone="light"
          onRetry={onRetry}
          uploadProgress={resolvedUpload?.percent}
          uploadedBytes={resolvedUpload?.uploadedBytes}
          totalBytes={resolvedUpload?.totalBytes}
          onCancelUpload={uploadIsActive
            ? () => void cancelCloudAttachmentUpload(uploadPath)
            : undefined}
          mediaLabel="video"
        />
      </div>
      {phase === 'error' && !transferPending ? (
        <VideoPlaybackError attachmentId={attachmentId} name={attachment.name} localPath={localPath} />
      ) : null}
    </div>
  );
}
