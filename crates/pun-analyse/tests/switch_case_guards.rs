use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

/// A switch case is entered from the switch's scope: a property a case that returns or throws assigned is still
/// undefined in the cases after it, as NodeScopeResolver gives each case the scope before the switch.
#[test]
fn returning_switch_case_assignments_do_not_reach_later_cases() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/switch-case-guards");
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
    assert_eq!(want.len(), 4);
    assert_eq!(got, want);
}
