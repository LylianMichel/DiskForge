-- Private Linux server metadata only; never opened by the desktop cache.
CREATE TABLE account_credentials (
    owner TEXT PRIMARY KEY NOT NULL REFERENCES metadata_accounts(id),
    password_hash TEXT NOT NULL CHECK(length(password_hash) BETWEEN 1 AND 256)
);
PRAGMA user_version = 5;
