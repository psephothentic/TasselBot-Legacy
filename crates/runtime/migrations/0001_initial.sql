CREATE TABLE objectives (
    id TEXT PRIMARY KEY,
    client_request_id TEXT NOT NULL UNIQUE,
    owner_id TEXT NOT NULL,
    agent_id TEXT NOT NULL,
    request TEXT NOT NULL,
    success_conditions_json TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('active', 'completed', 'failed', 'cancelled')),
    current_run_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE runs (
    id TEXT PRIMARY KEY,
    objective_id TEXT NOT NULL REFERENCES objectives(id),
    parent_run_id TEXT REFERENCES runs(id),
    status TEXT NOT NULL CHECK (status IN (
        'draft', 'queued', 'planning', 'ready', 'running', 'waiting_for_approval',
        'retry_wait', 'verifying', 'needs_review', 'blocked', 'pausing', 'paused',
        'cancelling', 'completed', 'failed', 'cancelled'
    )),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    checkpoint_id TEXT,
    worker_id TEXT,
    fencing_token INTEGER NOT NULL DEFAULT 0 CHECK (fencing_token >= 0),
    background_authorized INTEGER NOT NULL DEFAULT 0 CHECK (background_authorized IN (0, 1)),
    paused_from TEXT,
    outcome TEXT,
    error TEXT,
    tool_budget_remaining INTEGER NOT NULL DEFAULT 8 CHECK (tool_budget_remaining >= 0)
);

CREATE TABLE run_events (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id TEXT NOT NULL REFERENCES runs(id),
    event_type TEXT NOT NULL,
    occurred_at TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    worker_id TEXT,
    fencing_token INTEGER
);
CREATE INDEX run_events_run_sequence ON run_events(run_id, sequence);

CREATE TABLE checkpoints (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES runs(id),
    schema_version INTEGER NOT NULL,
    state_json TEXT NOT NULL,
    last_event_sequence INTEGER NOT NULL,
    budget_json TEXT NOT NULL,
    unresolved_effects_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX checkpoints_run_created ON checkpoints(run_id, created_at DESC);

CREATE TABLE worker_leases (
    run_id TEXT PRIMARY KEY REFERENCES runs(id),
    owner_id TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    fencing_token INTEGER NOT NULL CHECK (fencing_token > 0),
    acquired_at TEXT NOT NULL
);

CREATE TABLE capability_grants (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES runs(id),
    capability TEXT NOT NULL,
    resource_scope TEXT NOT NULL,
    created_at TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    revoked_at TEXT
);
CREATE INDEX capability_grants_lookup ON capability_grants(run_id, capability, resource_scope, expires_at);

CREATE TABLE approvals (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES runs(id),
    step_id TEXT NOT NULL,
    call_id TEXT NOT NULL,
    tool_id TEXT NOT NULL,
    capability TEXT NOT NULL,
    target_resource TEXT NOT NULL,
    args_json TEXT NOT NULL,
    args_digest TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('requested', 'allowed', 'denied', 'expired', 'revoked')),
    created_at TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    decided_at TEXT,
    UNIQUE(run_id, step_id, call_id, args_digest)
);
CREATE INDEX approvals_lookup ON approvals(run_id, call_id, args_digest, status, expires_at);

CREATE TABLE dispatch_intents (
    dispatch_id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES runs(id),
    step_id TEXT NOT NULL,
    call_id TEXT NOT NULL,
    tool_id TEXT NOT NULL,
    capability TEXT NOT NULL,
    args_json TEXT NOT NULL,
    args_digest TEXT NOT NULL,
    target_resource TEXT NOT NULL,
    grant_or_approval_id TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('authorized', 'dispatching', 'completed', 'failed', 'not_started', 'unknown')),
    permit_id TEXT NOT NULL,
    permit_signature TEXT NOT NULL,
    permit_expires_at TEXT NOT NULL,
    permit_revoked_at TEXT,
    permit_consumed_at TEXT,
    fencing_token INTEGER NOT NULL CHECK (fencing_token > 0),
    idempotency_key TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(run_id, step_id, call_id)
);
CREATE INDEX dispatch_intents_run_status ON dispatch_intents(run_id, status);

CREATE TABLE dispatch_results (
    dispatch_id TEXT PRIMARY KEY REFERENCES dispatch_intents(dispatch_id),
    outcome TEXT NOT NULL CHECK (outcome IN ('completed', 'failed', 'not_started', 'unknown')),
    effect_state TEXT NOT NULL CHECK (effect_state IN ('none', 'not_started', 'in_flight', 'confirmed', 'failed', 'unknown')),
    output_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE runtime_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
