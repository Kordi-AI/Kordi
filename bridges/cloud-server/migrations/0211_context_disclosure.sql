-- Personal disclosure decisions and drafts stay outside the chat transcript.
CREATE TABLE cloud_context_requests (
    request_id UUID PRIMARY KEY,
    source_id UUID NOT NULL REFERENCES cloud_chat_messages(message_id) ON DELETE CASCADE,
    logical_id TEXT NOT NULL,
    conversation_id UUID NOT NULL REFERENCES cloud_chat_conversations(conversation_id) ON DELETE CASCADE,
    owner_id TEXT NOT NULL REFERENCES cloud_accounts(account_id) ON DELETE CASCADE,
    recipient_id TEXT NOT NULL REFERENCES cloud_accounts(account_id) ON DELETE CASCADE,
    purpose TEXT NOT NULL,
    categories TEXT[] NOT NULL,
    client_id TEXT NOT NULL,
    audience TEXT NOT NULL CHECK (audience IN ('member','conversation')),
    data_source TEXT NOT NULL CHECK (data_source IN ('memory','profile')),
    original_members TEXT[] NOT NULL,
    stage TEXT NOT NULL DEFAULT 'request' CHECK (stage IN ('request','review','sent','stopped')),
    approved_text TEXT,
    events JSONB NOT NULL DEFAULT '[]',
    expires_at TIMESTAMPTZ NOT NULL DEFAULT (now() + interval '30 minutes'),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (owner_id <> recipient_id OR audience='conversation'),
    UNIQUE (source_id, owner_id, client_id, purpose, categories, data_source, audience, recipient_id)
);
CREATE INDEX cloud_context_requests_conversation ON cloud_context_requests(conversation_id);
