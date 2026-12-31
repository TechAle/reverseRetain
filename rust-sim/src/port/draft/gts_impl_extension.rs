// Draft Rust port of packages/core/src/gts/vm_impl/extension.ts
// (piovium/genius-invokation).
//
// Translates ExtensionModel + ExtensionViewModel (idHint offset, schema,
// initialState, description, mutateWhen) on top of gts_vm.rs and the existing
// ported ExtensionDefinition shape.
//
// TODO(runtime-glue): `mutateWhen` in TS builds
//   SkillContext.wrapCallback(SkillContextOptions.fromExtId(extId), context => {
//     context.setExtensionState(st => operation(st, context.rawEventArg, context.rawState));
//   })
// The draft SkillContextHost trait has no extension-state accessor and the
// draft GameState has no extensions table yet, so the compiled callback is
// wrapped with the correct SkillContextOptions::from_ext_id and invoked, but
// the setExtensionState bridge remains to be wired to the real SkillContext.
//
// This file is a draft and is intentionally NOT wired into src/port/mod.rs.

#![allow(dead_code)]

use super::gts_impl_skill::default_version_info;
use super::gts_vm::{
    arg_f64, arg_str, block_operation, get_sub_id, noop_op, wrap_filter, wrap_operation, AttrCall,
    GtsError, GtsOp, SkillContextOptions, SkillDefinition, TriggerOn, View,
};
use crate::port::version::VersionInfo;
use std::rc::Rc;

/// `EXTENSION_ID_OFFSET` from core/src/data/extension.ts.
pub const EXTENSION_ID_OFFSET: u32 = 50_000_000;

/// Handle value produced by `idHint` (`EXTENSION_ID_OFFSET + idHint`).
pub fn extension_handle_from_id_hint(id_hint: f64) -> f64 {
    EXTENSION_ID_OFFSET as f64 + id_hint
}

// ---------------------------------------------------------------------------
// ExtensionEntry (base/extension.ts + registry)
// ---------------------------------------------------------------------------

/// Faithful `ExtensionDefinition` entry emitted by ExtensionModel.getEntry().
/// (src/port/extension.rs's `ExtensionDefinition` stores `skill_ids: Vec<u32>`,
/// which cannot represent fractional sub-ids or full SkillDefinitions.)
#[derive(Clone)]
pub struct ExtensionEntry {
    pub id: f64,
    pub description: String,
    pub version: VersionInfo,
    pub schema: Option<serde_json::Value>,
    pub initial_state: Option<serde_json::Value>,
    pub skills: Vec<SkillDefinition>,
}

// ---------------------------------------------------------------------------
// ExtensionModel (extension.ts)
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct ExtensionModel {
    pub skill_index: usize,
    pub id: f64,
    pub description: String,
    pub schema: Option<serde_json::Value>,
    pub initial_state: Option<serde_json::Value>,
    pub skill_list: Vec<SkillDefinition>,
}

impl Default for ExtensionModel {
    fn default() -> Self {
        Self::new()
    }
}

impl ExtensionModel {
    pub fn new() -> Self {
        Self {
            skill_index: 0,
            id: 0.0,
            description: String::new(),
            schema: None,
            initial_state: None,
            skill_list: Vec::new(),
        }
    }

    pub fn get_sub_id(&self) -> Result<f64, GtsError> {
        get_sub_id(self.id as i64)
    }

    pub fn get_entry(&self) -> ExtensionEntry {
        ExtensionEntry {
            id: self.id,
            description: self.description.clone(),
            version: default_version_info(),
            schema: self.schema.clone(),
            initial_state: self.initial_state.clone(),
            skills: self.skill_list.clone(),
        }
    }

    /// Lossy conversion to the older src/port/extension.rs `ExtensionDefinition`
    /// (u32 ids only). Prefer `get_entry()` for fractional sub-skill ids.
    pub fn to_extension_definition(&self) -> crate::port::extension::ExtensionDefinition {
        crate::port::extension::ExtensionDefinition {
            id: self.id as u32,
            description: self.description.clone(),
            schema: self.schema.clone(),
            initial_state: self.initial_state.clone(),
            skill_ids: self.skill_list.iter().map(|s| s.id as u32).collect(),
        }
    }

    /// `mutateWhen` action builder. `operation` is the compiled implementation
    /// of `(extensionState, eventArg, currentGameState) => void`; runtime glue
    /// for setExtensionState is tracked in the TODO at the top of this file.
    pub fn add_mutate_when(
        &mut self,
        event: &str,
        operation: Option<GtsOp>,
    ) -> Result<(), GtsError> {
        let ext_id = self.id;
        let options = SkillContextOptions::from_ext_id(Some(ext_id as u32));
        let operation = operation.unwrap_or_else(noop_op);
        let action = wrap_operation(
            &options,
            Rc::new(move |context| {
                // TODO(runtime-glue): call setExtensionState with
                // `operation(st, context.rawEventArg, context.rawState)`.
                operation(context);
            }),
        );
        let filter = wrap_filter(&options, Rc::new(|_| true));
        let def = SkillDefinition {
            id: self.get_sub_id()?,
            owner_type: "extension".to_string(),
            skill_type: None,
            trigger_on: TriggerOn::Event(event.to_string()),
            initiative_skill_config: None,
            action,
            filter,
            usage_per_round_variable_name: None,
        };
        self.skill_list.push(def);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// ExtensionViewModel (extension.ts)
// ---------------------------------------------------------------------------

/// Compile-time meta helper (runtime default).
pub const DEFAULT_EXTENSION_VM_META_STATE_TYPE: Option<&serde_json::Value> = None;

pub struct ExtensionViewModel;

impl ExtensionViewModel {
    pub fn parse(view: &View) -> Result<ExtensionModel, GtsError> {
        let mut model = ExtensionModel::new();
        for attr in view.iter() {
            Self::apply_attribute(&mut model, attr)?;
        }
        Ok(model)
    }

    /// Apply one ExtensionViewModel attribute. `as` handle value for `idHint`
    /// is `extension_handle_from_id_hint(...)`.
    pub fn apply_attribute(
        model: &mut ExtensionModel,
        attr: &AttrCall,
    ) -> Result<bool, GtsError> {
        match attr.name.as_str() {
            "idHint" => {
                let id_hint = attr
                    .positionals
                    .first()
                    .and_then(arg_f64)
                    .ok_or_else(|| GtsError::data("idHint attribute requires number"))?;
                model.id = EXTENSION_ID_OFFSET as f64 + id_hint;
                Ok(true)
            }
            "schema" => {
                model.schema = Some(
                    attr.positionals
                        .first()
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                );
                Ok(true)
            }
            "initialState" => {
                model.initial_state = Some(
                    attr.positionals
                        .first()
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                );
                Ok(true)
            }
            "description" => {
                let description = attr
                    .positionals
                    .first()
                    .and_then(arg_str)
                    .ok_or_else(|| GtsError::data("description requires a string"))?;
                model.description = description.to_string();
                Ok(true)
            }
            "mutateWhen" => {
                let event = attr
                    .positionals
                    .first()
                    .and_then(arg_str)
                    .ok_or_else(|| GtsError::data("mutateWhen requires an event name"))?
                    .to_string();
                let operation = attr
                    .operation
                    .clone()
                    .or_else(|| attr.block.find("~action").and_then(|a| a.operation.clone()))
                    .or_else(|| {
                        if attr.block.attrs.is_empty() {
                            None
                        } else {
                            Some(block_operation(&attr.block))
                        }
                    });
                model.add_mutate_when(&event, operation)?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}
