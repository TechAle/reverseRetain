//! Draft port of `packages/core/src/log.ts` (piovium/genius-invokation).
//!
//! `DetailLogger` keeps the nested `subLog` tree with RAII guards (Rust `Drop`
//! mirrors TS `using` / `Symbol.dispose`). Log serialization relies on the
//! definition maps in `GameData` and the full `GameState` shape; the state port
//! currently has no `data`/`extensions`/`iterators` fields, so serialization is
//! kept as data-shape stubs with explicit TODOs below.
#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use super::engine::contracts::{
    DetailLogType as EngineDetailLogType, ResolutionMode as EngineResolutionMode,
};

/// `ResolutionMode` from `base/skill.ts` (re-exported for log consumers).
pub use super::engine::contracts::ResolutionMode;

/// `DetailLogType` enum from `log.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DetailLogType {
    Phase,
    Skill,
    Event,
    Primitive,
    Mutation,
    Other,
}

impl DetailLogType {
    pub fn as_str(&self) -> &'static str {
        match self {
            DetailLogType::Phase => "phase",
            DetailLogType::Skill => "skill",
            DetailLogType::Event => "event",
            DetailLogType::Primitive => "primitive",
            DetailLogType::Mutation => "mutation",
            DetailLogType::Other => "other",
        }
    }
}

impl From<EngineDetailLogType> for DetailLogType {
    fn from(v: EngineDetailLogType) -> Self {
        match v {
            EngineDetailLogType::Phase => DetailLogType::Phase,
            EngineDetailLogType::Skill => DetailLogType::Skill,
            EngineDetailLogType::Event => DetailLogType::Event,
            EngineDetailLogType::Primitive => DetailLogType::Primitive,
            EngineDetailLogType::Mutation => DetailLogType::Mutation,
            EngineDetailLogType::Other => DetailLogType::Other,
        }
    }
}

impl From<DetailLogType> for EngineDetailLogType {
    fn from(v: DetailLogType) -> Self {
        match v {
            DetailLogType::Phase => EngineDetailLogType::Phase,
            DetailLogType::Skill => EngineDetailLogType::Skill,
            DetailLogType::Event => EngineDetailLogType::Event,
            DetailLogType::Primitive => EngineDetailLogType::Primitive,
            DetailLogType::Mutation => EngineDetailLogType::Mutation,
            DetailLogType::Other => EngineDetailLogType::Other,
        }
    }
}

/// `DetailLogEntry` from `log.ts`.
#[derive(Clone, Debug)]
pub struct DetailLogEntry {
    pub log_type: DetailLogType,
    pub env: ResolutionMode,
    pub value: String,
    pub children: Option<Vec<DetailLogEntry>>,
}

impl DetailLogEntry {
    pub fn new(log_type: DetailLogType, env: ResolutionMode, value: impl Into<String>) -> Self {
        Self {
            log_type,
            env,
            value: value.into(),
            children: None,
        }
    }

    pub fn with_children(
        log_type: DetailLogType,
        env: ResolutionMode,
        value: impl Into<String>,
    ) -> Self {
        Self {
            log_type,
            env,
            value: value.into(),
            children: Some(Vec::new()),
        }
    }
}

struct DetailLoggerInner {
    environment: ResolutionMode,
    logs: Vec<DetailLogEntry>,
    /// Indices path into `logs` for nested children.
    current_path: Vec<usize>,
}

impl DetailLoggerInner {
    fn current_children_mut(&mut self) -> &mut Vec<DetailLogEntry> {
        let mut level = &mut self.logs;
        for idx in &self.current_path {
            let entry = &mut level[*idx];
            level = entry.children.as_mut().expect("current log entry has children");
        }
        level
    }

    fn push_log(&mut self, entry: DetailLogEntry) {
        let env = self.environment;
        let mut entry = entry;
        entry.env = env;
        let path = self.current_path.clone();
        let mut level = &mut self.logs;
        let mut last_idx = 0usize;
        for idx in &path {
            let e = &mut level[*idx];
            level = e.children.as_mut().expect("current log entry has children");
            last_idx = *idx;
        }
        let _ = last_idx;
        level.push(entry);
    }

    fn push_sub_log(&mut self, log_type: DetailLogType, value: String) {
        let env = self.environment;
        let entry = DetailLogEntry::with_children(log_type, env, value);
        let path = self.current_path.clone();
        let mut level = &mut self.logs;
        for idx in &path {
            let e = &mut level[*idx];
            level = e.children.as_mut().expect("current log entry has children");
        }
        let index = level.len();
        level.push(entry);
        self.current_path.push(index);
    }

    fn pop_sub_log(&mut self) {
        self.current_path.pop();
    }
}

/// `DetailLogger` from `log.ts`. Cloneable handle around shared inner state,
/// matching the TS reference semantics.
#[derive(Clone)]
pub struct DetailLogger {
    inner: Rc<RefCell<DetailLoggerInner>>,
}

impl Default for DetailLogger {
    fn default() -> Self {
        Self::new()
    }
}

impl DetailLogger {
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(DetailLoggerInner {
                environment: ResolutionMode::Normal,
                logs: Vec::new(),
                current_path: Vec::new(),
            })),
        }
    }

    pub fn environment(&self) -> ResolutionMode {
        self.inner.borrow().environment
    }

    pub fn set_environment(&self, environment: ResolutionMode) {
        self.inner.borrow_mut().environment = environment;
    }

    pub fn log(&self, log_type: DetailLogType, value: impl Into<String>) {
        let entry = DetailLogEntry::new(log_type, self.environment(), value.into());
        self.inner.borrow_mut().push_log(entry);
    }

    /// Enter a nested log scope. The returned guard pops the scope on drop
    /// (equivalent to TS `using l = logger.subLog(...)`).
    pub fn sub_log(&self, log_type: DetailLogType, value: impl Into<String>) -> DetailSubLogger {
        self.inner
            .borrow_mut()
            .push_sub_log(log_type, value.into());
        DetailSubLogger {
            logger: self.clone(),
        }
    }

    pub fn get_logs(&self) -> Vec<DetailLogEntry> {
        self.inner.borrow().logs.clone()
    }

    pub fn clear_logs(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.logs.clear();
        inner.current_path.clear();
    }

    /// Flattened log lines in the same shape as `detailLogToString`.
    pub fn format_logs(&self) -> String {
        fn walk(entries: &[DetailLogEntry], out: &mut Vec<String>) {
            for e in entries {
                let env = match e.env {
                    ResolutionMode::Normal => "",
                    ResolutionMode::Precalculate => "[precalculate]",
                    ResolutionMode::Preview => "[preview]",
                };
                out.push(format!("{} {} {}", e.log_type.as_str(), e.value, env).trim_end().to_string());
                if let Some(children) = &e.children {
                    walk(children, out);
                }
            }
        }
        let logs = self.get_logs();
        let mut out = Vec::new();
        walk(&logs, &mut out);
        out.join("\n")
    }
}

impl super::engine::contracts::DetailLogger for DetailLogger {
    fn log(&self, ty: EngineDetailLogType, value: &str) {
        DetailLogger::log(self, ty.into(), value);
    }

    fn sub_log(&self, ty: EngineDetailLogType, value: &str) {
        // Keep scoped semantics by leaking the guard until next clear? The
        // engine trait has no guard, so we record a normal nested entry and
        // immediately return to the parent level. A full integration should
        // switch `StateMutator::sub_log` to return a guard.
        let _guard = DetailLogger::sub_log(self, ty.into(), value);
    }
}

/// RAII sub-log guard, the Rust equivalent of `DetailSubLogger`.
pub struct DetailSubLogger {
    logger: DetailLogger,
}

impl DetailSubLogger {
    pub fn log(&self, log_type: DetailLogType, value: impl Into<String>) {
        self.logger.log(log_type, value);
    }
    pub fn sub_log(&self, log_type: DetailLogType, value: impl Into<String>) -> DetailSubLogger {
        self.logger.sub_log(log_type, value)
    }
}

impl Drop for DetailSubLogger {
    fn drop(&mut self) {
        self.logger.inner.borrow_mut().pop_sub_log();
    }
}

// ---------------------------------------------------------------------------
// Game-state log serialization (log.ts)
// ---------------------------------------------------------------------------

use super::data::registry::GameData;
use crate::port::state::GameState;

#[derive(Clone)]
pub struct GameStateLogEntry {
    pub state: GameState,
    pub can_resume: bool,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SerializedLogEntry {
    pub s: serde_json::Value,
    /// Reserved field (`e: []` in TS).
    pub e: Vec<serde_json::Value>,
    pub r: bool,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SerializedLog {
    /// Core version.
    pub v: String,
    pub store: Vec<serde_json::Value>,
    pub log: Vec<SerializedLogEntry>,
}

/// `serializeGameStateLog` from `log.ts`.
///
/// TODO(state-shape): the TS serializer omits `state.data`, interns object
/// graphs in `store`, and serializes definition references as
/// `{ $$: "<category>", id }`. Our `GameState` does not derive `Serialize` and
/// its definitions are not reference-counted maps, so this draft stores a
/// compact JSON snapshot (`phase`, `roundNumber`, `winner`, players) and leaves
/// the full structural serializer for the state migration.
pub fn serialize_game_state_log(log: &[GameStateLogEntry]) -> SerializedLog {
    let mut entries = Vec::new();
    for entry in log {
        let s = serde_json::json!({
            "phase": entry.state.phase.as_str(),
            "roundNumber": entry.state.round_number,
            "currentTurn": entry.state.current_turn,
            "winner": entry.state.winner,
        });
        entries.push(SerializedLogEntry {
            s,
            e: Vec::new(),
            r: entry.can_resume,
        });
    }
    SerializedLog {
        v: crate::port::version::CURRENT_VERSION.to_string(),
        store: Vec::new(),
        log: entries,
    }
}

/// `deserializeGameStateLog` from `log.ts`.
///
/// TODO(state-shape): see `serialize_game_state_log`. Deserialization cannot
/// reconstruct definitions or player state until `GameState` carries its
/// `data` and the ported state types are serde-serializable.
pub fn deserialize_game_state_log(
    _data: &GameData,
    _serialized: &SerializedLog,
) -> Result<Vec<GameStateLogEntry>, super::error::GiTcgError> {
    Err(super::error::GiTcgError::core_internal(
        "deserializeGameStateLog: state serialization not implemented for the ported GameState shape",
    ))
}

/// Bridge helpers for callers using the engine contracts log enum.
pub fn engine_resolution_mode(mode: ResolutionMode) -> EngineResolutionMode {
    mode
}
