ALTER TABLE files ADD COLUMN trashed INTEGER NOT NULL DEFAULT 0 CHECK(trashed IN (0,1));
ALTER TABLE files ADD COLUMN current_version TEXT REFERENCES versions(id);
ALTER TABLE versions ADD COLUMN size_bytes INTEGER CHECK(size_bytes IS NULL OR (size_bytes>=0 AND size_bytes<=9007199254740991));
ALTER TABLE versions ADD COLUMN ordinal INTEGER NOT NULL DEFAULT 1 CHECK(ordinal>=1 AND ordinal<=64);
UPDATE versions SET size_bytes=(SELECT f.size_bytes FROM files f WHERE f.id=versions.file_id);
-- Earlier schema only supported one version; ambiguity fails migration.
CREATE UNIQUE INDEX version_order_unique ON versions(file_id, ordinal);
UPDATE files SET current_version=(SELECT v.id FROM versions v WHERE v.file_id=files.id);
CREATE TRIGGER current_version_owner_guard BEFORE UPDATE OF current_version ON files
WHEN NEW.current_version IS NOT NULL AND NOT EXISTS (SELECT 1 FROM versions WHERE id=NEW.current_version AND file_id=NEW.id)
BEGIN SELECT RAISE(ABORT,'invalid current version'); END;
PRAGMA user_version=4;
