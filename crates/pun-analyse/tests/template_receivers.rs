use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

// FunctionCallParametersCheck at level 6, on PHPStan 2.3.1's output for calls.php:
// - `PlainBox::make()` on a class with no templates of its own reads `static<TMakeKey, TMakeValue>` as a plain
//   static (GenericStaticType::changeBaseClass()), so TMakeKey and TMakeValue are not in its return type;
// - the receiver's arguments fill the declaring class's templates before the templates in the return type are read:
//   `static<TKey, TValue|TConcatValue>` on a `Box<int, mixed>` or a raw `Box` keeps no TConcatValue, on a
//   `Box<int, string>` it does;
// - a property of a plain `object` reads as an error type, outside isset() and `??`.
#[test]
fn receiver_templates_and_object_properties() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/template-receivers");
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
