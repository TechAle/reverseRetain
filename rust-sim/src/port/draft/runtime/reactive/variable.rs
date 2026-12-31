//! Port of `packages/core/src/runtime/reactive/variable.ts`.
//!
//! TS uses a `Proxy` whose `get`/`set` traps forward to
//! `state.getVariable(prop)` / `state.setVariable(prop, value)`, giving
//! `self.variables.foo` read/write access to the live entity variables.
//! Rust has no property proxies and the ported `GameState` is owned rather than
//! Immer-drafted, so [`ReactiveVariables`] exposes the same semantics through
//! explicit `get`/`set`/`add` methods (plus the deprecated-variable helpers used
//! by GTS expressions).
//!
//! TODO(reactive): when the GTS/TS-subset interpreter lands it should lower
//! member access `variables.x` / assignment `variables.x = y` to these methods.
#![allow(dead_code)]

use crate::port::draft::runtime::skill_context::SkillContext;

/// `ReactiveVariables<Info>` from variable.ts.
///
/// The TS type is a mapped intersection of declared variable names and an
/// index signature (`[name: string]: number | undefined`). In Rust all
/// variables live in the same map, so this handle simply carries the target
/// entity id and a clone of the [`SkillContext`] façade.
#[derive(Clone)]
pub struct ReactiveVariables {
    cx: SkillContext,
    target_id: i64,
}

impl ReactiveVariables {
    pub fn new(cx: SkillContext, target_id: i64) -> Self {
        Self { cx, target_id }
    }

    pub fn id(&self) -> i64 {
        self.target_id
    }

    /// Proxy `get` trap: missing variables are `undefined` in TS.
    pub fn get(&self, name: &str) -> Option<i32> {
        self.cx.get_variable_of(self.target_id, name)
    }

    /// Proxy `get` trap with JS number coercion (`undefined` -> 0).
    pub fn get_or_zero(&self, name: &str) -> i32 {
        self.get(name).unwrap_or(0)
    }

    /// Proxy `set` trap: writes through `SkillContext.setVariable`.
    pub fn set(&self, name: &str, value: i32) -> Result<(), crate::port::draft::engine::contracts::EngineError> {
        self.cx.set_variable_of(self.target_id, name, value)
    }

    /// Convenience for `variables.x += delta`.
    pub fn add(&self, name: &str, delta: i32) -> Result<(), crate::port::draft::engine::contracts::EngineError> {
        let current = self.get(name).unwrap_or(0);
        self.set(name, current + delta)
    }
}

/// TS alias `ReadonlyReactiveVariables<Info>`. Reads are identical in the
/// shared-variable port; mutation methods remain available on the handle and
/// read-only-ness is enforced at the `TypedSkillContext` type level in TS.
pub type ReadonlyReactiveVariables = ReactiveVariables;

/// Helper matching `createReactiveVariables(state)`.
pub fn create_reactive_variables(cx: &SkillContext, target_id: i64) -> ReactiveVariables {
    ReactiveVariables::new(cx.clone(), target_id)
}
