// Ported from packages/core/src/query/composite_query.ts (piovium/genius-invokation).
#![allow(dead_code, non_snake_case)]

use super::binary_methods::BinaryMethods;
use super::make_ordered::{MakeOrderedMethods, NumOperand, OrderBySpec, OrderedQuery};
use super::utils::{
    BinaryOperator, CompositeOperator, Expression, IQuery, IUnorderedQuery, QueryError, QueryResult,
    UnaryOperator,
};

#[derive(Clone, Debug)]
pub struct CompositeQuery {
    pub(crate) type_: CompositeOperator,
    pub(crate) operands: Vec<Expression>,
}

impl CompositeQuery {
    pub fn new(type_: CompositeOperator, operands: Vec<Expression>) -> Self {
        Self { type_, operands }
    }

    pub fn try_to_expression_unordered(&self) -> QueryResult<Expression> {
        let op_name = self.type_.as_str();
        if matches!(
            self.type_,
            CompositeOperator::Unary(
                UnaryOperator::Not
                    | UnaryOperator::Has
                    | UnaryOperator::At
                    | UnaryOperator::With
                    | UnaryOperator::On
                    | UnaryOperator::RecentOppFrom
            )
        ) {
            if self.operands.len() != 1 {
                return Err(QueryError::message(format!(
                    "{op_name} operator requires exactly 1 operands"
                )));
            }
            return Ok(Expression::List(vec![
                Expression::String(op_name.to_string()),
                self.operands[0].clone(),
            ]));
        }
        if matches!(
            self.type_,
            CompositeOperator::Binary(BinaryOperator::OrElse | BinaryOperator::Exclude)
        ) {
            if self.operands.len() != 2 {
                return Err(QueryError::message(format!(
                    "{op_name} operator requires exactly 2 operands"
                )));
            }
            return Ok(Expression::List(vec![
                Expression::String(op_name.to_string()),
                self.operands[0].clone(),
                self.operands[1].clone(),
            ]));
        }
        let mut list = vec![Expression::String(op_name.to_string())];
        list.extend(self.operands.iter().cloned());
        Ok(Expression::List(list))
    }

    pub fn try_to_expression(&self) -> QueryResult<Expression> {
        self.try_to_expression_unordered()
    }
}

impl IUnorderedQuery for CompositeQuery {
    fn toExpressionUnordered(&self) -> Expression {
        self.try_to_expression_unordered()
            .expect("invalid composite query operand count")
    }
}

impl IQuery for CompositeQuery {
    fn toExpression(&self) -> Expression {
        self.toExpressionUnordered()
    }
}

impl BinaryMethods for CompositeQuery {}
impl MakeOrderedMethods for CompositeQuery {}

pub fn createCompositeQuery(
    type_: CompositeOperator,
    operands: Vec<Expression>,
) -> CompositeQuery {
    CompositeQuery::new(type_, operands)
}

pub fn create_composite_query(
    type_: CompositeOperator,
    operands: Vec<Expression>,
) -> CompositeQuery {
    CompositeQuery::new(type_, operands)
}

pub fn create_composite_query_from_queries(
    type_: CompositeOperator,
    operands: &[&dyn IUnorderedQuery],
) -> CompositeQuery {
    CompositeQuery::new(
        type_,
        operands
            .iter()
            .map(|q| q.toExpressionUnordered())
            .collect(),
    )
}


impl CompositeQuery {
    pub fn orElse<R: IUnorderedQuery + ?Sized>(&self, rhs: &R) -> CompositeQuery {
        <Self as BinaryMethods>::orElse(self, rhs)
    }
    pub fn exclude<R: IUnorderedQuery + ?Sized>(&self, rhs: &R) -> CompositeQuery {
        <Self as BinaryMethods>::exclude(self, rhs)
    }
    pub fn union<R: IUnorderedQuery + ?Sized>(&self, rhs: &R) -> CompositeQuery {
        <Self as BinaryMethods>::union(self, rhs)
    }
    pub fn intersection<R: IUnorderedQuery + ?Sized>(&self, rhs: &R) -> CompositeQuery {
        <Self as BinaryMethods>::intersection(self, rhs)
    }
    pub fn orderByFn(self, fn_code: impl Into<String>) -> OrderedQuery {
        <Self as MakeOrderedMethods>::orderByFn(self, fn_code)
    }
    pub fn orderBy(self, variable: &str) -> OrderedQuery {
        <Self as MakeOrderedMethods>::orderBy(self, variable)
    }
    pub fn orderByExpr<L: Into<NumOperand>, R: Into<NumOperand>>(
        self,
        lhs: L,
        op: &str,
        rhs: R,
    ) -> OrderedQuery {
        <Self as MakeOrderedMethods>::orderByExpr(self, lhs, op, rhs)
    }
    pub fn orderByRaw(self, specs: impl IntoIterator<Item = OrderBySpec>) -> OrderedQuery {
        <Self as MakeOrderedMethods>::orderByRaw(self, specs)
    }
    pub fn limit(self, count: f64) -> OrderedQuery {
        <Self as MakeOrderedMethods>::limit(self, count)
    }
}
