//! Closure `$this` providers for the analyzer plugin system.

use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;

/// PHPStan's `FunctionParameterClosureThisExtension` and `MethodParameterClosureThisExtension`: the type `$this` has
/// in an inline closure passed as `parameter` (`$name`) of `function_like`, instead of its `@param-closure-this` tag.
pub trait ClosureThisProvider: Provider {
    fn get_closure_this_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        function_like: &FunctionLikeIdentifier,
        parameter: &[u8],
    ) -> Option<TUnion>;
}
