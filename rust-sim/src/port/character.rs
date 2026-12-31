// Ported from packages/core/src/base/character.ts (piovium/genius-invokation).
#![allow(dead_code)]
use super::entity::{EntityDefinition, VariableConfig, VariableConfigs};
use super::enums::LunarReaction;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const ELEMENT_TAGS: [&str; 7] = ["cryo", "hydro", "pyro", "electro", "anemo", "geo", "dendro"];
pub const WEAPON_TAGS: [&str; 6] = ["sword", "claymore", "pole", "catalyst", "bow", "otherWeapon"];
pub const NATION_TAGS: [&str; 13] = ["mondstadt", "liyue", "inazuma", "sumeru", "fontaine", "natlan", "nodkrai", "fatui", "eremite", "monster", "hilichurl", "sacread", "calamity"];
pub const ARKHE_TAGS: [&str; 2] = ["pneuma", "ousia"];
pub type CharacterTag = String; // union of element/weapon/nation/arkhe tags

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpecialEnergyConfig { pub variable_name: String, pub slot_size: i32 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CoreCharacterVariables {
    pub health: i32, pub energy: i32, pub max_health: i32, pub max_energy: i32,
    pub aura: i32, pub alive: i32,
}
impl Default for CoreCharacterVariables {
    fn default() -> Self { Self { health: 10, energy: 0, max_health: 10, max_energy: 2, aura: 0, alive: 1 } }
}

#[derive(Clone, Debug, Default)]
pub struct CharacterDefinition {
    pub id: u32,
    pub name: String,
    pub tags: Vec<CharacterTag>,
    pub var_configs: VariableConfigs,
    pub skill_ids: Vec<u32>,
    pub associated_nightsouls_blessing: Option<EntityDefinition>,
    pub enabled_lunar_reactions: Vec<LunarReaction>,
    pub special_energy: Option<SpecialEnergyConfig>,
}

pub fn core_character_var_configs() -> HashMap<String, VariableConfig> {
    let mut m = HashMap::new();
    m.insert("health".into(), VariableConfig { initial_value: 10, lower_bound: 0, upper_bound: i32::MAX, ..Default::default() });
    m.insert("energy".into(), VariableConfig { initial_value: 0, lower_bound: 0, upper_bound: i32::MAX, ..Default::default() });
    m.insert("maxHealth".into(), VariableConfig { initial_value: 10, lower_bound: 1, upper_bound: i32::MAX, ..Default::default() });
    m.insert("maxEnergy".into(), VariableConfig { initial_value: 2, lower_bound: 0, upper_bound: i32::MAX, ..Default::default() });
    m.insert("aura".into(), VariableConfig { initial_value: 0, lower_bound: 0, upper_bound: 7, ..Default::default() });
    m.insert("alive".into(), VariableConfig { initial_value: 1, lower_bound: 0, upper_bound: 1, ..Default::default() });
    m
}
