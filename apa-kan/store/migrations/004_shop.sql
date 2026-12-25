-- Additive and portable between PostgreSQL and SQLite. Terms and receipts are
-- frozen snapshots, never foreign keys to mutable character data.
CREATE TABLE IF NOT EXISTS shop_packs (
    scope TEXT NOT NULL, sku TEXT NOT NULL, version BIGINT NOT NULL,
    body TEXT NOT NULL, visible TEXT, PRIMARY KEY(scope,sku)
);
CREATE TABLE IF NOT EXISTS shop_orders (
    scope TEXT NOT NULL, id TEXT NOT NULL, buyer TEXT NOT NULL, intent TEXT NOT NULL,
    session_id TEXT, payment_id TEXT, pending BOOLEAN NOT NULL, body TEXT NOT NULL,
    PRIMARY KEY(scope,id), UNIQUE(scope,buyer,intent),
    UNIQUE(scope,session_id), UNIQUE(scope,payment_id)
);
CREATE INDEX IF NOT EXISTS shop_pending ON shop_orders(scope,pending);
CREATE TABLE IF NOT EXISTS shop_events (
    scope TEXT NOT NULL, event_id TEXT NOT NULL, body TEXT NOT NULL,
    done BOOLEAN NOT NULL DEFAULT FALSE, PRIMARY KEY(scope,event_id)
);
-- A real instance can have exactly one immutable purchase origin. Demo
-- instances live exclusively in receipts and cannot enter tile_instances.
CREATE TABLE IF NOT EXISTS shop_bindings (
    instance_id BIGINT PRIMARY KEY REFERENCES tile_instances(instance_id),
    scope TEXT NOT NULL, order_id TEXT NOT NULL, ordinal INTEGER NOT NULL,
    granted_at BIGINT NOT NULL, UNIQUE(scope,order_id,ordinal),
    FOREIGN KEY(scope,order_id) REFERENCES shop_orders(scope,id)
);
-- Demo copies have distinct numbers across receipts without minting any
-- real tiles. A rollback also rolls the allocation back.
CREATE TABLE IF NOT EXISTS shop_demo_sequence (
    scope TEXT PRIMARY KEY, last_id BIGINT NOT NULL CHECK (last_id > 0)
);
