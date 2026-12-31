//! Port of `packages/runtime/src/typing.ts` (`TypingUtils` namespace).
//!
//! These are compile-time TypeScript helpers used by generated code and
//! provider typing. Rust has no equivalent type-level computations, so the
//! port keeps the names as zero-sized marker types plus the runtime
//! `checkRequired` no-op and the unique-key probability segment constant.

use std::marker::PhantomData;

/// `UniqueKeyProbSegment = "__gts_unique_prob_seg__"`.
pub const UNIQUE_KEY_PROB_SEGMENT: &str = "__gts_unique_prob_seg__";

/// Marker for `UnionToIntersection<U>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnionToIntersection<U>(PhantomData<fn() -> U>);

/// Marker for `WithMeta<Def, Meta> = { "~meta": Meta } & Omit<Def, "~meta">`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WithMeta<Def, Meta>(PhantomData<fn() -> (Def, Meta)>);

/// Marker for the non-distributive tuple-member lookup `Member`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Member<Def, AttrName, AttrProp, F>(PhantomData<fn() -> (Def, AttrName, AttrProp, F)>);

/// Marker for `RequiredAttrs<Def>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RequiredAttrs<Def>(PhantomData<fn() -> Def>);

/// Marker for `RequiredMessage<ExpectedAttributes, ProvidedAttributes>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RequiredMessage<ExpectedAttributes, ProvidedAttributes>(
    PhantomData<fn() -> (ExpectedAttributes, ProvidedAttributes)>,
);

/// Marker for `MergeMeta<Def, AttrName>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MergeMeta<Def, AttrName>(PhantomData<fn() -> (Def, AttrName)>);

/// `checkRequired` is a compile-time-only type check in TS (the runtime body
/// is empty); in Rust it is a no-op accepting the diagnostic message.
pub fn check_required(_message: &str) {}

/// Helper used by Rust-side provider validation: checks that every required
/// schema attribute is present in a provided attribute list.
pub fn missing_required_attributes<'a>(
    required: impl IntoIterator<Item = &'a str>,
    provided: impl IntoIterator<Item = &'a str>,
) -> Vec<String> {
    let provided: Vec<&str> = provided.into_iter().collect();
    required
        .into_iter()
        .filter(|expected| !provided.iter().any(|name| name == expected))
        .map(|expected| {
            format!("'{expected}' is a required attribute but not provided")
        })
        .collect()
}
