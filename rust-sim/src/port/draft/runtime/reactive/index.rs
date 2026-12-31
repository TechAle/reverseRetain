//! Port of `packages/core/src/runtime/reactive/index.ts`.
//!
//! TS uses revocable Proxy views created by `applyReactive(skillContext, value)`.
//! The Rust port replaces that with explicit wrapper handles:
//! * `get_raw` is the identity for owned states (no Immer drafts to unwrap),
//! * `apply_reactive` maps an `AnyState` to the corresponding typed wrapper,
//! * [`RxEntityState`] is the enum equivalent of the mapped `RxEntityState` type.
//!
//! `NoReactiveSymbol` remains a marker type; values are never implicitly
//! wrapped, so callers opt in by calling `apply_reactive`.
#![allow(dead_code)]

use super::attachment::Attachment;
use super::base::{
    LatestStateSymbol, RawStateSymbol, ReactiveKind, ReactiveStateBase, ReactiveStateSymbol,
};
use super::character::Character;
use super::entity::Entity;
use crate::port::draft::engine::contracts::EngineError;
use crate::port::draft::query::utils::{Expression, IQuery, IUnorderedQuery};
use crate::port::draft::runtime::skill_context::SkillContext;
use crate::port::entity::EntityArea;
use crate::port::state::{
    AnyState, AttachmentState, CharacterState, EntityState, GameState,
};

/// Marker for `NoReactiveSymbol = Symbol("GiTcgCoreStateNoReactive")`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoReactiveSymbol;

/// `RxEntityState<Meta, Info>`: typed reactive wrapper for an entity state.
///
/// The TS conditional type selects `TypedCharacter` / `TypedAttachment` /
/// `TypedEntity` based on `Info["type"]` and decides mutable vs. readonly from
/// `Meta["readonly"]`. In Rust mutability is enforced by the caller; all three
/// wrappers expose the shared mutation methods.
#[derive(Clone)]
pub enum RxEntityState {
    Character(Character),
    Entity(Entity),
    Attachment(Attachment),
}

impl RxEntityState {
    pub fn from_state(cx: &SkillContext, state: &AnyState) -> Self {
        match state {
            AnyState::Character(_) => RxEntityState::Character(Character::new(cx, state.id())),
            AnyState::Attachment(_) => {
                RxEntityState::Attachment(Attachment::new(cx, state.id()))
            }
            AnyState::Entity(_) => RxEntityState::Entity(Entity::new(cx, state.id())),
        }
    }

    pub fn id(&self) -> i64 {
        match self {
            RxEntityState::Character(c) => c.id(),
            RxEntityState::Entity(e) => e.id(),
            RxEntityState::Attachment(a) => a.id(),
        }
    }

    pub fn kind(&self) -> ReactiveKind {
        match self {
            RxEntityState::Character(_) => ReactiveKind::Character,
            RxEntityState::Entity(_) => ReactiveKind::Entity,
            RxEntityState::Attachment(_) => ReactiveKind::Attachment,
        }
    }

    pub fn latest(&self) -> Option<AnyState> {
        match self {
            RxEntityState::Character(c) => c.latest().map(AnyState::Character),
            RxEntityState::Entity(e) => e.latest().map(AnyState::Entity),
            RxEntityState::Attachment(a) => a.latest().map(AnyState::Attachment),
        }
    }

    pub fn area(&self) -> Result<EntityArea, EngineError> {
        match self {
            RxEntityState::Character(c) => c.area(),
            RxEntityState::Entity(e) => e.area(),
            RxEntityState::Attachment(a) => a.area(),
        }
    }

    pub fn who(&self) -> Option<u8> {
        match self {
            RxEntityState::Character(c) => c.who(),
            RxEntityState::Entity(e) => e.who(),
            RxEntityState::Attachment(a) => a.who(),
        }
    }

    pub fn get_variable(&self, name: &str) -> Option<i32> {
        match self {
            RxEntityState::Character(c) => c.get_variable(name),
            RxEntityState::Entity(e) => e.get_variable(name),
            RxEntityState::Attachment(a) => a.get_variable(name),
        }
    }

    pub fn set_variable(&self, name: &str, value: i32) -> Result<(), EngineError> {
        match self {
            RxEntityState::Character(c) => c.set_variable(name, value),
            RxEntityState::Entity(e) => e.set_variable(name, value),
            RxEntityState::Attachment(a) => a.set_variable(name, value),
        }
    }

    pub fn add_variable(&self, name: &str, value: i32) -> Result<(), EngineError> {
        let current = self.get_variable(name).unwrap_or(0);
        self.set_variable(name, current + value)
    }

    pub fn as_character(&self) -> Option<&Character> {
        match self {
            RxEntityState::Character(c) => Some(c),
            _ => None,
        }
    }

    pub fn as_entity(&self) -> Option<&Entity> {
        match self {
            RxEntityState::Entity(e) => Some(e),
            _ => None,
        }
    }

    pub fn as_attachment(&self) -> Option<&Attachment> {
        match self {
            RxEntityState::Attachment(a) => Some(a),
            _ => None,
        }
    }
}

impl IUnorderedQuery for RxEntityState {
    fn toExpressionUnordered(&self) -> Expression {
        Expression::List(vec![
            Expression::String("id".to_string()),
            Expression::Number(self.id() as f64),
        ])
    }
}

impl IQuery for RxEntityState {
    fn toExpression(&self) -> Expression {
        self.toExpressionUnordered()
    }
}

/// Alias for `RegularRxEntityState<Meta, Ty>`.
pub type RegularRxEntityState = RxEntityState;

/// `getRaw<T>(state, getLatest = false)`.
///
/// TS unwraps Immer drafts / reactive proxies using `RawStateSymbol` and
/// `LatestStateSymbol`. Rust states are plain owned values, so this is the
/// identity function. The `get_latest` flag is accepted for call-site parity.
pub fn get_raw<T>(state: T, _get_latest: bool) -> T {
    state
}

/// `getRaw(state)` one-argument form for plain owned state references.
pub fn get_raw_ref<T>(state: &T) -> &T {
    state
}

/// `applyReactive(skillContext, value)` for entity states.
///
/// The TS generic recursively maps arbitrary values; the Rust port only needs
/// entity states for `get`/`query` results, so the primary entry point accepts
/// `AnyState` and produces [`RxEntityState`].
pub fn apply_reactive(cx: &SkillContext, value: AnyState) -> RxEntityState {
    RxEntityState::from_state(cx, &value)
}

/// Convenience for `anyState[]` projections.
pub fn apply_reactive_all(cx: &SkillContext, values: &[AnyState]) -> Vec<RxEntityState> {
    values
        .iter()
        .map(|value| RxEntityState::from_state(cx, value))
        .collect()
}

/// `applyReactive(skillContext, state.entities)` for character attached
/// entities (`status` / `equipment`), returning entity wrappers.
pub fn apply_reactive_entities(cx: &SkillContext, states: &[EntityState]) -> Vec<Entity> {
    states
        .iter()
        .map(|state| Entity::new(cx, state.id))
        .collect()
}

// Re-export marker names so `use reactive::*` mirrors index.ts.
pub use super::base::{
    LatestStateSymbol as ReactiveLatestStateSymbol, RawStateSymbol as ReactiveRawStateSymbol,
    ReactiveStateSymbol as ReactiveStateMarker,
};

// Keep the imported marker symbols referenced for docs/intellisense.
const _: Option<(LatestStateSymbol, RawStateSymbol, ReactiveStateSymbol)> = None;
const _: Option<ReactiveStateBase> = None;
const _: Option<EntityState> = None;
const _: Option<CharacterState> = None;
const _: Option<AttachmentState> = None;
const _: Option<GameState> = None;
