CREATE TABLE agent_runs (
    run_id TEXT PRIMARY KEY REFERENCES runs(id),
    state_json TEXT NOT NULL,
    finished INTEGER NOT NULL DEFAULT 0
);
