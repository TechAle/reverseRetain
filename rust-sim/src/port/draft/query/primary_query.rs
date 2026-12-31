// Ported from packages/core/src/query/primary_query.ts (piovium/genius-invokation).
#![allow(dead_code, non_snake_case)]

use super::utils::{
    Expression, IQuery, IUnorderedQuery, UnaryOperator,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefeatedKeyword {
    DefeatedOnly,
    NoDefeated,
    All,
}

const DEFEATED_ONLY: [&str; 2] = ["defeated", "only"];
const NO_DEFEATED: [&str; 2] = ["defeated", "ignore"];

#[derive(Clone, Debug, Default)]
pub struct PrimaryMethodsInternal {
    constraints: Vec<Expression>,
    defeated_keyword: Option<DefeatedKeyword>,
}

impl PrimaryMethodsInternal {
    pub fn new() -> Self {
        Self {
            constraints: Vec::new(),
            // TS defaults to "noDefeated".
            defeated_keyword: Some(DefeatedKeyword::NoDefeated),
        }
    }

    pub fn setDefeatedConstraint(&mut self, kw: DefeatedKeyword) {
        self.defeated_keyword = Some(kw);
    }

    pub fn set_defeated_constraint(&mut self, kw: DefeatedKeyword) {
        self.setDefeatedConstraint(kw);
    }

    pub fn addConstraint(&mut self, constraints: impl IntoIterator<Item = Expression>) {
        self.constraints.extend(constraints);
    }

    pub fn add_constraint(&mut self, constraint: Expression) {
        self.constraints.push(constraint);
    }

    pub fn toExpressionUnordered(&self) -> Expression {
        let mut final_constraints: Vec<Expression> = Vec::new();
        match self.defeated_keyword.unwrap_or(DefeatedKeyword::NoDefeated) {
            DefeatedKeyword::DefeatedOnly => {
                final_constraints.push(Expression::List(
                    DEFEATED_ONLY
                        .iter()
                        .map(|s| Expression::String((*s).to_string()))
                        .collect(),
                ));
            }
            DefeatedKeyword::NoDefeated => {
                final_constraints.push(Expression::List(
                    NO_DEFEATED
                        .iter()
                        .map(|s| Expression::String((*s).to_string()))
                        .collect(),
                ));
            }
            DefeatedKeyword::All => {}
        }
        final_constraints.extend(self.constraints.iter().cloned());

        // An optimization to avoid unnecessary nesting of "intersection".
        if final_constraints.len() == 1 {
            final_constraints.into_iter().next().unwrap()
        } else {
            let mut flattened = Vec::new();
            for constr in final_constraints {
                let is_intersection = constr
                    .as_list()
                    .and_then(|l| l.first())
                    .and_then(Expression::as_str)
                    == Some("intersection");
                if is_intersection {
                    if let Expression::List(mut list) = constr {
                        list.remove(0);
                        flattened.extend(list);
                    }
                } else {
                    flattened.push(constr);
                }
            }
            let mut list = vec![Expression::String("intersection".to_string())];
            list.extend(flattened);
            Expression::List(list)
        }
    }

    pub fn to_expression_unordered(&self) -> Expression {
        self.toExpressionUnordered()
    }
}

#[derive(Clone, Debug, Default)]
pub struct PrimaryQueryInitOptions {
    pub leading_unary_op: Option<UnaryOperator>,
    pub init_expression: Vec<Expression>,
}

#[derive(Clone, Debug)]
pub struct PrimaryQuery {
    pub(crate) internal: PrimaryMethodsInternal,
    pub(crate) leading_unary_op: Option<UnaryOperator>,
}

impl PrimaryQuery {
    pub fn new(options: PrimaryQueryInitOptions) -> Self {
        let mut internal = PrimaryMethodsInternal::new();
        if !options.init_expression.is_empty() {
            internal.addConstraint(options.init_expression);
        }
        Self {
            internal,
            leading_unary_op: options.leading_unary_op,
        }
    }
}

impl IUnorderedQuery for PrimaryQuery {
    fn toExpressionUnordered(&self) -> Expression {
        if let Some(op) = self.leading_unary_op {
            return Expression::List(vec![
                Expression::String(op.as_str().to_string()),
                self.internal.toExpressionUnordered(),
            ]);
        }
        self.internal.toExpressionUnordered()
    }
}

impl IQuery for PrimaryQuery {
    fn toExpression(&self) -> Expression {
        self.toExpressionUnordered()
    }
}

pub fn createPrimaryQuery(options: PrimaryQueryInitOptions) -> PrimaryQuery {
    PrimaryQuery::new(options)
}

pub fn create_primary_query(options: PrimaryQueryInitOptions) -> PrimaryQuery {
    PrimaryQuery::new(options)
}
