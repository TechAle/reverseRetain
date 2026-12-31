// Ported from packages/core/src/base/state.ts + version behavior (piovium/genius-invokation).
#![allow(dead_code)]
use super::attachment::AttachmentDefinition;
use super::character::CharacterDefinition;
use super::entity::{EntityDefinition, VariableConfig};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhaseType { InitActives, InitHands, Roll, Action, End, GameEnd }
impl PhaseType {
    pub fn as_str(&self) -> &'static str { match self { PhaseType::InitActives => "initActives", PhaseType::InitHands => "initHands", PhaseType::Roll => "roll", PhaseType::Action => "action", PhaseType::End => "end", PhaseType::GameEnd => "gameEnd" } }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlungingStatus { None, Eligible, Consumed }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryStatus { Settled, Pending, PendingFromDrawn }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsufficientDiceBehavior { Throw, SkipConsume, SkipAction }

#[derive(Clone, Debug)]
pub struct GameConfig {
    pub initial_dice_count: usize, pub initial_hands_count: usize, pub max_dice_count: usize,
    pub max_hands_count: usize, pub max_pile_count: usize, pub max_rounds_count: u32,
    pub max_supports_count: usize, pub max_summons_count: usize,
    pub adventure_spot_candidates_count: usize, pub public_dice: bool, pub host_who: u8,
    pub random_element_includes_omni: bool, pub unexpected_insufficient_dice: InsufficientDiceBehavior,
}
impl Default for GameConfig {
    fn default() -> Self {
        Self { initial_dice_count: 8, initial_hands_count: 5, max_dice_count: 16, public_dice: false,
            max_hands_count: 10, max_pile_count: 200, max_rounds_count: 15, max_supports_count: 4, max_summons_count: 4,
            adventure_spot_candidates_count: 5, host_who: 0, random_element_includes_omni: false,
            unexpected_insufficient_dice: InsufficientDiceBehavior::SkipConsume }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct VersionBehavior { pub default_recreate_behavior_take_max: bool, pub food_omit_injured_only: bool, pub discard_max_cost_hands_abort_preview: bool, pub dice_cost_apply_attachments: bool }
impl VersionBehavior {
    pub fn for_version(compare_lt: impl Fn(&str, &str) -> bool, version: &str) -> Self {
        Self { default_recreate_behavior_take_max: !compare_lt(version, "v3.5.0"), food_omit_injured_only: !compare_lt(version, "v6.1.0"), discard_max_cost_hands_abort_preview: !compare_lt(version, "v6.1.0"), dice_cost_apply_attachments: !compare_lt(version, "v6.4.0") }
    }
}
#[derive(Clone, Debug)]
pub enum VariableValue { Int(i32), Undefined }
pub type Variables = HashMap<String, VariableValue>;

#[derive(Clone, Debug)]
pub struct AttachmentState { pub id: i64, pub definition: AttachmentDefinition, pub variables: Variables }
#[derive(Clone, Debug)]
pub struct EntityState { pub id: i64, pub definition: EntityDefinition, pub entry_status: EntryStatus, pub variables: Variables, pub attachments: Vec<AttachmentState> }
#[derive(Clone, Debug)]
pub struct CharacterState { pub id: i64, pub definition: CharacterDefinition, pub entry_status: EntryStatus, pub entities: Vec<EntityState>, pub variables: Variables }

#[derive(Clone, Debug)]
pub enum AnyState { Character(CharacterState), Entity(EntityState), Attachment(AttachmentState) }
impl AnyState {
    pub fn stringify(&self) -> String {
        match self {
            AnyState::Character(c) => format!("[character:{}]({})", c.definition.id, c.id),
            AnyState::Entity(e) => format!("[{}:{}]({})", e.definition.entity_type, e.definition.id, e.id),
            AnyState::Attachment(a) => format!("[attachment:{}]({})", a.definition.id, a.id),
        }
    }
    pub fn id(&self) -> i64 { match self { AnyState::Character(c) => c.id, AnyState::Entity(e) => e.id, AnyState::Attachment(a) => a.id } }
}

#[derive(Clone, Debug)]
pub struct PlayerState {
    pub who: u8,
    pub pile: Vec<EntityState>,
    pub active_character_id: i64,
    pub hands: Vec<EntityState>,
    pub characters: Vec<CharacterState>,
    pub combat_statuses: Vec<EntityState>,
    pub supports: Vec<EntityState>,
    pub summons: Vec<EntityState>,
    pub dice: Vec<i32>,
    pub declared_end: bool,
    pub has_defeated: bool,
    pub can_charged: bool,
    pub plunging_status: PlungingStatus,
    pub legend_used: bool,
    pub skip_next_turn: bool,
    pub defeated_switching: bool,
    pub round_skill_log: HashMap<u32, Vec<u32>>,
    pub removed_entities: Vec<AnyState>,
}
impl PlayerState {
    pub fn new(who: u8, characters: Vec<CharacterState>, pile: Vec<EntityState>) -> Self {
        Self { who, pile, active_character_id: characters.first().map(|c| c.id).unwrap_or(0), hands: vec![], characters,
            combat_statuses: vec![], supports: vec![], summons: vec![], dice: vec![], declared_end: false, has_defeated: false,
            can_charged: false, plunging_status: PlungingStatus::None, legend_used: false, skip_next_turn: false, defeated_switching: false,
            round_skill_log: HashMap::new(), removed_entities: vec![] }
    }
}

#[derive(Clone, Debug)]
pub struct GameState {
    pub config: GameConfig,
    pub version_behavior: VersionBehavior,
    pub phase: PhaseType,
    pub prev_phase: Option<PhaseType>,
    pub round_number: u32,
    pub current_turn: u8,
    pub winner: Option<u8>,
    pub players: [PlayerState; 2],
}

pub fn apply_variable_change(current: i32, config: &VariableConfig, value: i32, take_max_default: bool, append_default: bool) -> i32 {
    use super::entity::VariableRecreateBehavior::*;
    let v = value.clamp(config.lower_bound, config.upper_bound);
    match &config.recreate_behavior {
        Default => match if take_max_default { TakeMax } else { Overwrite } { TakeMax => current.max(v), _ => v },
        Overwrite => v,
        Keep => current,
        TakeMax => current.max(v),
        Append { append_limit, append_value } => {
            let mut next = current;
            for _ in 0..*append_limit { next += append_value; }
            if append_default { next = next.max(v); } else { next += v; }
            next
        }
    }
}
