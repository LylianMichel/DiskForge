-- A single lock row serializes quota reservations across *all* owners.
CREATE TABLE homecloud.quota_guard (
    singleton boolean PRIMARY KEY CHECK(singleton)
);
INSERT INTO homecloud.quota_guard(singleton) VALUES (true);
CREATE TABLE homecloud.account_quotas (
    owner text PRIMARY KEY REFERENCES homecloud.metadata_accounts(id),
    limit_bytes bigint NOT NULL CHECK(limit_bytes BETWEEN 0 AND 67108864)
);
CREATE TABLE homecloud.uploads (
    blob_id text PRIMARY KEY CHECK(blob_id ~ '^[0-9a-f]{32}$'),
    owner text NOT NULL REFERENCES homecloud.account_quotas(owner),
    folder text NOT NULL,
    expected_bytes bigint NOT NULL CHECK(expected_bytes BETWEEN 0 AND 16777216),
    state text NOT NULL CHECK(state IN ('reserved','committed')),
    FOREIGN KEY(folder,owner) REFERENCES homecloud.folders(id,owner)
);
