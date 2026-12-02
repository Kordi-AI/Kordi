import { useState } from 'react';
import { LockKeyhole } from 'lucide-react';
import { memoryCategoryLabel } from '@/features/memory/memoryCategory';
import { decideDisclosure, type DisclosureRequest } from './privateScheduling';

type Props = {
  accountId: string;
  card: DisclosureRequest;
  refresh: () => void;
};

export function ContextDisclosureCard({ accountId, card, refresh }: Props) {
  const [text, setText] = useState(card.draft ?? '');
  const [entries, setEntries] = useState<string[]>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const pending = card.stage === 'request' || card.stage === 'review';
  const until = new Date(card.expiresAt).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });

  async function decide(action: string) {
    if (busy) return;
    setBusy(true);
    setError('');
    const sendsText = action === 'disclose' || action === 'approveHandoff';
    try {
      const response = await decideDisclosure(accountId, card.id, sendsText ? { action, text } : { action });
      setEntries(response.entries);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Could not update this request.');
    } finally {
      setBusy(false);
      refresh();
    }
  }

  function button(label: string, action: string, primary = false, disabled = false) {
    return <button type="button" disabled={busy || disabled} onClick={() => void decide(action)}
      className={`${primary ? 'app-button-primary' : 'app-button-quiet'} rounded-lg px-3 py-1.5 text-xs font-semibold disabled:opacity-50`}>
      {label}
    </button>;
  }

  return <section aria-label="Personal context request"
    className="my-3 ml-8 max-w-[470px] space-y-2 rounded-[14px] border border-[var(--app-divider)] bg-[var(--app-main-muted-bg)] p-4 text-sm">
    <div className="flex items-center gap-2 text-xs"><LockKeyhole size={14} aria-hidden/>Only visible to you</div>
    <h3 className="font-semibold">{card.organizer ? 'Personal context request' : 'Information shared with you'}</h3>
    {card.purpose && <p>{card.purpose}</p>}
    {card.organizer && <p>{card.client} · Requested by {card.requester} · For {card.audience}</p>}
    {card.organizer && pending && <>
      {!card.handoff && <p>{card.dataSource === 'profile' ? 'Profile fields' : 'Saved memories'} · {card.categories.map(c => memoryCategoryLabel(c) ?? c).join(', ')}</p>}
      <p className="text-xs">Permission ends at {until}</p>
    </>}
    {card.organizer && card.stage === 'request' && <div>
      {button('Allow one private review', 'allow', true)}
      {button('Write a response myself', 'manual')}
    </div>}
    {card.organizer && card.stage === 'review' && <>
      {entries?.length === 0 && <p>No matching saved information. You can write a response below.</p>}
      {entries && entries.length > 0 && <details open>
        <summary>Personal context · only visible to you</summary>
        {entries.map((entry, i) => <button className="block py-1 text-left underline" type="button" key={i} onClick={() => setText(entry)}>{entry}</button>)}
      </details>}
      <label className="block">Exact text to share with {card.audience}
        <textarea className="mt-1 block w-full rounded border bg-transparent p-2" maxLength={2000} value={text} onChange={e => setText(e.target.value)}/>
      </label>
      {button('Share approved text', card.handoff ? 'approveHandoff' : 'disclose', true, !text.trim())}
      {!card.handoff && button('Review saved context', 'allow')}
    </>}
    {card.result && <p className="whitespace-pre-wrap">{card.result}</p>}
    {card.stage === 'sent' && <p>{card.organizer ? `Shared with ${card.audience}` : `Available here until ${until}`}</p>}
    {card.stage === 'expired' && <p>Permission expired</p>}
    {card.stage === 'stopped' && <p>Request stopped</p>}
    {card.organizer && pending && button('Decline', card.handoff ? 'declineHandoff' : 'stop')}
    {card.canStop && button('Stop access', 'stop')}
    {error && <p role="alert">{error}</p>}
    {card.organizer && card.history.length > 0 && <details>
      <summary>Access history</summary>
      {card.history.map((e, i) => <p key={i}>{new Date(e.at).toLocaleString()} · {e.description}</p>)}
    </details>}
  </section>;
}
