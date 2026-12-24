ALTER TABLE homecloud.folders ADD COLUMN revision bigint NOT NULL DEFAULT 1 CHECK(revision BETWEEN 1 AND 9007199254740991);
ALTER TABLE homecloud.files ADD COLUMN revision bigint NOT NULL DEFAULT 1 CHECK(revision BETWEEN 1 AND 9007199254740991);
CREATE TABLE homecloud.catalog_revisions(
    owner text PRIMARY KEY REFERENCES homecloud.metadata_accounts(id),
    revision bigint NOT NULL DEFAULT 1 CHECK(revision BETWEEN 1 AND 9007199254740991)
);
INSERT INTO homecloud.catalog_revisions(owner) SELECT id FROM homecloud.metadata_accounts;
CREATE FUNCTION homecloud.catalog_new_owner() RETURNS trigger LANGUAGE plpgsql SET search_path=pg_catalog AS $$
BEGIN INSERT INTO homecloud.catalog_revisions(owner) VALUES (NEW.id); RETURN NEW; END $$;
CREATE FUNCTION homecloud.catalog_folder_changed() RETURNS trigger LANGUAGE plpgsql SET search_path=pg_catalog AS $$
BEGIN UPDATE homecloud.catalog_revisions SET revision=revision+1 WHERE owner=NEW.owner; RETURN NEW; END $$;
CREATE FUNCTION homecloud.catalog_file_changed() RETURNS trigger LANGUAGE plpgsql SET search_path=pg_catalog AS $$
BEGIN UPDATE homecloud.catalog_revisions SET revision=revision+1 WHERE owner=(SELECT owner FROM homecloud.folders WHERE id=NEW.folder); RETURN NEW; END $$;
CREATE TRIGGER catalog_new_owner AFTER INSERT ON homecloud.metadata_accounts FOR EACH ROW EXECUTE FUNCTION homecloud.catalog_new_owner();
CREATE TRIGGER catalog_new_folder AFTER INSERT ON homecloud.folders FOR EACH ROW EXECUTE FUNCTION homecloud.catalog_folder_changed();
CREATE TRIGGER catalog_changed_folder AFTER UPDATE ON homecloud.folders FOR EACH ROW EXECUTE FUNCTION homecloud.catalog_folder_changed();
CREATE TRIGGER catalog_new_file AFTER INSERT ON homecloud.files FOR EACH ROW EXECUTE FUNCTION homecloud.catalog_file_changed();
CREATE TRIGGER catalog_changed_file AFTER UPDATE ON homecloud.files FOR EACH ROW EXECUTE FUNCTION homecloud.catalog_file_changed();
