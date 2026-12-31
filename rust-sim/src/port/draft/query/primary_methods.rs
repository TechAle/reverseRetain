// Ported from packages/core/src/query/primary_methods.ts (piovium/genius-invokation).
#![allow(dead_code, non_snake_case)]

use super::binary_methods::BinaryMethods;
use super::composite_query::CompositeQuery;
use super::make_ordered::{MakeOrderedMethods, NumOperand, OrderBySpec, OrderedQuery};
use super::primary_query::{PrimaryQuery, PrimaryMethodsInternal};
use super::utils::{
    escape_unsafe_chars, variableKeyToExpr, variableKeyToPropertyCode, wrapVariablePredicate,
    Expression, IUnorderedQuery, DICE_COST_KEY, IN_INITIAL_PILE_KEY,
};
use super::primary_query::DefeatedKeyword;

/// Right-hand side of a variable relation (`var(name, op, rhs)`).
#[derive(Clone, Debug, PartialEq)]
pub enum VarRhs {
    Number(f64),
    Variable(String),
}

impl VarRhs {
    fn toExpression(&self) -> Expression {
        match self {
            VarRhs::Number(n) => Expression::Number(*n),
            VarRhs::Variable(name) => variableKeyToExpr(name),
        }
    }
}

impl From<f64> for VarRhs {
    fn from(value: f64) -> Self {
        VarRhs::Number(value)
    }
}
impl From<i32> for VarRhs {
    fn from(value: i32) -> Self {
        VarRhs::Number(value as f64)
    }
}
impl From<&str> for VarRhs {
    fn from(value: &str) -> Self {
        VarRhs::Variable(value.to_string())
    }
}
impl From<String> for VarRhs {
    fn from(value: String) -> Self {
        VarRhs::Variable(value)
    }
}

fn list(items: Vec<Expression>) -> Expression {
    Expression::List(items)
}

impl PrimaryQuery {
    fn add_constraint(mut self, constraint: Expression) -> Self {
        self.internal.add_constraint(constraint);
        self
    }

    // who
    pub fn my(mut self) -> Self {
        self.internal.add_constraint(list(vec![
            Expression::string("who"),
            Expression::string("my"),
        ]));
        self
    }
    pub fn opp(mut self) -> Self {
        self.internal.add_constraint(list(vec![
            Expression::string("who"),
            Expression::string("opp"),
        ]));
        self
    }

    // on/off stage
    pub fn onStage(self) -> Self {
        self.add_constraint(list(vec![Expression::string("onStage")]))
    }
    pub fn on_stage(self) -> Self {
        self.onStage()
    }
    pub fn offStage(self) -> Self {
        self.add_constraint(list(vec![Expression::string("offStage")]))
    }
    pub fn off_stage(self) -> Self {
        self.offStage()
    }

    // area (by path)
    pub fn character(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("area"),
            Expression::string("characters"),
            Expression::string("true"),
        ]))
    }
    pub fn combatStatus(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("area"),
            Expression::string("combatStatuses"),
            Expression::string("true"),
        ]))
    }
    pub fn combat_status(self) -> Self {
        self.combatStatus()
    }
    pub fn summon(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("area"),
            Expression::string("summons"),
            Expression::string("true"),
        ]))
    }
    pub fn support(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("area"),
            Expression::string("supports"),
            Expression::string("true"),
        ]))
    }
    pub fn attachment(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("type"),
            Expression::string("attachment"),
        ]))
    }
    pub fn hand(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("area"),
            Expression::string("hands"),
            Expression::string("true"),
        ]))
    }
    pub fn pile(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("area"),
            Expression::string("pile"),
            Expression::string("true"),
        ]))
    }

    // area (not path)
    pub fn vCharacter(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("area"),
            Expression::string("characters"),
            Expression::string("false"),
        ]))
    }
    pub fn v_character(self) -> Self {
        self.vCharacter()
    }
    pub fn vHand(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("area"),
            Expression::string("hands"),
            Expression::string("false"),
        ]))
    }
    pub fn v_hand(self) -> Self {
        self.vHand()
    }
    pub fn vPile(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("area"),
            Expression::string("pile"),
            Expression::string("false"),
        ]))
    }
    pub fn v_pile(self) -> Self {
        self.vPile()
    }

    // type
    pub fn typeEquipment(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("type"),
            Expression::string("equipment"),
        ]))
    }
    pub fn type_equipment(self) -> Self {
        self.typeEquipment()
    }
    pub fn typeSupport(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("type"),
            Expression::string("support"),
        ]))
    }
    pub fn type_support(self) -> Self {
        self.typeSupport()
    }
    pub fn typeStatus(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("type"),
            Expression::string("status"),
        ]))
    }
    pub fn type_status(self) -> Self {
        self.typeStatus()
    }
    pub fn typeEventCard(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("type"),
            Expression::string("eventCard"),
        ]))
    }
    pub fn type_event_card(self) -> Self {
        self.typeEventCard()
    }
    /// Shortcut for `.onStage().typeEquipment()`.
    pub fn equipped(mut self) -> Self {
        self.internal.add_constraint(list(vec![Expression::string("onStage")]));
        self.internal.add_constraint(list(vec![
            Expression::string("type"),
            Expression::string("equipment"),
        ]));
        self
    }

    /// @deprecated Use `typeEquipment` instead.
    pub fn equipment(self) -> Self {
        self.typeEquipment()
    }
    /// @deprecated Use `typeStatus` instead.
    pub fn status(self) -> Self {
        self.typeStatus()
    }
    /// @deprecated Use `typeEventCard` instead.
    pub fn eventCard(self) -> Self {
        self.typeEventCard()
    }
    pub fn event_card(self) -> Self {
        self.typeEventCard()
    }

    // position
    pub fn active(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("position"),
            Expression::string("active"),
        ]))
    }
    pub fn prev(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("position"),
            Expression::string("prev"),
        ]))
    }
    pub fn next(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("position"),
            Expression::string("next"),
        ]))
    }
    pub fn standby(self) -> Self {
        self.add_constraint(list(vec![
            Expression::string("position"),
            Expression::string("standby"),
        ]))
    }

    // defeated
    pub fn onlyDefeated(mut self) -> Self {
        self.internal
            .setDefeatedConstraint(DefeatedKeyword::DefeatedOnly);
        self
    }
    pub fn only_defeated(self) -> Self {
        self.onlyDefeated()
    }
    pub fn includesDefeated(mut self) -> Self {
        self.internal.setDefeatedConstraint(DefeatedKeyword::All);
        self
    }
    pub fn includes_defeated(self) -> Self {
        self.includesDefeated()
    }

    // variable constraints
    pub fn var(mut self, name: &str, value: f64) -> Self {
        let lhs = variableKeyToExpr(name);
        let equality = list(vec![
            Expression::string("="),
            lhs,
            Expression::Number(value),
        ]);
        self.internal.add_constraint(list(vec![
            Expression::string("variables"),
            list(vec![Expression::string("expr"), equality]),
        ]));
        self
    }

    pub fn var_rel<R: Into<VarRhs>>(mut self, name: &str, op: &str, rhs: R) -> Self {
        let lhs = variableKeyToExpr(name);
        let rhs = rhs.into().toExpression();
        let comparison = list(vec![Expression::string(op), lhs, rhs]);
        self.internal.add_constraint(list(vec![
            Expression::string("variables"),
            list(vec![Expression::string("expr"), comparison]),
        ]));
        self
    }
    pub fn var_relation<R: Into<VarRhs>>(self, name: &str, op: &str, rhs: R) -> Self {
        self.var_rel(name, op, rhs)
    }

    /// Mirrors `var(name, (value) => ...)`: wraps the supplied JS function code
    /// into the same source generated by `PrimaryMethodsImpl.var`.
    pub fn var_pred(mut self, name: &str, fn_code: &str) -> Self {
        let wrapped = wrapVariablePredicate(name, fn_code);
        self.internal.add_constraint(list(vec![
            Expression::string("variables"),
            list(vec![Expression::string("fn"), Expression::string(wrapped)]),
        ]));
        self
    }

    /// Mirrors `var((values) => ...)`, storing the function source as-is.
    pub fn var_fn(mut self, fn_code: &str) -> Self {
        self.internal.add_constraint(list(vec![
            Expression::string("variables"),
            list(vec![
                Expression::string("fn"),
                Expression::string(fn_code),
            ]),
        ]));
        self
    }

    pub fn cost(self, value: f64) -> Self {
        self.var(DICE_COST_KEY, value)
    }
    pub fn cost_rel<R: Into<VarRhs>>(self, op: &str, rhs: R) -> Self {
        self.var_rel(DICE_COST_KEY, op, rhs)
    }
    pub fn cost_pred(self, fn_code: &str) -> Self {
        self.var_pred(DICE_COST_KEY, fn_code)
    }
    pub fn notInitial(self) -> Self {
        self.var(IN_INITIAL_PILE_KEY, 0.0)
    }
    pub fn not_initial(self) -> Self {
        self.notInitial()
    }

    pub fn id(mut self, id: i64) -> Self {
        self.internal.add_constraint(list(vec![
            Expression::string("id"),
            Expression::Number(id as f64),
        ]));
        self
    }

    pub fn def(mut self, id: i64) -> Self {
        self.internal.add_constraint(list(vec![
            Expression::string("definition"),
            Expression::Number(id as f64),
        ]));
        self
    }
    pub fn definition(self, id: i64) -> Self {
        self.def(id)
    }

    pub fn tag(mut self, tag: &str) -> Self {
        self.internal.add_constraint(list(vec![
            Expression::string("tag"),
            Expression::string(tag),
        ]));
        self
    }
    pub fn tags<I, S>(mut self, tags: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for tag in tags {
            self = self.tag(tag.as_ref());
        }
        self
    }

    pub fn tagOf(mut self, tag_type: &str, query: &dyn IUnorderedQuery) -> Self {
        self.internal.add_constraint(list(vec![
            Expression::string("tagOf"),
            Expression::string(tag_type),
            query.toExpressionUnordered(),
        ]));
        self
    }
    pub fn tag_of(self, tag_type: &str, query: &dyn IUnorderedQuery) -> Self {
        self.tagOf(tag_type, query)
    }
}

impl BinaryMethods for PrimaryQuery {}
impl MakeOrderedMethods for PrimaryQuery {}

// Keep these helpers referenced for parity with the TS module.
#[allow(dead_code)]
fn _parity_helpers(name: &str) -> String {
    escape_unsafe_chars(&variableKeyToPropertyCode(name))
}

#[allow(dead_code)]
fn _default_internal() -> PrimaryMethodsInternal {
    PrimaryMethodsInternal::new()
}


impl PrimaryQuery {
    // Inherent forwarding so callers do not have to import the mixin traits.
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
