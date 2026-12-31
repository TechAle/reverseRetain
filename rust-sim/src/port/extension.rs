// Ported from packages/core/src/base/extension.ts.
#![allow(dead_code)]
#[derive(Clone, Debug, Default)]
pub struct ExtensionDefinition {
    pub id: u32,
    pub description: String,
    pub schema: Option<serde_json::Value>,
    pub initial_state: Option<serde_json::Value>,
    pub skill_ids: Vec<u32>,
}
