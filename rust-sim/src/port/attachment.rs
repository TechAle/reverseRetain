// Ported from packages/core/src/base/attachment.ts (piovium/genius-invokation).
#![allow(dead_code)]
use super::entity::VariableConfigs;
use super::enums::DiceType;

pub const ATTACHMENT_TAGS: [&str; 1] = ["conductive"];

#[derive(Clone, Debug)]
pub enum AttachmentModification {
    IncreaseCardCost { value: i32 },
    DecreaseCardCost { value: i32 },
    ChangeCardCostType { to_type: DiceType },
    ChangeCardTuningTarget { tuning_target: DiceType },
    DisableCardTuning,
    MakeEffectless,
}

#[derive(Clone, Debug, Default)]
pub struct AttachmentDefinition {
    pub id: u32,
    pub name: String,
    pub tags: Vec<String>,
    pub visible_var_name: Option<String>,
    pub var_configs: VariableConfigs,
    pub skill_ids: Vec<u32>,
}
