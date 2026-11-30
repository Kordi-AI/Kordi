import { requireAiConsent } from '@/features/aiConsent/aiConsentStore';
import { useEffect, useRef, useState } from 'react';
import { Brain, Monitor, Trash2 } from 'lucide-react';

import { SettingsSwitch } from '@/kordi-app/components/settingsLayout';
import { ConnectorsSection } from './BuildConnectors';
import { DeviceRows, type CgDeviceBlocked, type CgDeviceTitles } from './BuildDeviceRows';
import { DocumentsRow } from './BuildDocuments';
import {
  agentFilesSummary, buildFailureMessage, canBuildProfile, commonGroundBuildRequest, currentUnreadLinks, notesHint, signInLinks, type CgBuildChoices,
} from './buildRequest';
import { DEVICE_SOURCES } from './deviceAccess';
import type { CgHost } from './host';
import { CgAvatar, CgBack, CgGroup, CgHero, CgIcon, CgNotice, CgProgress, CgRow, CgSection, CgUnreadLinks } from './parts';
import { DeleteProfileDialog } from './ProfileDialogs';
import { buildTitle } from './profiles';
import { currentProfile, type CgState, type CommonGroundStore } from './store';
import type { CgAgentFile } from './types';
import { includedConnectors, useConnectorStates } from './useConnectorStates';
import { useSourcePicks } from './useSourcePicks';

function useAgentFiles(read: CgHost['agentFiles']) {
  const [files, setFiles] = useState<CgAgentFile[] | null>(read ? null : []);
  useEffect(() => {
    if (!read) return;
    let cancelled = false;
    void read().then((found) => { if (!cancelled) setFiles(found); }, () => { if (!cancelled) setFiles([]); });
    return () => { cancelled = true; };
  }, [read]);
  return files;
}

/** Build for the current card: Kordi, connected accounts, this Mac, links and notes. Keyed by profile. */
export function BuildScreen({ state, store, host }: { state: CgState; store: CommonGroundStore; host: CgHost }) {
  const connectors = useConnectorStates(host.connectors);
  const agentFiles = useAgentFiles(host.agentFiles);
  const profile = currentProfile(state);
  const sourcesOn = Boolean(host.sources);
  const top = state.stack[state.stack.length - 1];
  const { picks, change: savePicks } = useSourcePicks(store, profile?.profileId ?? null, profile?.sources, top.name === 'build' && Boolean(top.memory), sourcesOn);
  const [titles, setTitles] = useState<CgDeviceTitles>({});
  const [blocked, setBlocked] = useState<CgDeviceBlocked>({});
  // Errors show after Build here (or the card's last failed build on opening) and clear with the next change to the sources.
  const [phase, setPhase] = useState<'opened' | 'attempted' | 'edited'>('opened');
  const [deleting, setDeleting] = useState(false);
  const notesRef = useRef<HTMLTextAreaElement>(null);
  const change: typeof savePicks = (update) => {
    setPhase('edited');
    savePicks(update);
  };

  const building = state.owner?.build.status === 'building' || state.busy === 'build';
  if (building) return <CgProgress line="Building your card" />;

  const set = (patch: Partial<typeof picks>) => change((current) => ({ ...current, ...patch }));
  const choices: CgBuildChoices = {
    memory: picks.memory && host.memoryAvailable,
    connectors: includedConnectors(picks.connectors, connectors.states),
    useAgents: picks.agents,
    agentFiles,
    device: DEVICE_SOURCES
      .filter(({ id }) => picks.device.includes(id) && titles[id]?.length)
      .map(({ id, label }) => ({ source: label, items: titles[id] ?? [] })),
    links: picks.links,
    notes: picks.notes,
    ...(sourcesOn ? { documents: picks.documents, picks } : {}),
  };
  // The card's own failed build always shows on opening, even when the store also carries a notice
  // (a build that failed while this screen was replaced, such as when a first card's profile arrives).
  const lastUnread = state.owner?.build.unreadLinks ?? [];
  const failed = state.owner?.build.status === 'failed' ? buildFailureMessage(state.owner.build.errorCode, lastUnread.length) : null;
  const notice = phase === 'attempted' ? state.notice ?? failed : phase === 'opened' ? failed : null;
  // Lines only for links still in the box; a link to a sign-in site is flagged as soon as it is pasted.
  const unreadLinks = currentUnreadLinks(lastUnread, picks.links);
  const signIn = signInLinks(picks.links, unreadLinks);
  const useNotes = () => {
    notesRef.current?.scrollIntoView?.({ block: 'center', behavior: 'smooth' });
    notesRef.current?.focus({ preventScroll: true });
  };
  const hasAgentFiles = Boolean(agentFiles?.length);
  const agentsRow = host.agentFiles ? (
    <CgRow
      lead={<CgIcon><Monitor className="h-4 w-4" /></CgIcon>}
      title="Agents"
      sub={agentFilesSummary(agentFiles)}
      trailing={<SettingsSwitch label="Agents on this Mac" enabled={picks.agents && hasAgentFiles} disabled={!hasAgentFiles} onChange={(agents) => set({ agents })} />}
    />
  ) : null;
  const memoryRow = host.memoryAvailable ? (
    <CgRow
      helpTarget="grounding-memory"
      lead={<CgIcon tone="violet"><Brain className="h-4 w-4" /></CgIcon>}
      title="Memory"
      trailing={<SettingsSwitch label="Memory" enabled={picks.memory} onChange={(memory) => set({ memory })} />}
    />
  ) : null;
  const documentsRow = sourcesOn ? <DocumentsRow client={store.client} chosen={picks.documents} onChange={(documents) => set({ documents })} /> : null;

  return (
    <>
      {state.stack.length > 1 ? <CgBack onBack={() => store.back()} /> : null}
      <CgHero avatar={<CgAvatar person={host.self} size={72} isSelf />} title={buildTitle(profile)} line={profile?.focus || undefined}>
        {profile ? (
          <button type="button" className="cg-mbtn is-ghost is-danger" disabled={state.busy === 'profile'} onClick={() => setDeleting(true)}>
            <Trash2 className="h-[13px] w-[13px]" aria-hidden="true" />Delete profile
          </button>
        ) : null}
      </CgHero>
      {deleting && profile ? (
        <DeleteProfileDialog
          profile={profile}
          busy={state.busy === 'profile'}
          onCancel={() => setDeleting(false)}
          onDelete={() => {
            void store.deleteProfile(profile.profileId).then((deleted) => {
              setDeleting(false);
              if (!deleted) setPhase('attempted');
            });
          }}
        />
      ) : null}
      {memoryRow || documentsRow ? <CgSection title="Kordi"><CgGroup className="cg-docs-group">{memoryRow}{documentsRow}</CgGroup></CgSection> : null}
      <ConnectorsSection
        access={host.connectors}
        connectors={connectors}
        picked={picks.connectors}
        onPick={(id, on) => change((current) => ({ ...current, connectors: on ? [...new Set([...current.connectors, id])] : current.connectors.filter((item) => item !== id) }))}
      />
      <DeviceRows
        host={host}
        titles={titles}
        setTitles={setTitles}
        blocked={blocked}
        setBlocked={setBlocked}
        included={picks.device}
        setIncluded={(update) => change((current) => ({ ...current, device: update(current.device) }))}
      >
        {agentsRow}
      </DeviceRows>
      <CgSection title="Links">
        <CgGroup>
          <textarea data-help-target="grounding-links" className="cg-textarea" value={picks.links} onChange={(event) => set({ links: event.target.value })} placeholder="Homepage; ORCID; papers" aria-label="Links" />
        </CgGroup>
        <CgUnreadLinks links={unreadLinks} signIn={signIn} onUseNotes={useNotes} />
      </CgSection>
      <CgSection title="Notes">
        <CgGroup>
          <textarea ref={notesRef} data-help-target="grounding-notes" className="cg-textarea" value={picks.notes} onChange={(event) => set({ notes: event.target.value })} placeholder={notesHint(profile?.kind)} aria-label="Notes" />
        </CgGroup>
      </CgSection>
      <div className="cg-actions-center">
        <CgNotice text={notice} />
        <button type="button" data-help-target="grounding-build" className="cg-build-pill" disabled={!canBuildProfile(choices, profile?.focus) || state.busy === 'profile'} onClick={() => {
          if (!requireAiConsent()) return;
          setPhase('attempted');
          void store.build(commonGroundBuildRequest(choices));
        }}>
          Build
        </button>
      </div>
    </>
  );
}
