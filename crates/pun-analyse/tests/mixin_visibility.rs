use std::path::Path;

use pun_analyse::{Project, run};

// MixinPropertiesClassReflectionExtension asks the mixin's hasInstanceProperty(), which a protected property answers
// too, so reading it through the class (a trait's `@mixin` included) is reported as a protected property, and reads
// as its declared type. Expected output from PHPStan 2.3.5 at level 6.
#[test]
fn non_public_mixin_properties() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mixin-visibility");
    let mut project = Project::new(vec![root.join("mixins.php")], Vec::new());
    project.level = 6;
    let got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.message))
        .collect();
    let want: Vec<_> = [
        (
            39,
            "Access to protected property PunMixinVisibility\\Outer::$hidden.",
        ),
        (39, "Dumped type: list<int>"),
        (
            40,
            "Access to protected property PunMixinVisibility\\Direct::$hidden.",
        ),
        (40, "Dumped type: list<int>"),
        (41, "Dumped type: int"),
    ]
    .into_iter()
    .map(|(line, message)| (line, message.to_owned()))
    .collect();
    assert_eq!(got, want);
}
