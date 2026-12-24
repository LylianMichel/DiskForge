-- Proposed Ultimate DB version 1 (distinct from legacy per-file version 1).
-- Staging only. No execution from legacy application or renderer.
CREATE TABLE ultimate_schema (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    format TEXT NOT NULL CHECK (format = 'diskforge-ultimate-v1'),
    scan_cache_version INTEGER NOT NULL CHECK (scan_cache_version = 1),
    transfer_journal_version INTEGER NOT NULL CHECK (transfer_journal_version = 1)
) STRICT;
INSERT INTO ultimate_schema VALUES (1, 'diskforge-ultimate-v1', 1, 1);

-- The legacy scan schema is installed by the migration runner unchanged.
CREATE TABLE transfers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source TEXT NOT NULL,
    destination TEXT NOT NULL,
    total_bytes INTEGER NOT NULL CHECK (total_bytes >= 0),
    copied_bytes INTEGER NOT NULL CHECK (copied_bytes >= 0 AND copied_bytes <= total_bytes),
    status TEXT NOT NULL CHECK (status IN ('planned','copying','verified','published','interrupted','failed','verified_unpublished')),
    partial_name TEXT,
    sha256 TEXT,
    error TEXT,
    updated_at INTEGER NOT NULL
) STRICT;
