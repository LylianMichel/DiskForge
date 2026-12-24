//! Reuses fixture models; no socket, cryptography, OS paths or data.
// Revocation and synthetic MITM/identity cases remain in the existing
// syncforge_protocol_preparation runner (#163), not a duplicate test module.
use diskforge_domain::syncforge::sync_contract::RelativeName;
#[test]
fn s21_reject_path_aliases_and_malicious_names() {
    for invalid in [
        "..",
        ".",
        "C:",
        "x:secret",
        "a/b",
        "a\\b",
        "CON.txt",
        "LPT¹.txt",
        "a.",
        "a ",
        "\u{202e}exe",
        "\0",
        "",
    ] {
        assert!(
            RelativeName::new(&[invalid]).is_err(),
            "accepted lexical invalid fixture {:?}",
            invalid
        );
    }
    let long = "a".repeat(256);
    assert!(RelativeName::new(&[&long]).is_err());
    assert!(RelativeName::new(&["fixture", "report.txt"]).is_ok());
}
