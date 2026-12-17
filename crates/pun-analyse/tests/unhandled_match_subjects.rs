use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// A match without a default arm is reported with what its subject has left whatever the subject's type
/// (MatchExpressionRule): `class-string|null` and `mixed` keep their type, losing only the values an arm names.
#[test]
fn unhandled_match_reports_subjects_its_arms_cannot_narrow() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unhandled-match-subjects");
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
    assert_eq!(want.len(), 3);
    assert_eq!(got, want);
}
