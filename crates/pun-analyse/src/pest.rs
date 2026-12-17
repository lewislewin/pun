//! pest-plugin-phpstan's type extensions: the test case class `$this` is bound to in a test's closures
//! (`TestClosureThisTypeExtension`, `WithClosureThisTypeExtension`, `UsesHookClosureThisTypeExtension`, read from
//! `Pest.php`'s `uses()` and `pest()` bindings by `PestConfigReader`), and the type of a property a `beforeEach()`
//! hook assigns on `$this` (`PestHookPropertyReader`, `TestCaseDynamicPropertyTypeExtension`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use mago_allocator::LocalArena;
use mago_analyzer::plugin::context::InvocationInfo;
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::{
    ClosureThisProvider, ExpressionHook, HookContext, HookResult, PluginRegistry, Provider,
    ProviderContext, ProviderMeta,
};
use mago_analyzer::settings::Settings;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::union::TUnion;
use mago_database::file::{File, FileType};
use mago_names::ResolvedNames;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::*;
use mago_syntax::walker::MutWalker;
use mago_word::Word;
use pun_phpstan::types::Type;
use pun_phpstan::{Array, Value};

use crate::Project;

const TEST_CASE: &str = "PHPUnit\\Framework\\TestCase";
const TEST_CALL: &str = "Pest\\PendingCalls\\TestCall";
const USES_CALL: &str = "Pest\\PendingCalls\\UsesCall";
/// `TestClosureThisTypeExtension`'s functions, whose closure is bound to the test case.
const CLOSURE_FUNCTIONS: [&str; 7] = [
    "it",
    "test",
    "describe",
    "beforeEach",
    "afterEach",
    "beforeAll",
    "afterAll",
];

/// The `uses()` and `pest()` bindings of the project's `Pest.php` files.
#[derive(Clone, Debug, Default)]
pub struct Pest {
    /// Classes and traits bound without `in()`, which every test file gets.
    global: Vec<String>,
    /// Classes and traits bound with `in()`, by target: a directory (ending in `/`) or a file.
    targets: Vec<(String, Vec<String>)>,
    /// What each file's `beforeEach()` hooks assign, by file and property (`Pest::needs_first_pass()`).
    hooks: Arc<Mutex<HashMap<String, HookPass>>>,
}

/// A file's pass over its hooks' assignments.
#[derive(Clone, Debug)]
enum HookPass {
    /// The first pass, collecting them; `true` once its registry is built.
    First(bool, HashMap<String, TUnion>),
    /// The main pass, reading them.
    Done(HashMap<String, TUnion>),
}

/// The class a test file's closures are bound to, and the traits bound beside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TestCase {
    pub class: String,
    pub traits: Vec<String>,
    /// Whether a binding names the class, rather than it being PHPUnit's by default.
    pub class_bound: bool,
}

impl TestCase {
    /// `PestTestCaseType::resolve()`: the class with the traits' members, as an intersection.
    pub(crate) fn this_type(&self) -> TUnion {
        let mut object = TNamedObject::new(mago_word::word(&self.class));
        if !self.traits.is_empty() {
            object.intersection_types = Some(Box::new(
                (self.traits.iter())
                    .map(|t| TAtomic::Object(TObject::Named(TNamedObject::new(mago_word::word(t)))))
                    .collect(),
            ));
        }
        TUnion::from_atomic(TAtomic::Object(TObject::Named(object)))
    }
}

impl Pest {
    /// On with the Pest ecosystem, which sets `pest.closureThis`.
    pub fn from_params(params: &Array) -> Option<Pest> {
        params.get_str("pest").and_then(Value::as_array)?;
        Some(Pest::default())
    }

    /// `PestFileDiscoverer::discoverPestFiles()`: the `Pest.php` files among the analysed files, and in the
    /// directories above them up to the project root.
    fn discover(project: &Project) -> Vec<PathBuf> {
        let root = normalize(&project.current_working_directory);
        let mut seen = HashSet::new();
        let mut found = Vec::new();
        for path in &project.analysed {
            let mut dir = path.parent();
            while let Some(d) = dir {
                if !seen.insert(d.to_path_buf()) {
                    break;
                }
                let candidate = d.join("Pest.php");
                if candidate.is_file() {
                    found.push(candidate);
                }
                if normalize(d) == root || !normalize(d).starts_with(&root) {
                    break;
                }
                dir = d.parent();
            }
        }
        found.sort();
        found.dedup();
        found
    }

    fn read_config(&mut self, path: &Path) {
        let Ok(contents) = std::fs::read(path) else {
            return;
        };
        let arena = LocalArena::new();
        let file = File::new(
            std::borrow::Cow::Owned(path.to_string_lossy().into_owned().into_bytes()),
            FileType::Host,
            Some(path.to_path_buf()),
            std::borrow::Cow::Owned(contents),
        );
        let (program, names) = crate::codebase::parse(&arena, &file);
        let dir = path.parent().unwrap_or(Path::new("."));
        for expression in top_level_expressions(program) {
            let Some(chain) = Chain::of(&names, expression) else {
                continue;
            };
            if chain.bound.is_empty() {
                continue;
            }
            match chain.targets {
                Some(targets) => {
                    for target in targets {
                        for key in expand_target(dir, &target) {
                            self.targets.push((key, chain.bound.clone()));
                        }
                    }
                }
                None => self.global.extend(chain.bound),
            }
        }
    }

    /// `PestTestCaseType::resolve()` for the file: its own `uses()` and `pest()` bindings, or else the
    /// directory's, with `PHPUnit\Framework\TestCase` when neither binds a class.
    pub(crate) fn test_case(
        &self,
        codebase: &CodebaseMetadata,
        file: &File,
        program: &Program<'_>,
        names: &ResolvedNames<'_>,
    ) -> TestCase {
        let own: Vec<String> = top_level_expressions(program)
            .filter_map(|e| Chain::of(names, e))
            .filter(|c| c.targets.is_none())
            .flat_map(|c| c.bound)
            .collect();
        let (mut classes, mut traits) = partition(codebase, &own);
        if classes.is_empty() {
            let path = file.path.as_deref().map(normalize).unwrap_or_default();
            let bound: Vec<String> = (self.global.iter().cloned())
                .chain(
                    (self.targets.iter())
                        .filter(|(key, _)| matches(key, &path))
                        .flat_map(|(_, b)| b.iter().cloned()),
                )
                .collect();
            let (directory_classes, directory_traits) = partition(codebase, &bound);
            classes = directory_classes;
            let own_traits = std::mem::take(&mut traits);
            traits = directory_traits;
            for t in own_traits {
                if !traits.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
                    traits.push(t);
                }
            }
        }
        TestCase {
            class_bound: !classes.is_empty(),
            class: classes
                .into_iter()
                .next()
                .unwrap_or_else(|| TEST_CASE.to_string()),
            traits,
        }
    }
}

/// The classes and the traits among `bound`, in order and without repeats; a name that is neither is dropped.
fn partition(codebase: &CodebaseMetadata, bound: &[String]) -> (Vec<String>, Vec<String>) {
    let (mut classes, mut traits) = (Vec::<String>::new(), Vec::<String>::new());
    for name in bound {
        let Some(k) = codebase.get_class_like(name.as_bytes()) else {
            continue;
        };
        let name = String::from_utf8_lossy(k.original_name.as_bytes()).into_owned();
        let out = if k.kind.is_trait() {
            &mut traits
        } else {
            &mut classes
        };
        if !out.iter().any(|x| x.eq_ignore_ascii_case(&name)) {
            out.push(name);
        }
    }
    (classes, traits)
}

fn normalize(path: &Path) -> String {
    std::fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .replace('\\', "/")
}

/// `PestTargetResolver::matches()`: a directory key holds the files below it, a file key only itself.
fn matches(key: &str, path: &str) -> bool {
    if key.ends_with('/') {
        path.starts_with(key)
    } else {
        path == key
    }
}

/// `PestTargetResolver::expandTarget()`: the target from the `Pest.php` file's directory, its glob's matches, or
/// the directory itself when nothing matches.
fn expand_target(dir: &Path, target: &str) -> Vec<String> {
    let path = if Path::new(target).is_absolute() {
        PathBuf::from(target)
    } else {
        dir.join(target)
    };
    let pattern = path.to_string_lossy().into_owned();
    let matched: Vec<PathBuf> = if pattern.contains(['*', '?', '[']) {
        crate::laravel::glob_directories(&pattern)
            .into_iter()
            .map(PathBuf::from)
            .collect()
    } else if path.exists() {
        vec![path.clone()]
    } else {
        Vec::new()
    };
    if matched.is_empty() {
        return vec![format!("{}/", normalize(&path))];
    }
    matched
        .into_iter()
        .map(|m| {
            if m.is_dir() {
                format!("{}/", normalize(&m))
            } else {
                normalize(&m)
            }
        })
        .collect()
}

fn top_level_expressions<'ast, 'arena>(
    program: &'ast Program<'arena>,
) -> impl Iterator<Item = &'ast Expression<'arena>> {
    fn collect<'ast, 'arena>(
        statements: impl Iterator<Item = &'ast Statement<'arena>>,
        out: &mut Vec<&'ast Expression<'arena>>,
    ) {
        for statement in statements {
            match statement {
                Statement::Expression(e) => out.push(e.expression),
                Statement::Namespace(n) => collect(n.statements().iter(), out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    collect(program.statements.iter(), &mut out);
    out.into_iter()
}

/// One `uses(...)` or `pest()` chain: the classes and traits it binds (`uses()`'s arguments, `extend()`'s and
/// `use()`'s), and its `in()` targets when it has any.
struct Chain {
    bound: Vec<String>,
    targets: Option<Vec<String>>,
}

impl Chain {
    fn of(names: &ResolvedNames, expression: &Expression) -> Option<Chain> {
        let mut chain = Chain {
            bound: Vec::new(),
            targets: None,
        };
        let mut calls = Vec::new();
        let mut current = expression;
        loop {
            match current {
                Expression::Call(Call::Method(m)) => {
                    let ClassLikeMemberSelector::Identifier(name) = &m.method else {
                        return None;
                    };
                    calls.push((name.value, &m.argument_list));
                    current = m.object;
                }
                Expression::Call(Call::Function(f)) => {
                    let Expression::Identifier(id) = f.function else {
                        return None;
                    };
                    let name = id
                        .value()
                        .rsplit(|b| *b == b'\\')
                        .next()
                        .unwrap_or_default();
                    if name.eq_ignore_ascii_case(b"uses") {
                        chain.bound.extend(class_arguments(names, &f.argument_list));
                    } else if !name.eq_ignore_ascii_case(b"pest") {
                        return None;
                    }
                    break;
                }
                Expression::Parenthesized(p) => current = p.expression,
                _ => return None,
            }
        }
        for (name, args) in calls.into_iter().rev() {
            if [&b"extend"[..], b"extends", b"use", b"uses"]
                .iter()
                .any(|m| name.eq_ignore_ascii_case(m))
            {
                chain.bound.extend(class_arguments(names, args));
            } else if name.eq_ignore_ascii_case(b"in") {
                let targets = chain.targets.get_or_insert_with(Vec::new);
                targets.extend(
                    args.arguments
                        .iter()
                        .filter_map(|a| target_string(a.value())),
                );
            }
        }
        Some(chain)
    }
}

/// `PestConfigReader::extractAllClassArgs()`: the `X::class` and string arguments.
fn class_arguments(names: &ResolvedNames, args: &ArgumentList) -> Vec<String> {
    args.arguments
        .iter()
        .filter_map(|a| match a.value() {
            Expression::Access(Access::ClassConstant(c))
                if matches!(&c.constant, ClassLikeConstantSelector::Identifier(i) if i.value.eq_ignore_ascii_case(b"class")) =>
            {
                match c.class {
                    Expression::Identifier(id) => {
                        Some(String::from_utf8_lossy(names.get(&id.span())).into_owned())
                    }
                    _ => None,
                }
            }
            Expression::Literal(Literal::String(s)) => s.value.map(|v| {
                String::from_utf8_lossy(v)
                    .replace("\\\\", "\\")
                    .trim_start_matches('\\')
                    .to_string()
            }),
            _ => None,
        })
        .collect()
}

/// `PestTargetResolver::resolveTargetArg()`: a string, `__DIR__` (`.`), or a concatenation of them.
fn target_string(e: &Expression) -> Option<String> {
    match e {
        Expression::Literal(Literal::String(s)) => {
            s.value.map(|v| String::from_utf8_lossy(v).into_owned())
        }
        Expression::MagicConstant(MagicConstant::Directory(_)) => Some(".".to_string()),
        Expression::Binary(b) if b.operator.is_concatenation() => {
            Some(target_string(b.lhs)? + &target_string(b.rhs)?)
        }
        Expression::Parenthesized(p) => target_string(p.expression),
        _ => None,
    }
}

/// Whether `function_like` is one whose closure argument Pest binds to the test case.
fn binds_test_case(function_like: &FunctionLikeIdentifier) -> bool {
    match function_like {
        FunctionLikeIdentifier::Function(name) => {
            let name = name.as_bytes();
            let name = name.strip_prefix(b"\\").unwrap_or(name);
            CLOSURE_FUNCTIONS
                .iter()
                .any(|f| name.eq_ignore_ascii_case(f.as_bytes()))
        }
        FunctionLikeIdentifier::Method(class, method) => {
            let (class, method) = (class.as_bytes(), method.as_bytes());
            (class.eq_ignore_ascii_case(TEST_CALL.as_bytes())
                && method.eq_ignore_ascii_case(b"with"))
                || (class.eq_ignore_ascii_case(USES_CALL.as_bytes())
                    && (method.eq_ignore_ascii_case(b"beforeEach")
                        || method.eq_ignore_ascii_case(b"afterEach")))
        }
        _ => false,
    }
}

/// `TestClosureThisTypeExtension`, `WithClosureThisTypeExtension` and `UsesHookClosureThisTypeExtension`, with the
/// spans of the file's `test()`/`it()` chains' `with()` calls (`WithDatasetClosureNodeVisitor`).
struct ClosureThis(TUnion, HashSet<Span>);

impl Provider for ClosureThis {
    fn meta() -> &'static ProviderMeta {
        static META: ProviderMeta = ProviderMeta::new(
            "pun-pest-closure-this",
            "Pest closure $this",
            "Binds a Pest test's closures to its test case",
        );
        &META
    }
}

impl ClosureThisProvider for ClosureThis {
    fn get_closure_this_type(
        &self,
        _: &ProviderContext<'_, '_, '_>,
        function_like: &FunctionLikeIdentifier,
        _: &[u8],
    ) -> Option<TUnion> {
        binds_test_case(function_like).then(|| self.0.clone())
    }

    /// `WithDatasetClosureNodeVisitor` wraps each argument of a test's `with()` that holds a closure in a closure,
    /// which `WithClosureThisTypeExtension` binds to the test case, so the closures inside it inherit its `$this`.
    fn get_argument_closure_this_type(
        &self,
        _: &ProviderContext<'_, '_, '_>,
        _: &FunctionLikeIdentifier,
        _: &[u8],
        call: Span,
    ) -> Option<TUnion> {
        self.1.contains(&call).then(|| self.0.clone())
    }
}

/// `TestFunctionReturnTypeExtension`: `test()` with no arguments, in a file a binding gives a test case class, is
/// `$this` when that is a test case, and the bound test case otherwise.
struct BareTest(TUnion);

impl Provider for BareTest {
    fn meta() -> &'static ProviderMeta {
        static META: ProviderMeta = ProviderMeta::new(
            "pun-pest-bare-test",
            "Pest test()",
            "Types test() with no arguments as the test case",
        );
        &META
    }
}

impl FunctionReturnTypeProvider for BareTest {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"test")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        if !invocation.arguments().is_empty() {
            return None;
        }
        if let Some(this) = context.get_variable_type(b"$this")
            && !this.possibly_undefined()
            && !this.types.is_empty()
            && this.types.iter().all(|t| match t {
                TAtomic::Object(TObject::Named(n)) => {
                    context.is_instance_of(n.name.as_bytes(), TEST_CASE.as_bytes())
                }
                _ => false,
            })
        {
            return Some((**this).clone());
        }
        Some(self.0.clone())
    }
}

/// `WithDatasetClosureNodeVisitor::isPestTestChain()`: the spans of the `with()` calls on a chain that starts with
/// `test()` or `it()`.
fn dataset_calls(program: &Program<'_>) -> HashSet<Span> {
    struct Datasets(HashSet<Span>);
    impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for Datasets {
        fn walk_in_method_call(&mut self, call: &'ast MethodCall<'arena>, (): &mut ()) {
            let ClassLikeMemberSelector::Identifier(name) = &call.method else {
                return;
            };
            if name.value != b"with" {
                return;
            }
            let mut root = call.object;
            loop {
                match root {
                    Expression::Call(Call::Method(m)) => root = m.object,
                    Expression::Parenthesized(p) => root = p.expression,
                    _ => break,
                }
            }
            let Expression::Call(Call::Function(f)) = root else {
                return;
            };
            let Expression::Identifier(id) = f.function else {
                return;
            };
            let name = id
                .value()
                .rsplit(|b| *b == b'\\')
                .next()
                .unwrap_or_default();
            if name == b"test" || name == b"it" {
                self.0.insert(call.span());
            }
        }
    }
    let mut datasets = Datasets(HashSet::new());
    datasets.walk_program(program, &mut ());
    datasets.0
}

/// `PestHookPropertyReader::parseTestFile()`: the right-hand sides of the `$this->name = ...` statements in the
/// file's `beforeEach()` closures, by span.
fn hook_assignments(program: &Program<'_>) -> HashMap<Span, String> {
    struct Hooks(HashMap<Span, String>);
    impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for Hooks {
        fn walk_in_function_call(&mut self, call: &'ast FunctionCall<'arena>, (): &mut ()) {
            let Expression::Identifier(id) = call.function else {
                return;
            };
            let name = id
                .value()
                .rsplit(|b| *b == b'\\')
                .next()
                .unwrap_or_default();
            if !name.eq_ignore_ascii_case(b"beforeEach") {
                return;
            }
            let hook = call
                .argument_list
                .arguments
                .iter()
                .find_map(|a| match a.value() {
                    Expression::Closure(c) => Some(Some(c)),
                    Expression::ArrowFunction(_) => Some(None),
                    _ => None,
                });
            let Some(Some(closure)) = hook else {
                if let Some(Some(f)) = call
                    .argument_list
                    .arguments
                    .iter()
                    .map(|a| match a.value() {
                        Expression::ArrowFunction(f) => Some(f),
                        _ => None,
                    })
                    .find(Option::is_some)
                {
                    self.assignment(f.expression);
                }
                return;
            };
            for statement in &closure.body.statements {
                match statement {
                    Statement::Expression(e) => self.assignment(e.expression),
                    Statement::Return(r) => {
                        if let Some(e) = r.value {
                            self.assignment(e);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    impl Hooks {
        fn assignment(&mut self, e: &Expression) {
            let Expression::Assignment(a) = e else {
                return;
            };
            if !a.operator.is_assign() {
                return;
            }
            let Expression::Access(Access::Property(p)) = a.lhs else {
                return;
            };
            let ClassLikeMemberSelector::Identifier(name) = &p.property else {
                return;
            };
            // isTestCaseReference(): `$this`, or a bare `test()`, which proxies the running test case
            let test_case = match p.object {
                Expression::Variable(Variable::Direct(v)) => v.name == b"$this",
                Expression::Call(Call::Function(f)) => {
                    f.argument_list.arguments.is_empty()
                        && matches!(f.function, Expression::Identifier(id)
                            if id.value().strip_prefix(b"\\").unwrap_or(id.value()) == b"test")
                }
                _ => false,
            };
            if test_case {
                self.0.insert(
                    a.rhs.span(),
                    String::from_utf8_lossy(name.value).into_owned(),
                );
            }
        }
    }
    let mut hooks = Hooks(HashMap::new());
    hooks.walk_program(program, &mut ());
    hooks.0
}

/// `TestCaseDynamicPropertyTypeExtension`: `$this->name` on a test case without a native `$name` is the union of
/// the non-`mixed` types the file's `beforeEach()` hooks assign to it.
struct HookProperties {
    assignments: HashMap<Span, String>,
    assigned: Mutex<HashMap<String, TUnion>>,
    /// Every hook's types, from a first pass over the file (`Pest::needs_first_pass()`).
    complete: Option<HashMap<String, TUnion>>,
    /// In the first pass, the file and where it keeps what the hooks assign.
    first: Option<(String, Arc<Mutex<HashMap<String, HookPass>>>)>,
}

impl ExpressionHook for HookProperties {
    fn after_expression(
        &self,
        expr: &Expression<'_>,
        context: &mut HookContext<'_, '_>,
    ) -> HookResult<()> {
        if let Some(name) = self.assignments.get(&expr.span()) {
            if let Some(ty) = context.get_expression_type(expr)
                && !ty.is_mixed()
                && !ty.is_never()
            {
                let mut assigned = self.assigned.lock().expect("not poisoned");
                let ty = match assigned.remove(name) {
                    Some(previous) => combine_union_types(
                        &previous,
                        ty,
                        context.codebase(),
                        mago_codex::ttype::combiner::CombinerOptions::default(),
                    ),
                    None => ty.clone(),
                };
                if let Some((file, hooks)) = &self.first
                    && let Some(HookPass::First(_, types)) =
                        hooks.lock().expect("not poisoned").get_mut(file)
                {
                    types.insert(name.clone(), ty.clone());
                }
                assigned.insert(name.clone(), ty);
            }
            return Ok(());
        }
        let Expression::Access(Access::Property(p)) = expr else {
            return Ok(());
        };
        let ClassLikeMemberSelector::Identifier(property) = &p.property else {
            return Ok(());
        };
        let name = String::from_utf8_lossy(property.value).into_owned();
        let complete = self.complete.as_ref().and_then(|c| c.get(&name)).cloned();
        let Some(ty) = complete.or_else(|| {
            self.assigned
                .lock()
                .expect("not poisoned")
                .get(&name)
                .cloned()
        }) else {
            return Ok(());
        };
        let Some(object) = context.get_expression_type(p.object) else {
            return Ok(());
        };
        let codebase = context.codebase();
        let dollar = format!("${name}");
        let test_case = !object.types.is_empty()
            && object.types.iter().all(|atomic| match atomic {
                TAtomic::Object(TObject::Named(n)) => {
                    codebase.is_instance_of(n.name.as_bytes(), TEST_CASE.as_bytes())
                }
                _ => false,
            });
        let native = object.types.iter().any(|atomic| match atomic {
            TAtomic::Object(TObject::Named(n)) => std::iter::once(n.name)
                .chain(n.intersection_types.iter().flat_map(|i| {
                    i.iter().filter_map(|a| match a {
                        TAtomic::Object(TObject::Named(t)) => Some(t.name),
                        _ => None,
                    })
                }))
                .any(|class: Word| {
                    codebase
                        .get_declaring_property_class(class.as_bytes(), dollar.as_bytes())
                        .is_some()
                }),
            _ => false,
        });
        if test_case && !native {
            context.set_expression_type(expr, ty);
        }
        Ok(())
    }
}

impl crate::AnalyseExtension for Pest {
    fn stub_files(&self, _: &Path) -> Vec<PathBuf> {
        Vec::new()
    }

    fn bundled_stub(&self, _: &Path) -> Option<&'static [u8]> {
        None
    }

    fn class_aliases(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    fn prepare_codebase(&self, _: &Project, _: &mut CodebaseMetadata) {}

    fn load(&mut self, project: &Project, _: &CodebaseMetadata) {
        for path in Self::discover(project) {
            self.read_config(&path);
        }
    }

    fn register(&self, registry: &mut PluginRegistry, _: &[u8], _: &ResolvedNames<'_>) {
        registry.register_function_provider(crate::pest_expectations::Expect);
        registry.register_method_provider(crate::pest_expectations::Matchers);
        registry.register_method_provider(crate::pest_expectations::HigherOrder);
        registry.register_expression_hook(crate::pest_expectations::Opposite);
    }

    fn register_file(
        &self,
        registry: &mut PluginRegistry,
        codebase: &CodebaseMetadata,
        file: &File,
        program: &Program<'_>,
        names: &ResolvedNames<'_>,
    ) {
        let test_case = self.test_case(codebase, file, program, names);
        registry.register_closure_this_provider(ClosureThis(
            test_case.this_type(),
            dataset_calls(program),
        ));
        if test_case.class_bound {
            registry.register_function_provider(BareTest(test_case.this_type()));
        }
        let assignments = hook_assignments(program);
        if !assignments.is_empty() {
            let key = String::from_utf8_lossy(&file.name).into_owned();
            let mut hooks = self.hooks.lock().expect("not poisoned");
            let (complete, first) = match hooks.get_mut(&key) {
                Some(HookPass::First(registered @ false, _)) => {
                    *registered = true;
                    (None, true)
                }
                Some(pass @ HookPass::First(true, _)) => {
                    let HookPass::First(_, types) = pass.clone() else {
                        unreachable!("matched above");
                    };
                    *pass = HookPass::Done(types.clone());
                    (Some(types), false)
                }
                Some(HookPass::Done(types)) => (Some(types.clone()), false),
                None => (None, false),
            };
            drop(hooks);
            registry.register_expression_hook(HookProperties {
                assignments,
                assigned: Mutex::new(HashMap::new()),
                complete,
                first: first.then(|| (key, Arc::clone(&self.hooks))),
            });
        }
    }

    /// `PestHookPropertyReader` reads every hook's assignment before the analyser reaches the file, so a property
    /// two hooks assign has both types wherever it is read: a first pass collects them.
    fn needs_first_pass(&self, file: &File, program: &Program<'_>) -> bool {
        let key = String::from_utf8_lossy(&file.name).into_owned();
        let mut hooks = self.hooks.lock().expect("not poisoned");
        if hooks.contains_key(&key) {
            return false;
        }
        let assignments = hook_assignments(program);
        let mut names: Vec<&String> = assignments.values().collect();
        names.sort_unstable();
        let needed = names.windows(2).any(|w| w[0] == w[1]);
        if needed {
            hooks.insert(key, HookPass::First(false, HashMap::new()));
        }
        needed
    }

    fn settings(&self, _: &mut Settings) {}

    fn typed_expressions<'arena>(
        &self,
        _: &ResolvedNames<'arena>,
        _: &Program<'arena>,
    ) -> Vec<Span> {
        Vec::new()
    }

    fn type_node(&self, _: &CodebaseMetadata, _: &str, _: &[Type]) -> Option<Type> {
        None
    }
}
