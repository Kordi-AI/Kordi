-- Decisions stay outside the canonical group message stream.
CREATE TABLE cloud_private_scheduling (
    request_id UUID PRIMARY KEY,
    source_id UUID NOT NULL UNIQUE REFERENCES cloud_chat_messages(message_id) ON DELETE CASCADE,
    logical_id TEXT NOT NULL,
    conversation_id UUID NOT NULL REFERENCES cloud_chat_conversations(conversation_id) ON DELETE CASCADE,
    owner_id TEXT NOT NULL REFERENCES cloud_accounts(account_id) ON DELETE CASCADE,
    recipient_id TEXT NOT NULL REFERENCES cloud_accounts(account_id) ON DELETE CASCADE,
    duration INTEGER NOT NULL CHECK (duration BETWEEN 5 AND 480),
    proposed TIMESTAMPTZ[] NOT NULL,
    candidates TIMESTAMPTZ[] NOT NULL DEFAULT '{}',
    chosen TIMESTAMPTZ,
    stage TEXT NOT NULL DEFAULT 'request' CHECK (stage IN ('request','review','waiting','ready','sent','stopped','declined')),
    shared BOOLEAN NOT NULL DEFAULT FALSE,
    events JSONB NOT NULL DEFAULT '[]',
    expires_at TIMESTAMPTZ NOT NULL DEFAULT (now() + interval '30 minutes'),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (owner_id <> recipient_id)
);
CREATE INDEX cloud_private_scheduling_owner ON cloud_private_scheduling(conversation_id,owner_id);
CREATE INDEX cloud_private_scheduling_recipient ON cloud_private_scheduling(conversation_id,recipient_id);
