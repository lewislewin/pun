use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// A `class-string` is a string to PHPStan's boolean conversion (ClassStringType::toBoolean()), so negating one is
/// not always false; only a class name written out, `Offering::class`, is always true.
#[test]
fn only_written_class_names_are_always_truthy() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/class-string-truthiness");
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
    assert_eq!(want.len(), 1);
    assert_eq!(got, want);
}
