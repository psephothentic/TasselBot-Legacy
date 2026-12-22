CREATE TABLE teammates (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    avatar TEXT NOT NULL,
    role TEXT NOT NULL,
    instructions TEXT NOT NULL,
    marker_enabled INTEGER NOT NULL CHECK (marker_enabled IN (0, 1)),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1))
);

CREATE TABLE conversations (
    id TEXT PRIMARY KEY,
    teammate_id TEXT NOT NULL REFERENCES teammates(id),
    title TEXT NOT NULL,
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    updated_at TEXT NOT NULL
);
CREATE INDEX conversations_teammate_updated ON conversations(teammate_id, updated_at DESC, id);

CREATE TABLE conversation_messages (
    position INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    conversation_id TEXT NOT NULL REFERENCES conversations(id),
    role TEXT NOT NULL CHECK (role IN ('user', 'assistant')),
    parts_json TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('streaming', 'completed', 'failed', 'cancelled', 'interrupted')),
    input_id TEXT REFERENCES conversation_messages(id),
    replaces_id TEXT REFERENCES conversation_messages(id),
    revision INTEGER NOT NULL DEFAULT 0,
    attribution_json TEXT,
    error TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX conversation_transcript ON conversation_messages(conversation_id, position);
CREATE UNIQUE INDEX conversation_single_generation ON conversation_messages(conversation_id) WHERE status = 'streaming';

CREATE TABLE conversation_objectives (
    objective_id TEXT PRIMARY KEY REFERENCES objectives(id),
    conversation_id TEXT NOT NULL REFERENCES conversations(id)
);
CREATE INDEX conversation_objective_lookup ON conversation_objectives(conversation_id);
CREATE INDEX conversation_message_attempts ON conversation_messages(input_id, position DESC);
CREATE INDEX teammate_objective_activity ON objectives(agent_id, status);
