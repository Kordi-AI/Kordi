# Support notification recovery

A support ticket receipt has `status = 'received'` once the report is saved.
The separate `notificationStatus` field tracks email delivery. After eight
attempts, an SMTP failure or an expired delivery claim changes that field to
`failed`. An expired claim may have reached SMTP before the worker stopped.

Use the approved operator database access path to inspect failed notifications.
The last recorded error stays on the ticket. Check the support inbox before
requeuing an interrupted delivery.

```sql
SELECT ticket_id, notification_attempts, notification_error
FROM cloud_support_tickets
WHERE notification_status = 'failed';
```

After mail delivery is restored, requeue one failed notification by ticket ID.
The database caller must have permission to update support tickets.

```sql
SELECT kordi_support_requeue_notification('<ticket_id>');
```

`true` means the worker can pick the existing ticket up with a fresh attempt
budget. Active, sent, and unknown ticket IDs return `false`.
