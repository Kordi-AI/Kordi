ALTER TABLE cloud_support_tickets
    DROP CONSTRAINT cloud_support_tickets_notification_status_check,
    ADD CONSTRAINT cloud_support_tickets_notification_status_check
        CHECK (notification_status IN ('pending', 'sending', 'sent', 'failed')),
    ALTER COLUMN next_notification_attempt_at DROP NOT NULL;

-- Invokers need permission to update the support ticket table.
CREATE FUNCTION kordi_support_requeue_notification(p_ticket_id TEXT)
RETURNS BOOLEAN LANGUAGE sql SECURITY INVOKER AS $$
    WITH requeued AS (
        UPDATE cloud_support_tickets
        SET notification_status = 'pending', notification_attempts = 0,
            next_notification_attempt_at = retry.at, updated_at = retry.at
        FROM (SELECT to_char(statement_timestamp() AT TIME ZONE 'UTC',
                             'YYYY-MM-DD"T"HH24:MI:SS.US"+00:00"') AS at) retry
        WHERE ticket_id = p_ticket_id AND notification_status = 'failed'
          AND notified_at IS NULL
        RETURNING 1
    )
    SELECT EXISTS (SELECT 1 FROM requeued);
$$;
