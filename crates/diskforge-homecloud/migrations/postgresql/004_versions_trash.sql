ALTER TABLE homecloud.files ADD COLUMN trashed boolean NOT NULL DEFAULT false;
ALTER TABLE homecloud.versions ADD COLUMN size_bytes bigint CHECK(size_bytes IS NULL OR size_bytes BETWEEN 0 AND 9007199254740991);
ALTER TABLE homecloud.versions ADD COLUMN ordinal integer NOT NULL DEFAULT 1 CHECK(ordinal BETWEEN 1 AND 64);
UPDATE homecloud.versions v SET size_bytes=f.size_bytes FROM homecloud.files f WHERE f.id=v.file_id;
CREATE UNIQUE INDEX version_order_unique ON homecloud.versions(file_id,ordinal);
ALTER TABLE homecloud.files ADD COLUMN current_version text;
UPDATE homecloud.files f SET current_version=v.id FROM homecloud.versions v WHERE v.file_id=f.id;
-- Composite reference prevents assigning a version belonging to a different file.
ALTER TABLE homecloud.files ADD CONSTRAINT current_version_owner_guard
 FOREIGN KEY(current_version,id) REFERENCES homecloud.versions(id,file_id);
