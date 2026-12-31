//! Draft Rust port of the piovium/genius-invokation engine layer
//! (`packages/core/src/engine`).
//!
//! This module is intentionally not wired into `src/port/mod.rs` yet.
#![allow(dead_code)]

pub mod contracts;
pub mod event_batch;
pub mod primitive_operations;
pub mod skill_resolver;
pub mod state_mutator;
