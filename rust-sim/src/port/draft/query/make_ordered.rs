// Ported from packages/core/src/query/make_ordered.ts (piovium/genius-invokation).
#![allow(dead_code, non_snake_case)]

use super::utils::{
    variableKeyToExpr, Expression, IQuery, IUnorderedQuery,
};

/// TS `SExprSchema.OrderBySpec = ["expr", NumericalExpression] | ["fn", string]`.
#[derive(Clone, Debug, PartialEq)]
pub enum OrderBySpec {
    Expr(Expression),
    Fn(String),
}

impl OrderBySpec {
    pub fn toExpression(&self) -> Expression {
        match self {
            OrderBySpec::Expr(expr) => Expression::List(vec![
                Expression::String("expr".to_string()),
                expr.clone(),
            ]),
            OrderBySpec::Fn(code) => Expression::List(vec![
                Expression::String("fn".to_string()),
                Expression::String(code.clone()),
            ]),
        }
    }
    pub fn to_expression(&self) -> Expression {
        self.toExpression()
    }
}

/// TS `VariableSpec = ["expr", BooleanExpression] | ["fn", string]`.
#[derive(Clone, Debug, PartialEq)]
pub enum VariableSpec {
    Expr(Expression),
    Fn(String),
}

impl VariableSpec {
    pub fn toExpression(&self) -> Expression {
        match self {
            VariableSpec::Expr(expr) => Expression::List(vec![
                Expression::String("expr".to_string()),
                expr.clone(),
            ]),
            VariableSpec::Fn(code) => Expression::List(vec![
                Expression::String("fn".to_string()),
                Expression::String(code.clone()),
            ]),
        }
    }
    pub fn to_expression(&self) -> Expression {
        self.toExpression()
    }
}

/// Operand accepted by `orderBy(lhs, op, rhs)`.
#[derive(Clone, Debug, PartialEq)]
pub enum NumOperand {
    Number(f64),
    Variable(String),
}

impl NumOperand {
    pub fn toExpression(&self) -> Expression {
        match self {
            NumOperand::Number(n) => Expression::Number(*n),
            NumOperand::Variable(key) => variableKeyToExpr(key),
        }
    }
    pub fn to_expression(&self) -> Expression {
        self.toExpression()
    }
}

impl From<f64> for NumOperand {
    fn from(value: f64) -> Self {
        NumOperand::Number(value)
    }
}
impl From<i32> for NumOperand {
    fn from(value: i32) -> Self {
        NumOperand::Number(value as f64)
    }
}
impl From<usize> for NumOperand {
    fn from(value: usize) -> Self {
        NumOperand::Number(value as f64)
    }
}
impl From<&str> for NumOperand {
    fn from(value: &str) -> Self {
        NumOperand::Variable(value.to_string())
    }
}
impl From<String> for NumOperand {
    fn from(value: String) -> Self {
        NumOperand::Variable(value)
    }
}

#[derive(Clone, Debug)]
pub struct OrderedQuery {
    unordered_query: Expression,
    limit_count: f64,
    order_by_specs: Vec<OrderBySpec>,
}

impl OrderedQuery {
    pub fn new(unordered_query: Expression) -> Self {
        Self {
            unordered_query,
            limit_count: f64::INFINITY,
            order_by_specs: Vec::new(),
        }
    }

    pub fn orderByFn(mut self, fn_code: impl Into<String>) -> Self {
        self.order_by_specs
            .push(OrderBySpec::Fn(fn_code.into()));
        self
    }
    pub fn order_by_fn(self, fn_code: impl Into<String>) -> Self {
        self.orderByFn(fn_code)
    }

    pub fn orderBy(mut self, variable: &str) -> Self {
        self.order_by_specs
            .push(OrderBySpec::Expr(variableKeyToExpr(variable)));
        self
    }
    pub fn order_by(self, variable: &str) -> Self {
        self.orderBy(variable)
    }

    pub fn orderByExpr<L: Into<NumOperand>, R: Into<NumOperand>>(
        mut self,
        lhs: L,
        op: &str,
        rhs: R,
    ) -> Self {
        let lhs_expr = lhs.into().toExpression();
        let rhs_expr = rhs.into().toExpression();
        self.order_by_specs.push(OrderBySpec::Expr(Expression::List(
            vec![
                Expression::String(op.to_string()),
                lhs_expr,
                rhs_expr,
            ],
        )));
        self
    }
    pub fn order_by_expr<L: Into<NumOperand>, R: Into<NumOperand>>(
        self,
        lhs: L,
        op: &str,
        rhs: R,
    ) -> Self {
        self.orderByExpr(lhs, op, rhs)
    }

    pub fn orderByRaw(mut self, specs: impl IntoIterator<Item = OrderBySpec>) -> Self {
        self.order_by_specs.extend(specs);
        self
    }
    pub fn order_by_raw(self, specs: impl IntoIterator<Item = OrderBySpec>) -> Self {
        self.orderByRaw(specs)
    }

    pub fn limit(mut self, count: f64) -> Self {
        self.limit_count = count;
        self
    }
}

impl IQuery for OrderedQuery {
    fn toExpression(&self) -> Expression {
        Expression::List(vec![
            Expression::String("orderBy".to_string()),
            self.unordered_query.clone(),
            Expression::List(
                self.order_by_specs
                    .iter()
                    .map(OrderBySpec::toExpression)
                    .collect(),
            ),
            Expression::Number(self.limit_count),
        ])
    }
}

/// Methods mixed into unordered query builders in TS.
pub trait MakeOrderedMethods: IUnorderedQuery + Sized {
    fn orderByFn(self, fn_code: impl Into<String>) -> OrderedQuery {
        OrderedQuery::new(self.toExpressionUnordered()).orderByFn(fn_code)
    }
    fn order_by_fn(self, fn_code: impl Into<String>) -> OrderedQuery {
        self.orderByFn(fn_code)
    }
    fn orderBy(self, variable: &str) -> OrderedQuery {
        OrderedQuery::new(self.toExpressionUnordered()).orderBy(variable)
    }
    fn order_by(self, variable: &str) -> OrderedQuery {
        self.orderBy(variable)
    }
    fn orderByExpr<L: Into<NumOperand>, R: Into<NumOperand>>(
        self,
        lhs: L,
        op: &str,
        rhs: R,
    ) -> OrderedQuery {
        OrderedQuery::new(self.toExpressionUnordered()).orderByExpr(lhs, op, rhs)
    }
    fn order_by_expr<L: Into<NumOperand>, R: Into<NumOperand>>(
        self,
        lhs: L,
        op: &str,
        rhs: R,
    ) -> OrderedQuery {
        self.orderByExpr(lhs, op, rhs)
    }
    fn orderByRaw(self, specs: impl IntoIterator<Item = OrderBySpec>) -> OrderedQuery {
        OrderedQuery::new(self.toExpressionUnordered()).orderByRaw(specs)
    }
    fn order_by_raw(self, specs: impl IntoIterator<Item = OrderBySpec>) -> OrderedQuery {
        self.orderByRaw(specs)
    }
    fn limit(self, count: f64) -> OrderedQuery {
        OrderedQuery::new(self.toExpressionUnordered()).limit(count)
    }
}
