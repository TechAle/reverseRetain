//! Port of `packages/runtime/src/utilts.ts`.
//!
//! Type-level tuple utilities (`UnionToIntersection`, `LastOf`, `Push`,
//! `TuplifyUnion`, `IsSingleton`) kept as marker types for name fidelity, plus
//! a runtime equivalent of `IsSingleton` for JSON-schema union branch lists
//! (used by `simple_view_model.ts` object-schema extraction).

use std::marker::PhantomData;

/// Marker for `UnionToIntersection<U>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnionToIntersection<U>(PhantomData<fn() -> U>);

/// Marker for `LastOf<T>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LastOf<T>(PhantomData<fn() -> T>);

/// Marker for `Push<T extends any[], V>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Push<T, V>(PhantomData<fn() -> (T, V)>);

/// Marker for `TuplifyUnion<T>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TuplifyUnion<T>(PhantomData<fn() -> T>);

/// Marker for `IsSingleton<T>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IsSingleton<T>(PhantomData<fn() -> T>);

/// Runtime helper mirroring the `IsSingleton` union property: returns true
/// when a list of candidate branches has exactly one element.
pub fn is_singleton<T>(values: &[T]) -> bool {
    values.len() == 1
}

/// Runtime helper extracting the unique element of a singleton list.
pub fn singleton<T: Clone>(values: &[T]) -> Option<T> {
    if values.len() == 1 {
        values.first().cloned()
    } else {
        None
    }
}
