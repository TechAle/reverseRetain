//! Port of `packages/runtime/src/execution_context.ts`.
//!
//! The execution state is synchronous and scoped to the current `parse()`
//! call. A `View` is stable across the binder and action passes for the same
//! definition, while `phase` describes the current pass.
//!
//! The TypeScript original uses module-level mutable variables with
//! `try/finally` restoration. The Rust port uses thread-local storage plus
//! RAII guards so the previous execution/model context is restored on both
//! early error returns and panics.

use crate::port::draft::gts_lang_runtime::view::{BindingContext, View};
use std::cell::RefCell;

/// `RuntimePhase = "action" | "binder"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimePhase {
    Action,
    Binder,
}

impl RuntimePhase {
    pub fn as_str(self) -> &'static str {
        match self {
            RuntimePhase::Action => "action",
            RuntimePhase::Binder => "binder",
        }
    }
}

impl Default for RuntimePhase {
    fn default() -> Self {
        RuntimePhase::Action
    }
}

/// `ModelConstructionContext` visible while a Model is being constructed.
#[derive(Clone)]
pub struct ModelConstructionContext {
    pub view: View,
    pub phase: RuntimePhase,
}

/// Internal execution state: phase plus optional binding collector.
#[derive(Clone)]
pub struct ViewModelExecution {
    pub phase: RuntimePhase,
    pub binding_context: Option<BindingContext>,
}

impl ViewModelExecution {
    pub fn new(phase: RuntimePhase) -> Self {
        Self {
            phase,
            binding_context: None,
        }
    }

    pub fn new_action() -> Self {
        Self::new(RuntimePhase::Action)
    }

    pub fn new_binder(binding_context: BindingContext) -> Self {
        Self {
            phase: RuntimePhase::Binder,
            binding_context: Some(binding_context),
        }
    }
}

thread_local! {
    static CURRENT_EXECUTION: RefCell<Option<ViewModelExecution>> = RefCell::new(None);
    static CURRENT_MODEL_CONTEXT: RefCell<Option<ModelConstructionContext>> = RefCell::new(None);
}

/// Restores the previous execution when dropped (normal return or panic).
struct ExecutionGuard {
    previous: Option<ViewModelExecution>,
}

impl Drop for ExecutionGuard {
    fn drop(&mut self) {
        let previous = self.previous.take();
        CURRENT_EXECUTION.with(|cell| {
            *cell.borrow_mut() = previous;
        });
    }
}

/// Restores the previous model context when dropped (normal return or panic).
struct ModelContextGuard {
    previous: Option<ModelConstructionContext>,
}

impl Drop for ModelContextGuard {
    fn drop(&mut self) {
        let previous = self.previous.take();
        CURRENT_MODEL_CONTEXT.with(|cell| {
            *cell.borrow_mut() = previous;
        });
    }
}

/// Returns the context for the current synchronous ViewModel parse call.
pub fn get_current_model_context() -> Option<ModelConstructionContext> {
    CURRENT_MODEL_CONTEXT.with(|cell| cell.borrow().clone())
}

/// Returns the View currently being parsed, or `None` outside ViewModel parsing.
pub fn get_current_view() -> Option<View> {
    get_current_model_context().map(|ctx| ctx.view)
}

/// Returns whether the current ViewModel parse is running actions or binders.
pub fn get_current_context() -> Option<RuntimePhase> {
    get_current_model_context().map(|ctx| ctx.phase)
}

/// Returns the current execution state (phase + optional binding context).
pub fn get_current_view_model_execution() -> Option<ViewModelExecution> {
    CURRENT_EXECUTION.with(|cell| cell.borrow().clone())
}

/// `runInViewModelExecution`: runs `callback` with `execution` installed and
/// restores the previous execution afterwards (including on errors/panics).
pub fn run_in_view_model_execution<T, F>(execution: ViewModelExecution, callback: F) -> T
where
    F: FnOnce() -> T,
{
    let previous = CURRENT_EXECUTION.with(|cell| cell.replace(Some(execution)));
    let _guard = ExecutionGuard { previous };
    callback()
}

/// `runWithCurrentView`: installs a `ModelConstructionContext` for `view`
/// using the phase from the current execution (defaulting to `action`), then
/// restores the previous context.
pub fn run_with_current_view<T, F>(view: View, callback: F) -> T
where
    F: FnOnce() -> T,
{
    let phase = get_current_view_model_execution()
        .map(|execution| execution.phase)
        .unwrap_or(RuntimePhase::Action);
    let context = ModelConstructionContext { view, phase };
    let previous = CURRENT_MODEL_CONTEXT.with(|cell| cell.replace(Some(context)));
    let _guard = ModelContextGuard { previous };
    callback()
}

/// Test/loader helper: clear the thread-local execution and model contexts.
pub fn reset_execution_context() {
    CURRENT_EXECUTION.with(|cell| {
        *cell.borrow_mut() = None;
    });
    CURRENT_MODEL_CONTEXT.with(|cell| {
        *cell.borrow_mut() = None;
    });
}
