//! Port of `packages/core/src/runtime/reactive/entity.ts`.
#![allow(dead_code)]

use super::base::{ReactiveKind, ReactiveStateBase};
use super::index::RxEntityState;
use super::utils::dice_cost_size_of_card;
use crate::port::draft::engine::contracts::{get_entity_area, get_entity_by_id, EngineError};
use crate::port::draft::query::utils::{Expression, IQuery, IUnorderedQuery};
use crate::port::draft::runtime::skill_context::SkillContext;
use crate::port::entity::{EntityArea, EntityDefinition};
use crate::port::state::{AttachmentState, EntryStatus, EntityState};

/// `ReadonlyEntity<Meta, Info>` and `Entity<Meta, Info>` from entity.ts.
///
/// The TS split is compile-time only (`Meta["readonly"]` removes mutation
/// methods); Rust keeps one wrapper and exposes the mutable methods directly.
/// Callers in read-only positions simply avoid them.
#[derive(Clone)]
pub struct Entity {
    pub base: ReactiveStateBase,
}

impl Entity {
    pub fn new(cx: &SkillContext, id: i64) -> Self {
        Self {
            base: ReactiveStateBase::new(cx.clone(), id, ReactiveKind::Entity),
        }
    }

    pub fn from_base(base: ReactiveStateBase) -> Self {
        Self { base }
    }

    pub fn id(&self) -> i64 {
        self.base.id
    }

    pub fn skill_context(&self) -> &SkillContext {
        self.base.skill_context()
    }

    fn cx(&self) -> &SkillContext {
        self.base.skill_context()
    }

    /// `get [LatestStateSymbol]()`: fetches the current entity state from the
    /// raw `GameState`.
    pub fn latest(&self) -> Option<EntityState> {
        match get_entity_by_id(&self.cx().raw_state(), self.base.id).ok()? {
            crate::port::state::AnyState::Entity(e) => Some(e),
            _ => None,
        }
    }

    pub fn state(&self) -> Option<EntityState> {
        self.latest()
    }

    pub fn definition(&self) -> Option<EntityDefinition> {
        self.latest().map(|s| s.definition)
    }

    pub fn entry_status(&self) -> Option<EntryStatus> {
        self.latest().map(|s| s.entry_status)
    }

    pub fn attachments(&self) -> Vec<AttachmentState> {
        self.latest().map(|s| s.attachments).unwrap_or_default()
    }

    /// `area`: `EntityArea & { type: Info["areaType"] }` in TS.
    pub fn area(&self) -> Result<EntityArea, EngineError> {
        self.base.area()
    }

    pub fn who(&self) -> Option<u8> {
        get_entity_area(&self.cx().raw_state(), self.base.id)
            .ok()
            .map(|a| crate::port::draft::engine::contracts::area_who(&a))
    }

    pub fn is_mine(&self) -> bool {
        self.who() == Some(self.cx().self_who())
    }

    pub fn get_variable(&self, name: &str) -> Option<i32> {
        self.cx().get_variable_of(self.base.id, name)
    }

    pub fn set_variable(&self, name: &str, value: i32) -> Result<(), EngineError> {
        self.cx().set_variable_of(self.base.id, name, value)
    }

    pub fn add_variable(&self, name: &str, delta: i32) -> Result<(), EngineError> {
        self.cx().add_variable_of(self.base.id, name, delta)
    }

    /// `diceCost()`: current dice cost of this card considering attachments.
    pub fn dice_cost(&self) -> i32 {
        match self.latest() {
            Some(state) => self.cx().dice_cost_size_of_card(&state),
            None => {
                // Fallback to state-only helper when the entity vanished.
                let state = self.cx().raw_state();
                if let crate::port::state::AnyState::Entity(e) =
                    get_entity_by_id(&state, self.base.id).unwrap_or(crate::port::state::AnyState::Entity(
                        EntityState {
                            id: self.base.id,
                            definition: EntityDefinition::default(),
                            entry_status: EntryStatus::Settled,
                            variables: Default::default(),
                            attachments: vec![],
                        },
                    ))
                {
                    dice_cost_size_of_card(&state, &e)
                } else {
                    0
                }
            }
        }
    }

    pub fn with_attachment(&self, id: u32) -> bool {
        self.attachments()
            .iter()
            .any(|att| att.definition.id == id)
    }

    /// Empowerment is attachment id 206.
    pub fn empowered(&self) -> bool {
        self.with_attachment(206)
    }

    /// `master`: resolves the owning character for an entity in the
    /// `characters` area.
    pub fn master(&self) -> Option<RxEntityState> {
        let area = self.area().ok()?;
        if let EntityArea::Characters { character_id, .. } = area {
            Some(RxEntityState::Character(
                super::character::Character::new(self.cx(), character_id as i64),
            ))
        } else {
            None
        }
    }

    pub fn consume_usage(&self, count: i32) -> Result<(), EngineError> {
        self.cx().consume_usage_of(self.base.id, count)
    }

    pub fn reset_usage_per_round(&self) -> Result<(), EngineError> {
        self.cx().reset_usage_per_round_of(self.base.id)
    }

    pub fn dispose(&self) -> Result<(), EngineError> {
        self.cx().dispose_of(self.base.id, Default::default())
    }

    pub fn variables(&self) -> super::variable::ReactiveVariables {
        self.base.variables()
    }

    pub fn to_expression_unordered(&self) -> Expression {
        self.base.to_expression_unordered()
    }
}

impl IUnorderedQuery for Entity {
    fn toExpressionUnordered(&self) -> Expression {
        self.to_expression_unordered()
    }
}

impl IQuery for Entity {
    fn toExpression(&self) -> Expression {
        self.to_expression_unordered()
    }
}

/// TS aliases `ReadonlyEntityWithoutMaster` / `EntityWithoutMaster` /
/// `TypedEntity` collapse to [`Entity`] for `characters`-area entities; the
/// non-master variants only differ at the type level.
pub type ReadonlyEntity = Entity;
pub type EntityWithoutMaster = Entity;
pub type ReadonlyEntityWithoutMaster = Entity;
pub type TypedEntity = Entity;
