CREATE TABLE IF NOT EXISTS ranked_pool (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    version BIGINT NOT NULL,
    snapshot TEXT NOT NULL
);
INSERT INTO ranked_pool (id, version, snapshot) VALUES (1, 0, '{}') ON CONFLICT (id) DO NOTHING;

CREATE TABLE IF NOT EXISTS ranked_results (
    game_id TEXT PRIMARY KEY,
    score TEXT NOT NULL
);
