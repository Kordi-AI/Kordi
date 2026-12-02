-- An agent changing the recipient of private context needs its owner's decision.
-- A request only names a chat message; the draft stays out of message history.
CREATE TABLE cloud_private_agent_handoffs (
    id UUID PRIMARY KEY,
    parent_run TEXT NOT NULL REFERENCES cloud_agent_fallback_runs(run_id) ON DELETE CASCADE,
    source_id UUID NOT NULL REFERENCES cloud_chat_messages(message_id) ON DELETE CASCADE,
    logical_id TEXT NOT NULL,
    owner_id TEXT NOT NULL REFERENCES cloud_accounts(account_id) ON DELETE CASCADE,
    target_agent TEXT NOT NULL,
    request_key TEXT NOT NULL,
    UNIQUE(parent_run,request_key),
    target_owner TEXT NOT NULL REFERENCES cloud_accounts(account_id) ON DELETE CASCADE,
    purpose TEXT NOT NULL,
    draft TEXT NOT NULL,
    stage TEXT NOT NULL DEFAULT 'review' CHECK (stage IN ('review','sent','stopped')),
    approved_text TEXT,
    decided_at TIMESTAMPTZ,
    expires_at TIMESTAMPTZ NOT NULL DEFAULT (now() + interval '30 minutes')
);

-- Rebuild undelivered shared-turn notes using the current profile policy.
UPDATE cloud_agent_fallback_runs r SET turn_identity=NULL
FROM cloud_chat_conversations c WHERE c.legacy_session_id=r.session_id
AND c.kind IN ('group','direct') AND r.status IN ('queued','leased','running')
AND r.turn_identity IS NOT NULL;
