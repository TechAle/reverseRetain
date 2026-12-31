//! Draft Rust port of `@gi-tcg/gts-transpiler`
//! (`piovium/genius-invokation/packages/transpiler/src`).
//!
//! # What is ported
//!
//! | TS source | Rust module |
//! | --- | --- |
//! | `types.ts` (GTS AST + ESTree/TS type model) | [`types`] |
//! | `keywords.ts` | [`keywords`] |
//! | `config.ts` | [`config`] |
//! | `parse/gts_plugin.ts` + `parse/loose_plugin.ts` + `parse/index.ts` | [`lexer`] + [`parser`] |
//! | `transform/gts.ts` | [`transform::gts`] |
//! | `transform/erase_ts.ts` | [`transform::erase_ts`] |
//! | `transform/index.ts` | [`transform`] |
//! | `parse/record_call_lparen_plugin.ts` | `CallExpression::l_paren_range` / `NewExpression::l_paren_range` |
//!
//! The parser is a **pure-Rust lexer + recursive-descent/Pratt parser** for the
//! GTS `define ... { ... }` grammar and the JavaScript/TypeScript subset used
//! by the real `packages/data/src/**/*.gts` files (~202 files / ~53k lines).
//! It replaces acorn + `@sveltejs/acorn-typescript` + the two acorn plugins.
//!
//! ## Volar / TypeScript language-service integration
//!
//! The original package also exposes `parseLoose` + `transformForVolar`
//! (`transform/volar/*`) which emit source maps and Volar mappings for IDE
//! tooling (hover, signature help, diagnostics). Porting that is not feasible
//! without embedding the TypeScript/Volar compiler; it is intentionally
//! omitted. The pure-Rust parser still exposes:
//! * exact byte spans + 1-based line / 0-based column locations on every node
//!   and token, plus the full comment list;
//! * `l_paren_range` on calls/new expressions (the purpose of
//!   `record_call_lparen_plugin.ts`);
//! * `parse_loose` recovery nodes (`StatementKind::Raw` / `PatternKind::Raw` /
//!   `ExpressionKind::Raw` with the offending tokens and error message) instead
//!   of failing the whole file.
//!
//! # Supported GTS / TS syntax
//!
//! * `define <attr> <positionals>? { ... } as [private|protected|public] Name;`
//!   with the exact attribute grammar (`GtsDefineStatement`,
//!   `GtsNamedAttributeDefinition`, positional expressions restricted to
//!   subscripts, named attribute blocks, `DirectShortcutFunction`).
//! * Attributes without parentheses/semicolon via ASI, trailing commas before
//!   a named block, string attribute names (leading `~` rejected).
//! * `:expr` / `:{ ... }` shortcut functions in attribute position and `:name`
//!   shortcut arguments inside shortcut/direct-function bodies; nested
//!   `if`, loops, locals, arrow callbacks, object/array literals, template
//!   strings, optional chaining `?.`, non-null `!`, `as` / `satisfies`
//!   casts, generic calls `f<T>(...)`, `new Set<...>()`.
//! * `$` query expressions (`$.my.active`, `$.opp.typeStatus.def(X).union(...)`,
//!   `$.any.var(...)`, `$.macros.*`, spreads and callbacks) — parsed as
//!   ordinary member/call expressions rooted at the `$` identifier.
//! * Top-level/module imports/exports (default, namespace, named, type-only,
//!   `export const`, `export default`, `export * from`, re-exports, import
//!   attributes), `customEvent<T>(...)`, top-level `const`/`let`/`type`/
//!   `interface`/`enum`/`namespace`/`declare`.
//! * Statements: const/let/var + destructuring/rest/defaults, functions,
//!   arrows (single/paren/async, type annotations, destructured params),
//!   classes (fields, methods, getters/setters, static blocks, decorators
//!   parsed), `if`/`else`, `for` (classic/`in`/`of`/`await`), `while`,
//!   `do..while`, `switch`, `try/catch/finally`, `throw`, `return`,
//!   `break`/`continue`/labels, `with`, `debugger`, `function*`, `yield`,
//!   `await`, regex/template literals.
//! * TypeScript type nodes: keywords, references with type arguments, arrays,
//!   tuples (named/optional/rest), unions/intersections, literals, template
//!   literal types, function/constructor types, object type members
//!   (properties, methods, index/call/construct signatures), mapped types,
//!   `keyof`/`typeof`/`infer`, indexed access, conditional types, type
//!   queries, predicates, `import("x").T`, parenthesized types.
//!
//! # Limitations
//!
//! * Volar mappings / JS source printing (`esrap`) / source maps are not
//!   produced; instead `transform()` emits JSON-serializable IR
//!   ([`TransformedProgram`]) mirroring the `createDefine` / `createBinding`
//!   node shape.
//! * Parser is pragmatic rather than a full ECMAScript grammar: JSX, `using`
//!   declarations (`VarKind::Using` exists but the parser treats `using` as an
//!   identifier), class private methods are parsed as normal keys with
//!   `PrivateIdentifier` keys, and a few exotic TS constructs may be captured
//!   only in loose mode. The real data corpus parses in strict mode.
//! * Enums are parsed into `TsEnumDeclaration` (and `TsEnumMember`), but
//!   `erase_ts` rejects them with `TypeScript feature not supported: enums`,
//!   matching the original transpiler.
//! * Decorators are parsed and then rejected by `erase_ts`, matching
//!   `erase_ts.ts`.
//! * The `types.ts` acorn `Parse.Parser` / token-context / plugin typings are
//!   compile-time-only and are not reproduced; the runtime AST/type model is.
//!
//! # Quick start
//!
//! ```ignore
//! use crate::port::draft::gts_transpiler as gts;
//!
//! let ast = gts::parse(source)?;
//! let result = gts::transform(&ast, &gts::TranspileOption::default())?;
//! for (id, root, bindings) in result.program.defines() {
//!     println!("#{id}: {} ({} bindings)", root.name, bindings.len());
//! }
//! // `result.json` is a serializable IR tree suitable for the Rust VM.
//! ```

pub mod config;
pub mod keywords;
pub mod lexer;
pub mod parser;
pub mod transform;
pub mod types;

pub use config::{
    default_gts_config, resolve_gts_config, resolve_gts_config_from_fs,
    resolve_gts_config_sync, GtsConfig, PackageJson, PathModule, ResolveGtsConfigAsyncOptions,
    ResolveGtsConfigSyncOptions, StdPathModule,
};
pub use lexer::{tokenize, LexResult};
pub use parser::{parse, parse_loose, parse_with_options, ParseOptions};
pub use transform::{
    erase_ts, gts_to_ir, gts_to_json, gts_to_json_pretty, transform, transpile, transpile_loose,
    TranspileOption, TranspileResult,
};
pub use types::*;
