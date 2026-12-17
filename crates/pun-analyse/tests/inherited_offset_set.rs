use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// An offset on an ArrayAccess object is checked against the offsetSet() key the receiver's class gives its ancestor
/// (ObjectType::hasOffsetValueType()): a class extending `Items<int, string>` has no offset `'spa'`, as shop's
/// `LedgerLineCollection` keyed by name has none.
#[test]
fn inherited_offset_set_keys_take_the_ancestor_arguments() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/inherited-offset-set");
    let mut project = Project::new(vec![root.join("types.php")], Vec::new());
    project.level = 6;
    let got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message))
        .collect();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let want: Vec<_> = oracle["files"]["types.php"]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["message"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(want.len(), 2);
    assert_eq!(got, want);
}
