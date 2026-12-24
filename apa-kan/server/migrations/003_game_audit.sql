-- A derived, disposable snapshot. Never consulted for transaction admission.
CREATE TABLE ododo_game_audit_v1 (
    stream_id TEXT PRIMARY KEY,
    next_seq BIGINT NOT NULL,
    head_hash TEXT NOT NULL,
    game_view JSONB NOT NULL,
    checked_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
