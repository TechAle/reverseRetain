// Ported from packages/core/src/query/dollar.ts (piovium/genius-invokation).
#![allow(dead_code, non_snake_case)]

use super::composite_query::{create_composite_query, CompositeQuery};
use super::macro_::{create_macros, Macros};
use super::primary_methods::VarRhs;
use super::primary_query::{createPrimaryQuery, PrimaryQuery, PrimaryQueryInitOptions};
use super::utils::{
    BinaryOperator, CompositeOperator, IUnorderedQuery, UnaryOperator, DICE_COST_KEY,
    IN_INITIAL_PILE_KEY,
};

#[derive(Clone, Copy, Debug)]
pub struct DollarKeys {
    pub diceCost: &'static str,
    pub inInitialPile: &'static str,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Dollar;

/// In TS `IDollar` is the intersection type of `Dollar`, `PrimaryMethods`, and
/// unary operator methods; the Rust builder exposes the same methods directly.
pub type IDollar = Dollar;

pub fn dollar() -> Dollar {
    Dollar
}

impl Dollar {
    pub fn new() -> Self {
        Dollar
    }

    pub fn any(&self) -> PrimaryQuery {
        createPrimaryQuery(PrimaryQueryInitOptions::default())
    }

    pub fn intersection(&self, operands: &[&dyn IUnorderedQuery]) -> CompositeQuery {
        create_composite_query(
            CompositeOperator::Binary(BinaryOperator::Intersection),
            operands
                .iter()
                .map(|q| q.toExpressionUnordered())
                .collect(),
        )
    }

    pub fn union(&self, operands: &[&dyn IUnorderedQuery]) -> CompositeQuery {
        create_composite_query(
            CompositeOperator::Binary(BinaryOperator::Union),
            operands
                .iter()
                .map(|q| q.toExpressionUnordered())
                .collect(),
        )
    }

    pub fn keys(&self) -> DollarKeys {
        DollarKeys {
            diceCost: DICE_COST_KEY,
            inInitialPile: IN_INITIAL_PILE_KEY,
        }
    }

    pub const KEYS: DollarKeys = DollarKeys {
        diceCost: DICE_COST_KEY,
        inInitialPile: IN_INITIAL_PILE_KEY,
    };

    pub fn macros(&self) -> Macros {
        create_macros(self)
    }

    // ---- PrimaryMethods forwarded to a fresh primary query ----

    pub fn my(&self) -> PrimaryQuery {
        self.any().my()
    }
    pub fn opp(&self) -> PrimaryQuery {
        self.any().opp()
    }
    pub fn onStage(&self) -> PrimaryQuery {
        self.any().onStage()
    }
    pub fn on_stage(&self) -> PrimaryQuery {
        self.onStage()
    }
    pub fn offStage(&self) -> PrimaryQuery {
        self.any().offStage()
    }
    pub fn off_stage(&self) -> PrimaryQuery {
        self.offStage()
    }
    pub fn character(&self) -> PrimaryQuery {
        self.any().character()
    }
    pub fn combatStatus(&self) -> PrimaryQuery {
        self.any().combatStatus()
    }
    pub fn combat_status(&self) -> PrimaryQuery {
        self.combatStatus()
    }
    pub fn summon(&self) -> PrimaryQuery {
        self.any().summon()
    }
    pub fn support(&self) -> PrimaryQuery {
        self.any().support()
    }
    pub fn attachment(&self) -> PrimaryQuery {
        self.any().attachment()
    }
    pub fn hand(&self) -> PrimaryQuery {
        self.any().hand()
    }
    pub fn pile(&self) -> PrimaryQuery {
        self.any().pile()
    }
    pub fn vCharacter(&self) -> PrimaryQuery {
        self.any().vCharacter()
    }
    pub fn v_character(&self) -> PrimaryQuery {
        self.vCharacter()
    }
    pub fn vHand(&self) -> PrimaryQuery {
        self.any().vHand()
    }
    pub fn v_hand(&self) -> PrimaryQuery {
        self.vHand()
    }
    pub fn vPile(&self) -> PrimaryQuery {
        self.any().vPile()
    }
    pub fn v_pile(&self) -> PrimaryQuery {
        self.vPile()
    }
    pub fn typeEquipment(&self) -> PrimaryQuery {
        self.any().typeEquipment()
    }
    pub fn type_equipment(&self) -> PrimaryQuery {
        self.typeEquipment()
    }
    pub fn typeSupport(&self) -> PrimaryQuery {
        self.any().typeSupport()
    }
    pub fn type_support(&self) -> PrimaryQuery {
        self.typeSupport()
    }
    pub fn typeStatus(&self) -> PrimaryQuery {
        self.any().typeStatus()
    }
    pub fn type_status(&self) -> PrimaryQuery {
        self.typeStatus()
    }
    pub fn typeEventCard(&self) -> PrimaryQuery {
        self.any().typeEventCard()
    }
    pub fn type_event_card(&self) -> PrimaryQuery {
        self.typeEventCard()
    }
    pub fn equipped(&self) -> PrimaryQuery {
        self.any().equipped()
    }
    pub fn equipment(&self) -> PrimaryQuery {
        self.any().equipment()
    }
    pub fn status(&self) -> PrimaryQuery {
        self.any().status()
    }
    pub fn eventCard(&self) -> PrimaryQuery {
        self.any().eventCard()
    }
    pub fn event_card(&self) -> PrimaryQuery {
        self.eventCard()
    }
    pub fn active(&self) -> PrimaryQuery {
        self.any().active()
    }
    pub fn prev(&self) -> PrimaryQuery {
        self.any().prev()
    }
    pub fn next(&self) -> PrimaryQuery {
        self.any().next()
    }
    pub fn standby(&self) -> PrimaryQuery {
        self.any().standby()
    }
    pub fn onlyDefeated(&self) -> PrimaryQuery {
        self.any().onlyDefeated()
    }
    pub fn only_defeated(&self) -> PrimaryQuery {
        self.onlyDefeated()
    }
    pub fn includesDefeated(&self) -> PrimaryQuery {
        self.any().includesDefeated()
    }
    pub fn includes_defeated(&self) -> PrimaryQuery {
        self.includesDefeated()
    }
    pub fn notInitial(&self) -> PrimaryQuery {
        self.any().notInitial()
    }
    pub fn not_initial(&self) -> PrimaryQuery {
        self.notInitial()
    }

    pub fn var(&self, name: &str, value: f64) -> PrimaryQuery {
        self.any().var(name, value)
    }
    pub fn var_rel<R: Into<VarRhs>>(&self, name: &str, op: &str, rhs: R) -> PrimaryQuery {
        self.any().var_rel(name, op, rhs)
    }
    pub fn var_pred(&self, name: &str, fn_code: &str) -> PrimaryQuery {
        self.any().var_pred(name, fn_code)
    }
    pub fn var_fn(&self, fn_code: &str) -> PrimaryQuery {
        self.any().var_fn(fn_code)
    }
    pub fn cost(&self, value: f64) -> PrimaryQuery {
        self.any().cost(value)
    }
    pub fn cost_rel<R: Into<VarRhs>>(&self, op: &str, rhs: R) -> PrimaryQuery {
        self.any().cost_rel(op, rhs)
    }
    pub fn cost_pred(&self, fn_code: &str) -> PrimaryQuery {
        self.any().cost_pred(fn_code)
    }
    pub fn id(&self, id: i64) -> PrimaryQuery {
        self.any().id(id)
    }
    pub fn def(&self, id: i64) -> PrimaryQuery {
        self.any().def(id)
    }
    pub fn definition(&self, id: i64) -> PrimaryQuery {
        self.any().definition(id)
    }
    pub fn tag(&self, tag: &str) -> PrimaryQuery {
        self.any().tag(tag)
    }
    pub fn tags<I, S>(&self, tags: I) -> PrimaryQuery
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.any().tags(tags)
    }
    pub fn tagOf(&self, tag_type: &str, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        self.any().tagOf(tag_type, query)
    }
    pub fn tag_of(&self, tag_type: &str, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        self.tagOf(tag_type, query)
    }

    // ---- Leading unary operators ----
    // In TS each unary operator property is both callable (`$.has(q)`) and a
    // chainable primary query (`$.has.def(...)`). Rust has no call overload, so
    // `has()` starts the chainable form and `has_query(q)` is the calling form.

    fn leading_unary(&self, op: UnaryOperator) -> PrimaryQuery {
        createPrimaryQuery(PrimaryQueryInitOptions {
            leading_unary_op: Some(op),
            init_expression: Vec::new(),
        })
    }

    fn leading_unary_call(&self, op: UnaryOperator, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        createPrimaryQuery(PrimaryQueryInitOptions {
            leading_unary_op: Some(op),
            init_expression: vec![query.toExpressionUnordered()],
        })
    }

    pub fn has(&self) -> PrimaryQuery {
        self.leading_unary(UnaryOperator::Has)
    }
    pub fn has_query(&self, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        self.leading_unary_call(UnaryOperator::Has, query)
    }
    pub fn hasQuery(&self, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        self.has_query(query)
    }

    pub fn at(&self) -> PrimaryQuery {
        self.leading_unary(UnaryOperator::At)
    }
    pub fn at_query(&self, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        self.leading_unary_call(UnaryOperator::At, query)
    }
    pub fn atQuery(&self, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        self.at_query(query)
    }

    pub fn with(&self) -> PrimaryQuery {
        self.leading_unary(UnaryOperator::With)
    }
    pub fn with_query(&self, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        self.leading_unary_call(UnaryOperator::With, query)
    }
    pub fn withQuery(&self, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        self.with_query(query)
    }

    pub fn on(&self) -> PrimaryQuery {
        self.leading_unary(UnaryOperator::On)
    }
    pub fn on_query(&self, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        self.leading_unary_call(UnaryOperator::On, query)
    }
    pub fn onQuery(&self, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        self.on_query(query)
    }

    pub fn not(&self) -> PrimaryQuery {
        self.leading_unary(UnaryOperator::Not)
    }
    pub fn not_query(&self, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        self.leading_unary_call(UnaryOperator::Not, query)
    }
    pub fn notQuery(&self, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        self.not_query(query)
    }

    pub fn recentOppFrom(&self) -> PrimaryQuery {
        self.leading_unary(UnaryOperator::RecentOppFrom)
    }
    pub fn recent_opp_from(&self) -> PrimaryQuery {
        self.recentOppFrom()
    }
    pub fn recentOppFrom_query(&self, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        self.leading_unary_call(UnaryOperator::RecentOppFrom, query)
    }
    pub fn recent_opp_from_query(&self, query: &dyn IUnorderedQuery) -> PrimaryQuery {
        self.recentOppFrom_query(query)
    }
}
