//! Draft Rust port of `packages/core/src/runtime/*`
//! (piovium/genius-invokation):
//! * `runtime/skill.ts` -> [`skill`]
//! * `runtime/skill_context.ts` -> [`skill_context`]
//! * `runtime/reaction_skills.ts` -> [`reaction_skills`]
//! * `runtime/reactive/*` -> [`reactive`]
//!
//! This module is a draft and is intentionally not wired into
//! `src/port/draft/mod.rs` yet; the parent draft build enables dead-code
//! allowances for unwired drafts.
#![allow(dead_code)]

pub mod skill;
pub mod skill_context;
pub mod reaction_skills;
pub mod reactive;
