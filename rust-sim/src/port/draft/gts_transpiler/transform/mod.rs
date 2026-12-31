//! Port of `packages/transpiler/src/transform/index.ts`.
//!
//! The original `transform` pipeline is `gtsToTs(ast)` → `eraseTs(ts)` →
//! `print(js)`. The Rust port runs `erase_ts` on the parsed program and then
//! lowers the result to the serializable VM intermediate representation in
//! `gts.rs`; instead of printing JavaScript source it returns both the erased
//! AST and the IR / JSON.

pub mod erase_ts;
pub mod gts;

pub use erase_ts::erase_ts;
pub use gts::{
    gts_to_ir, gts_to_json, gts_to_json_pretty, TranspileOption, ACTION_ATTRIBUTE_NAME,
    FN_ARG_NAME,
};

use crate::port::draft::gts_transpiler::parser::parse_with_options;
use crate::port::draft::gts_transpiler::parser::ParseOptions;
use crate::port::draft::gts_transpiler::types::{
    Program, TranspileError, TransformedProgram,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TranspileResult {
    /// Erased (TS-free) AST, still containing GTS nodes.
    pub erased: Program,
    /// Lowered VM intermediate representation.
    pub program: TransformedProgram,
    /// JSON serialization of `program`, suitable for caching/inspection/tests.
    pub json: String,
}

pub fn transform(
    program: &Program,
    option: &TranspileOption,
) -> Result<TranspileResult, TranspileError> {
    let erased = erase_ts(program)?;
    let ir = gts_to_ir(&erased, option)?;
    let json = serde_json::to_string(&ir)
        .map_err(|e| TranspileError::new(format!("Failed to serialize GTS IR: {e}"), None))?;
    Ok(TranspileResult {
        erased,
        program: ir,
        json,
    })
}

/// Port of `transpile(source, filename, option)` from index.ts.
pub fn transpile(
    source: &str,
    filename: &str,
    option: &TranspileOption,
) -> Result<TranspileResult, TranspileError> {
    let ast = parse_with_options(
        source,
        ParseOptions {
            filename: Some(filename.to_string()),
            ..ParseOptions::default()
        },
    )?;
    transform(&ast, option).map_err(|e| e.with_filename(filename))
}

/// Loose variant (recovering parser) of `transpile`, mirroring
/// `parseLoose` + `transformForVolar`'s parser option (but producing the
/// plain IR instead of Volar mappings).
pub fn transpile_loose(
    source: &str,
    filename: &str,
    option: &TranspileOption,
) -> Result<TranspileResult, TranspileError> {
    let ast = parse_with_options(
        source,
        ParseOptions {
            loose: true,
            allow_empty_shortcut_member: true,
            allow_empty_positional_attribute: true,
            filename: Some(filename.to_string()),
        },
    )?;
    transform(&ast, option).map_err(|e| e.with_filename(filename))
}
