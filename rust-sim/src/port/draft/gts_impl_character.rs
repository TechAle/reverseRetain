// Draft Rust port of packages/core/src/gts/vm_impl/character.ts
// (piovium/genius-invokation).
//
// Translates CharacterModel, CharacterViewModel attributes and CharacterEntry
// emission on top of gts_vm.rs / existing ported model types.
//
// This file is a draft and is intentionally NOT wired into src/port/mod.rs.

#![allow(dead_code)]

use super::gts_impl_skill::version_info_from;
use super::gts_vm::{arg_f64, arg_i64, arg_str, create_variable_config, GtsError, GtsVariableOptions, View};
use crate::port::character::{CharacterTag, SpecialEnergyConfig};
use crate::port::entity::VariableConfigs;
use crate::port::enums::{Aura, LunarReaction};
use crate::port::version::{VersionInfo, VERSIONS};
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// CharacterEntry (data/registry.ts)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct CharacterEntry {
    pub id: f64,
    pub version: VersionInfo,
    pub tags: Vec<CharacterTag>,
    pub skill_ids: Vec<f64>,
    pub var_configs: VariableConfigs,
    pub associated_nightsouls_blessing_id: Option<f64>,
    pub enabled_lunar_reactions: Vec<LunarReaction>,
    pub special_energy: Option<SpecialEnergyConfig>,
}

fn create_variable(initial_value: i32) -> crate::port::entity::VariableConfig {
    // `createVariable(initialValue, false)` from data/utils.ts.
    create_variable_config(initial_value, &GtsVariableOptions::default())
        .expect("default variable config is always valid")
}

fn default_version_info() -> VersionInfo {
    // DEFAULT_VERSION_INFO: official since VERSIONS[0].
    VersionInfo::OfficialSince(VERSIONS[0])
}

fn parse_lunar_reaction(s: &str) -> Option<LunarReaction> {
    match s {
        "LunarElectroCharged" | "Lunar-Charged" => Some(LunarReaction::LunarElectroCharged),
        "LunarBloom" | "Lunar-Bloom" => Some(LunarReaction::LunarBloom),
        "LunarCrystallizeHydro" | "Lunar-Crystallize" => {
            Some(LunarReaction::LunarCrystallizeHydro)
        }
        _ => None,
    }
}

fn push_handle_ids(out: &mut Vec<f64>, value: &serde_json::Value) {
    if let Some(arr) = value.as_array() {
        for v in arr {
            if let Some(n) = arg_f64(v) {
                out.push(n);
            }
        }
    } else if let Some(n) = arg_f64(value) {
        out.push(n);
    }
}

// ---------------------------------------------------------------------------
// CharacterModel (character.ts)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct CharacterModel {
    pub id: f64,
    pub max_health: i32,
    pub max_energy: i32,
    pub tags: Vec<CharacterTag>,
    pub version_info: Option<VersionInfo>,
    pub skill_ids: Vec<f64>,
    pub associated_nightsouls_blessing_id: Option<f64>,
    pub enabled_lunar_reactions: Vec<LunarReaction>,
    pub special_energy: Option<SpecialEnergyConfig>,
}

impl Default for CharacterModel {
    fn default() -> Self {
        Self::new()
    }
}

impl CharacterModel {
    pub fn new() -> Self {
        Self {
            id: 0.0,
            max_health: 10,
            max_energy: 3,
            tags: Vec::new(),
            version_info: None,
            skill_ids: Vec::new(),
            associated_nightsouls_blessing_id: None,
            enabled_lunar_reactions: Vec::new(),
            special_energy: None,
        }
    }

    pub fn get_entry(&self) -> CharacterEntry {
        let mut var_configs: HashMap<String, crate::port::entity::VariableConfig> = HashMap::new();
        // Order mirrors the TS object literal; key order has no semantic effect.
        var_configs.insert("health".to_string(), create_variable(self.max_health));
        var_configs.insert("energy".to_string(), create_variable(0));
        var_configs.insert("alive".to_string(), create_variable(1));
        var_configs.insert("aura".to_string(), create_variable(Aura::None as i32));
        var_configs.insert("maxHealth".to_string(), create_variable(self.max_health));
        var_configs.insert("maxEnergy".to_string(), create_variable(self.max_energy));
        CharacterEntry {
            id: self.id,
            version: self
                .version_info
                .clone()
                .unwrap_or_else(default_version_info),
            tags: self.tags.clone(),
            skill_ids: self.skill_ids.clone(),
            var_configs,
            associated_nightsouls_blessing_id: self.associated_nightsouls_blessing_id,
            enabled_lunar_reactions: self.enabled_lunar_reactions.clone(),
            special_energy: self.special_energy.clone(),
        }
    }
}

// ---------------------------------------------------------------------------
// CharacterViewModel attributes (character.ts)
// ---------------------------------------------------------------------------

/// Compile-time meta helper (runtime defaults).
pub const DEFAULT_CHARACTER_VM_META_ID: f64 = 0.0;
pub const DEFAULT_CHARACTER_VM_META_VARIABLES: &str = "";

pub struct CharacterViewModel;

impl CharacterViewModel {
    pub fn parse(view: &View) -> Result<CharacterModel, GtsError> {
        let mut model = CharacterModel::new();
        for attr in view.iter() {
            Self::apply_attribute(&mut model, attr)?;
        }
        Ok(model)
    }

    pub fn apply_attribute(
        model: &mut CharacterModel,
        attr: &super::gts_vm::AttrCall,
    ) -> Result<bool, GtsError> {
        match attr.name.as_str() {
            "id" => {
                let id = attr
                    .positionals
                    .first()
                    .and_then(arg_f64)
                    .ok_or_else(|| GtsError::data("id attribute requires number"))?;
                model.id = id;
                Ok(true)
            }
            "since" => {
                let v = attr
                    .positionals
                    .first()
                    .and_then(arg_str)
                    .ok_or_else(|| GtsError::data("since requires a version"))?;
                model.version_info = Some(version_info_from("since", v)?);
                Ok(true)
            }
            "until" => {
                let v = attr
                    .positionals
                    .first()
                    .and_then(arg_str)
                    .ok_or_else(|| GtsError::data("until requires a version"))?;
                model.version_info = Some(version_info_from("until", v)?);
                Ok(true)
            }
            "tags" => {
                for tag in &attr.positionals {
                    if let Some(s) = arg_str(tag) {
                        model.tags.push(s.to_string());
                    }
                }
                Ok(true)
            }
            "health" => {
                let v = attr
                    .positionals
                    .first()
                    .and_then(arg_i64)
                    .ok_or_else(|| GtsError::data("health requires a number"))?;
                model.max_health = v as i32;
                Ok(true)
            }
            "energy" => {
                let v = attr
                    .positionals
                    .first()
                    .and_then(arg_i64)
                    .ok_or_else(|| GtsError::data("energy requires a number"))?;
                model.max_energy = v as i32;
                Ok(true)
            }
            "skills" => {
                for v in &attr.positionals {
                    push_handle_ids(&mut model.skill_ids, v);
                }
                Ok(true)
            }
            "associateNightsoul" => {
                let id = attr
                    .positionals
                    .first()
                    .and_then(arg_f64)
                    .ok_or_else(|| {
                        GtsError::data("associateNightsoul requires a StatusHandle")
                    })?;
                model.associated_nightsouls_blessing_id = Some(id);
                Ok(true)
            }
            "enabledLunarReactions" => {
                for v in &attr.positionals {
                    let reaction = if let Some(s) = arg_str(v) {
                        parse_lunar_reaction(s)
                    } else if let Some(n) = arg_i64(v) {
                        match n {
                            17 => Some(LunarReaction::LunarElectroCharged),
                            18 => Some(LunarReaction::LunarBloom),
                            19 => Some(LunarReaction::LunarCrystallizeHydro),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    if let Some(r) = reaction {
                        model.enabled_lunar_reactions.push(r);
                    } else {
                        return Err(GtsError::data(format!(
                            "Unknown LunarReaction: {v}"
                        )));
                    }
                }
                Ok(true)
            }
            "specialEnergy" => {
                let variable_name = attr
                    .positionals
                    .first()
                    .and_then(arg_str)
                    .ok_or_else(|| {
                        GtsError::data("specialEnergy requires a variable name")
                    })?
                    .to_string();
                let slot_size = attr
                    .positionals
                    .get(1)
                    .and_then(arg_i64)
                    .ok_or_else(|| GtsError::data("specialEnergy requires a slot size"))?
                    as i32;
                model.special_energy = Some(SpecialEnergyConfig {
                    variable_name,
                    slot_size,
                });
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}
