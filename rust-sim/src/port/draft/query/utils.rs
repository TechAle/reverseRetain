// Ported from packages/core/src/query/utils.ts (piovium/genius-invokation).
//! Shared query DSL concepts: S-expression AST, operators, variable keys and errors.
#![allow(dead_code, non_snake_case)]

use serde_json::Value;
use std::collections::HashMap;
use std::fmt;

/// A tiny S-expression structure. Can be a string, a number, or a recursive list.
/// This mirrors the TypeScript `Expression = string | number | Expression[]`.
#[derive(Clone, Debug, PartialEq)]
pub enum Expression {
    String(String),
    Number(f64),
    List(Vec<Expression>),
}

impl Expression {
    pub fn string(s: impl Into<String>) -> Self {
        Expression::String(s.into())
    }
    pub fn number(n: impl Into<f64>) -> Self {
        Expression::Number(n.into())
    }
    pub fn list(items: Vec<Expression>) -> Self {
        Expression::List(items)
    }
    pub fn is_string(&self) -> bool {
        matches!(self, Expression::String(_))
    }
    pub fn is_number(&self) -> bool {
        matches!(self, Expression::Number(_))
    }
    pub fn is_list(&self) -> bool {
        matches!(self, Expression::List(_))
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Expression::String(s) => Some(s.as_str()),
            _ => None,
        }
    }
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Expression::Number(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_list(&self) -> Option<&[Expression]> {
        match self {
            Expression::List(v) => Some(v.as_slice()),
            _ => None,
        }
    }
    pub fn into_list(self) -> Option<Vec<Expression>> {
        match self {
            Expression::List(v) => Some(v),
            _ => None,
        }
    }
    /// Converts from `serde_json::Value`, accepting only string/number/array.
    pub fn from_json_value(value: &Value) -> Result<Self, QueryError> {
        match value {
            Value::String(s) => Ok(Expression::String(s.clone())),
            Value::Number(n) => n
                .as_f64()
                .map(Expression::Number)
                .ok_or_else(|| QueryError::message("Invalid expression number.")),
            Value::Array(arr) => {
                let mut out = Vec::with_capacity(arr.len());
                for item in arr {
                    out.push(Expression::from_json_value(item)?);
                }
                Ok(Expression::List(out))
            }
            _ => Err(QueryError::message("Invalid expression type.")),
        }
    }
    /// Converts to `serde_json::Value`. Non-finite numbers become JSON null,
    /// matching `JSON.stringify` behavior for `NaN`/`Infinity`.
    pub fn to_json_value(&self) -> Value {
        match self {
            Expression::String(s) => Value::String(s.clone()),
            Expression::Number(n) => serde_json::Number::from_f64(*n)
                .map(Value::Number)
                .unwrap_or(Value::Null),
            Expression::List(items) => {
                Value::Array(items.iter().map(|item| item.to_json_value()).collect())
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum QueryError {
    Message(String),
    UnsupportedFunction(String),
}

impl QueryError {
    pub fn message(msg: impl Into<String>) -> Self {
        QueryError::Message(msg.into())
    }
    pub fn unsupported_function(code: impl Into<String>) -> Self {
        QueryError::UnsupportedFunction(code.into())
    }
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QueryError::Message(m) => f.write_str(m),
            QueryError::UnsupportedFunction(code) => {
                write!(f, "Cannot execute JavaScript function in Rust port: {code}")
            }
        }
    }
}

impl std::error::Error for QueryError {}

pub type QueryResult<T> = Result<T, QueryError>;

/// Special variable keys, corresponding to the `Symbol.for` keys in the TS code.
pub const DICE_COST_KEY: &str = "GiTcgCore/query/varKey/diceCost";
pub const IN_INITIAL_PILE_KEY: &str = "GiTcgCore/query/varKey/inInitialPile";

/// Runtime variable map. Missing keys correspond to `undefined` in JS.
pub type StateVariables = HashMap<String, f64>;

/// Query object with a full expression representation.
pub trait IQuery {
    fn toExpression(&self) -> Expression;
}

/// Query object that may be used inside composite/relation expressions.
pub trait IUnorderedQuery: IQuery {
    fn toExpressionUnordered(&self) -> Expression;
}

impl<T: IUnorderedQuery + ?Sized> IQuery for &T {
    fn toExpression(&self) -> Expression {
        (*self).toExpression()
    }
}

pub const RELATIONAL_METHODS: [&str; 4] = ["has", "at", "with", "on"];

pub const UNARY_OPERATORS: [&str; 6] = [
    "has",
    "at",
    "with",
    "on",
    "not",
    "recentOppFrom",
];

pub const BINARY_OPERATORS: [&str; 4] = ["orElse", "exclude", "union", "intersection"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnaryOperator {
    Has,
    At,
    With,
    On,
    Not,
    RecentOppFrom,
}
impl UnaryOperator {
    pub fn as_str(&self) -> &'static str {
        match self {
            UnaryOperator::Has => "has",
            UnaryOperator::At => "at",
            UnaryOperator::With => "with",
            UnaryOperator::On => "on",
            UnaryOperator::Not => "not",
            UnaryOperator::RecentOppFrom => "recentOppFrom",
        }
    }
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "has" => Some(Self::Has),
            "at" => Some(Self::At),
            "with" => Some(Self::With),
            "on" => Some(Self::On),
            "not" => Some(Self::Not),
            "recentOppFrom" => Some(Self::RecentOppFrom),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BinaryOperator {
    OrElse,
    Exclude,
    Union,
    Intersection,
}
impl BinaryOperator {
    pub fn as_str(&self) -> &'static str {
        match self {
            BinaryOperator::OrElse => "orElse",
            BinaryOperator::Exclude => "exclude",
            BinaryOperator::Union => "union",
            BinaryOperator::Intersection => "intersection",
        }
    }
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "orElse" => Some(Self::OrElse),
            "exclude" => Some(Self::Exclude),
            "union" => Some(Self::Union),
            "intersection" => Some(Self::Intersection),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CompositeOperator {
    Unary(UnaryOperator),
    Binary(BinaryOperator),
}
impl CompositeOperator {
    pub fn as_str(&self) -> &'static str {
        match self {
            CompositeOperator::Unary(u) => u.as_str(),
            CompositeOperator::Binary(b) => b.as_str(),
        }
    }
    pub fn from_str(s: &str) -> Option<Self> {
        UnaryOperator::from_str(s)
            .map(CompositeOperator::Unary)
            .or_else(|| BinaryOperator::from_str(s).map(CompositeOperator::Binary))
    }
}

/// A variable name or special key.
pub type StateVariablesKey = String;

pub fn variableKeyToExpr(key: &str) -> Expression {
    if key == DICE_COST_KEY {
        Expression::list(vec![Expression::string("special:diceCost")])
    } else if key == IN_INITIAL_PILE_KEY {
        Expression::list(vec![Expression::string("special:inInitialPile")])
    } else {
        Expression::string(key)
    }
}

fn json_quote(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

pub fn variableKeyToPropertyCode(key: &str) -> String {
    if key == DICE_COST_KEY || key == IN_INITIAL_PILE_KEY {
        format!("Symbol.for({})", json_quote(key))
    } else {
        json_quote(key)
    }
}

/// Mirror of the `escapeUnsafeChars` helper in primary_methods.ts.
pub fn escape_unsafe_chars(str: &str) -> String {
    let mut out = String::with_capacity(str.len());
    for ch in str.chars() {
        match ch {
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            other => out.push(other),
        }
    }
    out
}

/// Mirror of the wrapped predicate source generated by `PrimaryMethodsImpl.var`
/// when a function predicate is supplied. In Rust this source is stored in the
/// S-expression but cannot be executed without a JS runtime (see runtime::QueryRunner).
pub fn wrapVariablePredicate(name: &str, fnCode: &str) -> String {
    let prop = escape_unsafe_chars(&variableKeyToPropertyCode(name));
    format!(
        "(v) => {{\n          const value = Number(v[{prop}]);\n          return value === value && ({fnCode})(value);\n        }}"
    )
}

// Type-level helpers in utils.ts (IsExtends, StrictlySuperTypeOf, etc.) have
// no runtime counterpart in Rust. Meta information used by the query builder is
// represented by the expression itself in this port.
