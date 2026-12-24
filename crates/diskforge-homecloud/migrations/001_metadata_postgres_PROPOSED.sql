-- PROPOSITION ONLY, not executed or wired to a PostgreSQL service.
-- Metadata accounts are opaque references, not persisted auth credentials.
BEGIN;
CREATE TABLE metadata_accounts (
    id text PRIMARY KEY
);
CREATE TABLE folders (
    id text PRIMARY KEY,
    owner text NOT NULL REFERENCES metadata_accounts(id),
    parent text,
    label text NOT NULL,
    label_key text NOT NULL,
    UNIQUE (id, owner),
    UNIQUE (owner, parent, label_key),
    FOREIGN KEY (parent, owner) REFERENCES folders(id, owner),
    CHECK (parent IS NULL OR parent <> id)
);
CREATE UNIQUE INDEX root_label_unique ON folders(owner, label_key) WHERE parent IS NULL;
CREATE TABLE files (
    id text PRIMARY KEY,
    folder text NOT NULL REFERENCES folders(id),
    label text NOT NULL,
    label_key text NOT NULL,
    size_bytes bigint CHECK (size_bytes IS NULL OR (size_bytes >= 0 AND size_bytes <= 9007199254740991)),
    UNIQUE (folder, label_key)
);
CREATE TABLE versions (
    id text PRIMARY KEY,
    file_id text NOT NULL REFERENCES files(id),
    blob_id text NOT NULL UNIQUE,
    hash_label text CHECK (hash_label IS NULL OR length(hash_label) = 64)
);
CREATE TABLE metadata_schema_version (version integer PRIMARY KEY CHECK (version = 1));
INSERT INTO metadata_schema_version VALUES (1);
COMMIT;
-- Future: least-privilege role, real account auth references, transaction
-- policy and RLS/security review before migration on a real database.
