use std::path::Path;

use pun_analyse::{analyse, reports};
use pun_phpstan::config::{Options, resolve};
use serde_json::Value;

// A fetch by a variable name (`isset($customer->{$attribute})`, an assigned `$o->{$field}`) is known as a named one is,
// a truthy `?->` fetch or one in isset()/empty() makes its `->` fetch known (TypeSpecifier::createNullsafeTypes()),
// method_exists() narrows a property fetch (`$this->tool`) as it does a variable, and assert() and `@phpstan-assert`
// tags narrow the statements after them: PHPStan 2.3.1's errors on fetches.php at level 2
#[test]
fn dynamic_nullsafe_and_asserted_fetches_are_narrowed() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fetch-narrowing");
    let root = dir.to_string_lossy().into_owned();
    let config = resolve(&Options {
        config: Some(format!("{root}/phpstan.neon")),
        ..Options::for_project(&root)
    })
    .unwrap();
    let expected: Value =
        serde_json::from_slice(&std::fs::read(dir.join("expected-phpstan.json")).unwrap()).unwrap();
    let mut want: Vec<_> = (expected["errors"].as_array().unwrap().iter())
        .filter(|e| reports(e["identifier"].as_str().unwrap()))
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_owned(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let mut got: Vec<_> = (analyse(&dir, &config).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    want.sort();
    got.sort();
    assert_eq!(got, want);
}
