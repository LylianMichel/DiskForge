-- Dedicated PostgreSQL authority foundation; never executed on the desktop.
CREATE TABLE homecloud.metadata_accounts (
    id text PRIMARY KEY CHECK(id ~ '^[A-Za-z0-9_-]{1,64}$')
);
CREATE TABLE homecloud.folders (
    id text PRIMARY KEY CHECK(id ~ '^[A-Za-z0-9_-]{1,64}$'),
    owner text NOT NULL REFERENCES homecloud.metadata_accounts(id),
    parent text,
    label text NOT NULL CHECK(label ~ '^[A-Za-z0-9_-][A-Za-z0-9_.-]{0,254}$' AND right(label,1)<>'.'),
    label_key text NOT NULL CHECK(label_key=lower(label COLLATE "C")),
    UNIQUE(id,owner),
    UNIQUE(owner,parent,label_key),
    FOREIGN KEY(parent,owner) REFERENCES homecloud.folders(id,owner),
    CHECK(parent IS NULL OR parent<>id)
);
CREATE UNIQUE INDEX root_label_unique ON homecloud.folders(owner,label_key) WHERE parent IS NULL;
CREATE TABLE homecloud.files (
    id text PRIMARY KEY CHECK(id ~ '^[A-Za-z0-9_-]{1,64}$'),
    folder text NOT NULL REFERENCES homecloud.folders(id),
    label text NOT NULL CHECK(label ~ '^[A-Za-z0-9_-][A-Za-z0-9_.-]{0,254}$' AND right(label,1)<>'.'),
    label_key text NOT NULL CHECK(label_key=lower(label COLLATE "C")),
    size_bytes bigint CHECK(size_bytes IS NULL OR size_bytes BETWEEN 0 AND 9007199254740991),
    UNIQUE(folder,label_key)
);
CREATE TABLE homecloud.versions (
    id text PRIMARY KEY CHECK(id ~ '^[A-Za-z0-9_-]{1,64}$'),
    file_id text NOT NULL REFERENCES homecloud.files(id),
    blob_id text NOT NULL UNIQUE CHECK(blob_id ~ '^[0-9a-f]{32}$'),
    hash_label text CHECK(hash_label IS NULL OR hash_label ~ '^[0-9a-f]{64}$'),
    UNIQUE(id,file_id)
);
