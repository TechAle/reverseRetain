// Ported from packages/core/src/query/macro.ts (piovium/genius-invokation).
#![allow(dead_code, non_snake_case)]

use super::dollar::Dollar;
use super::make_ordered::{MakeOrderedMethods, OrderedQuery};
use super::primary_query::PrimaryQuery;
use super::utils::DICE_COST_KEY;

#[derive(Clone, Debug)]
pub struct Macros {
    pub(crate) my_active: PrimaryQuery,
    pub(crate) opp_active: PrimaryQuery,
    pub(crate) my_first_energy_not_full: OrderedQuery,
    pub(crate) opp_active_prioritized: OrderedQuery,
    pub(crate) my_min_health: OrderedQuery,
    pub(crate) opp_min_health: OrderedQuery,
    pub(crate) my_max_health: OrderedQuery,
    pub(crate) opp_max_health: OrderedQuery,
    pub(crate) my_most_injured: OrderedQuery,
    pub(crate) opp_most_injured: OrderedQuery,
    pub(crate) my_least_injured: OrderedQuery,
    pub(crate) opp_least_injured: OrderedQuery,
    pub(crate) my_hands_order_by_cost: OrderedQuery,
    pub(crate) opp_hands_order_by_cost: OrderedQuery,
    pub(crate) my_hands_not_free: PrimaryQuery,
    pub(crate) opp_hands_not_free: PrimaryQuery,
    pub(crate) my_pile_not_free: PrimaryQuery,
    pub(crate) opp_pile_not_free: PrimaryQuery,
}

impl Macros {
    pub fn myActive(&self) -> PrimaryQuery {
        self.my_active.clone()
    }
    pub fn oppActive(&self) -> PrimaryQuery {
        self.opp_active.clone()
    }
    pub fn myFirstEnergyNotFull(&self) -> OrderedQuery {
        self.my_first_energy_not_full.clone()
    }
    pub fn oppActivePrioritized(&self) -> OrderedQuery {
        self.opp_active_prioritized.clone()
    }
    pub fn myMinHealth(&self) -> OrderedQuery {
        self.my_min_health.clone()
    }
    pub fn oppMinHealth(&self) -> OrderedQuery {
        self.opp_min_health.clone()
    }
    pub fn myMaxHealth(&self) -> OrderedQuery {
        self.my_max_health.clone()
    }
    pub fn oppMaxHealth(&self) -> OrderedQuery {
        self.opp_max_health.clone()
    }
    pub fn myMostInjured(&self) -> OrderedQuery {
        self.my_most_injured.clone()
    }
    pub fn oppMostInjured(&self) -> OrderedQuery {
        self.opp_most_injured.clone()
    }
    pub fn myLeastInjured(&self) -> OrderedQuery {
        self.my_least_injured.clone()
    }
    pub fn oppLeastInjured(&self) -> OrderedQuery {
        self.opp_least_injured.clone()
    }
    pub fn myHandsOrderByCost(&self) -> OrderedQuery {
        self.my_hands_order_by_cost.clone()
    }
    pub fn oppHandsOrderByCost(&self) -> OrderedQuery {
        self.opp_hands_order_by_cost.clone()
    }
    pub fn myHandsNotFree(&self) -> PrimaryQuery {
        self.my_hands_not_free.clone()
    }
    pub fn oppHandsNotFree(&self) -> PrimaryQuery {
        self.opp_hands_not_free.clone()
    }
    pub fn myPileNotFree(&self) -> PrimaryQuery {
        self.my_pile_not_free.clone()
    }
    pub fn oppPileNotFree(&self) -> PrimaryQuery {
        self.opp_pile_not_free.clone()
    }
}

pub fn create_macros(dollar: &Dollar) -> Macros {
    Macros {
        my_active: dollar.my().active(),
        opp_active: dollar.opp().active(),
        my_first_energy_not_full: dollar.my()
            .character()
            .var_rel("energy", "<", "maxEnergy")
            .limit(1.0),
        opp_active_prioritized: dollar.opp()
            .character()
            .var_rel("health", ">", 0.0)
            .limit(1.0),
        my_min_health: dollar.my().character().orderBy("health").limit(1.0),
        opp_min_health: dollar.opp().character().orderBy("health").limit(1.0),
        my_max_health: dollar.my()
            .character()
            .orderByExpr(0.0, "-", "health")
            .limit(1.0),
        opp_max_health: dollar.opp()
            .character()
            .orderByExpr(0.0, "-", "health")
            .limit(1.0),
        my_most_injured: dollar.my()
            .character()
            .orderByExpr("health", "-", "maxHealth")
            .limit(1.0),
        opp_most_injured: dollar.opp()
            .character()
            .orderByExpr("health", "-", "maxHealth")
            .limit(1.0),
        my_least_injured: dollar.my()
            .character()
            .orderByExpr("maxHealth", "-", "health")
            .limit(1.0),
        opp_least_injured: dollar.opp()
            .character()
            .orderByExpr("maxHealth", "-", "health")
            .limit(1.0),
        my_hands_order_by_cost: dollar.my().hand().orderByExpr(0.0, "-", DICE_COST_KEY),
        opp_hands_order_by_cost: dollar.opp().hand().orderByExpr(0.0, "-", DICE_COST_KEY),
        my_hands_not_free: dollar.my().hand().cost_rel(">", 0.0),
        opp_hands_not_free: dollar.opp().hand().cost_rel(">", 0.0),
        my_pile_not_free: dollar.my().pile().cost_rel(">", 0.0),
        opp_pile_not_free: dollar.opp().pile().cost_rel(">", 0.0),
    }
}
