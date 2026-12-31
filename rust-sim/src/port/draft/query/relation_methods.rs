// Ported from packages/core/src/query/relation_methods.ts (piovium/genius-invokation).
#![allow(dead_code, non_snake_case)]

use super::primary_query::PrimaryQuery;
use super::utils::{Expression, IUnorderedQuery};

impl PrimaryQuery {
    fn add_relation_constraint(
        mut self,
        method_name: &str,
        object: &dyn IUnorderedQuery,
    ) -> Self {
        let constraint = Expression::List(vec![
            Expression::String(method_name.to_string()),
            object.toExpressionUnordered(),
        ]);
        self.internal.add_constraint(constraint);
        self
    }

    pub fn has(self, object: &dyn IUnorderedQuery) -> Self {
        self.add_relation_constraint("has", object)
    }
    pub fn at(self, object: &dyn IUnorderedQuery) -> Self {
        self.add_relation_constraint("at", object)
    }
    pub fn with(self, object: &dyn IUnorderedQuery) -> Self {
        self.add_relation_constraint("with", object)
    }
    pub fn on(self, object: &dyn IUnorderedQuery) -> Self {
        self.add_relation_constraint("on", object)
    }
}
