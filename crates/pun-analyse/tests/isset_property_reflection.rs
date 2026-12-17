use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

// IssetCheck's property messages name the class PHPStan's property reflection declares the property on: the class using
// a trait (a parent's, when a child uses the trait again), the class an `@property` tag that stands in for a native
// property is on; a docblock before a property's attributes types it, and an invalid `@var` leaves it untyped:
// PHPStan 2.3.1's errors on isset.php at level 6
#[test]
fn isset_property_messages_follow_phpstans_property_reflection() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/isset-property-reflection");
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let mut want: Vec<_> = (oracle["errors"].as_array().unwrap().iter())
        .map(|e| {
            (
                e["file"].as_str().unwrap().to_owned(),
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_owned(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let mut project = Project::new(vec![root.join("isset.php")], Vec::new());
    project.level = 6;
    let prefix = format!("{}/", root.display());
    let mut got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| {
            let file = e.file.strip_prefix(&prefix).unwrap_or(&e.file).to_owned();
            (file, e.line, e.identifier, e.message)
        })
        .collect();
    want.sort();
    got.sort();
    assert_eq!(got, want);
}
