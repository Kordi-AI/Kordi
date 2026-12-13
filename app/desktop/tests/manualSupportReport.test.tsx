import assert from 'node:assert/strict';
import { test, type TestContext } from 'node:test';

import React, { act } from 'react';
import { createRoot } from 'react-dom/client';

import type {
  CloudSupportTicketInput,
  CloudSupportTicketResult,
} from '../src/features/cloud/supportClient';
import { SupportReportDialog } from '../src/features/support/SupportReportDialog';
import { installDom, setTextControlValue } from './helpers/supportReportDom';

const draft = {
  subject: '  Session failed  ',
  description: '  The send action never completed.  ',
};

async function openManualReport(testContext: TestContext, loseFirstResponse = false) {
  const installed = installDom();
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  testContext.after(async () => {
    await act(async () => root.unmount());
    host.remove();
    installed.restore();
  });

  const attempts: CloudSupportTicketInput[] = [];
  const tickets = new Map<string, { input: CloudSupportTicketInput; result: CloudSupportTicketResult }>();
  await act(async () => {
    root.render(
      <SupportReportDialog
        sessionId="session:support"
        onDismiss={() => undefined}
        onSubmit={async (input) => {
          attempts.push(input);
          const existing = tickets.get(input.clientSubmissionId);
          if (existing) return { ...existing.result, created: false };

          const result = {
            ticketId: `ticket:${tickets.size + 1}`,
            status: 'received' as const,
            createdAt: '2026-08-04T12:00:00.000Z',
            created: true,
          };
          tickets.set(input.clientSubmissionId, { input, result });
          if (loseFirstResponse && attempts.length === 1) throw new Error('Response lost');
          return result;
        }}
      />,
    );
  });

  const dialog = document.querySelector('[role="dialog"]');
  assert.ok(dialog);

  const button = (label: string) => {
    const match = Array.from(dialog.querySelectorAll('button'))
      .find((candidate) => candidate.textContent?.trim() === label);
    assert.ok(match, `Expected button: ${label}`);
    return match;
  };
  const click = async (label: string) => {
    await act(async () => button(label).click());
  };
  const fill = async (selector: string, value: string) => {
    const control = dialog.querySelector<HTMLInputElement | HTMLTextAreaElement>(selector);
    assert.ok(control);
    await act(async () => {
      control.focus();
      setTextControlValue(control, value);
    });
  };
  const approveAndSend = async () => {
    const approval = dialog.querySelector<HTMLInputElement>('input[type="checkbox"]');
    assert.ok(approval);
    assert.equal(approval.checked, false);
    assert.equal(button('Allow and send').disabled, true);
    await act(async () => approval.click());
    await click('Allow and send');
  };

  await fill('input[placeholder="Brief summary"]', draft.subject);
  await fill('textarea', draft.description);
  await click('Review report');
  return { attempts, tickets, dialog, click, fill, approveAndSend };
}

test('a first manual report is saved after approval and shows its ticket', async (testContext) => {
  const report = await openManualReport(testContext);
  assert.equal(report.attempts.length, 0);

  await report.approveAndSend();

  assert.equal(report.attempts.length, 1);
  const input = report.attempts[0];
  assert.match(input.clientSubmissionId, /^desktop:.+/);
  assert.equal(input.subject, draft.subject.trim());
  assert.equal(input.description, draft.description.trim());
  assert.deepEqual(input.consent, { reportSubmission: true, diagnostics: false });
  assert.equal(input.diagnostics, undefined);
  assert.match(report.dialog.textContent ?? '', /Report received.*Reference: ticket:1/s);
});

test('retrying the same reviewed manual report recovers the original ticket', async (testContext) => {
  const report = await openManualReport(testContext, true);
  await report.approveAndSend();
  assert.match(report.dialog.textContent ?? '', /Response lost/);

  await report.click('Back');
  await report.fill('textarea', draft.description.trim());
  await report.click('Review report');
  await report.approveAndSend();

  assert.equal(report.attempts.length, 2);
  assert.deepEqual(report.attempts[1], report.attempts[0]);
  assert.equal(report.tickets.size, 1);
  assert.match(report.dialog.textContent ?? '', /Report received.*Reference: ticket:1/s);
});

test('editing and approving a manual report after a lost response saves a new ticket', async (testContext) => {
  const report = await openManualReport(testContext, true);
  await report.approveAndSend();
  assert.match(report.dialog.textContent ?? '', /Response lost/);

  const revisedDescription = 'Sending completes, but the message never appears in the session.';
  await report.click('Back');
  await report.fill('textarea', revisedDescription);
  await report.click('Review report');
  assert.ok(report.dialog.textContent?.includes(revisedDescription));
  await report.approveAndSend();

  assert.equal(report.attempts.length, 2);
  const [first, revised] = report.attempts;
  assert.notEqual(revised.clientSubmissionId, first.clientSubmissionId);
  assert.equal(report.tickets.size, 2);
  assert.equal(report.tickets.get(first.clientSubmissionId)?.input.description, draft.description.trim());
  assert.equal(report.tickets.get(revised.clientSubmissionId)?.input.description, revisedDescription);
  assert.match(report.dialog.textContent ?? '', /Report received.*Reference: ticket:2/s);
});
