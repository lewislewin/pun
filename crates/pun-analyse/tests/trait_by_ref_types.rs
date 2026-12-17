use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// A trait's method is checked in the context of each class using it, its by-ref parameters too
/// (ParameterOutAssignedTypeRule): a by-ref `array` given an `array|ArrayAccess` is reported once per user.
#[test]
fn trait_by_ref_parameters_are_checked_in_each_context() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/trait-by-ref-types");
    let mut project = Project::new(vec![root.join("types.php")], Vec::new());
    project.level = 5;
    let mut got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| (e.line, e.message))
        .collect();
    got.sort();
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let mut want: Vec<_> = oracle["files"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|f| f["messages"].as_array().unwrap().iter())
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["message"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    want.sort();
    assert_eq!(want.len(), 2);
    assert_eq!(got, want);
}
