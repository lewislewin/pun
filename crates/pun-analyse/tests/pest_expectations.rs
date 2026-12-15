use std::path::Path;

use pun_analyse::{Pest, Project, run};
use serde_json::Value;

// pest-plugin-phpstan's PestFunctionReturnTypeExtension, ExpectationMethodReturnTypeExtension,
// OppositeExpectationMethodReturnTypeExtension and HigherOrderExpectationTypeExtension's `->not`, with the object crates
// pestphp/pest's extension.neon adds. Expected output from PHPStan 2.3.1 with pest-plugin-phpstan 5.2.2 at level 6, on
// expectations.php against the real Pest classes (pest.stub.php copies the parts it calls).
#[test]
fn expectation_types() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pest-expectation-types");
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let want: Vec<_> = (oracle["errors"].as_array().unwrap().iter())
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let mut project = Project::new(
        vec![root.join("expectations.php")],
        vec![root.join("pest.stub.php")],
    );
    project.level = 6;
    project.pest = Some(Pest::default());
    project.universal_object_crates = vec![
        "Pest\\Support\\HigherOrderTapProxy".to_owned(),
        "Pest\\Expectation".to_owned(),
        "PHPUnit\\Framework\\TestCase".to_owned(),
    ];
    let mut got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.message))
        .collect();
    got.sort();
    assert_eq!(got, want);
}
