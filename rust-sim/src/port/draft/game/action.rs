//! Game action info draft used by `game.ts` / `preview.ts`.
//!
//! `engine/contracts.rs` models `ActionInfo` with per-variant structs whose
//! fields differ from `base/skill.ts` (notably `SwitchActive`/`DeclareEnd`/
//! `ElementalTuning` lack `cost`/`validity`/`fast` details). This module ports
//! the uniform `WithActionDetail<ActionInfoBase>` shape from TS and provides
//! conversion to/from the engine draft.
#![allow(dead_code)]

use std::sync::Arc;

use super::super::engine::contracts as engine;
use super::super::skill::ActionValidity;
use crate::port::enums::DiceType;
use crate::port::state::{AnyState, CharacterState, EntityState};

pub type SkillInfoRef = Arc<engine::SkillInfo>;
pub type DiceRequirement = engine::DiceRequirement;

/// `ActionInfoBase = UseSkillInfo | PlayCardInfo | SwitchActiveInfo | ElementalTuningInfo | DeclareEndInfo`.
#[derive(Clone)]
pub enum ActionInfoBase {
    UseSkill {
        who: u8,
        skill: SkillInfoRef,
        targets: Vec<AnyState>,
    },
    PlayCard {
        who: u8,
        skill: SkillInfoRef,
        targets: Vec<AnyState>,
        will_be_effectless: bool,
    },
    SwitchActive {
        who: u8,
        from: Option<CharacterState>,
        to: CharacterState,
        from_reaction: bool,
    },
    ElementalTuning {
        who: u8,
        card: EntityState,
        result: DiceType,
        allow_tuning_any_dice: bool,
    },
    DeclareEnd {
        who: u8,
    },
}

impl ActionInfoBase {
    pub fn who(&self) -> u8 {
        match self {
            ActionInfoBase::UseSkill { who, .. }
            | ActionInfoBase::PlayCard { who, .. }
            | ActionInfoBase::SwitchActive { who, .. }
            | ActionInfoBase::ElementalTuning { who, .. }
            | ActionInfoBase::DeclareEnd { who } => *who,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            ActionInfoBase::UseSkill { .. } => "useSkill",
            ActionInfoBase::PlayCard { .. } => "playCard",
            ActionInfoBase::SwitchActive { .. } => "switchActive",
            ActionInfoBase::ElementalTuning { .. } => "elementalTuning",
            ActionInfoBase::DeclareEnd { .. } => "declareEnd",
        }
    }

    pub fn skill(&self) -> Option<&SkillInfoRef> {
        match self {
            ActionInfoBase::UseSkill { skill, .. } | ActionInfoBase::PlayCard { skill, .. } => {
                Some(skill)
            }
            _ => None,
        }
    }
}

/// `ActionInfo = WithActionDetail<ActionInfoBase>`.
#[derive(Clone)]
pub struct ActionInfo {
    pub base: ActionInfoBase,
    pub original_cost: DiceRequirement,
    pub cost: DiceRequirement,
    pub original_fast: bool,
    pub fast: bool,
    pub validity: ActionValidity,
    pub auto_selected_dice: Vec<DiceType>,
    pub main_damage_target_id: Option<i64>,
    pub preview: Vec<serde_json::Value>,
    pub log: Option<String>,
}

impl ActionInfo {
    pub fn who(&self) -> u8 {
        self.base.who()
    }
    pub fn type_name(&self) -> &'static str {
        self.base.type_name()
    }

    /// Convert to the engine contracts action used in event arguments.
    pub fn to_engine_action(&self) -> engine::ActionInfo {
        let who = self.base.who();
        match &self.base {
            ActionInfoBase::UseSkill {
                skill, targets, ..
            } => engine::ActionInfo::UseSkill(engine::UseSkillInfo {
                who,
                skill: skill.clone(),
                targets: targets.clone(),
                main_damage_target_id: self.main_damage_target_id,
                original_cost: self.original_cost.clone(),
                cost: self.cost.clone(),
                original_fast: self.original_fast,
                fast: self.fast,
                validity: if self.validity == ActionValidity::Valid {
                    engine::ActionValidity::Valid
                } else {
                    engine::ActionValidity::Invalid
                },
                auto_selected_dice: self.auto_selected_dice.clone(),
                log: self.log.clone(),
                preview: self.preview.clone(),
            }),
            ActionInfoBase::PlayCard {
                skill,
                targets,
                will_be_effectless,
                ..
            } => engine::ActionInfo::PlayCard(engine::PlayCardInfo {
                who,
                skill: skill.clone(),
                targets: targets.clone(),
                will_be_effectless: *will_be_effectless,
                original_cost: self.original_cost.clone(),
                cost: self.cost.clone(),
                original_fast: self.original_fast,
                fast: self.fast,
                validity: if self.validity == ActionValidity::Valid {
                    engine::ActionValidity::Valid
                } else {
                    engine::ActionValidity::Invalid
                },
                auto_selected_dice: self.auto_selected_dice.clone(),
                log: self.log.clone(),
                preview: self.preview.clone(),
            }),
            ActionInfoBase::SwitchActive {
                from,
                to,
                from_reaction,
                ..
            } => engine::ActionInfo::SwitchActive(engine::SwitchActiveInfo {
                who,
                from: from.clone(),
                via: self.base.skill().cloned(),
                to: to.clone(),
                from_reaction: *from_reaction,
                fast: Some(self.fast),
            }),
            ActionInfoBase::ElementalTuning {
                card,
                result,
                allow_tuning_any_dice,
                ..
            } => engine::ActionInfo::ElementalTuning(engine::ElementalTuningInfo {
                who,
                card: card.clone(),
                result: *result,
                allow_tuning_any_dice: *allow_tuning_any_dice,
            }),
            ActionInfoBase::DeclareEnd { .. } => {
                engine::ActionInfo::DeclareEnd(engine::DeclareEndInfo { who })
            }
        }
    }

    /// Copy back mutable fields modified by `modifyAction` handlers.
    pub fn apply_engine_action(&mut self, action: &engine::ActionInfo) {
        match action {
            engine::ActionInfo::UseSkill(a) => {
                self.cost = a.cost.clone();
                self.fast = a.fast;
                self.validity = if a.validity == engine::ActionValidity::Valid {
                    ActionValidity::Valid
                } else {
                    ActionValidity::ConditionNotMet
                };
                self.auto_selected_dice = a.auto_selected_dice.clone();
                self.main_damage_target_id = a.main_damage_target_id;
                self.log = a.log.clone();
                self.preview = a.preview.clone();
            }
            engine::ActionInfo::PlayCard(a) => {
                self.cost = a.cost.clone();
                self.fast = a.fast;
                self.validity = if a.validity == engine::ActionValidity::Valid {
                    ActionValidity::Valid
                } else {
                    ActionValidity::ConditionNotMet
                };
                self.auto_selected_dice = a.auto_selected_dice.clone();
                self.log = a.log.clone();
                self.preview = a.preview.clone();
            }
            _ => {}
        }
    }
}

/// Port of `ActionInfo` display helper used in error messages.
pub fn action_cost_to_map(cost: &DiceRequirement) -> serde_json::Map<String, serde_json::Value> {
    let mut map = serde_json::Map::new();
    for (ty, count) in cost {
        map.insert(format!("{ty:?}"), serde_json::json!(count));
    }
    map
}
