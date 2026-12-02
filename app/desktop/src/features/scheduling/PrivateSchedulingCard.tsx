import { useState } from 'react';
import {
  CalendarDays,
  ChevronRight,
  Clock3,
  LockKeyhole,
  UsersRound,
} from 'lucide-react';
import { changeRequest, type PrivateRequest } from './privateScheduling';

const timeLabel = (value: string) =>
  new Date(value).toLocaleString(undefined, {
    weekday: 'short',
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
    timeZoneName: 'short',
  });
const primary =
  'app-button-primary rounded-[8px] px-3 py-1.5 text-xs font-semibold disabled:opacity-50';
const secondary =
  'app-button-quiet rounded-[8px] px-3 py-1.5 text-xs font-medium disabled:opacity-50';

export function PrivateSchedulingCard({
  card,
  accountId,
  refresh,
}: {
  card: PrivateRequest;
  accountId: string;
  refresh: () => void;
}) {
  const [manual, setManual] = useState(false);
  const [fields, setFields] = useState(['', '']);
  const [prefs, setPrefs] = useState<string[]>();
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [choice, setChoice] = useState('');
  const owner = card.organizer;
  const initial = card.stage === 'request' && owner;
  const review = card.stage === 'review' && owner;
  const pick = card.stage === 'waiting' && !owner;
  const publish = card.stage === 'ready' && owner;
  const active = ['request', 'review', 'waiting', 'ready'].includes(card.stage);
  async function act(action: string, extra: object = {}) {
    if (busy) return;
    setBusy(true);
    setError('');
    try {
      const response = await changeRequest(accountId, card.id, {
        action,
        ...extra,
      });
      if (action === 'inspect') setPrefs(response.preferences ?? []);
      else {
        setManual(false);
        refresh();
      }
    } catch (e) {
      setError(
        e instanceof Error ? e.message : 'Could not update this request.',
      );
      refresh();
    } finally {
      setBusy(false);
    }
  }
  const title = {
    request: 'Use your scheduling preferences?',
    review: 'Share these two times?',
    waiting: owner
      ? `Waiting for ${card.recipientName}`
      : 'Which time works for you?',
    ready: owner ? 'Share the agreed time?' : 'Time approved',
    sent: 'Agreed time sent',
    stopped: 'Request stopped',
    expired: 'Permission expired',
    declined: 'Request declined',
  }[card.stage];
  const button = (
    text: string,
    run: () => void,
    main = false,
    disabled = false,
  ) => (
    <button
      type="button"
      className={main ? primary : secondary}
      disabled={busy || disabled}
      onClick={run}
    >
      {text}
    </button>
  );
  return (
    <section
      aria-label="Private scheduling request"
      className="my-3 ml-8 max-w-[470px] rounded-[14px] border p-4 text-[13px] leading-5"
      style={{
        borderColor: 'var(--app-divider)',
        background: 'var(--app-main-muted-bg)',
        color: 'var(--utility-foreground)',
      }}
    >
      <div className="mb-2 flex items-center gap-1.5 text-xs font-semibold text-[var(--utility-muted-text)]">
        <LockKeyhole size={13} /> Only visible to you · Your Kordi
      </div>
      <h3 className="text-[15px] font-semibold">{title}</h3>
      <p className="mt-1 text-[var(--utility-muted-text)]">
        {initial
          ? `Your Kordi can use your saved preferences to suggest two times for a ${card.duration}-minute meeting with ${card.recipientName}.`
          : `${card.duration}-minute meeting · ${owner ? card.recipientName : card.ownerName}`}
      </p>
      {initial && (
        <div
          className="my-3 border-y py-1 text-xs"
          style={{ borderColor: 'var(--app-divider)' }}
        >
          <details
            className="group"
            onToggle={(e) => {
              if (e.currentTarget.open && !prefs) void act('inspect');
            }}
          >
            <summary className="flex cursor-pointer list-none items-center gap-2.5 rounded py-1.5 focus-visible:outline-2 [&::-webkit-details-marker]:hidden">
              <LockKeyhole aria-hidden size={14} />
              <span className="flex-1">
                <strong>Private to your Kordi</strong> · Scheduling preferences
              </span>
              <ChevronRight
                aria-hidden
                size={14}
                strokeWidth={1.6}
                className="group-open:rotate-90 motion-safe:transition-transform"
              />
            </summary>
            <div className="pl-6 pb-1">
              {prefs?.length
                ? prefs.map((p, i) => <p key={i}>{p}</p>)
                : prefs
                  ? 'No eligible saved preferences. Enter times yourself.'
                  : 'Loading preferences…'}
            </div>
          </details>
          <div className="flex items-center gap-2.5 py-1.5">
            <UsersRound size={14} />
            <span>
              <strong>{card.recipientName} receives</strong> · Two candidate
              times
            </span>
          </div>
          <div className="flex items-center gap-2.5 py-1.5">
            <CalendarDays size={14} />
            <span>
              <strong>{card.groupTitle} receives</strong> · Only the time you
              both approve
            </span>
          </div>
          <div className="flex items-center gap-2.5 py-1.5">
            <Clock3 size={14} />
            <span>
              <strong>Permission ends</strong> · {timeLabel(card.expiresAt)}
            </span>
          </div>
        </div>
      )}
      {manual && (initial || review) && (
        <fieldset className="my-2 space-y-1">
          <legend>Two times in your local time zone</legend>
          {fields.map((v, i) => (
            <input
              key={i}
              aria-label={`Candidate time ${i + 1}`}
              type="datetime-local"
              className="block rounded border bg-transparent px-2 py-1"
              value={v}
              onChange={(e) =>
                setFields(fields.map((x, j) => (i === j ? e.target.value : x)))
              }
            />
          ))}
        </fieldset>
      )}
      {review && !manual && (
        <ul className="my-2 list-disc pl-5">
          {card.candidates.map((x) => (
            <li key={x}>{timeLabel(x)}</li>
          ))}
        </ul>
      )}
      {pick && (
        <fieldset className="mt-3">
          <legend>Choose one to share in {card.groupTitle}</legend>
          {card.candidates.map((x) => (
            <label className="my-1 flex gap-2" key={x}>
              <input
                type="radio"
                name={card.id}
                checked={choice === x}
                onChange={() => setChoice(x)}
              />
              {timeLabel(x)}
            </label>
          ))}
        </fieldset>
      )}
      {card.chosen && ['ready', 'sent'].includes(card.stage) && (
        <p className="my-2">
          {timeLabel(card.chosen)} · {card.duration} minutes
        </p>
      )}
      <div className="mt-3 flex flex-wrap gap-2">
        {initial &&
          !manual &&
          button(
            'Allow once',
            () =>
              void act('allow', {
                zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
              }),
            true,
          )}
        {review &&
          !manual &&
          button(
            `Share with ${card.recipientName}`,
            () => void act('share'),
            true,
          )}
        {manual &&
          (initial || review) &&
          button(
            'Review times',
            () =>
              void act('manual', {
                times: fields.map((x) => new Date(x).toISOString()),
              }),
            true,
            fields.some((x) => !Number.isFinite(Date.parse(x))),
          )}
        {(initial || review) &&
          button(manual ? 'Back' : 'Enter times myself', () =>
            setManual(!manual),
          )}
        {pick &&
          button(
            `Approve for ${card.groupTitle}`,
            () => void act('choose', { time: choice }),
            true,
            !choice,
          )}
        {pick && button('Decline', () => void act('decline'))}
        {publish &&
          button(`Send to ${card.groupTitle}`, () => void act('publish'), true)}
        {owner &&
          active &&
          button(initial ? 'Decline' : 'Stop request', () => void act('stop'))}
      </div>
      {error && (
        <p role="alert" className="mt-2">
          {error}
        </p>
      )}
      {owner && card.history.length > 0 && (
        <details className="mt-3 text-xs">
          <summary className="cursor-pointer">Access history</summary>
          <ul className="mt-1 space-y-1">
            {card.history.map((e, i) => (
              <li key={i}>
                {timeLabel(e.at)} · {e.description}
              </li>
            ))}
          </ul>
        </details>
      )}
    </section>
  );
}
