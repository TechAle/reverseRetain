//! Port of `packages/core/src/runtime/reactive/base.ts`.
//!
//! TS implements reactive state views with Proxy objects backed by Immer.
//! The Rust port keeps owned `GameState` clones inside `SkillContext` (which
//! wraps the shared `StateMutator`), so a reactive wrapper is a lightweight
//! `(SkillContext, entity id)` handle. Every getter reads the *latest* state
//! from the mutator, matching the TS `[LatestStateSymbol]` behaviour.
#![allow(dead_code)]

use crate::port::draft::engine::contracts::{get_entity_area, get_entity_by_id, EngineError};
use crate::port::draft::query::utils::{Expression, IQuery, IUnorderedQuery};
use crate::port::draft::runtime::reactive::variable::ReactiveVariables;
use crate::port::draft::runtime::skill_context::SkillContext;
use crate::port::entity::EntityArea;
use crate::port::state::AnyState;

/// Marker corresponding to `ReactiveStateSymbol = Symbol("ReactiveState")`.
/// TS uses the symbol value as a phantom type tag (`"character"`,
/// `"entity"`, `"attachment"`). In Rust the concrete wrapper type plays that
/// role, so this is a zero-sized marker kept for name fidelity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReactiveStateSymbol;

/// Marker corresponding to `RawStateSymbol`. TS exposes the underlying
/// non-proxied state through `state[RawStateSymbol]`; the Rust equivalent is
/// `state.raw_state()` / `get_raw()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawStateSymbol;

/// Marker corresponding to `LatestStateSymbol`. The Rust equivalent is the
/// `latest()` method on each reactive wrapper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LatestStateSymbol;

/// The reactive entity kind (`ReactiveStateSymbol` phantom type in TS).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReactiveKind {
    Character,
    Entity,
    Attachment,
}

impl ReactiveKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ReactiveKind::Character => "character",
            ReactiveKind::Entity => "entity",
            ReactiveKind::Attachment => "attachment",
        }
    }
}

/// `ReactiveStateBase<Info>` from base.ts.
///
/// Abstract in TS; here concrete so the three wrappers can embed it and share
/// query/variable plumbing. Subclasses (`Entity`, `Character`, `Attachment`)
/// expose the typed `latest()` accessors.
#[derive(Clone)]
pub struct ReactiveStateBase {
    pub id: i64,
    pub kind: ReactiveKind,
    pub(crate) cx: SkillContext,
}

impl ReactiveStateBase {
    pub fn new(cx: SkillContext, id: i64, kind: ReactiveKind) -> Self {
        Self { id, kind, cx }
    }

    pub fn id(&self) -> i64 {
        self.id
    }

    pub fn kind(&self) -> ReactiveKind {
        self.kind
    }

    pub fn skill_context(&self) -> &SkillContext {
        &self.cx
    }

    /// Raw underlying state, equivalent to `state[RawStateSymbol]`.
    pub fn raw_state(&self) -> Option<AnyState> {
        get_entity_by_id(&self.cx.raw_state(), self.id).ok()
    }

    /// Latest underlying state, equivalent to `state[LatestStateSymbol]`.
    ///
    /// Because the Rust wrappers always read through the shared mutator this
    /// returns the same value as [`Self::raw_state`] (the TS latest symbol is
    /// only needed because Immer drafts snapshot reads).
    pub fn latest_state(&self) -> Option<AnyState> {
        self.raw_state()
    }

    pub fn area(&self) -> Result<EntityArea, EngineError> {
        self.cx.get_entity_area(self.id)
    }

    pub fn who(&self) -> Option<u8> {
        get_entity_area(&self.cx.raw_state(), self.id)
            .ok()
            .map(|a| crate::port::draft::engine::contracts::area_who(&a))
    }

    /// Port of `base.getVariable(name)`: `undefined` for a missing variable.
    pub fn get_variable(&self, name: &str) -> Option<i32> {
        self.cx.get_variable_of(self.id, name)
    }

    /// Base implementation throws in TS (`setVariable` fallback on readonly
    /// implementations). Concrete mutable wrappers override this; the base
    /// keeps a working implementation via `SkillContext` for interactive use.
    pub fn set_variable(&self, name: &str, value: i32) -> Result<(), EngineError> {
        self.cx.set_variable_of(self.id, name, value)
    }

    /// Reactive variables proxy equivalent.
    pub fn variables(&self) -> ReactiveVariables {
        ReactiveVariables::new(self.cx.clone(), self.id)
    }

    /// Query expression `["id", this.id]`.
    pub fn to_expression_unordered(&self) -> Expression {
        Expression::List(vec![
            Expression::String("id".to_string()),
            Expression::Number(self.id as f64),
        ])
    }

    pub fn to_expression(&self) -> Expression {
        self.to_expression_unordered()
    }

    /// TS `cast<Ty>()` is a compile-time-only cast; this is identity.
    pub fn cast(self) -> Self {
        self
    }

    /// TS `latest()` returns the latest raw/reactive state object.
    pub fn latest(&self) -> Option<AnyState> {
        self.latest_state()
    }
}

impl IUnorderedQuery for ReactiveStateBase {
    fn toExpressionUnordered(&self) -> Expression {
        self.to_expression_unordered()
    }
}

impl IQuery for ReactiveStateBase {
    fn toExpression(&self) -> Expression {
        self.to_expression()
    }
}
