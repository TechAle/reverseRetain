//! Port of `packages/runtime/src/attribute_return.ts`.
//!
//! In TypeScript `AttributeReturn` / `AR` is a compile-time contract describing
//! what an attribute positional call returns (meta rewriting, nested named
//! block definition, binder availability). Rust has no dependent type-level
//! meta rewriting, so the namespace is ported as zero-sized marker types plus
//! the runtime [`AttributePositionalReturnBase`] shape used by the draft
//! provider contract.

use crate::port::draft::gts_lang_runtime::value::AttributeValue;
use std::marker::PhantomData;

/// `AttributePositionalReturnBase` runtime payload.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AttributePositionalReturnBase {
    pub key: Option<String>,
    pub rewrite_meta: Option<AttributeValue>,
    pub named_definition: AttributeBlockDefinitionMeta,
}

/// `{ "~meta": ... }` named definition shape.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AttributeBlockDefinitionMeta {
    pub meta: AttributeValue,
}

/// `AttributeBlockDefinition` marker used by the `mergeMeta` contract.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttributeBlockDefinitionMarker<T>(PhantomData<fn() -> T>);

/// `partialAttributeBlockDefinition` marker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartialAttributeBlockDefinitionMarker;

/// `Computed<T, Constraint>` marker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Computed<T, Constraint = ()>(PhantomData<fn() -> (T, Constraint)>);

/// `AttributeReturn` namespace (aliased as `AR`).
pub mod attribute_return {
    use super::*;

    /// `AR.This<TMeta>`: the model's current meta type.
    pub struct This<TMeta = ()>(PhantomData<fn() -> TMeta>);

    impl<TMeta> Default for This<TMeta> {
        fn default() -> Self {
            Self(PhantomData)
        }
    }

    /// `AR.EnableIf<Condition, T = void>`.
    pub struct EnableIf<Condition, T = ()>(PhantomData<fn() -> (Condition, T)>);

    impl<Condition, T> Default for EnableIf<Condition, T> {
        fn default() -> Self {
            Self(PhantomData)
        }
    }

    /// `AR.Done`: attribute consumes positionals and opens no nested block.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Done;

    /// `AR.With<VMI, TMeta>`: attribute opens the named block of `VMI`.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct With<VMI, TMeta = ()>(PhantomData<fn() -> (VMI, TMeta)>);

    /// `AR.DoneRewriteMeta<NewMeta>`: consumes positionals and rewrites meta.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct DoneRewriteMeta<NewMeta = ()>(PhantomData<fn() -> NewMeta>);

    /// `AR.WithRewriteMeta<NewMeta, VMI, TMeta>`.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct WithRewriteMeta<NewMeta, VMI, TMeta = ()>(
        PhantomData<fn() -> (NewMeta, VMI, TMeta)>,
    );

    /// Runtime-checkable kind of an attribute positional return.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum AttributeReturnKind {
        /// `AR.Done`
        Done,
        /// `AR.DoneRewriteMeta`
        DoneRewriteMeta,
        /// `AR.With`
        With,
        /// `AR.WithRewriteMeta`
        WithRewriteMeta,
    }

    /// Marker trait implemented by every `AR.*` type.
    pub trait AttributeReturn {
        const KIND: AttributeReturnKind;
    }

    impl AttributeReturn for Done {
        const KIND: AttributeReturnKind = AttributeReturnKind::Done;
    }

    impl<NewMeta> AttributeReturn for DoneRewriteMeta<NewMeta> {
        const KIND: AttributeReturnKind = AttributeReturnKind::DoneRewriteMeta;
    }

    impl<VMI, TMeta> AttributeReturn for With<VMI, TMeta> {
        const KIND: AttributeReturnKind = AttributeReturnKind::With;
    }

    impl<NewMeta, VMI, TMeta> AttributeReturn for WithRewriteMeta<NewMeta, VMI, TMeta> {
        const KIND: AttributeReturnKind = AttributeReturnKind::WithRewriteMeta;
    }
}

/// Re-export matching `export type { AttributeReturn as AR }`.
pub use attribute_return as AR;
