//! CLI example only: does not read arguments, files, environment or network.
use diskforge_domain::fileforge::{module_banner, FileCatalog, FixtureCatalog, ListRequest};
fn main() {
    println!("{}", module_banner());
    let fixture = FixtureCatalog::new();
    let request = ListRequest::new(fixture.root_id().clone(), None, 0, 10).expect("fixture");
    let page = fixture.list(&request).expect("fixture");
    println!("{} entrées fictives à la racine.", page.total);
    for item in page.items {
        println!("{} — {:?}", item.display_path(), item.kind());
    }
}
