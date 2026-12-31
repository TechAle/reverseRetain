// Ported from packages/core/src/base/entity.ts (piovium/genius-invokation).
#![allow(dead_code)]
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub type EntityType = &'static str; // eventCard | status | combatStatus | equipment | support | summon
pub const STATUS_TAGS: [&str; 5] = ["bondOfLife", "disableSkill", "immuneControl", "preparingSkill", "nightsoulsBlessing"];
pub const SUPPORT_TAGS: [&str; 5] = ["ally", "place", "item", "blessing", "adventureSpot"];
pub const CARD_TAGS: [&str; 6] = ["legend", "action", "food", "resonance", "abyss", "hexenzirkel"];
pub const COMMON_ENTITY_TAGS: [&str; 3] = ["shield", "barrier", "normalAsPlunging"];
pub const WEAPON_CARD_TAGS: [&str; 5] = ["sword", "claymore", "pole", "catalyst", "bow"];
pub const USAGE_PER_ROUND_VARIABLE_NAMES: [&str; 16] = [
    "usagePerRound", "usagePerRound1", "usagePerRound2", "usagePerRound3", "usagePerRound4",
    "usagePerRound5", "usagePerRound6", "usagePerRound7", "usagePerRound8", "usagePerRound9",
    "usagePerRound10", "usagePerRound11", "usagePerRound12", "usagePerRound13", "usagePerRound14", "usagePerRound15",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum VariableRecreateBehavior {
    Default, Overwrite, Keep, TakeMax, Append { append_limit: i32, append_value: i32 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VariableConfig {
    pub initial_value: i32,
    pub lower_bound: i32,
    pub upper_bound: i32,
    pub recreate_behavior: VariableRecreateBehavior,
}
impl Default for VariableConfig {
    fn default() -> Self { Self { initial_value: 0, lower_bound: i32::MIN, upper_bound: i32::MAX, recreate_behavior: VariableRecreateBehavior::Default } }
}
pub type VariableConfigs = HashMap<String, VariableConfig>;

#[derive(Clone, Debug, Default)]
pub struct ConflictWithConfig { pub ids: Vec<u32>, pub cross_character: bool }

#[derive(Clone, Debug, Default)]
pub struct EntityDefinition {
    pub entity_type: String,
    pub id: u32,
    pub name: String,
    pub obtainable: bool,
    pub visible_var_name: Option<String>,
    pub tags: Vec<String>,
    pub hint_text: Option<String>,
    pub disable_tuning: bool,
    pub var_configs: VariableConfigs,
    pub dispose_when_usage_is_zero: bool,
    pub dispose_on_master_defeated: bool,
    pub conflict_with: Option<ConflictWithConfig>,
    /// Skill ids/definitions are attached from the generic skill registry once fully ported.
    pub skill_ids: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntityArea {
    CombatStatuses { who: u8 }, Supports { who: u8 }, Summons { who: u8 }, RemovedEntities { who: u8 },
    Pile { who: u8, card_id: u32 }, Hands { who: u8, card_id: u32 },
    Characters { who: u8, character_id: u32 },
}
impl EntityArea {
    pub fn stringify(&self) -> String {
        match self {
            EntityArea::Characters { who, character_id } => format!("character ({character_id}) of player {who}"),
            EntityArea::CombatStatuses { who } => format!("combatStatuses of player {who}"),
            EntityArea::Supports { who } => format!("supports of player {who}"),
            EntityArea::Summons { who } => format!("summons of player {who}"),
            EntityArea::RemovedEntities { who } => format!("removedEntities of player {who}"),
            EntityArea::Pile { who, card_id } => format!("pile ({card_id}) of player {who}"),
            EntityArea::Hands { who, card_id } => format!("hands ({card_id}) of player {who}"),
        }
    }
}
