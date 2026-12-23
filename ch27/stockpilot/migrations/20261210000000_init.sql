CREATE TABLE products (
    sku           TEXT PRIMARY KEY CHECK (length(sku) BETWEEN 3 AND 20),
    name          TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    price_cents   INTEGER NOT NULL CHECK (price_cents >= 0),
    reorder_level INTEGER NOT NULL DEFAULT 5 CHECK (reorder_level >= 0),
    on_hand       INTEGER NOT NULL DEFAULT 0 CHECK (on_hand >= 0),
    created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE movements (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    sku        TEXT NOT NULL REFERENCES products (sku) ON DELETE CASCADE,
    delta      INTEGER NOT NULL CHECK (delta <> 0),
    reason     TEXT NOT NULL CHECK (reason IN ('receive', 'ship', 'adjust')),
    note       TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX movements_by_sku ON movements (sku, id);
