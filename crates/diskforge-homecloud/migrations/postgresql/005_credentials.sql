CREATE TABLE homecloud.account_credentials (
    owner text PRIMARY KEY REFERENCES homecloud.metadata_accounts(id),
    password_hash text NOT NULL CHECK(length(password_hash) BETWEEN 1 AND 256)
);
