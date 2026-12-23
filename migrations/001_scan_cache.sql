-- Durable cache of a single, complete scan; no file content or privileges.
CREATE TABLE scan_cache (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    root TEXT NOT NULL CHECK (length(CAST(root AS BLOB)) BETWEEN 1 AND 32768),
    scanned_at INTEGER NOT NULL CHECK (scanned_at BETWEEN 0 AND 253402300800),
    entry_count INTEGER NOT NULL CHECK (entry_count BETWEEN 0 AND 250000)
) STRICT;

CREATE TABLE scan_cache_entry (
    path TEXT PRIMARY KEY NOT NULL CHECK (length(CAST(path AS BLOB)) BETWEEN 1 AND 32768),
    cache_id INTEGER NOT NULL DEFAULT 1 REFERENCES scan_cache(id) ON DELETE CASCADE CHECK (cache_id = 1),
    kind INTEGER NOT NULL CHECK (kind IN (0, 1)),
    size INTEGER CHECK (size BETWEEN 0 AND 9007199254740991),
    mtime INTEGER CHECK (mtime BETWEEN 0 AND 253402300800),
    CHECK ((kind = 0 AND size IS NOT NULL) OR (kind = 1 AND size IS NULL))
) STRICT;
