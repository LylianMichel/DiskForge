//! Exercise: separate two artificial accounts. This is not authentication.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Account {
    AliceFixture,
    BobFixture,
}

struct Item {
    owner: Account,
    label: &'static str,
}

fn visible_for(account: Account, items: &[Item]) -> Vec<&'static str> {
    items
        .iter()
        .filter(|item| item.owner == account)
        .map(|item| item.label)
        .collect()
}

fn fixture() -> [Item; 2] {
    [
        Item {
            owner: Account::AliceFixture,
            label: "fixture-a.txt",
        },
        Item {
            owner: Account::BobFixture,
            label: "fixture-b.txt",
        },
    ]
}

fn main() {
    let items = fixture();
    println!(
        "Alice (fixture) : {:?}",
        visible_for(Account::AliceFixture, &items)
    );
    println!(
        "Bob (fixture) : {:?}",
        visible_for(Account::BobFixture, &items)
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_account_sees_only_own_item() {
        let items = fixture();
        assert_eq!(
            visible_for(Account::AliceFixture, &items),
            ["fixture-a.txt"]
        );
        assert_eq!(visible_for(Account::BobFixture, &items), ["fixture-b.txt"]);
    }
    #[test]
    fn foreign_item_is_refused() {
        assert!(visible_for(Account::BobFixture, &fixture()[..1]).is_empty());
    }
}
