//! Test double only, intentionally cannot access real files or the network.
use diskforge_domain::fileforge::*;

struct RefusingCatalog(FileError);
impl FileCatalog for RefusingCatalog {
    fn list(&self, _: &ListRequest) -> Result<ListPage, FileError> {
        Err(self.0)
    }
    fn metadata(&self, _: &EntryRef) -> Result<FileItem, FileError> {
        Err(self.0)
    }
}

#[test]
fn adapter_unavailable_cancelled_and_denied_are_not_empty_successes() {
    let entry = EntryRef::new("fixture-files", "empty").unwrap();
    let request = ListRequest::new(entry.root_id.clone(), None, 0, 10).unwrap();
    for error in [
        FileError::AccessDenied,
        FileError::Cancelled,
        FileError::Unavailable,
    ] {
        let adapter: Box<dyn FileCatalog> = Box::new(RefusingCatalog(error));
        assert_eq!(adapter.list(&request), Err(error));
        assert_eq!(adapter.metadata(&entry), Err(error));
    }
}
