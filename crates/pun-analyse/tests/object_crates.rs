use std::path::Path;

use pun_analyse::{Project, run};

// UniversalObjectCratesClassReflectionExtension: every property of a `universalObjectCratesClasses` class, and of a
// class that extends one, exists and reads as mixed, so a method called on it is not reported (a property it was
// given keeps the assigned type). Expected output from PHPStan 2.3.5 at level 6 with `PunObjectCrates\Bag` and
// `PunObjectCrates\Base` listed.
#[test]
fn reads_are_mixed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/object-crates");
    let mut project = Project::new(vec![root.join("crates.php")], Vec::new());
    project.level = 6;
    project.universal_object_crates = vec![
        "punobjectcrates\\bag".to_owned(),
        "punobjectcrates\\base".to_owned(),
    ];
    let got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.message))
        .collect();
    assert_eq!(got, vec![(23, "If condition is always true.".to_owned())]);
}
