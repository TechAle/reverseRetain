// Ported from packages/core/src/query/binary_methods.ts (piovium/genius-invokation).
#![allow(dead_code, non_snake_case)]

use super::composite_query::CompositeQuery;
use super::utils::{BinaryOperator, CompositeOperator, IUnorderedQuery};

fn combine<L: IUnorderedQuery + ?Sized, R: IUnorderedQuery + ?Sized>(
    op: BinaryOperator,
    lhs: &L,
    rhs: &R,
) -> CompositeQuery {
    CompositeQuery::new(
        CompositeOperator::Binary(op),
        vec![lhs.toExpressionUnordered(), rhs.toExpressionUnordered()],
    )
}

/// Binary operators mixed into every unordered query (`orElse`, `exclude`,
/// `union`, `intersection`).
pub trait BinaryMethods: IUnorderedQuery + Sized {
    fn orElse<R: IUnorderedQuery + ?Sized>(&self, rhs: &R) -> CompositeQuery {
        combine(BinaryOperator::OrElse, self, rhs)
    }
    fn or_else<R: IUnorderedQuery + ?Sized>(&self, rhs: &R) -> CompositeQuery {
        self.orElse(rhs)
    }
    fn exclude<R: IUnorderedQuery + ?Sized>(&self, rhs: &R) -> CompositeQuery {
        combine(BinaryOperator::Exclude, self, rhs)
    }
    fn union<R: IUnorderedQuery + ?Sized>(&self, rhs: &R) -> CompositeQuery {
        combine(BinaryOperator::Union, self, rhs)
    }
    fn intersection<R: IUnorderedQuery + ?Sized>(&self, rhs: &R) -> CompositeQuery {
        combine(BinaryOperator::Intersection, self, rhs)
    }
}
