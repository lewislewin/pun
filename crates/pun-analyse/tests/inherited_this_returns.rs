use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// A `$this` in an inherited `@return` names the class whose method is checked, not the ancestor that wrote it
/// (StaticType::changeBaseClass() in MutatingScope::transformStaticType()): a model overriding mongodb's
/// HybridRelations::morphTo() returns `MorphTo<Model, $this(the model)>`, so `parent::morphTo()` is accepted and
/// another return is described with the model.
#[test]
fn inherited_this_return_names_the_overriding_class() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/inherited-this-returns");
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
