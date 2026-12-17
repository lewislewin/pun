use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use mago_codex::assertion::Assertion;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::symbol::SymbolKind;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::*;
use mago_syntax::walker::MutWalker;
use pun_phpstan::types::{Type, is_super_type_of};

use super::Checker;
use super::members::Method;
use crate::bitset::BitSet;

#[derive(Clone, Debug, Eq)]
pub(super) enum Guard {
    Class(String),
    Function(String),
    ClassConstant(String),
    Constant(String),
    Method(String),
    MethodSource(String, Span),
    MethodExists(String),
    ThisNotInstanceOf(String),
    ThisInstanceOf(String),
    PhpVersion(Option<i64>, Option<i64>),
    Expr(String),
    ConstantFetch(String),
    ExprStrings(String, Vec<String>),
    ExprWhen(String, Vec<Vec<(String, Vec<String>)>>),
    File(super::include_file::FileGuard),
}

impl PartialEq for Guard {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Method(a), Self::Method(b))
            | (Self::MethodSource(a, _), Self::MethodSource(b, _)) => {
                let (a, am) = a.split_once("::").expect("method receiver key");
                let (b, bm) = b.split_once("::").expect("method receiver key");
                a == b && am.eq_ignore_ascii_case(bm)
            }
            (Self::Class(a), Self::Class(b))
            | (Self::Function(a), Self::Function(b))
            | (Self::ClassConstant(a), Self::ClassConstant(b))
            | (Self::Constant(a), Self::Constant(b))
            | (Self::MethodExists(a), Self::MethodExists(b))
            | (Self::ThisNotInstanceOf(a), Self::ThisNotInstanceOf(b))
            | (Self::ThisInstanceOf(a), Self::ThisInstanceOf(b))
            | (Self::Expr(a), Self::Expr(b))
            | (Self::ConstantFetch(a), Self::ConstantFetch(b)) => a == b,
            (Self::ExprStrings(a, av), Self::ExprStrings(b, bv)) => a == b && av == bv,
            (Self::ExprWhen(a, av), Self::ExprWhen(b, bv)) => a == b && av == bv,
            (Self::PhpVersion(a, b), Self::PhpVersion(c, d)) => (a, b) == (c, d),
            (Self::File(a), Self::File(b)) => a == b,
            _ => false,
        }
    }
}

fn expression_guard(g: &Guard) -> bool {
    matches!(
        g,
        Guard::Expr(_)
            | Guard::MethodExists(_)
            | Guard::ConstantFetch(..)
            | Guard::ExprStrings(..)
            | Guard::ExprWhen(..)
    )
}

pub(super) fn definite_expression(g: &Guard) -> bool {
    matches!(
        g,
        Guard::Expr(_) | Guard::MethodExists(_) | Guard::ConstantFetch(..)
    )
}

pub(super) fn remembered_guard(g: &Guard) -> bool {
    !expression_guard(g) && !matches!(g, Guard::File(_))
}

pub(super) fn truthy(
    expr: &Expression,
    var: &dyn Fn(&[u8]) -> Vec<Guard>,
    resolve: &dyn Fn(&Identifier) -> String,
    function: &dyn Fn(&Identifier) -> String,
) -> Vec<Guard> {
    let mut guards = truthy_of(expr, var, resolve, function);
    if !compound(expr) {
        super::property_access::narrowed(expr, true, resolve, &mut guards);
        super::property_access::nullsafe_truthy(expr, &mut guards);
        constant_narrowed(expr, true, resolve, function, &mut guards);
    }
    guards
}

fn compound(expr: &Expression) -> bool {
    match expr {
        Expression::Parenthesized(_) => true,
        Expression::UnaryPrefix(u) => matches!(u.operator, UnaryPrefixOperator::Not(_)),
        Expression::Binary(b) => matches!(
            b.operator,
            BinaryOperator::And(_)
                | BinaryOperator::LowAnd(_)
                | BinaryOperator::Or(_)
                | BinaryOperator::LowOr(_)
        ),
        _ => false,
    }
}

fn truthy_of(
    expr: &Expression,
    var: &dyn Fn(&[u8]) -> Vec<Guard>,
    resolve: &dyn Fn(&Identifier) -> String,
    function: &dyn Fn(&Identifier) -> String,
) -> Vec<Guard> {
    match expr {
        Expression::Parenthesized(p) => truthy(p.expression, var, resolve, function),
        Expression::UnaryPrefix(u) if matches!(u.operator, UnaryPrefixOperator::Not(_)) => {
            falsy(u.operand, var, resolve, function)
        }
        Expression::Binary(b) => match b.operator {
            BinaryOperator::And(_) | BinaryOperator::LowAnd(_) => {
                let mut g = truthy(b.lhs, var, resolve, function);
                g.extend(truthy(b.rhs, var, resolve, function));
                g
            }
            BinaryOperator::Or(_) | BinaryOperator::LowOr(_) => both(
                truthy(b.lhs, var, resolve, function),
                truthy(b.rhs, var, resolve, function),
            ),
            BinaryOperator::Instanceof(_) => match (b.lhs, b.rhs) {
                (Expression::Variable(Variable::Direct(v)), Expression::Identifier(id))
                    if v.name == b"$this" =>
                {
                    vec![Guard::ThisInstanceOf(resolve(id))]
                }
                _ => Vec::new(),
            },
            BinaryOperator::Identical(_) | BinaryOperator::Equal(_) => {
                match (bool_literal(b.lhs), bool_literal(b.rhs)) {
                    (_, Some(true)) => truthy(b.lhs, var, resolve, function),
                    (Some(true), _) => truthy(b.rhs, var, resolve, function),
                    (_, Some(false)) => falsy(b.lhs, var, resolve, function),
                    (Some(false), _) => falsy(b.rhs, var, resolve, function),
                    _ => Vec::new(),
                }
            }
            BinaryOperator::NotIdentical(_) | BinaryOperator::NotEqual(_) => {
                match (bool_literal(b.lhs), bool_literal(b.rhs)) {
                    (_, Some(false)) => truthy(b.lhs, var, resolve, function),
                    (Some(false), _) => truthy(b.rhs, var, resolve, function),
                    (_, Some(true)) => falsy(b.lhs, var, resolve, function),
                    (Some(true), _) => falsy(b.rhs, var, resolve, function),
                    _ => Vec::new(),
                }
            }
            _ => php_version(b, true).into_iter().collect(),
        },
        Expression::Variable(Variable::Direct(v)) => var(v.name),
        Expression::Assignment(a) => truthy(a.rhs, var, resolve, function),
        Expression::Call(Call::Function(call)) => {
            if let Expression::Identifier(id) = call.function
                && function(id)
                    .trim_start_matches('\\')
                    .eq_ignore_ascii_case("method_exists")
                && call.argument_list.arguments.len() >= 2
                && constant_string(
                    call.argument_list
                        .arguments
                        .get(1)
                        .expect("two arguments")
                        .value(),
                    resolve,
                )
                .is_none()
                && let Some(key) = expression_key(expr, resolve, &|id| {
                    let name = function(id);
                    if name
                        .trim_start_matches('\\')
                        .eq_ignore_ascii_case("method_exists")
                    {
                        "\\method_exists".into()
                    } else {
                        name
                    }
                })
            {
                return vec![Guard::MethodExists(key)];
            }
            let Some(guard) = exists_call(call, resolve) else {
                return Vec::new();
            };
            let mut guards = Vec::new();
            if let Guard::Method(key) = &guard {
                guards.push(Guard::MethodSource(
                    key.clone(),
                    call.argument_list
                        .arguments
                        .first()
                        .expect("exists receiver")
                        .value()
                        .span(),
                ));
            }
            guards.push(guard);
            guards
        }
        _ => Vec::new(),
    }
}

pub(super) fn falsy(
    expr: &Expression,
    var: &dyn Fn(&[u8]) -> Vec<Guard>,
    resolve: &dyn Fn(&Identifier) -> String,
    function: &dyn Fn(&Identifier) -> String,
) -> Vec<Guard> {
    let mut guards = falsy_of(expr, var, resolve, function);
    if !compound(expr) {
        super::property_access::narrowed(expr, false, resolve, &mut guards);
        constant_narrowed(expr, false, resolve, function, &mut guards);
    }
    guards
}

fn contains_call(e: &Expression) -> bool {
    struct Calls(bool);
    impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for Calls {
        fn walk_in_expression(&mut self, e: &'ast Expression<'arena>, (): &mut ()) {
            self.0 |= matches!(e, Expression::Call(_));
        }
    }
    let mut calls = Calls(false);
    calls.walk_expression(e, &mut ());
    calls.0
}

fn expression_key(
    e: &Expression,
    resolve: &dyn Fn(&Identifier) -> String,
    function: &dyn Fn(&Identifier) -> String,
) -> Option<String> {
    let key = |e| expression_key(e, resolve, function);
    Some(match super::types::flow::unparen(e) {
        Expression::Variable(Variable::Direct(v)) => String::from_utf8_lossy(v.name).into_owned(),
        Expression::Identifier(id) => format!("\\{}", resolve(id)),
        Expression::Self_(_) => "self".into(),
        Expression::Static(_) => "static".into(),
        Expression::Parent(_) => "parent".into(),
        Expression::Literal(Literal::Integer(i)) => format!("int({})", i.value?),
        Expression::Literal(Literal::String(s)) => format!(
            "string({})",
            s.value?
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        ),
        Expression::Literal(Literal::True(_)) => "true".into(),
        Expression::Literal(Literal::False(_)) => "false".into(),
        Expression::Literal(Literal::Null(_)) => "null".into(),
        Expression::Call(call) => {
            let (callee, args) = match call {
                Call::Function(f) => {
                    let Expression::Identifier(id) = f.function else {
                        return None;
                    };
                    (function(id), &f.argument_list)
                }
                Call::Method(m) => {
                    let method = match &m.method {
                        ClassLikeMemberSelector::Identifier(id) => {
                            String::from_utf8_lossy(id.value).into_owned()
                        }
                        ClassLikeMemberSelector::Variable(Variable::Direct(v)) => {
                            format!("{{{}}}", String::from_utf8_lossy(v.name))
                        }
                        ClassLikeMemberSelector::Expression(e) => {
                            object_property_key(e.expression, resolve, function)?
                        }
                        _ => return None,
                    };
                    (format!("{}->{method}", key(m.object)?), &m.argument_list)
                }
                Call::StaticMethod(m) => {
                    let method = match &m.method {
                        ClassLikeMemberSelector::Identifier(id) => {
                            String::from_utf8_lossy(id.value).into_owned()
                        }
                        ClassLikeMemberSelector::Variable(Variable::Direct(v)) => {
                            String::from_utf8_lossy(v.name).into_owned()
                        }
                        ClassLikeMemberSelector::Expression(e) => {
                            match super::types::flow::unparen(e.expression) {
                                Expression::Variable(Variable::Direct(v)) => {
                                    String::from_utf8_lossy(v.name).into_owned()
                                }
                                e => format!("{{{}}}", key(e)?),
                            }
                        }
                        _ => return None,
                    };
                    (format!("{}::{method}", key(m.class)?), &m.argument_list)
                }
                _ => return None,
            };
            let args: Option<Vec<_>> = args
                .arguments
                .iter()
                .map(|arg| {
                    let value = key(arg.value())?;
                    Some(match arg {
                        Argument::Named(n) => {
                            format!("{}: {value}", String::from_utf8_lossy(n.name.value))
                        }
                        Argument::Positional(p) => {
                            format!("{}{value}", if p.ellipsis.is_some() { "..." } else { "" })
                        }
                    })
                })
                .collect();
            format!("{callee}({})", args?.join(", "))
        }
        Expression::ArrayAccess(a) => format!("{}[{}]", key(a.array)?, key(a.index)?),
        Expression::ArrayAppend(a) => format!("{}[]", key(a.array)?),
        Expression::Access(Access::Property(p)) => {
            let ClassLikeMemberSelector::Identifier(id) = &p.property else {
                return None;
            };
            format!("{}->{}", key(p.object)?, String::from_utf8_lossy(id.value))
        }
        Expression::Access(Access::StaticProperty(p)) => {
            let Variable::Direct(v) = &p.property else {
                return None;
            };
            format!("{}::{}", key(p.class)?, String::from_utf8_lossy(v.name))
        }
        Expression::Access(Access::ClassConstant(a)) => constant_key(a, resolve, function)?,
        _ => return None,
    })
}

static IDENTIFIER: LazyLock<pcre2::bytes::Regex> = LazyLock::new(|| {
    pcre2::bytes::Regex::new(r"^[a-zA-Z_\x80-\xff][a-zA-Z0-9_\x80-\xff]*$")
        .expect("identifier regexp")
});

fn object_property_key(
    e: &Expression,
    resolve: &dyn Fn(&Identifier) -> String,
    function: &dyn Fn(&Identifier) -> String,
) -> Option<String> {
    Some(match super::types::flow::unparen(e) {
        Expression::Literal(Literal::String(s))
            if IDENTIFIER.is_match(s.value?).expect("byte regexp") =>
        {
            String::from_utf8_lossy(s.value?).into_owned()
        }
        e => format!("{{{}}}", expression_key(e, resolve, function)?),
    })
}

fn constant_key(
    a: &ClassConstantAccess,
    resolve: &dyn Fn(&Identifier) -> String,
    function: &dyn Fn(&Identifier) -> String,
) -> Option<String> {
    let name = match &a.constant {
        ClassLikeConstantSelector::Identifier(id) => String::from_utf8_lossy(id.value).into_owned(),
        ClassLikeConstantSelector::Expression(e) => {
            object_property_key(e.expression, resolve, function)?
        }
        ClassLikeConstantSelector::Missing(_) => return None,
    };
    Some(format!(
        "{}::{name}",
        expression_key(a.class, resolve, function)?
    ))
}

fn constant_narrowed(
    e: &Expression,
    truthy: bool,
    resolve: &dyn Fn(&Identifier) -> String,
    function: &dyn Fn(&Identifier) -> String,
    out: &mut Vec<Guard>,
) {
    match super::types::flow::unparen(e) {
        Expression::Access(Access::ClassConstant(a)) => {
            if let Some(key) = constant_key(a, resolve, function) {
                out.push(Guard::ConstantFetch(key));
            }
        }
        Expression::Binary(b)
            if b.operator.is_comparison()
                && !matches!(b.operator, BinaryOperator::Spaceship(_)) =>
        {
            if contains_call(e) {
                return;
            }
            if matches!(
                b.operator,
                BinaryOperator::Equal(_)
                    | BinaryOperator::NotEqual(_)
                    | BinaryOperator::AngledNotEqual(_)
            ) {
                let equal = truthy == matches!(b.operator, BinaryOperator::Equal(_));
                let sentinel = |e: &Expression| {
                    matches!(
                        e,
                        Expression::Literal(
                            Literal::Null(_) | Literal::True(_) | Literal::False(_)
                        )
                    ) || matches!(e, Expression::Literal(Literal::Integer(i)) if i.value == Some(0))
                        || matches!(e, Expression::Literal(Literal::String(s)) if s.value == Some(b""))
                };
                if !equal && !sentinel(b.lhs) && !sentinel(b.rhs) {
                    return;
                }
            }
            constant_narrowed(b.lhs, truthy, resolve, function, out);
            constant_narrowed(b.rhs, truthy, resolve, function, out);
        }
        _ => {}
    }
}

fn falsy_of(
    expr: &Expression,
    var: &dyn Fn(&[u8]) -> Vec<Guard>,
    resolve: &dyn Fn(&Identifier) -> String,
    function: &dyn Fn(&Identifier) -> String,
) -> Vec<Guard> {
    match expr {
        Expression::Parenthesized(p) => falsy(p.expression, var, resolve, function),
        Expression::UnaryPrefix(u) if matches!(u.operator, UnaryPrefixOperator::Not(_)) => {
            truthy(u.operand, var, resolve, function)
        }
        Expression::Binary(b) => match b.operator {
            BinaryOperator::Or(_) | BinaryOperator::LowOr(_) => {
                let mut g = falsy(b.lhs, var, resolve, function);
                g.extend(falsy(b.rhs, var, resolve, function));
                g
            }
            BinaryOperator::And(_) | BinaryOperator::LowAnd(_) => both(
                falsy(b.lhs, var, resolve, function),
                falsy(b.rhs, var, resolve, function),
            ),
            BinaryOperator::Instanceof(_) => match (b.lhs, b.rhs) {
                (Expression::Variable(Variable::Direct(v)), Expression::Identifier(id))
                    if v.name == b"$this" =>
                {
                    vec![Guard::ThisNotInstanceOf(resolve(id))]
                }
                _ => Vec::new(),
            },
            BinaryOperator::Identical(_)
            | BinaryOperator::Equal(_)
            | BinaryOperator::NotIdentical(_)
            | BinaryOperator::NotEqual(_) => {
                let flipped = matches!(
                    b.operator,
                    BinaryOperator::Identical(_) | BinaryOperator::Equal(_)
                );
                match (bool_literal(b.lhs), bool_literal(b.rhs)) {
                    (_, Some(v)) if v != flipped => truthy(b.lhs, var, resolve, function),
                    (Some(v), _) if v != flipped => truthy(b.rhs, var, resolve, function),
                    _ => Vec::new(),
                }
            }
            _ => php_version(b, false).into_iter().collect(),
        },
        _ => Vec::new(),
    }
}

fn both(a: Vec<Guard>, b: Vec<Guard>) -> Vec<Guard> {
    let mut out: Vec<Guard> = a.iter().filter(|g| b.contains(g)).cloned().collect();
    if let (Some((alo, ahi)), Some((blo, bhi))) = (version_range(&a), version_range(&b)) {
        out.retain(|g| !matches!(g, Guard::PhpVersion(..)));
        out.push(Guard::PhpVersion(
            alo.zip(blo).map(|(x, y)| x.min(y)),
            ahi.zip(bhi).map(|(x, y)| x.max(y)),
        ));
    }
    out
}

pub(super) fn version_range(guards: &[Guard]) -> Option<(Option<i64>, Option<i64>)> {
    guards.iter().fold(None, |acc, g| match g {
        Guard::PhpVersion(lo, hi) => {
            let (alo, ahi) = acc.unwrap_or((None, None));
            let hi = match (ahi, *hi) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            Some((alo.max(*lo), hi))
        }
        _ => acc,
    })
}

fn php_version(b: &Binary, holds: bool) -> Option<Guard> {
    let int = |e: &Expression| match e {
        Expression::Literal(Literal::Integer(i)) => i.value.and_then(|v| i64::try_from(v).ok()),
        _ => None,
    };
    let is_version = |e: &Expression| {
        matches!(e, Expression::ConstantAccess(c)
            if c.name.value().strip_prefix(b"\\").unwrap_or(c.name.value()) == b"PHP_VERSION_ID")
    };
    let (n, flip) = if is_version(b.lhs) {
        (int(b.rhs)?, false)
    } else if is_version(b.rhs) {
        (int(b.lhs)?, true)
    } else {
        return None;
    };
    let (less, equal) = match (b.operator, flip) {
        (BinaryOperator::LessThan(_), false) | (BinaryOperator::GreaterThan(_), true) => {
            (true, false)
        }
        (BinaryOperator::LessThanOrEqual(_), false)
        | (BinaryOperator::GreaterThanOrEqual(_), true) => (true, true),
        (BinaryOperator::GreaterThan(_), false) | (BinaryOperator::LessThan(_), true) => {
            (false, false)
        }
        (BinaryOperator::GreaterThanOrEqual(_), false)
        | (BinaryOperator::LessThanOrEqual(_), true) => (false, true),
        _ => return None,
    };
    let (less, equal) = if holds {
        (less, equal)
    } else {
        (!less, !equal)
    };
    Some(match (less, equal) {
        (true, true) => Guard::PhpVersion(None, Some(n)),
        (true, false) => Guard::PhpVersion(None, Some(n - 1)),
        (false, true) => Guard::PhpVersion(Some(n), None),
        (false, false) => Guard::PhpVersion(Some(n + 1), None),
    })
}

fn bool_literal(e: &Expression) -> Option<bool> {
    match e {
        Expression::Literal(Literal::True(_)) => Some(true),
        Expression::Literal(Literal::False(_)) => Some(false),
        _ => None,
    }
}

fn exists_call(call: &FunctionCall, resolve: &dyn Fn(&Identifier) -> String) -> Option<Guard> {
    let Expression::Identifier(id) = call.function else {
        return None;
    };
    let name = match id {
        Identifier::Local(l) => String::from_utf8_lossy(l.value).into_owned(),
        _ => resolve(id),
    }
    .to_ascii_lowercase();
    let arg = call.argument_list.arguments.first()?.value();
    if name.trim_start_matches('\\') == "method_exists" {
        let class = method_receiver(arg, resolve)?;
        let method = call.argument_list.arguments.get(1)?.value();
        let method = constant_string(method, resolve)?;
        return Some(Guard::Method(format!("{class}::{method}")));
    }
    if name.trim_start_matches('\\') == "is_callable" {
        return super::method_callable::literal_guard(arg, resolve).map(Guard::Method);
    }
    let value = constant_string(arg, resolve)?;
    let value = value.trim_start_matches('\\').to_string();
    match name.trim_start_matches('\\') {
        "class_exists" | "interface_exists" | "trait_exists" | "enum_exists" => {
            Some(Guard::Class(value))
        }
        "function_exists" => Some(Guard::Function(value)),
        "define" => Some(Guard::Constant(value)),
        "defined" => Some(match value.split_once("::") {
            Some((class, constant)) => {
                Guard::ClassConstant(format!("{}::{constant}", class.to_ascii_lowercase()))
            }
            None => Guard::Constant(value),
        }),
        _ => None,
    }
}

pub(super) fn method_receiver(
    e: &Expression,
    resolve: &dyn Fn(&Identifier) -> String,
) -> Option<String> {
    let receiver = match e {
        Expression::Parenthesized(p) => return method_receiver(p.expression, resolve),
        Expression::Access(Access::ClassConstant(ClassConstantAccess {
            class: Expression::Static(_),
            constant: ClassLikeConstantSelector::Identifier(c),
            ..
        })) if c.value.eq_ignore_ascii_case(b"class") => "static".to_string(),
        Expression::Access(Access::ClassConstant(ClassConstantAccess {
            class: Expression::Self_(_),
            constant: ClassLikeConstantSelector::Identifier(c),
            ..
        })) if c.value.eq_ignore_ascii_case(b"class") => "self".to_string(),
        Expression::Variable(Variable::Direct(v)) => {
            return Some(String::from_utf8_lossy(v.name).into_owned());
        }
        // MethodExistsTypeSpecifyingExtension specifies whatever expression it is given, a property fetch on a
        // variable (`method_exists($this->tool, 'name')`) as much as the variable
        Expression::Access(Access::Property(_)) => {
            return super::property_access::object_key(e);
        }
        _ => constant_string(e, resolve)?,
    };
    Some(receiver.trim_start_matches('\\').to_ascii_lowercase())
}

pub(super) fn typed_method_receivers(program: &Program) -> Vec<Span> {
    struct Wanted(Vec<Span>);
    impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for Wanted {
        fn walk_in_function_call(&mut self, call: &'ast FunctionCall<'arena>, (): &mut ()) {
            if matches!(
                exists_call(call, &|id| String::from_utf8_lossy(id.value()).into_owned()),
                Some(Guard::Method(_))
            ) {
                self.0.push(
                    call.argument_list
                        .arguments
                        .first()
                        .expect("exists receiver")
                        .value()
                        .span(),
                );
            }
        }
    }
    let mut wanted = Wanted(Vec::new());
    wanted.walk_program(program, &mut ());
    wanted.0
}

fn constant_string(e: &Expression, resolve: &dyn Fn(&Identifier) -> String) -> Option<String> {
    match e {
        Expression::Literal(Literal::String(s)) => {
            s.value.map(|v| String::from_utf8_lossy(v).into_owned())
        }
        Expression::Access(Access::ClassConstant(ClassConstantAccess {
            class: Expression::Identifier(id),
            constant: ClassLikeConstantSelector::Identifier(c),
            ..
        })) if c.value.eq_ignore_ascii_case(b"class") => Some(resolve(id)),
        _ => None,
    }
}

pub(super) fn terminates(s: &Statement) -> bool {
    match s {
        Statement::Return(_) | Statement::Continue(_) | Statement::Break(_) => true,
        Statement::Expression(e) => matches!(
            e.expression,
            Expression::Throw(_) | Expression::Construct(Construct::Exit(_) | Construct::Die(_))
        ),
        Statement::Block(b) => b.statements.iter().last().is_some_and(terminates),
        _ => false,
    }
}

pub(super) fn statements_terminate<'a>(mut s: impl Iterator<Item = &'a Statement<'a>>) -> bool {
    s.any(terminates)
}
/// A `switch` being walked. PHPStan walks each case from the scope before the switch (merged with the end of the case
/// before it, when that one falls through, which leaves nothing it added certain), and the scope after the switch
/// merges the scopes its `break`s and its last case leave it with, and the scope before it when it has no `default`.
pub(super) struct SwitchScope {
    /// Where in `marks` the guards before the first case end.
    mark: Option<usize>,
    /// The expression guards of each way out of the switch.
    exits: Vec<Vec<Guard>>,
    remaining: usize,
    default: bool,
}

pub(super) struct Saved {
    guards: Vec<Guard>,
    marks: Vec<usize>,
    vars: HashMap<Vec<u8>, Vec<Guard>>,
}

impl<'arena> Checker<'_, 'arena> {
    pub(super) fn this_is_never(&self, class: &ClassLikeMetadata) -> bool {
        self.guards.iter().any(|g| match g {
            Guard::ThisNotInstanceOf(x) => {
                self.codebase.get_class_like(x.as_bytes()).is_some_and(|x| {
                    x.kind != SymbolKind::Trait
                        && self
                            .codebase
                            .is_instance_of(class.name.as_bytes(), x.name.as_bytes())
                })
            }
            _ => false,
        })
    }

    pub(super) fn exit_guards<'s>(
        &self,
        statements: impl Iterator<Item = &'s Statement<'arena>>,
    ) -> Vec<Guard>
    where
        'arena: 's,
    {
        let mut guards = Vec::new();
        for s in statements {
            if let Statement::Expression(e) = s
                && let Expression::Call(Call::Function(call)) = e.expression
            {
                guards.extend(self.define_guard(call));
            }
            if let Statement::If(i) = s
                && let IfBody::Statement(b) = &i.body
                && b.else_if_clauses.is_empty()
                && b.else_clause.is_none()
                && terminates(b.statement)
            {
                guards.extend(self.falsy(i.condition).into_iter().filter(|g| {
                    !matches!(
                        g,
                        Guard::ThisNotInstanceOf(_) | Guard::ThisInstanceOf(_) | Guard::File(_)
                    ) && !expression_guard(g)
                }));
            }
        }
        guards
    }

    pub(super) fn define_guard(&self, call: &FunctionCall<'arena>) -> Option<Guard> {
        let Expression::Identifier(id) = call.function else {
            return None;
        };
        let name = id.value().rsplit(|b| *b == b'\\').next().expect("a name");
        if !name.eq_ignore_ascii_case(b"define") {
            return None;
        }
        exists_call(call, &|id| self.resolved(id))
    }

    pub(super) fn truthy(&self, e: &Expression<'arena>) -> Vec<Guard> {
        let mut guards = truthy(
            e,
            &|v| self.vars.get(v).cloned().unwrap_or_default(),
            &|id| self.resolved(id),
            &|id| self.guard_function_name(id),
        );
        guards.extend(super::include_file::guards(self, e, true));
        guards
    }

    /// What an expression statement narrows for the statements after it: the condition of assert()
    /// (NodeScopeResolver), and the arguments of a method whose `@phpstan-assert` tags TypeSpecifier applies. An
    /// asserted `true` or `false` narrows by the argument's truthiness, any other type specifies the argument.
    pub(super) fn statement_assertions(&self, e: &Expression<'arena>) -> Vec<Guard> {
        let (method, args) = match super::types::flow::unparen(e) {
            Expression::Call(Call::Function(call)) => {
                let Expression::Identifier(id) = call.function else {
                    return Vec::new();
                };
                if !self
                    .written_or_resolved(id)
                    .trim_start_matches('\\')
                    .eq_ignore_ascii_case("assert")
                {
                    return Vec::new();
                }
                return (call.argument_list.arguments.first())
                    .map_or_else(Vec::new, |a| self.truthy(a.value()));
            }
            Expression::Call(Call::Method(call)) => (
                self.method_target(call.object, &call.method),
                &call.argument_list,
            ),
            Expression::Call(Call::StaticMethod(call)) => (
                self.method_target(call.class, &call.method),
                &call.argument_list,
            ),
            _ => return Vec::new(),
        };
        let Some(Method::User { f, .. }) = method else {
            return Vec::new();
        };
        let mut guards = Vec::new();
        for (name, assertions) in &f.assertions {
            let Some(i) = f.parameters.iter().position(|p| p.get_name().0 == *name) else {
                continue;
            };
            let Some(arg) = args
                .arguments
                .iter()
                .enumerate()
                .find_map(|(j, a)| match a {
                    Argument::Positional(a) if j == i => Some(a.value),
                    Argument::Named(a) if name.as_bytes()[1..] == *a.name.value => Some(a.value),
                    _ => None,
                })
            else {
                continue;
            };
            for assertion in assertions {
                match assertion {
                    Assertion::IsType(TAtomic::Scalar(s)) if s.is_true() => {
                        guards.extend(self.truthy(arg));
                    }
                    Assertion::IsType(TAtomic::Scalar(s)) if s.is_false() => {
                        guards.extend(self.falsy(arg));
                    }
                    Assertion::IsType(_) | Assertion::IsNotType(_) => {
                        guards.extend(super::property_access::fetch_guard(arg));
                    }
                    _ => {}
                }
            }
        }
        guards
    }

    pub(super) fn falsy(&self, e: &Expression<'arena>) -> Vec<Guard> {
        let mut guards = falsy(
            e,
            &|v| self.vars.get(v).cloned().unwrap_or_default(),
            &|id| self.resolved(id),
            &|id| self.guard_function_name(id),
        );
        guards.extend(super::include_file::guards(self, e, false));
        guards
    }

    fn guard_function_name(&self, id: &Identifier) -> String {
        match id {
            Identifier::Local(l) if !self.names.is_imported(&l.span) => {
                String::from_utf8_lossy(l.value).into_owned()
            }
            _ => format!("\\{}", self.resolved(id)),
        }
    }

    pub(super) fn in_class_exists(&self, name: &str) -> bool {
        self.in_exists_call > 0
            || self
                .guards
                .contains(&Guard::Class(name.trim_start_matches('\\').to_string()))
    }

    pub(super) fn in_function_exists(&self, name: &str) -> bool {
        self.guards
            .contains(&Guard::Function(name.trim_start_matches('\\').to_string()))
    }

    pub(super) fn assignment_key(&self, e: &Expression) -> Option<String> {
        expression_key(e, &|id| self.resolved(id), &|id| {
            self.guard_function_name(id)
        })
    }

    pub(super) fn in_dynamic_method_exists(
        &self,
        receiver: &Expression,
        selector: &Expression,
        name: &str,
    ) -> bool {
        let key = |e| {
            expression_key(e, &|id| self.resolved(id), &|id| {
                self.guard_function_name(id)
            })
        };
        let (Some(receiver), Some(selector)) = (key(receiver), key(selector)) else {
            return false;
        };
        let call = format!("\\method_exists({receiver}, {selector})");
        self.guards.iter().any(|guard| match guard {
            Guard::MethodExists(key) => *key == call,
            Guard::ExprWhen(key, missing) if *key == call => missing.iter().all(|path| {
                path.iter().any(|(key, values)| {
                    *key == selector && !values.iter().any(|value| value == name)
                })
            }),
            _ => false,
        })
    }

    pub(super) fn with_guards(&mut self, extra: Vec<Guard>, body: impl FnOnce(&mut Self)) {
        let saved = self.guards.clone();
        let marks = self.marks.clone();
        let assignments = self.assign.expressions.clone();
        self.guards.extend(extra);
        body(self);
        self.guards = saved;
        self.marks = marks;
        self.assign.expressions = assignments;
    }

    fn retain_guards(&mut self, mut keep: impl FnMut(&Guard) -> bool) {
        let mut removed = Vec::new();
        let mut index = 0;
        self.guards.retain(|guard| {
            let retained = keep(guard);
            if !retained {
                removed.push(index);
            }
            index += 1;
            retained
        });
        for mark in &mut self.marks {
            *mark -= removed.partition_point(|index| *index < *mark);
        }
    }

    pub(super) fn end_guard_block(&mut self) {
        let mark = self.marks.pop().expect("pushed");
        let outgoing = self.guards.split_off(mark);
        self.guards
            .extend(outgoing.into_iter().filter(expression_guard));
    }

    pub(super) fn has_class_constant_type(&self, a: &ClassConstantAccess, name: &str) -> bool {
        let Some(key) = constant_key(a, &|id| self.resolved(id), &|id| {
            self.guard_function_name(id)
        }) else {
            return false;
        };
        self.guards.iter().any(|g| match g {
            Guard::ConstantFetch(k) => *k == key,
            Guard::ExprWhen(k, missing) if *k == key => {
                let ClassLikeConstantSelector::Expression(selector) = &a.constant else {
                    return false;
                };
                let selector =
                    expression_key(selector.expression, &|id| self.resolved(id), &|id| {
                        self.guard_function_name(id)
                    });
                missing.iter().all(|path| {
                    path.iter().any(|(k, values)| {
                        selector.as_ref() == Some(k) && !values.iter().any(|v| v == name)
                    })
                })
            }
            _ => false,
        })
    }

    fn guard_method(
        &self,
        on: &Expression,
        selector: &ClassLikeMemberSelector,
    ) -> Option<Method<'_>> {
        let ClassLikeMemberSelector::Identifier(id) = selector else {
            return None;
        };
        let name = match super::types::flow::unparen(on) {
            Expression::Identifier(id) => self.resolved(id),
            Expression::Self_(_) | Expression::Static(_) => self.class_scope()?.name.to_string(),
            Expression::Parent(_) => self.class_scope()?.direct_parent_class?.to_string(),
            e => match self.phpstan_type(e)? {
                Type::Object(n, _, _)
                | Type::Static(n, _)
                | Type::This(n)
                | Type::EnumCase(n, _) => n,
                _ => return None,
            },
        };
        match super::reflection::known(self, &name)? {
            super::reflection::Known::User(_) => self.method_of(&name, id.value).ok().flatten(),
            super::reflection::Known::Builtin(k) => std::iter::once(k)
                .chain(
                    k.ancestors
                        .iter()
                        .filter_map(|n| self.builtins.classes.get(&n.to_ascii_lowercase())),
                )
                .find_map(|declaring| {
                    declaring
                        .methods
                        .get(&String::from_utf8_lossy(id.value).to_ascii_lowercase())
                        .map(|f| Method::Builtin { declaring, f })
                }),
        }
    }

    /// An instance call PHPStan finds no method reflection for: a user class without the method or `__call`.
    fn missing_method(&self, on: &Expression, selector: &ClassLikeMemberSelector) -> bool {
        let ClassLikeMemberSelector::Identifier(id) = selector else {
            return false;
        };
        let name = match self.phpstan_type(super::types::flow::unparen(on)) {
            Some(Type::Object(n, _, _) | Type::Static(n, _) | Type::This(n)) => n,
            _ => return false,
        };
        matches!(
            super::reflection::known(self, &name),
            Some(super::reflection::Known::User(_))
        ) && matches!(self.method_of(&name, id.value), Ok(None))
            && matches!(self.method_of(&name, b"__call"), Ok(None))
    }

    fn invalidating_method(&self, method: &Method) -> bool {
        match method {
            Method::Builtin { f, .. } => f.side_effects == "Yes",
            Method::User { declaring, f, .. } => {
                if f.name.as_bytes().eq_ignore_ascii_case(b"__construct") {
                    return true;
                }
                if method.variants().all.iter().all(|v| v.void) {
                    return true;
                }
                if let Some(pure) =
                    super::declared::method_purity(self, declaring, f.name.as_bytes()).0
                {
                    return !pure;
                }
                super::declared::with_classes(self, || {
                    // The reflected return, with the PHPDoc it inherits (`{@inheritDoc}` over `@return $this`)
                    let ret = super::declared::codex_return_type(
                        self,
                        f,
                        Some(declaring),
                        &String::from_utf8_lossy(f.name.as_bytes()),
                    );
                    let own = declaring.original_name.to_string();
                    // An override typed natively `static` takes its ancestor's `@return $this`: PHPStan reads that
                    // `$this` as the overriding class, which narrows the native `static`
                    let ret = match (
                        ret,
                        super::declared::method_doc_ret(self, declaring, f.name.as_bytes()),
                    ) {
                        (Type::Static(..), Some(Type::This(n))) => Type::This(n),
                        (ret, _) => ret,
                    };
                    // A `$this` inherited from an ancestor's PHPDoc is `$this` of the class that inherits it
                    let ret = match ret {
                        Type::This(n)
                            if declaring
                                .all_parent_classes
                                .iter()
                                .any(|p| p.as_bytes().eq_ignore_ascii_case(n.as_bytes())) =>
                        {
                            Type::This(own.clone())
                        }
                        ret => ret,
                    };
                    is_super_type_of(&Type::This(own), &ret).yes()
                })
            }
        }
    }

    fn has_fetch_guards(&self) -> bool {
        self.guards.iter().any(|g| {
            matches!(
                g,
                Guard::ConstantFetch(_) | Guard::MethodExists(_) | Guard::ExprWhen(..)
            )
        })
    }

    pub(super) fn invalidate_called_receiver(
        &mut self,
        on: &Expression,
        selector: &ClassLikeMemberSelector,
    ) {
        let Some(key) = expression_key(on, &|id| self.resolved(id), &|id| {
            self.guard_function_name(id)
        }) else {
            return;
        };
        let fetches = self.has_fetch_guards();
        // PHPStan's invalidateExpression($var, requireMoreCharacters: true): the fetches remembered on the receiver
        // (`$model->name = ...`), not the receiver itself
        let remembered: Vec<String> = (self.guards.iter())
            .filter_map(|guard| match guard {
                Guard::Expr(expr)
                    if *expr != key
                        && self.assigned_fetches.contains(expr)
                        && key_contains(expr, &key) =>
                {
                    Some(expr.clone())
                }
                _ => None,
            })
            .collect();
        let remembered_any = !remembered.is_empty();
        if !(fetches || remembered_any) {
            return;
        }
        // MethodCallHandler invalidates after a method with side effects, and after one it cannot find at all; a
        // method Pun cannot answer for (a magic `__call`) leaves the remembered fetches, and the constant fetches go
        let invalidating = match self.guard_method(on, selector) {
            Some(m) => Some(self.invalidating_method(&m)),
            None => self.missing_method(on, selector).then_some(true),
        };
        if fetches && invalidating.is_none_or(|yes| yes) {
            self.invalidate_constant_fetches(&key);
        }
        if remembered_any && invalidating == Some(true) {
            self.retain_guards(
                |guard| !matches!(guard, Guard::Expr(expr) if remembered.contains(expr)),
            );
            for expr in &remembered {
                self.assigned_fetches.remove(expr);
            }
        }
    }

    pub(super) fn invalidate_call_references(&mut self, args: &ArgumentList, references: BitSet) {
        for (arg, reference) in args.arguments.iter().zip(references) {
            if reference {
                self.invalidate_expression(arg.value());
            }
        }
    }

    pub(super) fn invalidate_static_call(&mut self, call: &StaticMethodCall) {
        if !self.has_fetch_guards()
            || !matches!(
                call.class,
                Expression::Identifier(_)
                    | Expression::Self_(_)
                    | Expression::Static(_)
                    | Expression::Parent(_)
            )
        {
            return;
        }
        let invalidate = self
            .guard_method(call.class, &call.method)
            .is_some_and(|m| {
                self.class_scope().is_some_and(|k| {
                    k.original_name
                        .as_bytes()
                        .eq_ignore_ascii_case(m.declaring_name().as_bytes())
                }) && self.invalidating_method(&m)
            });
        if invalidate {
            self.invalidate_constant_fetches("$this");
        }
    }

    fn invalidate_constant_fetches(&mut self, receiver: &str) {
        let class = self.class_scope().map(|k| {
            let parents: Vec<_> = k
                .all_parent_classes
                .iter()
                .chain(k.all_parent_interfaces.iter())
                .map(|n| format!("\\{n}").to_ascii_lowercase())
                .collect();
            (format!("\\{}", k.original_name), parents)
        });
        self.retain_guards(|guard| {
            let key = match guard {
                Guard::ConstantFetch(key) | Guard::MethodExists(key) | Guard::ExprWhen(key, _) => {
                    key
                }
                _ => return true,
            };
            !key_contains(key, receiver)
                && !(receiver == "$this"
                    && ["self::", "static::", "parent::"]
                        .iter()
                        .any(|n| key_contains(key, n)))
                && !(receiver == "$this"
                    && class.as_ref().is_some_and(|(own, parents)| {
                        key_contains(key, own)
                            || parents
                                .iter()
                                .any(|n| key_contains(&key.to_ascii_lowercase(), n))
                    }))
        });
    }

    pub(super) fn assigned_expression(&mut self, a: &Assignment) {
        self.invalidate_expression(a.lhs);
        if matches!(a.operator, AssignmentOperator::Assign(_))
            && let Some(key) = expression_key(a.lhs, &|id| self.resolved(id), &|id| {
                self.guard_function_name(id)
            })
            && let Some(ty) = self.phpstan_type(a.rhs)
        {
            let values = super::names::constant_strings(&ty);
            if !values.is_empty() {
                self.guards.push(Guard::ExprStrings(key, values));
            }
        }
    }

    pub(super) fn guarded_expression(
        &mut self,
        extra: Vec<Guard>,
        e: &Expression<'arena>,
    ) -> Vec<Guard> {
        let mut outgoing = Vec::new();
        self.with_guards(extra, |c| {
            c.walk_expression(e, &mut ());
            outgoing = c.expression_guards();
        });
        outgoing
    }

    pub(super) fn expression_guards(&self) -> Vec<Guard> {
        self.guards
            .iter()
            .filter(|g| expression_guard(g))
            .cloned()
            .collect()
    }

    pub(super) fn enter_switch(&mut self, body: &SwitchBody) {
        self.switch_scopes.push(SwitchScope {
            mark: None,
            exits: Vec::new(),
            remaining: body.cases().len(),
            default: body.has_default_case(),
        });
    }

    pub(super) fn enter_switch_case(&mut self) {
        let Some(switch) = self.switch_scopes.last_mut() else {
            return;
        };
        match switch.mark {
            Some(i) => self.guards.truncate(self.marks[i]),
            None => {
                self.marks.push(self.guards.len());
                switch.mark = Some(self.marks.len() - 1);
            }
        }
    }

    pub(super) fn leave_switch_case(&mut self, statements: &[Statement]) {
        let Some(switch) = self.switch_scopes.last_mut() else {
            return;
        };
        switch.remaining = switch.remaining.saturating_sub(1);
        let last = switch.remaining == 0;
        let exits = match statements.last() {
            Some(Statement::Break(_)) => true,
            _ => last && !statements.iter().any(terminates),
        };
        if exits {
            let guards = self.expression_guards();
            if let Some(switch) = self.switch_scopes.last_mut() {
                switch.exits.push(guards);
            }
        }
    }

    pub(super) fn leave_switch(&mut self) {
        let Some(switch) = self.switch_scopes.pop() else {
            return;
        };
        let Some(i) = switch.mark else {
            return;
        };
        self.guards.truncate(self.marks[i]);
        self.marks.truncate(i);
        let mut exits = switch.exits;
        if !switch.default {
            exits.push(self.expression_guards());
        }
        self.join_expression_guards(&exits);
    }

    pub(super) fn join_expression_guards(&mut self, paths: &[Vec<Guard>]) {
        if paths.len() > 1 {
            self.assign.expressions.clear();
        }
        self.retain_guards(|guard| {
            !expression_guard(guard) || paths.iter().all(|p| p.contains(guard))
        });
        if let Some((first, rest)) = paths.split_first() {
            for guard in first.iter().filter(|g| rest.iter().all(|p| p.contains(g))) {
                if !self.guards.contains(guard) {
                    self.guards.push(guard.clone());
                }
            }
        }
        for guard in paths.iter().flatten() {
            let key = match guard {
                Guard::Expr(key) | Guard::MethodExists(key) | Guard::ConstantFetch(key) => key,
                _ => continue,
            };
            let missing: Vec<_> = paths
                .iter()
                .filter(|p| !p.contains(guard))
                .map(|path| {
                    path.iter()
                        .filter_map(|g| match g {
                            Guard::ExprStrings(key, values) => Some((key.clone(), values.clone())),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                })
                .collect();
            if !missing.is_empty() && missing.iter().all(|p| !p.is_empty()) {
                let guard = Guard::ExprWhen(key.clone(), missing);
                if !self.guards.contains(&guard) {
                    self.guards.push(guard);
                }
            }
        }
    }

    pub(super) fn invalidate_expression(&mut self, e: &Expression) {
        let e = super::types::flow::unparen(e);
        match e {
            Expression::ArrayAccess(a) => return self.invalidate_expression(a.array),
            Expression::ArrayAppend(a) => return self.invalidate_expression(a.array),
            Expression::List(l) => {
                for item in &l.elements {
                    self.invalidate_element(item);
                }
                return;
            }
            Expression::Array(a) => {
                for item in &a.elements {
                    self.invalidate_element(item);
                }
                return;
            }
            _ => {}
        }
        let Some(key) = expression_key(e, &|id| self.resolved(id), &|id| {
            self.guard_function_name(id)
        }) else {
            return;
        };
        self.invalidate_key(&key);
    }

    fn invalidate_key(&mut self, key: &str) {
        let contains_key = |expr: &str| key_contains(expr, key);
        let contains = |guard: &Guard| match guard {
            Guard::Expr(expr)
            | Guard::MethodExists(expr)
            | Guard::ConstantFetch(expr)
            | Guard::ExprStrings(expr, _) => contains_key(expr),
            Guard::ExprWhen(expr, missing) => {
                contains_key(expr) || missing.iter().flatten().any(|(key, _)| contains_key(key))
            }
            _ => false,
        };
        self.retain_guards(|guard| !contains(guard));
    }

    fn invalidate_element(&mut self, item: &ArrayElement) {
        match item {
            ArrayElement::KeyValue(kv) => self.invalidate_expression(kv.value),
            ArrayElement::Value(v) => self.invalidate_expression(v.value),
            _ => {}
        }
    }

    /// A closure or arrow function's scope: what it narrows or assigns stays in it, and its parameters are new
    /// variables, so nothing known about an outer variable of the same name holds for them.
    pub(super) fn enter_anonymous_function(&mut self, parameters: &FunctionLikeParameterList) {
        self.saved.push(Saved {
            guards: self.guards.clone(),
            marks: self.marks.clone(),
            vars: HashMap::new(),
        });
        for parameter in &parameters.parameters {
            self.invalidate_key(&String::from_utf8_lossy(parameter.variable.name));
        }
    }

    pub(super) fn leave_anonymous_function(&mut self) {
        let s = self.saved.pop().expect("entered");
        self.guards = s.guards;
        self.marks = s.marks;
    }

    pub(super) fn enter_function(&mut self, mut guards: Vec<Guard>) {
        self.assign.enter_scope();
        guards.extend(
            self.guards
                .iter()
                .filter(|g| matches!(g, Guard::PhpVersion(..)))
                .cloned(),
        );
        self.saved.push(Saved {
            guards: std::mem::replace(&mut self.guards, guards),
            marks: std::mem::take(&mut self.marks),
            vars: std::mem::take(&mut self.vars),
        });
    }

    fn php_versions(&self) -> Option<(i64, Option<i64>)> {
        const MIN: i64 = 50207;
        match version_range(&self.guards) {
            Some((lo, Some(hi))) if lo.is_none_or(|l| l <= MIN) => {
                Some((i64::from(self.php_version).min(hi), Some(hi)))
            }
            Some((lo, hi)) if lo.is_some_and(|l| l > MIN) || hi.is_some() => {
                Some((lo.unwrap_or(MIN).max(MIN), hi))
            }
            _ => None,
        }
    }

    pub(super) fn surely_at_least(&self, version: i64) -> bool {
        match self.php_versions() {
            Some((lo, hi)) => lo >= version || hi.is_some_and(|h| h < lo),
            None => i64::from(self.php_version) >= version,
        }
    }

    pub(super) fn surely_below(&self, version: i64) -> bool {
        match self.php_versions() {
            Some((lo, hi)) => hi.is_some_and(|h| h < version || h < lo),
            None => i64::from(self.php_version) < version,
        }
    }

    pub(super) fn may_be_at_least(&self, version: i64) -> bool {
        match self.php_versions() {
            Some((lo, hi)) => hi.is_none_or(|h| h >= version || h < lo),
            None => i64::from(self.php_version) >= version,
        }
    }

    pub(super) fn leave_function(&mut self) {
        self.assign.leave_scope();
        let s = self.saved.pop().expect("entered");
        self.guards = s.guards;
        self.marks = s.marks;
        self.vars = s.vars;
    }

    pub(super) fn walk_branch(
        &mut self,
        extra: Vec<Guard>,
        statements: &[&Statement<'arena>],
    ) -> (bool, Vec<Guard>, HashSet<String>) {
        let mut outgoing = Vec::new();
        let mut assignments = HashSet::new();
        self.with_guards(extra, |c| {
            c.marks.push(c.guards.len());
            for s in statements {
                c.walk_statement(s, &mut ());
            }
            outgoing = c.expression_guards();
            assignments.clone_from(&c.assign.expressions);
            let mark = c.marks.pop().expect("pushed");
            c.guards.truncate(mark);
        });
        (
            statements_terminate(statements.iter().copied()),
            outgoing,
            assignments,
        )
    }
}

fn key_contains(expr: &str, key: &str) -> bool {
    expr.match_indices(key).any(|(start, _)| {
        (start == 0
            || expr.as_bytes().get(start - 1).is_some_and(|b| {
                !b.is_ascii_alphanumeric() && !matches!(*b, b'_' | b'\\') && *b < 0x80
            }))
            && (key.ends_with("::")
                || expr
                    .as_bytes()
                    .get(start + key.len())
                    .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_' && *b < 0x80))
    })
}
