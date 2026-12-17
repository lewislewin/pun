//! pest-plugin-phpstan's return types for expectations: `PestFunctionReturnTypeExtension` (`expect($value)` is an
//! `Expectation` of the value's type), `ExpectationMethodReturnTypeExtension` (a matcher of `Mixins\Expectation`
//! called on an `Expectation` returns an `Expectation`, narrowed by the type matchers such as `toBeString()`) and
//! `OppositeExpectationMethodReturnTypeExtension` (one called through `->not` returns the `Expectation` again), and
//! `HigherOrderExpectationTypeExtension`'s method calls (a method of the value, called on an expectation, is a
//! `HigherOrderExpectation` of what it returns).

use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::provider::method::{MethodReturnTypeProvider, MethodTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_analyzer::plugin::{ExpressionHook, HookContext, HookResult};
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator::is_contained_by;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::{
    get_bool, get_false, get_float, get_int, get_list, get_mixed, get_mixed_callable,
    get_mixed_iterable, get_mixed_keyed_array, get_null, get_numeric, get_object, get_resource,
    get_scalar, get_string, get_true,
};
use mago_span::{HasSpan, Span};
use mago_syntax::cst::{Access, ClassLikeMemberSelector, Expression};
use mago_word::Word;

const EXPECTATION: &[u8] = b"Pest\\Expectation";
const OPPOSITE: &[u8] = b"Pest\\Expectations\\OppositeExpectation";
const MIXIN: &[u8] = b"Pest\\Mixins\\Expectation";
const HIGHER_ORDER: &[u8] = b"Pest\\Expectations\\HigherOrderExpectation";

static FUNCTION_META: ProviderMeta = ProviderMeta::new(
    "pun-pest-expect",
    "pun",
    "pest-plugin-phpstan's expect() return type",
);
static METHOD_META: ProviderMeta = ProviderMeta::new(
    "pun-pest-expectation-methods",
    "pun",
    "pest-plugin-phpstan's expectation matcher return types",
);

static HIGHER_ORDER_META: ProviderMeta = ProviderMeta::new(
    "pun-pest-higher-order-expectation-methods",
    "pun",
    "pest-plugin-phpstan's higher order expectation method types",
);

fn expectation(codebase: &CodebaseMetadata, value: TUnion) -> Option<TUnion> {
    let name = codebase.get_class_like(EXPECTATION)?.original_name;
    Some(TUnion::from_atomic(TAtomic::Object(TObject::Named(
        TNamedObject::new_with_type_parameters(name, Some(vec![value])),
    ))))
}

/// `PestFunctionReturnTypeExtension`.
pub(crate) struct Expect;

impl Provider for Expect {
    fn meta() -> &'static ProviderMeta {
        &FUNCTION_META
    }
}

impl FunctionReturnTypeProvider for Expect {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"expect")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let value = match invocation.arguments().first() {
            None => get_null(),
            Some(argument) => context.get_expression_type(argument.value()?)?.clone(),
        };
        expectation(context.codebase(), value)
    }
}

/// `ExpectationMethodReturnTypeExtension` and `OppositeExpectationMethodReturnTypeExtension`.
pub(crate) struct Matchers;

impl Provider for Matchers {
    fn meta() -> &'static ProviderMeta {
        &METHOD_META
    }
}

impl MethodReturnTypeProvider for Matchers {
    fn targets() -> &'static [MethodTarget] {
        static TARGETS: [MethodTarget; 3] = [
            MethodTarget::all_methods(EXPECTATION),
            MethodTarget::all_methods(OPPOSITE),
            MethodTarget::all_methods(MIXIN),
        ];
        &TARGETS
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        _: &[u8],
        method: &[u8],
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let codebase = context.codebase();
        let target = invocation.inner().target.get_method_context()?;
        // isMethodSupported(): the matcher is one `Mixins\Expectation` declares
        let declaring = target.declaring_method_id?;
        if !declaring
            .get_class_name()
            .as_bytes()
            .eq_ignore_ascii_case(MIXIN)
        {
            return None;
        }
        // `$scope->getType($methodCall->var)`: the receiver, whichever class the analyzer found the matcher through
        let receiver = receiver(context, invocation, method)?;
        let receiver = context.get_expression_type(&receiver)?;
        let [TAtomic::Object(TObject::Named(receiver))] = receiver.types.as_ref() else {
            return None;
        };
        let opposite = receiver.name.as_bytes().eq_ignore_ascii_case(OPPOSITE);
        if !opposite && !receiver.name.as_bytes().eq_ignore_ascii_case(EXPECTATION) {
            return None;
        }
        // getTemplateType(…, 'TValue'): the receiver's first type argument
        let value = (receiver.get_type_parameters())
            .and_then(|p| p.first())
            .cloned()
            .unwrap_or_else(get_mixed);
        if opposite {
            return expectation(codebase, value);
        }
        let value = match asserted(context, method, invocation) {
            Some(asserted) => narrow(codebase, &value, &asserted),
            None => value,
        };
        expectation(codebase, value)
    }
}

/// The span of the object a method call is made on: the source before `->method(`.
fn receiver(
    context: &ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
    method: &[u8],
) -> Option<Span> {
    let call = invocation.span();
    let arguments = invocation.inner().arguments_source.span();
    let before = context
        .source_file()
        .contents
        .get(call.start.offset as usize..arguments.start.offset as usize)?
        .trim_ascii_end();
    let name = before.len().checked_sub(method.len())?;
    if !before[name..].eq_ignore_ascii_case(method) {
        return None;
    }
    let before = before[..name].trim_ascii_end().strip_suffix(b"->")?;
    let before = before.strip_suffix(b"?").unwrap_or(before).trim_ascii_end();
    Some(Span::new(
        call.file_id,
        call.start,
        call.start.forward(before.len() as u32),
    ))
}

/// `MatcherAssertionRegistry::assertedTypeFor()`.
fn asserted(
    context: &ProviderContext<'_, '_, '_>,
    method: &[u8],
    invocation: &InvocationInfo<'_, '_, '_>,
) -> Option<TUnion> {
    let method = String::from_utf8_lossy(method).to_ascii_lowercase();
    Some(match method.as_str() {
        "tobestring" => get_string(),
        "tobeint" => get_int(),
        "tobefloat" => get_float(),
        "tobebool" => get_bool(),
        "tobetrue" => get_true(),
        "tobefalse" => get_false(),
        "tobenull" => get_null(),
        "tobearray" => get_mixed_keyed_array(),
        "tobelist" => get_list(get_mixed()),
        "tobeobject" => get_object(),
        "tobecallable" => get_mixed_callable(),
        "tobeiterable" => get_mixed_iterable(),
        "tobenumeric" => get_numeric(),
        "tobescalar" => get_scalar(),
        "toberesource" => get_resource(),
        "tobeinstanceof" => instance_of(context, invocation),
        _ => return None,
    })
}

/// `resolveToBeInstanceOf()`: the classes the argument's constant strings name, or `object`.
fn instance_of(
    context: &ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
) -> TUnion {
    let names: Vec<Word> = invocation
        .arguments()
        .first()
        .and_then(|a| a.value())
        .and_then(|v| context.get_expression_type(v))
        .map(|t| {
            t.types
                .iter()
                .filter_map(|a| {
                    let single = TUnion::from_atomic(a.clone());
                    (single
                        .get_single_literal_string_value()
                        .map(mago_word::word))
                    .or_else(|| single.get_single_class_string_value())
                })
                .collect()
        })
        .unwrap_or_default();
    if names.is_empty() {
        return get_object();
    }
    TUnion::from_vec(
        names
            .into_iter()
            .map(|n| {
                let name = context
                    .codebase()
                    .get_class_like(n.as_bytes())
                    .map_or(n, |k| k.original_name);
                TAtomic::Object(TObject::Named(TNamedObject::new(name)))
            })
            .collect(),
    )
}

fn contained(codebase: &CodebaseMetadata, input: &TUnion, container: &TUnion) -> bool {
    is_contained_by(
        codebase,
        input,
        container,
        false,
        false,
        false,
        &mut ComparisonResult::new(),
    )
}

/// `ExpectationTypeNarrower::narrow()`: the incoming type when the matcher's type covers it, else the members that
/// overlap it, each narrowed to its intersection with it, or the matcher's type when none does.
fn narrow(codebase: &CodebaseMetadata, incoming: &TUnion, expected: &TUnion) -> TUnion {
    if contained(codebase, incoming, expected) {
        return incoming.clone();
    }
    let mut kept: Vec<TAtomic> = Vec::new();
    for atomic in incoming.types.iter() {
        let single = TUnion::from_atomic(atomic.clone());
        if contained(codebase, &single, expected) {
            kept.push(atomic.clone());
        } else if contained(codebase, expected, &single) {
            // the intersection of a wider member and the matcher's type is the matcher's type
            kept.extend(expected.types.iter().cloned());
        }
    }
    if kept.is_empty() {
        return expected.clone();
    }
    let mut out: Vec<TAtomic> = Vec::new();
    for a in kept {
        if !out.contains(&a) {
            out.push(a);
        }
    }
    TUnion::from_vec(out)
}

fn generic(codebase: &CodebaseMetadata, class: &[u8], arguments: Vec<TUnion>) -> Option<TUnion> {
    let name = codebase.get_class_like(class)?.original_name;
    Some(TUnion::from_atomic(TAtomic::Object(TObject::Named(
        TNamedObject::new_with_type_parameters(name, Some(arguments)),
    ))))
}

/// The `TValue` of `ty` when every member of it is an `Expectation` (`isSuperTypeOf()->yes()`), as
/// `getTemplateType(Expectation::class, 'TValue')` reads it.
fn expectation_value(codebase: &CodebaseMetadata, ty: &TUnion) -> Option<TUnion> {
    let mut values: Vec<TUnion> = Vec::new();
    for atomic in ty.types.iter() {
        let TAtomic::Object(TObject::Named(n)) = atomic else {
            return None;
        };
        if !n.name.as_bytes().eq_ignore_ascii_case(EXPECTATION)
            && !codebase.is_instance_of(n.name.as_bytes(), EXPECTATION)
        {
            return None;
        }
        values.push(
            n.get_type_parameters()
                .and_then(|p| p.first())
                .cloned()
                .unwrap_or_else(get_mixed),
        );
    }
    let mut values = values.into_iter();
    let first = values.next()?;
    Some(values.fold(first, |all, v| {
        mago_codex::ttype::combine_union_types(&all, &v, codebase, Default::default())
    }))
}

/// `HigherOrderExpectationTypeExtension::resolveMethodCall()`: a method an `Expectation` doesn't have (one `__call()`
/// answers) is called on its value, and returns a `HigherOrderExpectation` of the original expectation and what the
/// value's method returns. On a `HigherOrderExpectation`, its own methods keep their types, a method of the original
/// expectation (a matcher) goes back to the original value, and any other is called on the current value.
pub(crate) struct HigherOrder;

impl Provider for HigherOrder {
    fn meta() -> &'static ProviderMeta {
        &HIGHER_ORDER_META
    }
}

impl MethodReturnTypeProvider for HigherOrder {
    fn targets() -> &'static [MethodTarget] {
        static TARGETS: [MethodTarget; 3] = [
            MethodTarget::all_methods(EXPECTATION),
            MethodTarget::all_methods(HIGHER_ORDER),
            MethodTarget::all_methods(MIXIN),
        ];
        &TARGETS
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        _: &[u8],
        method: &[u8],
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let codebase = context.codebase();
        let target = invocation.inner().target.get_method_context()?;
        let declaring = target.declaring_method_id?;
        // the class has no such method: the analyzer reached its `__call()`
        let magic = (declaring.get_method_name().as_bytes()).eq_ignore_ascii_case(b"__call");
        let span = receiver(context, invocation, method)?;
        let receiver = context.get_expression_type(&span)?;
        // getType(): a `never` receiver is left alone
        if receiver.is_never() {
            return None;
        }
        let [TAtomic::Object(TObject::Named(receiver))] = receiver.types.as_ref() else {
            return None;
        };
        let parameter = |i: usize| {
            (receiver.get_type_parameters())
                .and_then(|p| p.get(i))
                .cloned()
                .unwrap_or_else(get_mixed)
        };
        if receiver.name.as_bytes().eq_ignore_ascii_case(EXPECTATION) {
            // resolveExpectationMethodCall(): isKnownExpectationMethod() keeps the method's own type
            if !magic {
                return None;
            }
            let value = parameter(0);
            let returned = value_method(context, invocation, &value, method);
            return generic(
                codebase,
                HIGHER_ORDER,
                vec![expectation(codebase, value)?, returned],
            );
        }
        if !receiver.name.as_bytes().eq_ignore_ascii_case(HIGHER_ORDER) {
            return None;
        }
        // resolveHigherOrderMethodCall()
        let original = parameter(0);
        if !magic {
            // isNativeHigherOrderExpectationMethod() (`and()` among them) keeps the method's own type
            if (declaring.get_class_name().as_bytes()).eq_ignore_ascii_case(HIGHER_ORDER) {
                return None;
            }
            // Expectation::hasMethod(): an assertion on the original expectation's value
            let value = expectation_value(codebase, &original).unwrap_or_else(get_mixed);
            return generic(codebase, HIGHER_ORDER, vec![original, value]);
        }
        let returned = value_method(context, invocation, &parameter(1), method);
        generic(codebase, HIGHER_ORDER, vec![original, returned])
    }
}

/// `resolveMethodReturnType()`: what the value's method returns for the call's arguments, with `void` read as
/// `null`, or `mixed` when no member of the value has the method.
fn value_method(
    context: &ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
    value: &TUnion,
    method: &[u8],
) -> TUnion {
    let codebase = context.codebase();
    let returned: Vec<TUnion> = (value.types.iter())
        .filter_map(|atomic| {
            let TAtomic::Object(TObject::Named(object)) = atomic else {
                return None;
            };
            let returned = crate::rules::larastan_method_type(
                codebase,
                object.name.as_bytes(),
                object,
                method,
                Some((context, invocation)),
            )?;
            Some(if returned.is_void() {
                get_null()
            } else {
                returned
            })
        })
        .collect();
    let mut returned = returned.into_iter();
    let Some(first) = returned.next() else {
        return get_mixed();
    };
    returned.fold(first, |all, r| {
        mago_codex::ttype::combine_union_types(&all, &r, codebase, Default::default())
    })
}

/// `HigherOrderExpectationTypeExtension::resolveExpectationPropertyFetch()`'s `->not`: an `OppositeExpectation` of
/// the expectation's value.
pub(crate) struct Opposite;

impl ExpressionHook for Opposite {
    fn after_expression(
        &self,
        expr: &Expression<'_>,
        context: &mut HookContext<'_, '_>,
    ) -> HookResult<()> {
        let Expression::Access(Access::Property(p)) = expr else {
            return Ok(());
        };
        let ClassLikeMemberSelector::Identifier(property) = &p.property else {
            return Ok(());
        };
        if property.value != b"not" {
            return Ok(());
        }
        let Some(object) = context.get_expression_type(p.object) else {
            return Ok(());
        };
        if object.is_never() {
            return Ok(());
        }
        let codebase = context.codebase();
        if let Some(value) = expectation_value(codebase, object)
            && let Some(ty) = generic(codebase, OPPOSITE, vec![value])
        {
            context.set_expression_type(expr, ty);
        }
        Ok(())
    }
}
