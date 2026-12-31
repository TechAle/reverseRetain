//! Rust draft port of `packages/core/src/query/*` (piovium/genius-invokation).
#![allow(dead_code, non_snake_case, unused_imports)]

pub mod utils;
pub mod expr_schema;
pub mod s_expr;
pub mod make_ordered;
pub mod primary_query;
pub mod primary_methods;
pub mod relation_methods;
pub mod binary_methods;
pub mod composite_query;
#[path = "macro.rs"]
pub mod macro_;
pub mod dollar;
pub mod runtime;

// Re-export the main API surface (mirrors index.ts).
pub use utils::{
    BINARY_OPERATORS, CompositeOperator, BinaryOperator, DICE_COST_KEY, Expression, IQuery,
    IUnorderedQuery, IN_INITIAL_PILE_KEY, QueryError, QueryResult, RELATIONAL_METHODS,
    StateVariables, StateVariablesKey, UNARY_OPERATORS, UnaryOperator, escape_unsafe_chars,
    variableKeyToExpr, variableKeyToPropertyCode, wrapVariablePredicate,
};
pub use expr_schema::{
    ArbitraryKind, Argument, NonTerminalConfig, NonTerminalsConfig, Rule,
};
pub use s_expr::{
    parseSExpr, parse_sexpr, prettyStringifySExpr, pretty_stringify_sexpr, stringifySExpr,
    stringify_sexpr,
};
pub use make_ordered::{
    MakeOrderedMethods, NumOperand, OrderBySpec, OrderedQuery, VariableSpec,
};
pub use primary_query::{
    createPrimaryQuery, create_primary_query, DefeatedKeyword, PrimaryMethodsInternal,
    PrimaryQuery, PrimaryQueryInitOptions,
};
pub use primary_methods::VarRhs;
pub use relation_methods::*;
pub use binary_methods::BinaryMethods;
pub use composite_query::{
    createCompositeQuery, create_composite_query, create_composite_query_from_queries,
    CompositeQuery,
};
pub use macro_::{create_macros, Macros};
pub use dollar::{dollar, Dollar, DollarKeys, IDollar};
pub use runtime::{
    estimate_expression_depth, getAllEntitiesWithArea, get_all_entities_with_area,
    interpret_expression, queryToExpression, query_to_expression, runQuery, runSExprQuery,
    run_query, run_sexpr_query, should_compile_expression, EntityEntry, EntityWithArea,
    QueryRunner,
};
