//! Draft port of `packages/core/src/error.ts` (piovium/genius-invokation).
//!
//! TS models the error hierarchy with classes:
//! `GiTcgError` -> `GiTcgCoreInternalError` -> `GiTcgCoreConflictError` /
//! `GiTcgCoreInternalEntityNotFoundError` -> `GiTcgPreviewAbortedError` ->
//! `GiTcgIoNotProvideError`, plus `GiTcgDataError` and `GiTcgIoError`.
//! Rust has no inheritance, so this port uses one enum with constructors and
//! helper predicates. The `detailLogToString` interpolation into the message
//! relies on the TS async context (`async_context.ts`); the Rust port stores
//! optional detail-log lines on the error so callers can attach them when a
//! runtime logger is available (see `with_logs`).
#![allow(dead_code)]

use std::fmt;

use super::engine::contracts::EngineError;
use super::gts_vm::GtsError;

/// `GiTcgErrorOptions`.
#[derive(Clone, Debug, Default)]
pub struct GiTcgErrorOptions {
    pub omit_logs: bool,
    pub cause: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GiTcgErrorKind {
    CoreInternal,
    CoreConflict,
    InternalEntityNotFound,
    Data,
    Io,
    PreviewAborted,
    IoNotProvide,
}

#[derive(Clone, Debug)]
pub struct GiTcgError {
    pub kind: GiTcgErrorKind,
    pub message: String,
    /// Port of the `detailLogToString` suffix from `error.ts`.
    pub logs: Vec<String>,
    pub omit_logs: bool,
    pub cause: Option<String>,
    /// Entity id carried by `GiTcgCoreInternalEntityNotFoundError`.
    pub entity_id: Option<i64>,
    /// Player index carried by `GiTcgIoError`.
    pub who: Option<u8>,
}

impl GiTcgError {
    fn new(kind: GiTcgErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            logs: Vec::new(),
            omit_logs: false,
            cause: None,
            entity_id: None,
            who: None,
        }
    }

    pub fn core_internal(message: impl Into<String>) -> Self {
        Self::new(GiTcgErrorKind::CoreInternal, message)
    }

    pub fn core_conflict(message: impl Into<String>) -> Self {
        Self::new(GiTcgErrorKind::CoreConflict, message)
    }

    pub fn internal_entity_not_found(id: i64) -> Self {
        let mut e = Self::new(
            GiTcgErrorKind::InternalEntityNotFound,
            format!("Cannot found entity {id}"),
        );
        e.entity_id = Some(id);
        e
    }

    pub fn data(message: impl Into<String>) -> Self {
        Self::new(GiTcgErrorKind::Data, message)
    }

    pub fn io(who: u8, message: impl Into<String>) -> Self {
        let mut e = Self::new(GiTcgErrorKind::Io, message);
        e.who = Some(who);
        e
    }

    pub fn preview_aborted(message: Option<&str>) -> Self {
        let mut e = Self::new(
            GiTcgErrorKind::PreviewAborted,
            format!(
                "{} This error should be caught.",
                message.unwrap_or("Preview aborted.")
            ),
        );
        e.omit_logs = true;
        e
    }

    pub fn io_not_provide() -> Self {
        let mut e = Self::new(GiTcgErrorKind::IoNotProvide, "IO is not provided. This error should be caught.");
        e.omit_logs = true;
        e
    }

    /// Attach the current detail logger lines (mirrors the async context lookup
    /// in the TS constructor).
    pub fn with_logs(mut self, logs: Vec<String>) -> Self {
        if !self.omit_logs {
            self.logs = logs;
        }
        self
    }

    pub fn with_cause(mut self, cause: impl Into<String>) -> Self {
        self.cause = Some(cause.into());
        self
    }

    pub fn is_io_error(&self) -> bool {
        self.kind == GiTcgErrorKind::Io
    }

    pub fn is_preview_aborted(&self) -> bool {
        matches!(
            self.kind,
            GiTcgErrorKind::PreviewAborted | GiTcgErrorKind::IoNotProvide
        )
    }

    pub fn is_data_error(&self) -> bool {
        self.kind == GiTcgErrorKind::Data
    }

    pub fn is_core_internal(&self) -> bool {
        matches!(
            self.kind,
            GiTcgErrorKind::CoreInternal
                | GiTcgErrorKind::CoreConflict
                | GiTcgErrorKind::InternalEntityNotFound
                | GiTcgErrorKind::PreviewAborted
                | GiTcgErrorKind::IoNotProvide
        )
    }
}

impl fmt::Display for GiTcgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self.kind {
            GiTcgErrorKind::CoreInternal => "GiTcgCoreInternalError",
            GiTcgErrorKind::CoreConflict => "GiTcgCoreConflictError",
            GiTcgErrorKind::InternalEntityNotFound => "GiTcgCoreInternalEntityNotFoundError",
            GiTcgErrorKind::Data => "GiTcgDataError",
            GiTcgErrorKind::Io => "GiTcgIoError",
            GiTcgErrorKind::PreviewAborted => "GiTcgPreviewAbortedError",
            GiTcgErrorKind::IoNotProvide => "GiTcgIoNotProvideError",
        };
        write!(f, "{name}: {}", self.message)?;
        if let Some(who) = self.who {
            write!(f, " (player {who})")?;
        }
        for log in &self.logs {
            write!(f, "\n    when {log}")?;
        }
        if let Some(cause) = &self.cause {
            write!(f, "\nCaused by: {cause}")?;
        }
        Ok(())
    }
}

impl std::error::Error for GiTcgError {}

// Aliases matching the TS class names so downstream code can use either name.
pub type GiTcgCoreInternalError = GiTcgError;
pub type GiTcgCoreConflictError = GiTcgError;
pub type GiTcgCoreInternalEntityNotFoundError = GiTcgError;
pub type GiTcgDataError = GiTcgError;
pub type GiTcgIoError = GiTcgError;
pub type GiTcgPreviewAbortedError = GiTcgError;
pub type GiTcgIoNotProvideError = GiTcgError;

impl From<EngineError> for GiTcgError {
    fn from(e: EngineError) -> Self {
        match e {
            EngineError::CoreInternalError(m) => GiTcgError::core_internal(m),
            EngineError::DataError(m) => GiTcgError::data(m),
            EngineError::IoError { who, message } => GiTcgError::io(who, message),
            EngineError::IoNotProvide => GiTcgError::io_not_provide(),
            EngineError::PreviewAborted(m) => GiTcgError::preview_aborted(Some(&m)),
            EngineError::InternalEntityNotFound { id } => {
                GiTcgError::internal_entity_not_found(id)
            }
        }
    }
}

impl From<GiTcgError> for EngineError {
    fn from(e: GiTcgError) -> Self {
        match e.kind {
            GiTcgErrorKind::CoreInternal | GiTcgErrorKind::CoreConflict => {
                EngineError::CoreInternalError(e.message)
            }
            GiTcgErrorKind::InternalEntityNotFound => EngineError::InternalEntityNotFound {
                id: e.entity_id.unwrap_or(0),
            },
            GiTcgErrorKind::Data => EngineError::DataError(e.message),
            GiTcgErrorKind::Io => EngineError::IoError {
                who: e.who.unwrap_or(0),
                message: e.message,
            },
            GiTcgErrorKind::PreviewAborted => EngineError::PreviewAborted(e.message),
            GiTcgErrorKind::IoNotProvide => EngineError::IoNotProvide,
        }
    }
}

impl From<GtsError> for GiTcgError {
    fn from(e: GtsError) -> Self {
        match e {
            GtsError::Data(m) => GiTcgError::data(m),
            GtsError::CoreInternal(m) => GiTcgError::core_internal(m),
            GtsError::PreviewAborted => GiTcgError::preview_aborted(None),
        }
    }
}

/// `detailLogToString` helper from `error.ts`: formats the nested detail log
/// chain from innermost to outermost as `when <value> [<env>]` lines.
pub fn detail_log_to_string(logs: &[LogChainNode]) -> String {
    let mut lines = Vec::new();
    let mut entries = logs;
    loop {
        let Some(last) = entries.last() else { break };
        let env = if last.env != "normal" {
            format!("[{}]", last.env)
        } else {
            String::new()
        };
        lines.push(format!("    when {} {}", last.value, env).trim_end().to_string());
        match &last.children {
            Some(children) => entries = children,
            None => break,
        }
    }
    lines.reverse();
    lines.join("\n")
}

/// Minimal view of a `DetailLogEntry` used by `detail_log_to_string` without
/// introducing a module cycle with `log.rs`.
#[derive(Clone, Debug)]
pub struct LogChainNode {
    pub env: String,
    pub value: String,
    pub children: Option<Vec<LogChainNode>>,
}
