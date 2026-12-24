ALTER TABLE folders ADD COLUMN revision INTEGER NOT NULL DEFAULT 1 CHECK(revision > 0 AND revision <= 9007199254740991);
ALTER TABLE files ADD COLUMN revision INTEGER NOT NULL DEFAULT 1 CHECK(revision > 0 AND revision <= 9007199254740991);
CREATE TABLE catalog_revisions(owner TEXT PRIMARY KEY NOT NULL REFERENCES metadata_accounts(id), revision INTEGER NOT NULL DEFAULT 1 CHECK(revision>0 AND revision<=9007199254740991));
INSERT INTO catalog_revisions(owner) SELECT id FROM metadata_accounts;
CREATE TRIGGER catalog_new_owner AFTER INSERT ON metadata_accounts BEGIN
 INSERT INTO catalog_revisions(owner) VALUES (NEW.id);
END;
CREATE TRIGGER catalog_new_folder AFTER INSERT ON folders BEGIN
 UPDATE catalog_revisions SET revision=revision+1 WHERE owner=NEW.owner;
END;
CREATE TRIGGER catalog_changed_folder AFTER UPDATE ON folders BEGIN
 UPDATE catalog_revisions SET revision=revision+1 WHERE owner=NEW.owner;
END;
CREATE TRIGGER catalog_new_file AFTER INSERT ON files BEGIN
 UPDATE catalog_revisions SET revision=revision+1 WHERE owner=(SELECT owner FROM folders WHERE id=NEW.folder);
END;
CREATE TRIGGER catalog_changed_file AFTER UPDATE ON files BEGIN
 UPDATE catalog_revisions SET revision=revision+1 WHERE owner=(SELECT owner FROM folders WHERE id=NEW.folder);
END;
PRAGMA user_version=3;
