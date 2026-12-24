-- Local isolated test adapter only. No password, secret or file payload.
CREATE TABLE metadata_accounts (
    id TEXT PRIMARY KEY NOT NULL
);
CREATE TABLE folders (
    id TEXT PRIMARY KEY NOT NULL,
    owner TEXT NOT NULL REFERENCES metadata_accounts(id),
    parent TEXT,
    label TEXT NOT NULL,
    label_key TEXT NOT NULL,
    UNIQUE (id, owner),
    UNIQUE (owner, parent, label_key),
    FOREIGN KEY (parent, owner) REFERENCES folders(id, owner),
    CHECK (parent IS NULL OR parent <> id)
);
CREATE UNIQUE INDEX root_label_unique ON folders(owner, label_key) WHERE parent IS NULL;
CREATE TABLE files (
    id TEXT PRIMARY KEY NOT NULL,
    folder TEXT NOT NULL REFERENCES folders(id),
    label TEXT NOT NULL,
    label_key TEXT NOT NULL,
    size_bytes INTEGER CHECK (size_bytes IS NULL OR (size_bytes >= 0 AND size_bytes <= 9007199254740991)),
    UNIQUE (folder, label_key)
);
CREATE TABLE versions (
    id TEXT PRIMARY KEY NOT NULL,
    file_id TEXT NOT NULL REFERENCES files(id),
    blob_id TEXT NOT NULL UNIQUE,
    hash_label TEXT,
    CHECK (hash_label IS NULL OR length(hash_label) = 64)
);
PRAGMA user_version = 1;
