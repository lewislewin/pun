use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

// FunctionCallParametersCheck at level 6, on PHPStan 2.3.1's output for calls.php:
// - a `static<TKey, TMapValue>` return type keeps its templates, so a callback returning an undefined property
//   leaves TMapValue unresolved, and `static<TKey, value-of<TWrapped>>` an unresolvable return type;
// - the receiver's arguments fill the declaring class's templates in the return type (`all()` on a
//   `Box<int, array{missing: *ERROR*}>`), and a raw `Box` fills them with their bounds;
// - a template inferred as an error type reads as its bound in the call's type (`Box<int, mixed>`);
// - a property no class of the receiver has (an interface's, a final class's) reads as an error type.
#[test]
fn unresolvable_templates_and_return_types() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/template-resolution");
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let mut want: Vec<_> = (oracle["errors"].as_array().unwrap().iter())
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_owned(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let mut project = Project::new(vec![root.join("calls.php")], Vec::new());
    project.level = 6;
    let mut got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    want.sort();
    got.sort();
    assert_eq!(got, want);
}
