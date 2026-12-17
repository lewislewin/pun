use std::path::Path;

use pun_analyse::{Pest, Project, run};
use serde_json::Value;

// pest-plugin-phpstan's PestFunctionReturnTypeExtension, ExpectationMethodReturnTypeExtension,
// OppositeExpectationMethodReturnTypeExtension and HigherOrderExpectationTypeExtension's `->not`, with the object crates
// pestphp/pest's extension.neon adds. Expected output from PHPStan 2.3.1 with pest-plugin-phpstan 5.2.2 at level 6, on
// expectations.php against the real Pest classes (pest.stub.php copies the parts it calls).
#[test]
fn expectation_types() {
    assert_matches_oracle(
        "pest-expectation-types",
        "expectations.php",
        "expected-phpstan.json",
    );
}

// HigherOrderExpectationTypeExtension's method calls and HigherOrderExpectationMethodIgnoreExtension: a method the
// value has, called on an expectation, is a `HigherOrderExpectation` of what it returns, and is reported only when the
// value doesn't certainly have it; a matcher on that goes back to the original value. Expected output from PHPStan
// 2.3.1 with pest-plugin-phpstan 5.2.2 at level 6, on higher-order.php against the real Pest classes.
#[test]
fn higher_order_expectations() {
    assert_matches_oracle(
        "pest-expectation-types",
        "higher-order.php",
        "expected-higher-order.json",
    );
}

// WithDatasetClosureNodeVisitor and WithClosureThisTypeExtension: the closures inside a `with()` argument of a
// `test()` or `it()` chain are bound to the test case, but not a static one, nor one outside such a chain. Expected
// output from PHPStan 2.3.5 with pest-plugin-phpstan 5.3.1 at level 6, on datasets.php against the real PHPUnit and
// Pest classes (pest.stub.php copies the parts it calls).
#[test]
fn dataset_closures() {
    assert_matches_oracle("pest-test-case", "datasets.php", "expected-datasets.json");
}

// TestFunctionReturnTypeExtension: `test()` with no arguments, in a file bound to a test case class, is `$this` in a
// test and the bound class elsewhere. Expected output as for `dataset_closures`, on bare-test.php.
#[test]
fn bare_test_function() {
    assert_matches_oracle("pest-test-case", "bare-test.php", "expected-bare-test.json");
}

#[test]
fn uses_traits() {
    assert_matches_oracle("pest-test-case", "traits.php", "expected-traits.json");
}

// TestCallMethodsClassReflectionExtension: a method `TestCall` doesn't declare is a public method of
// `HigherOrderCallables` (`arch()->expect()`), and one no mixin class has is still undefined. Expected output from
// PHPStan 2.3.5 with pest-plugin-phpstan 5.3.1 at level 6, on test-calls.php against the real Pest classes.
#[test]
fn test_call_methods() {
    assert_matches_oracle(
        "pest-test-case",
        "test-calls.php",
        "expected-test-calls.json",
    );
}

// PestHookPropertyReader and TestCaseDynamicPropertyTypeExtension: `$this->thing` is every `beforeEach()` hook's type
// wherever it is read, a hook later in the file and the one that just assigned it included. Expected output from
// PHPStan 2.3.5 with pest-plugin-phpstan 5.3.1 at level 6, on hook-properties.php.
#[test]
fn hook_properties() {
    assert_matches_oracle(
        "pest-test-case",
        "hook-properties.php",
        "expected-hook-properties.json",
    );
}

// PestHookPropertyReader::isTestCaseReference(): a hook's `test()->thing = ...` assigns the test case's property as
// `$this->thing = ...` does, and a read of it anywhere in the file, a helper function's included, has the hook's type.
// Expected output from PHPStan 2.3.1 with pest-plugin-phpstan 5.2.2 at level 6, on bare-test-hooks.php.
#[test]
fn bare_test_hook_properties() {
    assert_matches_oracle(
        "pest-test-case",
        "bare-test-hooks.php",
        "expected-bare-test-hooks.json",
    );
}

fn assert_matches_oracle(fixture: &str, file: &str, expected: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture);
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join(expected)).unwrap()).unwrap();
    let want: Vec<_> = (oracle["errors"].as_array().unwrap().iter())
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let mut project = Project::new(vec![root.join(file)], vec![root.join("pest.stub.php")]);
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
