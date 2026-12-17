//! PHPStan's class reflection extensions: the methods and properties an extension adds to a class.

use mago_codex::metadata::class_like::ClassLikeMetadata;
use pun_phpstan::types::Type;

use super::Checker;

/// Where the method lookup asks the extensions. PHPStan asks them once, after a class's own methods. Pun asks twice,
/// so that a forward found before `@mixin` keeps its place and the rest still comes after `@phpstan-require-extends`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MethodPhase {
    /// After the class's native methods, before its `@method` tags, where PHPStan asks every extension it does not
    /// wire itself. Pun asks here only for the extensions that ignore a `@method` tag.
    BeforeAnnotations,
    /// After the class's own methods, before `@mixin`. A forward that finds nothing lets the lookup go on.
    BeforeMixins,
    /// After `@mixin` and `@phpstan-require-extends`: the lookup's last step.
    Last,
}

/// An extension's answer to a method lookup.
pub(super) enum MethodAnswer {
    /// The method is the one this type has, reflected as the second field says.
    Forward(Type, Reflected),
    /// The method exists, with a signature Pun doesn't know; `Some` names its declaring class when PHPStan's
    /// reflection of it is static.
    Exists(Option<String>),
}

/// What the extension's method reflection answers for `isStatic()` and `getDeclaringClass()`, which
/// strict-rules' `staticMethod.dynamicCall` reports.
#[derive(Clone)]
pub(super) enum Reflected {
    /// As the method found says.
    Declared,
    /// Larastan's EloquentBuilderMethodReflection: static, declared in this class (its display name) or, without
    /// one, in the class the method found names, and with no throw type whatever the method declares.
    EloquentBuilder(Option<String>),
    /// Static, declared in the class the method found names.
    StaticDeclared,
    /// Not static.
    Instance,
}

/// PHPStan's `MethodsClassReflectionExtension` and `PropertiesClassReflectionExtension`.
pub(super) trait ClassReflectionExtension {
    /// The extension's answer for `name` on `receiver`, whose class is `class`, or `None` when it has none.
    fn method(
        &self,
        c: &Checker,
        phase: MethodPhase,
        receiver: &Type,
        class: &ClassLikeMetadata,
        name: &[u8],
    ) -> Option<MethodAnswer>;

    fn has_property(&self, c: &Checker, class: &ClassLikeMetadata, property: &[u8]) -> bool;

    /// Whether a call to `method` on `receiver` that the scope can't make natively still works, because the
    /// extension's method answers it: PHPStan's `ClassReflection::getMethod($name, $scope)` fallback.
    fn calls_inaccessible_method(&self, c: &Checker, receiver: &Type, method: &str) -> bool;

    /// The type a static call on `class` to an instance method declared in `declaring` forwards to, as Larastan
    /// returns a builder's method as static for a model.
    fn static_forward(
        &self,
        c: &Checker,
        class: &ClassLikeMetadata,
        declaring: &str,
    ) -> Option<Type>;
}

impl<'a> Checker<'a, '_> {
    pub(super) fn class_reflection_extensions(
        &self,
    ) -> impl Iterator<Item = &'a dyn ClassReflectionExtension> {
        (self.larastan.into_iter())
            .map(|l| l as &dyn ClassReflectionExtension)
            .chain(
                self.pest
                    .then_some(&PestExpectationProperties as &dyn ClassReflectionExtension),
            )
            .chain(
                (!self.pest_traits.is_empty())
                    .then_some(&PestTestCaseTraits as &dyn ClassReflectionExtension),
            )
            .chain(
                self.pest
                    .then_some(&PestTestCallMethods as &dyn ClassReflectionExtension),
            )
            .chain([&SoapClientMethods as &dyn ClassReflectionExtension])
    }
}

/// pest-plugin-phpstan's `TestCallMethodsClassReflectionExtension`: a method `TestCall` doesn't declare is the
/// public native method of the first of `Testable`, `HigherOrderCallables` and the bound classes that has one
/// (`arch()->expect()`). Pun knows the bound classes of the file being checked, through its `uses()` traits.
struct PestTestCallMethods;

impl ClassReflectionExtension for PestTestCallMethods {
    fn method(
        &self,
        c: &Checker,
        phase: MethodPhase,
        _receiver: &Type,
        class: &ClassLikeMetadata,
        name: &[u8],
    ) -> Option<MethodAnswer> {
        const TEST_CALL: &[u8] = b"Pest\\PendingCalls\\TestCall";
        if phase != MethodPhase::BeforeMixins
            || !(class.name.as_bytes().eq_ignore_ascii_case(TEST_CALL)
                || c.codebase.is_instance_of(class.name.as_bytes(), TEST_CALL))
        {
            return None;
        }
        let lower = mago_word::word(name.to_ascii_lowercase());
        let mixins = [
            "Pest\\Concerns\\Testable",
            "Pest\\Support\\HigherOrderCallables",
        ]
        .into_iter()
        .map(str::to_owned)
        .chain(c.pest_traits.iter().cloned());
        let owner = mixins.into_iter().find_map(|mixin| {
            let k = c.codebase.get_class_like(mixin.as_bytes())?;
            let m = (k.methods.contains(&lower))
                .then(|| c.codebase.get_method(k.name.as_bytes(), name))
                .flatten()?;
            let public = m
                .method_metadata
                .as_ref()
                .is_some_and(|mm| mm.visibility.is_public());
            (public && !m.flags.is_magic_method()).then(|| k.original_name.to_string())
        })?;
        Some(MethodAnswer::Forward(
            Type::Object(owner, vec![], false),
            Reflected::Declared,
        ))
    }

    fn has_property(&self, _c: &Checker, _class: &ClassLikeMetadata, _property: &[u8]) -> bool {
        false
    }

    fn calls_inaccessible_method(&self, _c: &Checker, _receiver: &Type, _method: &str) -> bool {
        false
    }

    fn static_forward(
        &self,
        _c: &Checker,
        _class: &ClassLikeMetadata,
        _declaring: &str,
    ) -> Option<Type> {
        None
    }
}

/// PHPStan's `SoapClientMethodsClassReflectionExtension`, which it registers after every other methods extension:
/// any method exists on `SoapClient` and its subclasses, because ext-soap calls the service's operations through
/// `__call()`.
struct SoapClientMethods;

impl ClassReflectionExtension for SoapClientMethods {
    fn method(
        &self,
        c: &Checker,
        phase: MethodPhase,
        _receiver: &Type,
        class: &ClassLikeMetadata,
        _name: &[u8],
    ) -> Option<MethodAnswer> {
        (phase == MethodPhase::Last
            && (c.codebase).is_instance_of(class.name.as_bytes(), b"soapclient"))
        .then_some(MethodAnswer::Exists(None))
    }

    fn has_property(&self, _c: &Checker, _class: &ClassLikeMetadata, _property: &[u8]) -> bool {
        false
    }

    fn calls_inaccessible_method(&self, _c: &Checker, _receiver: &Type, _method: &str) -> bool {
        false
    }

    fn static_forward(
        &self,
        _c: &Checker,
        _class: &ClassLikeMetadata,
        _declaring: &str,
    ) -> Option<Type> {
        None
    }
}

/// pest-plugin-phpstan's `ExpectationPropertiesExtension`: a property an expectation doesn't declare is a
/// higher-order expectation on its value (`expect($user)->name`), except the ones Pest gives meaning to; any property
/// of a higher-order expectation is too; and an arch expectation has `not`.
struct PestExpectationProperties;

const KNOWN_EXPECTATION_PROPERTIES: [&str; 7] = [
    "not",
    "each",
    "classes",
    "traits",
    "interfaces",
    "enums",
    "value",
];

impl ClassReflectionExtension for PestExpectationProperties {
    fn method(
        &self,
        _c: &Checker,
        _phase: MethodPhase,
        _receiver: &Type,
        _class: &ClassLikeMetadata,
        _name: &[u8],
    ) -> Option<MethodAnswer> {
        None
    }

    fn has_property(&self, c: &Checker, class: &ClassLikeMetadata, property: &[u8]) -> bool {
        let is = |parent: &[u8]| {
            class.name.as_bytes().eq_ignore_ascii_case(parent)
                || c.codebase.is_instance_of(class.name.as_bytes(), parent)
        };
        let dollar = [b"$", property].concat();
        let native = class.properties.contains_key(&mago_word::word(&dollar))
            || c.codebase
                .get_declaring_property_class(class.name.as_bytes(), &dollar)
                .is_some();
        if native {
            return false;
        }
        if is(b"Pest\\Arch\\Contracts\\ArchExpectation") && property == b"not" {
            return true;
        }
        if is(b"Pest\\Expectation") {
            return !KNOWN_EXPECTATION_PROPERTIES
                .iter()
                .any(|p| p.as_bytes() == property);
        }
        is(b"Pest\\Support\\HigherOrderExpectation")
    }

    fn calls_inaccessible_method(&self, _c: &Checker, _receiver: &Type, _method: &str) -> bool {
        false
    }

    fn static_forward(
        &self,
        _c: &Checker,
        _class: &ClassLikeMetadata,
        _declaring: &str,
    ) -> Option<Type> {
        None
    }
}

/// pest-plugin-phpstan's `PestTestCaseWithTraitsType`: the test case a file's closures run on has the methods and
/// properties of the traits its `uses()` and `pest()` bindings add, after its own. A trait's method is the trait's,
/// so a `static` it returns stays the trait's.
struct PestTestCaseTraits;

impl PestTestCaseTraits {
    /// The trait among `name` and the traits it uses that declares `method`: a trait's native reflection has the
    /// methods of the traits it uses.
    fn declaring(c: &Checker, name: &[u8], method: &[u8], depth: u8) -> Option<String> {
        let t = c.codebase.get_class_like(name)?;
        let lower = method.to_ascii_lowercase();
        if t.methods.iter().any(|m| m.as_bytes() == lower.as_slice()) {
            return Some(t.original_name.to_string());
        }
        (depth < 8)
            .then(|| {
                t.used_traits
                    .iter()
                    .find_map(|u| Self::declaring(c, u.as_bytes(), method, depth + 1))
            })
            .flatten()
    }

    fn test_case(c: &Checker, class: &ClassLikeMetadata) -> bool {
        const TEST_CASE: &[u8] = b"PHPUnit\\Framework\\TestCase";
        class.name.as_bytes().eq_ignore_ascii_case(TEST_CASE)
            || c.codebase.is_instance_of(class.name.as_bytes(), TEST_CASE)
    }
}

impl ClassReflectionExtension for PestTestCaseTraits {
    fn method(
        &self,
        c: &Checker,
        phase: MethodPhase,
        _receiver: &Type,
        class: &ClassLikeMetadata,
        name: &[u8],
    ) -> Option<MethodAnswer> {
        if phase != MethodPhase::Last || !Self::test_case(c, class) {
            return None;
        }
        let owner = c
            .pest_traits
            .iter()
            .find_map(|t| Self::declaring(c, t.as_bytes(), name, 0))?;
        Some(MethodAnswer::Forward(
            Type::Object(owner, vec![], false),
            Reflected::Declared,
        ))
    }

    fn has_property(&self, c: &Checker, class: &ClassLikeMetadata, property: &[u8]) -> bool {
        let dollar = [b"$", property].concat();
        fn has(c: &Checker, name: &[u8], dollar: &[u8], depth: u8) -> bool {
            c.codebase.get_class_like(name).is_some_and(|t| {
                t.properties.contains_key(&mago_word::word(dollar))
                    || (depth < 8
                        && t.used_traits
                            .iter()
                            .any(|u| has(c, u.as_bytes(), dollar, depth + 1)))
            })
        }
        Self::test_case(c, class)
            && c.pest_traits
                .iter()
                .any(|t| has(c, t.as_bytes(), &dollar, 0))
    }

    fn calls_inaccessible_method(&self, _c: &Checker, _receiver: &Type, _method: &str) -> bool {
        false
    }

    fn static_forward(
        &self,
        _c: &Checker,
        _class: &ClassLikeMetadata,
        _declaring: &str,
    ) -> Option<Type> {
        None
    }
}
