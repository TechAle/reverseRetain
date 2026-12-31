//! Draft port of `packages/core/src/data/utils.ts`
//! (piovium/genius-invokation).
#![allow(dead_code)]

use crate::port::entity::{VariableConfig, VariableRecreateBehavior};

use super::super::mutation::{DEFAULT_VARIABLE_LOWER_BOUND, DEFAULT_VARIABLE_UPPER_BOUND};

/// `createVariable(initialValue, forceOverwrite = false)` from `data/utils.ts`.
pub fn create_variable(initial_value: i32, force_overwrite: bool) -> VariableConfig {
    VariableConfig {
        initial_value,
        lower_bound: DEFAULT_VARIABLE_LOWER_BOUND,
        upper_bound: DEFAULT_VARIABLE_UPPER_BOUND,
        recreate_behavior: if force_overwrite {
            VariableRecreateBehavior::Overwrite
        } else {
            VariableRecreateBehavior::Default
        },
    }
}

/// `TypeHint<T>` from `data/utils.ts`: compile-time only marker.
#[derive(Clone, Copy, Debug, Default)]
pub struct TypeHint<T>(std::marker::PhantomData<T>);

/// `typeHint<T>()`: returns the zero-sized marker.
pub fn type_hint<T>() -> TypeHint<T> {
    TypeHint(std::marker::PhantomData)
}

/// `clampVariable(value, config)`: clamp to inclusive declared bounds.
pub fn clamp_variable(value: i32, config: &VariableConfig) -> i32 {
    value.clamp(config.lower_bound, config.upper_bound)
}
