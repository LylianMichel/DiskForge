-- Local isolated adapter only. Charge reservations until verified reconciliation.
CREATE TABLE account_quotas (
    owner TEXT PRIMARY KEY REFERENCES metadata_accounts(id),
    limit_bytes INTEGER NOT NULL CHECK (limit_bytes >= 0 AND limit_bytes <= 67108864)
);
CREATE TABLE uploads (
    blob_id TEXT PRIMARY KEY NOT NULL,
    owner TEXT NOT NULL REFERENCES account_quotas(owner),
    folder TEXT NOT NULL,
    expected_bytes INTEGER NOT NULL CHECK (expected_bytes >= 0 AND expected_bytes <= 16777216),
    state TEXT NOT NULL CHECK (state IN ('reserved','committed')),
    FOREIGN KEY (folder, owner) REFERENCES folders(id, owner)
);
PRAGMA user_version = 2;
