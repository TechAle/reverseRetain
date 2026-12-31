//! Draft port of `packages/core/src/base/mutation.ts` (piovium/genius-invokation).
//!
//! The mutation data schema and `stringifyMutation` are ported closely. `applyMutation`
//! implements what the currently ported `state.rs` shape supports; cases that depend on
//! fields not present in the ported `GameState`/`PlayerState` are marked with explicit TODOs
//! and leave the state unchanged rather than inventing semantics.
#![allow(dead_code)]

use serde::{Deserialize, Serialize};

use crate::port::character::CharacterDefinition;
use crate::port::entity::{
    EntityArea, EntityDefinition, USAGE_PER_ROUND_VARIABLE_NAMES, VariableConfigs,
};
use crate::port::enums::DiceType;
use crate::port::state::{
    AnyState, AttachmentState, CharacterState, EntityState, EntryStatus, GameState, PhaseType,
    PlungingStatus, VariableValue, Variables,
};

use super::skill::{
    entity_area_who, get_entity_area, get_entity_by_id, stringify_any_state,
    stringify_attachment_state, stringify_character_state, stringify_entity_state, DamageEventArg,
    ReactionEventArg, VariableDirection,
};

/// TS: `type IdWritable<T extends { readonly id: number }> = Omit<T, "id" | StateSymbol> & { id: number }`.
/// The Rust state types have no `StateSymbol`; IDs are already owned mutable fields.
pub type IdWritable<T> = T;

pub const DEFAULT_VARIABLE_UPPER_BOUND: i32 = 2_147_483_647; // 2 ** 31 - 1
pub const DEFAULT_VARIABLE_LOWER_BOUND: i32 = -2_147_483_648; // -(2 ** 31)

/// Discriminator values of `Mutation` interfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MutationType {
    StepRandom,
    StepId,
    ChangePhase,
    StepRound,
    SwitchTurn,
    SetWinner,
    SwitchActive,
    SwapCharacterPosition,
    CreateCharacter,
    CreateEntity,
    CreateAttachment,
    MoveEntity,
    MarkEntryStatus,
    RemoveEntity,
    ModifyEntityVar,
    TransformDefinition,
    ResetVariables,
    ResetDice,
    SetPlungingStatus,
    SetPlayerFlag,
    MutateExtensionState,
    PushRoundSkillLog,
    RemoveRoundSkillLog,
    ClearRoundLogs,
    ClearRemovedEntities,
    PushPhaseDamageLog,
    PushPhaseReactionLog,
    ClearPhaseLogs,
}

impl MutationType {
    pub fn as_str(&self) -> &'static str {
        match self {
            MutationType::StepRandom => "stepRandom",
            MutationType::StepId => "stepId",
            MutationType::ChangePhase => "changePhase",
            MutationType::StepRound => "stepRound",
            MutationType::SwitchTurn => "switchTurn",
            MutationType::SetWinner => "setWinner",
            MutationType::SwitchActive => "switchActive",
            MutationType::SwapCharacterPosition => "swapCharacterPosition",
            MutationType::CreateCharacter => "createCharacter",
            MutationType::CreateEntity => "createEntity",
            MutationType::CreateAttachment => "createAttachment",
            MutationType::MoveEntity => "moveEntity",
            MutationType::MarkEntryStatus => "markEntryStatus",
            MutationType::RemoveEntity => "removeEntity",
            MutationType::ModifyEntityVar => "modifyEntityVar",
            MutationType::TransformDefinition => "transformDefinition",
            MutationType::ResetVariables => "resetVariables",
            MutationType::ResetDice => "resetDice",
            MutationType::SetPlungingStatus => "setPlungingStatus",
            MutationType::SetPlayerFlag => "setPlayerFlag",
            MutationType::MutateExtensionState => "mutateExtensionState",
            MutationType::PushRoundSkillLog => "pushRoundSkillLog",
            MutationType::RemoveRoundSkillLog => "removeRoundSkillLog",
            MutationType::ClearRoundLogs => "clearRoundLogs",
            MutationType::ClearRemovedEntities => "clearRemovedEntities",
            MutationType::PushPhaseDamageLog => "pushPhaseDamageLog",
            MutationType::PushPhaseReactionLog => "pushPhaseReactionLog",
            MutationType::ClearPhaseLogs => "clearPhaseLogs",
        }
    }
}

// ---------------------------------------------------------------------------
// Mutation interfaces
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StepRandomM {
    pub r#type: MutationType,
    /// output
    pub value: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StepIdM {
    pub r#type: MutationType,
    /// output
    pub value: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChangePhaseM {
    pub r#type: MutationType,
    /// output
    pub has_change: bool,
    pub new_phase: PhaseType,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StepRoundM {
    pub r#type: MutationType,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SwitchTurnM {
    pub r#type: MutationType,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SetWinnerM {
    pub r#type: MutationType,
    pub winner: u8,
}

#[derive(Clone, Debug)]
pub struct SwitchActiveM {
    pub r#type: MutationType,
    pub who: u8,
    pub value: CharacterState,
}

#[derive(Clone, Debug)]
pub struct SwapCharacterPositionM {
    pub r#type: MutationType,
    pub who: u8,
    /// TS: `readonly [CharacterState, CharacterState]`.
    pub characters: [CharacterState; 2],
}

#[derive(Clone, Debug)]
pub struct CreateCharacterM {
    pub r#type: MutationType,
    pub who: u8,
    pub value: IdWritable<CharacterState>,
}

#[derive(Clone, Debug)]
pub struct CreateEntityM {
    pub r#type: MutationType,
    pub target: EntityArea,
    pub target_index: Option<i64>,
    pub value: IdWritable<EntityState>,
}

#[derive(Clone, Debug)]
pub struct CreateAttachmentM {
    pub r#type: MutationType,
    /// TS: `EntityArea & { cardId: number }`.
    pub target: EntityArea,
    pub value: IdWritable<AttachmentState>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MoveEntityReason {
    Switch,
    Draw,
    Undraw,
    Steal,
    Swap,
    Equip,
    CreateSupport,
    Unequip,
    Unsupport,
    Unspecified,
}

impl MoveEntityReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            MoveEntityReason::Switch => "switch",
            MoveEntityReason::Draw => "draw",
            MoveEntityReason::Undraw => "undraw",
            MoveEntityReason::Steal => "steal",
            MoveEntityReason::Swap => "swap",
            MoveEntityReason::Equip => "equip",
            MoveEntityReason::CreateSupport => "createSupport",
            MoveEntityReason::Unequip => "unequip",
            MoveEntityReason::Unsupport => "unsupport",
            MoveEntityReason::Unspecified => "unspecified",
        }
    }
}

#[derive(Clone, Debug)]
pub struct MoveEntityM {
    pub r#type: MutationType,
    pub value: EntityState,
    /// A display hint, not for applying mutation
    pub from: EntityArea,
    pub target: EntityArea,
    pub target_index: Option<i64>,
    pub reason: MoveEntityReason,
}

/// TS: `CharacterState | EntityState`.
#[derive(Clone, Debug)]
pub enum MarkEntryStatusValue {
    Character(CharacterState),
    Entity(EntityState),
}

impl MarkEntryStatusValue {
    pub fn id(&self) -> i64 {
        match self {
            MarkEntryStatusValue::Character(c) => c.id,
            MarkEntryStatusValue::Entity(e) => e.id,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MarkEntryStatusM {
    pub r#type: MutationType,
    pub value: MarkEntryStatusValue,
    pub status: EntryStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RemoveEntityReason {
    /// 舍弃
    Discarded,
    TargetOfSupportPlayed,
    EventCardPlayed,
    EventCardDrawn,
    ElementalTuning,
    Overflow,
    EventCardPlayNoEffect,
    EquipOverridden,
    EquipmentReplaced,
    ParentMoved,
    CostAttachmentNeutralized,
    SelectedCardNotPlayed,
    Unspecified,
}

impl RemoveEntityReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            RemoveEntityReason::Discarded => "discarded",
            RemoveEntityReason::TargetOfSupportPlayed => "targetOfSupportPlayed",
            RemoveEntityReason::EventCardPlayed => "eventCardPlayed",
            RemoveEntityReason::EventCardDrawn => "eventCardDrawn",
            RemoveEntityReason::ElementalTuning => "elementalTuning",
            RemoveEntityReason::Overflow => "overflow",
            RemoveEntityReason::EventCardPlayNoEffect => "eventCardPlayNoEffect",
            RemoveEntityReason::EquipOverridden => "equipOverridden",
            RemoveEntityReason::EquipmentReplaced => "equipmentReplaced",
            RemoveEntityReason::ParentMoved => "parentMoved",
            RemoveEntityReason::CostAttachmentNeutralized => "costAttachmentNeutralized",
            RemoveEntityReason::SelectedCardNotPlayed => "selectedCardNotPlayed",
            RemoveEntityReason::Unspecified => "unspecified",
        }
    }
}

#[derive(Clone, Debug)]
pub struct RemoveEntityM {
    pub r#type: MutationType,
    /// A display hint, not for applying mutation
    pub from: EntityArea,
    pub old_state: AnyState,
    pub reason: RemoveEntityReason,
}

#[derive(Clone, Debug)]
pub struct ModifyEntityVarM {
    pub r#type: MutationType,
    pub state: AnyState,
    pub var_name: String,
    /// output
    pub old_value: i32,
    pub value: i32,
    pub direction: Option<VariableDirection>,
}

/// TS: `CharacterDefinition | EntityDefinition`.
#[derive(Clone, Debug)]
pub enum TransformDefinitionTarget {
    Character(CharacterDefinition),
    Entity(EntityDefinition),
}

#[derive(Clone, Debug)]
pub struct TransformDefinitionM {
    pub r#type: MutationType,
    pub state: AnyState,
    pub new_definition: TransformDefinitionTarget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResetVariablesScope {
    All,
    UsagePerRound,
}

impl ResetVariablesScope {
    pub fn as_str(&self) -> &'static str {
        match self {
            ResetVariablesScope::All => "all",
            ResetVariablesScope::UsagePerRound => "usagePerRound",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ResetVariablesM {
    pub r#type: MutationType,
    pub state: AnyState,
    pub scope: ResetVariablesScope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResetDiceReason {
    Roll,
    Consume,
    ElementalTuning,
    Generate,
    Convert,
    Absorb,
    Unspecified,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResetDiceM {
    pub r#type: MutationType,
    pub who: u8,
    pub value: Vec<DiceType>,
    pub reason: ResetDiceReason,
    pub conversion_target_hint: Option<DiceType>,
}

/// `PlayerFlag = { [P in keyof PlayerState]: PlayerState[P] extends boolean ? P : never }[keyof PlayerState]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlayerFlag {
    DeclaredEnd,
    HasDefeated,
    CanCharged,
    LegendUsed,
    SkipNextTurn,
    DefeatedSwitching,
}

impl PlayerFlag {
    pub fn as_str(&self) -> &'static str {
        match self {
            PlayerFlag::DeclaredEnd => "declaredEnd",
            PlayerFlag::HasDefeated => "hasDefeated",
            PlayerFlag::CanCharged => "canCharged",
            PlayerFlag::LegendUsed => "legendUsed",
            PlayerFlag::SkipNextTurn => "skipNextTurn",
            PlayerFlag::DefeatedSwitching => "defeatedSwitching",
        }
    }
}

#[derive(Clone, Debug)]
pub struct SetPlungingStatusM {
    pub r#type: MutationType,
    pub who: u8,
    pub value: PlungingStatus,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SetPlayerFlagM {
    pub r#type: MutationType,
    pub who: u8,
    pub flag_name: PlayerFlag,
    pub value: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MutateExtensionStateM {
    pub r#type: MutationType,
    pub extension_id: u32,
    /// TS: `unknown`.
    pub new_state: serde_json::Value,
}

#[derive(Clone, Debug)]
pub struct PushRoundSkillLogM {
    pub r#type: MutationType,
    pub caller: CharacterState,
    pub skill_id: u32,
}

#[derive(Clone, Debug)]
pub struct RemoveRoundSkillLogM {
    pub r#type: MutationType,
    pub caller: CharacterState,
}

#[derive(Clone, Debug)]
pub struct ClearRoundLogsM {
    pub r#type: MutationType,
}

#[derive(Clone, Debug)]
pub struct ClearRemovedEntitiesM {
    pub r#type: MutationType,
}

#[derive(Clone)]
pub struct PushPhaseDamageLogM {
    pub r#type: MutationType,
    pub damage_event: DamageEventArg,
}

#[derive(Clone)]
pub struct PushPhaseReactionLogM {
    pub r#type: MutationType,
    pub reaction_event: ReactionEventArg,
}

#[derive(Clone, Debug)]
pub struct ClearPhaseLogsM {
    pub r#type: MutationType,
}

/// `Mutation` union from `base/mutation.ts`.
#[derive(Clone)]
pub enum Mutation {
    StepRandom(StepRandomM),
    StepId(StepIdM),
    ChangePhase(ChangePhaseM),
    StepRound(StepRoundM),
    SwitchTurn(SwitchTurnM),
    SetWinner(SetWinnerM),
    SwitchActive(SwitchActiveM),
    SwapCharacterPosition(SwapCharacterPositionM),
    CreateCharacter(CreateCharacterM),
    CreateEntity(CreateEntityM),
    CreateAttachment(CreateAttachmentM),
    MoveEntity(MoveEntityM),
    MarkEntryStatus(MarkEntryStatusM),
    RemoveEntity(RemoveEntityM),
    ModifyEntityVar(ModifyEntityVarM),
    TransformDefinition(TransformDefinitionM),
    ResetVariables(ResetVariablesM),
    ResetDice(ResetDiceM),
    SetPlungingStatus(SetPlungingStatusM),
    SetPlayerFlag(SetPlayerFlagM),
    MutateExtensionState(MutateExtensionStateM),
    PushRoundSkillLog(PushRoundSkillLogM),
    RemoveRoundSkillLog(RemoveRoundSkillLogM),
    ClearRoundLogs(ClearRoundLogsM),
    ClearRemovedEntities(ClearRemovedEntitiesM),
    PushPhaseDamageLog(PushPhaseDamageLogM),
    PushPhaseReactionLog(PushPhaseReactionLogM),
    ClearPhaseLogs(ClearPhaseLogsM),
}

impl Mutation {
    pub fn mutation_type(&self) -> MutationType {
        match self {
            Mutation::StepRandom(_) => MutationType::StepRandom,
            Mutation::StepId(_) => MutationType::StepId,
            Mutation::ChangePhase(_) => MutationType::ChangePhase,
            Mutation::StepRound(_) => MutationType::StepRound,
            Mutation::SwitchTurn(_) => MutationType::SwitchTurn,
            Mutation::SetWinner(_) => MutationType::SetWinner,
            Mutation::SwitchActive(_) => MutationType::SwitchActive,
            Mutation::SwapCharacterPosition(_) => MutationType::SwapCharacterPosition,
            Mutation::CreateCharacter(_) => MutationType::CreateCharacter,
            Mutation::CreateEntity(_) => MutationType::CreateEntity,
            Mutation::CreateAttachment(_) => MutationType::CreateAttachment,
            Mutation::MoveEntity(_) => MutationType::MoveEntity,
            Mutation::MarkEntryStatus(_) => MutationType::MarkEntryStatus,
            Mutation::RemoveEntity(_) => MutationType::RemoveEntity,
            Mutation::ModifyEntityVar(_) => MutationType::ModifyEntityVar,
            Mutation::TransformDefinition(_) => MutationType::TransformDefinition,
            Mutation::ResetVariables(_) => MutationType::ResetVariables,
            Mutation::ResetDice(_) => MutationType::ResetDice,
            Mutation::SetPlungingStatus(_) => MutationType::SetPlungingStatus,
            Mutation::SetPlayerFlag(_) => MutationType::SetPlayerFlag,
            Mutation::MutateExtensionState(_) => MutationType::MutateExtensionState,
            Mutation::PushRoundSkillLog(_) => MutationType::PushRoundSkillLog,
            Mutation::RemoveRoundSkillLog(_) => MutationType::RemoveRoundSkillLog,
            Mutation::ClearRoundLogs(_) => MutationType::ClearRoundLogs,
            Mutation::ClearRemovedEntities(_) => MutationType::ClearRemovedEntities,
            Mutation::PushPhaseDamageLog(_) => MutationType::PushPhaseDamageLog,
            Mutation::PushPhaseReactionLog(_) => MutationType::PushPhaseReactionLog,
            Mutation::ClearPhaseLogs(_) => MutationType::ClearPhaseLogs,
        }
    }
}

// ---------------------------------------------------------------------------
// State mutation helpers (draft-level replacements for utils.ts / immer)
// ---------------------------------------------------------------------------

fn insert_entity(
    area: &mut Vec<EntityState>,
    target_index: Option<i64>,
    value: EntityState,
) {
    match target_index {
        Some(idx) if idx >= 0 && idx as usize <= area.len() => area.insert(idx as usize, value),
        _ => area.push(value),
    }
}

fn insert_removed_entity(
    area: &mut Vec<AnyState>,
    target_index: Option<i64>,
    value: AnyState,
) {
    match target_index {
        Some(idx) if idx >= 0 && idx as usize <= area.len() => area.insert(idx as usize, value),
        _ => area.push(value),
    }
}

/// Draft replacement for `removeEntity(draft, id)` from `utils.ts`.
fn remove_entity_from_state(state: &mut GameState, id: i64) -> Option<AnyState> {
    for player in &mut state.players {
        for (i, ch) in player.characters.iter_mut().enumerate() {
            if ch.id == id {
                let removed = player.characters.remove(i);
                return Some(AnyState::Character(removed));
            }
            if let Some(eidx) = ch.entities.iter().position(|e| e.id == id) {
                let removed = ch.entities.remove(eidx);
                return Some(AnyState::Entity(removed));
            }
            for e in &mut ch.entities {
                if let Some(aidx) = e.attachments.iter().position(|a| a.id == id) {
                    let removed = e.attachments.remove(aidx);
                    return Some(AnyState::Attachment(removed));
                }
            }
        }
        for e in &mut player.combat_statuses {
            if e.id == id {
                let removed = player.combat_statuses.remove(
                    player
                        .combat_statuses
                        .iter()
                        .position(|x| x.id == id)
                        .unwrap(),
                );
                return Some(AnyState::Entity(removed));
            }
            if let Some(aidx) = e.attachments.iter().position(|a| a.id == id) {
                let removed = e.attachments.remove(aidx);
                return Some(AnyState::Attachment(removed));
            }
        }
        for e in &mut player.summons {
            if e.id == id {
                let idx = player.summons.iter().position(|x| x.id == id).unwrap();
                let removed = player.summons.remove(idx);
                return Some(AnyState::Entity(removed));
            }
            if let Some(aidx) = e.attachments.iter().position(|a| a.id == id) {
                let removed = e.attachments.remove(aidx);
                return Some(AnyState::Attachment(removed));
            }
        }
        for e in &mut player.supports {
            if e.id == id {
                let idx = player.supports.iter().position(|x| x.id == id).unwrap();
                let removed = player.supports.remove(idx);
                return Some(AnyState::Entity(removed));
            }
            if let Some(aidx) = e.attachments.iter().position(|a| a.id == id) {
                let removed = e.attachments.remove(aidx);
                return Some(AnyState::Attachment(removed));
            }
        }
        for e in &mut player.hands {
            if e.id == id {
                let idx = player.hands.iter().position(|x| x.id == id).unwrap();
                let removed = player.hands.remove(idx);
                return Some(AnyState::Entity(removed));
            }
            if let Some(aidx) = e.attachments.iter().position(|a| a.id == id) {
                let removed = e.attachments.remove(aidx);
                return Some(AnyState::Attachment(removed));
            }
        }
        for e in &mut player.pile {
            if e.id == id {
                let idx = player.pile.iter().position(|x| x.id == id).unwrap();
                let removed = player.pile.remove(idx);
                return Some(AnyState::Entity(removed));
            }
            if let Some(aidx) = e.attachments.iter().position(|a| a.id == id) {
                let removed = e.attachments.remove(aidx);
                return Some(AnyState::Attachment(removed));
            }
        }
    }
    None
}

fn find_entity_list_vars(list: &mut [EntityState], id: i64) -> Option<&mut Variables> {
    for e in list.iter_mut() {
        if e.id == id {
            return Some(&mut e.variables);
        }
        for a in e.attachments.iter_mut() {
            if a.id == id {
                return Some(&mut a.variables);
            }
        }
    }
    None
}

fn find_variables_mut(state: &mut GameState, id: i64) -> Option<&mut Variables> {
    for player in &mut state.players {
        for ch in player.characters.iter_mut() {
            if ch.id == id {
                return Some(&mut ch.variables);
            }
            if let Some(vars) = find_entity_list_vars(&mut ch.entities, id) {
                return Some(vars);
            }
        }
        if let Some(vars) = find_entity_list_vars(&mut player.combat_statuses, id) {
            return Some(vars);
        }
        if let Some(vars) = find_entity_list_vars(&mut player.summons, id) {
            return Some(vars);
        }
        if let Some(vars) = find_entity_list_vars(&mut player.supports, id) {
            return Some(vars);
        }
        if let Some(vars) = find_entity_list_vars(&mut player.hands, id) {
            return Some(vars);
        }
        if let Some(vars) = find_entity_list_vars(&mut player.pile, id) {
            return Some(vars);
        }
    }
    None
}

fn set_entry_status_in_state(state: &mut GameState, id: i64, status: EntryStatus) -> bool {
    for player in &mut state.players {
        for ch in player.characters.iter_mut() {
            if ch.id == id {
                ch.entry_status = status;
                return true;
            }
            if let Some(e) = ch.entities.iter_mut().find(|e| e.id == id) {
                e.entry_status = status;
                return true;
            }
        }
        for list in [
            &mut player.combat_statuses,
            &mut player.summons,
            &mut player.supports,
            &mut player.hands,
            &mut player.pile,
        ] {
            if let Some(e) = list.iter_mut().find(|e| e.id == id) {
                e.entry_status = status;
                return true;
            }
        }
    }
    false
}

fn transform_character_definition(
    state: &mut GameState,
    id: i64,
    new_definition: CharacterDefinition,
) -> bool {
    for player in &mut state.players {
        for ch in player.characters.iter_mut() {
            if ch.id == id {
                ch.definition = new_definition;
                ch.entry_status = EntryStatus::Pending;
                return true;
            }
        }
    }
    false
}

fn transform_entity_definition(
    state: &mut GameState,
    id: i64,
    new_definition: EntityDefinition,
) -> bool {
    for player in &mut state.players {
        for ch in player.characters.iter_mut() {
            for e in ch.entities.iter_mut() {
                if e.id == id {
                    e.definition = new_definition;
                    e.entry_status = EntryStatus::Pending;
                    return true;
                }
            }
        }
        for list in [
            &mut player.combat_statuses,
            &mut player.summons,
            &mut player.supports,
            &mut player.hands,
            &mut player.pile,
        ] {
            for e in list.iter_mut() {
                if e.id == id {
                    e.definition = new_definition;
                    e.entry_status = EntryStatus::Pending;
                    return true;
                }
            }
        }
    }
    false
}

fn var_configs_of(state: &AnyState) -> &VariableConfigs {
    match state {
        AnyState::Character(c) => &c.definition.var_configs,
        AnyState::Entity(e) => &e.definition.var_configs,
        AnyState::Attachment(a) => &a.definition.var_configs,
    }
}

fn get_var_i32(vars: &Variables, name: &str) -> i32 {
    match vars.get(name) {
        Some(VariableValue::Int(v)) => *v,
        _ => 0,
    }
}

fn set_player_flag_in_state(state: &mut GameState, who: u8, flag: PlayerFlag, value: bool) {
    let player = &mut state.players[who as usize];
    match flag {
        PlayerFlag::DeclaredEnd => player.declared_end = value,
        PlayerFlag::HasDefeated => player.has_defeated = value,
        PlayerFlag::CanCharged => player.can_charged = value,
        PlayerFlag::LegendUsed => player.legend_used = value,
        PlayerFlag::SkipNextTurn => player.skip_next_turn = value,
        PlayerFlag::DefeatedSwitching => player.defeated_switching = value,
    }
}

/// `doMutation` from `base/mutation.ts` (draft over the ported state shape).
fn do_mutation(state: &GameState, m: &mut Mutation) -> GameState {
    let mut draft = state.clone();
    match m {
        Mutation::StepRandom(mm) => {
            // TS: nextRandom(state.iterators.random); draft.iterators.random = next;
            // TODO: ported GameState has no `iterators` field yet.
            let _ = mm;
            draft
        }
        Mutation::StepId(mm) => {
            // TS: m.value = state.iterators.id; draft.iterators.id--;
            // TODO: ported GameState has no `iterators` field yet.
            let _ = mm;
            draft
        }
        Mutation::ChangePhase(mm) => {
            mm.has_change = draft.phase != mm.new_phase;
            draft.prev_phase = Some(draft.phase);
            draft.phase = mm.new_phase;
            draft
        }
        Mutation::StepRound(_) => {
            draft.round_number += 1;
            draft
        }
        Mutation::SwitchTurn(_) => {
            draft.current_turn = 1 - draft.current_turn; // `flip` from @gi-tcg/utils
            draft
        }
        Mutation::SetWinner(mm) => {
            draft.winner = Some(mm.winner);
            draft
        }
        Mutation::SwitchActive(mm) => {
            draft.players[mm.who as usize].active_character_id = mm.value.id;
            draft
        }
        Mutation::SwapCharacterPosition(mm) => {
            let player = &mut draft.players[mm.who as usize];
            let id1 = mm.characters[0].id;
            let id2 = mm.characters[1].id;
            let idx1 = player.characters.iter().position(|c| c.id == id1);
            let idx2 = player.characters.iter().position(|c| c.id == id2);
            let (Some(idx1), Some(idx2)) = (idx1, idx2) else {
                panic!("Character not found in player {}", mm.who);
            };
            player.characters.swap(idx1, idx2);
            draft
        }
        Mutation::CreateCharacter(mm) => {
            if mm.value.id == 0 {
                // TS: m.value.id = draft.iterators.id--;
                panic!("TODO: GameState.iterators.id is not ported (createCharacter)");
            }
            let mut value = mm.value.clone();
            value.entry_status = EntryStatus::Pending;
            draft.players[mm.who as usize].characters.push(value);
            draft
        }
        Mutation::CreateEntity(mm) => {
            if mm.value.id == 0 {
                // TS: m.value.id = draft.iterators.id--;
                panic!("TODO: GameState.iterators.id is not ported (createEntity)");
            }
            let target = mm.target.clone();
            let value = mm.value.clone();
            match target {
                EntityArea::Characters {
                    who,
                    character_id,
                } => {
                    let character = draft.players[who as usize]
                        .characters
                        .iter_mut()
                        .find(|c| c.id == character_id as i64)
                        .unwrap_or_else(|| panic!("Character {character_id} not found"));
                    character.entities.push(value);
                }
                EntityArea::CombatStatuses { who } => {
                    insert_entity(
                        &mut draft.players[who as usize].combat_statuses,
                        mm.target_index,
                        value,
                    );
                }
                EntityArea::Supports { who } => {
                    insert_entity(
                        &mut draft.players[who as usize].supports,
                        mm.target_index,
                        value,
                    );
                }
                EntityArea::Summons { who } => {
                    insert_entity(
                        &mut draft.players[who as usize].summons,
                        mm.target_index,
                        value,
                    );
                }
                EntityArea::Hands { who, .. } => {
                    insert_entity(
                        &mut draft.players[who as usize].hands,
                        mm.target_index,
                        value,
                    );
                }
                EntityArea::Pile { who, .. } => {
                    insert_entity(
                        &mut draft.players[who as usize].pile,
                        mm.target_index,
                        value,
                    );
                }
                EntityArea::RemovedEntities { who } => {
                    insert_removed_entity(
                        &mut draft.players[who as usize].removed_entities,
                        mm.target_index,
                        AnyState::Entity(value),
                    );
                }
            }
            draft
        }
        Mutation::CreateAttachment(mm) => {
            if mm.value.id == 0 {
                // TS: m.value.id = draft.iterators.id--;
                panic!("TODO: GameState.iterators.id is not ported (createAttachment)");
            }
            let value = mm.value.clone();
            match &mm.target {
                EntityArea::Hands { who, card_id } => {
                    if *card_id == 0 {
                        panic!("Attachments must be created with specified cardId");
                    }
                    let target_card = draft.players[*who as usize]
                        .hands
                        .iter_mut()
                        .find(|c| c.id == *card_id as i64)
                        .unwrap_or_else(|| panic!("Card {card_id} not found"));
                    target_card.attachments.push(value);
                }
                EntityArea::Pile { who, card_id } => {
                    if *card_id == 0 {
                        panic!("Attachments must be created with specified cardId");
                    }
                    let target_card = draft.players[*who as usize]
                        .pile
                        .iter_mut()
                        .find(|c| c.id == *card_id as i64)
                        .unwrap_or_else(|| panic!("Card {card_id} not found"));
                    target_card.attachments.push(value);
                }
                other => panic!(
                    "Attachments can only be created in hands or pile, got: {}",
                    other.stringify()
                ),
            }
            draft
        }
        Mutation::MoveEntity(mm) => {
            let latest = remove_entity_from_state(&mut draft, mm.value.id)
                .unwrap_or_else(|| panic!("Entity {} not found", mm.value.id));
            let mut latest_state = match latest {
                AnyState::Entity(e) => e,
                _ => panic!("moveEntity expects an EntityState with id {}", mm.value.id),
            };
            let target = mm.target.clone();
            let target_index = mm.target_index;
            if matches!(target, EntityArea::Pile { .. } | EntityArea::Hands { .. }) {
                latest_state.entry_status = if matches!(
                    mm.reason,
                    MoveEntityReason::Draw | MoveEntityReason::Switch
                ) {
                    EntryStatus::PendingFromDrawn
                } else {
                    EntryStatus::Pending
                };
            } else {
                latest_state.entry_status = EntryStatus::Settled;
            }
            match target {
                EntityArea::Characters {
                    who,
                    character_id,
                } => {
                    let character = draft.players[who as usize]
                        .characters
                        .iter_mut()
                        .find(|c| c.id == character_id as i64)
                        .unwrap_or_else(|| panic!("Character {character_id} not found"));
                    insert_entity(&mut character.entities, target_index, latest_state);
                }
                EntityArea::CombatStatuses { who } => {
                    insert_entity(
                        &mut draft.players[who as usize].combat_statuses,
                        target_index,
                        latest_state,
                    );
                }
                EntityArea::Supports { who } => {
                    insert_entity(
                        &mut draft.players[who as usize].supports,
                        target_index,
                        latest_state,
                    );
                }
                EntityArea::Summons { who } => {
                    insert_entity(
                        &mut draft.players[who as usize].summons,
                        target_index,
                        latest_state,
                    );
                }
                EntityArea::Hands { who, .. } => {
                    insert_entity(
                        &mut draft.players[who as usize].hands,
                        target_index,
                        latest_state,
                    );
                }
                EntityArea::Pile { who, .. } => {
                    insert_entity(
                        &mut draft.players[who as usize].pile,
                        target_index,
                        latest_state,
                    );
                }
                EntityArea::RemovedEntities { who } => {
                    insert_removed_entity(
                        &mut draft.players[who as usize].removed_entities,
                        target_index,
                        AnyState::Entity(latest_state),
                    );
                }
            }
            draft
        }
        Mutation::MarkEntryStatus(mm) => {
            let id = mm.value.id();
            let status = mm.status;
            if !set_entry_status_in_state(&mut draft, id, status) {
                panic!("Entity {id} not found");
            }
            draft
        }
        Mutation::RemoveEntity(mm) => {
            let removed = remove_entity_from_state(&mut draft, mm.old_state.id())
                .unwrap_or_else(|| panic!("Entity {} not found", mm.old_state.id()));
            draft.players[entity_area_who(&mm.from) as usize]
                .removed_entities
                .push(removed);
            draft
        }
        Mutation::ModifyEntityVar(mm) => {
            // Not representable, skip.
            if mm.value > DEFAULT_VARIABLE_UPPER_BOUND || mm.value < DEFAULT_VARIABLE_LOWER_BOUND {
                return draft;
            }
            let id = mm.state.id();
            let var_name = mm.var_name.clone();
            let value = mm.value;
            {
                let vars = find_variables_mut(&mut draft, id)
                    .unwrap_or_else(|| panic!("Entity {id} not found"));
                let old = get_var_i32(vars, &var_name);
                mm.old_value = old;
                vars.insert(var_name, VariableValue::Int(value));
            }
            mm.state = get_entity_by_id(&draft, id).expect("Entity not found after modifyEntityVar");
            draft
        }
        Mutation::TransformDefinition(mm) => {
            let id = mm.state.id();
            let area = get_entity_area(&draft, id).expect("transformDefinition: area not found");
            let old_state = get_entity_by_id(&draft, id).expect("transformDefinition: state not found");
            match (&old_state, &mm.new_definition) {
                (
                    AnyState::Character(old_char),
                    TransformDefinitionTarget::Character(new_def),
                ) => {
                    let old_def_id = old_char.definition.id;
                    let new_def = new_def.clone();
                    let new_def_id = new_def.id;
                    if !transform_character_definition(&mut draft, id, new_def) {
                        panic!("Entity {id} not found");
                    }
                    // 如果是转换角色形态，则移动 skillLog 到新的定义 id 下
                    let player = &mut draft.players[entity_area_who(&area) as usize];
                    let entries = player.round_skill_log.remove(&old_def_id).unwrap_or_default();
                    player.round_skill_log.insert(new_def_id, entries);
                }
                (AnyState::Entity(old_entity), TransformDefinitionTarget::Entity(new_def)) => {
                    if old_entity.definition.entity_type != new_def.entity_type {
                        panic!(
                            "Cannot transform definition from different types: {} -> {}",
                            old_entity.definition.entity_type, new_def.entity_type
                        );
                    }
                    let new_def = new_def.clone();
                    if !transform_entity_definition(&mut draft, id, new_def) {
                        panic!("Entity {id} not found");
                    }
                }
                _ => {
                    panic!("Cannot transform definition from different types");
                }
            }
            mm.state = get_entity_by_id(&draft, id).expect("transformDefinition: state not found");
            draft
        }
        Mutation::ResetVariables(mm) => {
            let id = mm.state.id();
            let old = get_entity_by_id(&draft, id).unwrap_or_else(|| panic!("Entity {id} not found"));
            let configs = var_configs_of(&old).clone();
            let scope = mm.scope;
            {
                let vars = find_variables_mut(&mut draft, id)
                    .unwrap_or_else(|| panic!("Entity {id} not found"));
                for (key, config) in configs {
                    if scope == ResetVariablesScope::UsagePerRound
                        && !USAGE_PER_ROUND_VARIABLE_NAMES.contains(&key.as_str())
                    {
                        continue;
                    }
                    vars.insert(key, VariableValue::Int(config.initial_value));
                }
            }
            mm.state = get_entity_by_id(&draft, id).expect("resetVariables: state not found");
            draft
        }
        Mutation::ResetDice(_mm) => {
            // TS: draft.players[m.who].dice = sortDice(state.players[m.who], m.value);
            // TODO: ported PlayerState.dice is `Vec<i32>` rather than `Vec<DiceType>`,
            // and `sortDice`/`playerUsefulDice`/`diceIndex` are not ported yet.
            draft
        }
        Mutation::SetPlungingStatus(mm) => {
            draft.players[mm.who as usize].plunging_status = mm.value;
            draft
        }
        Mutation::SetPlayerFlag(mm) => {
            set_player_flag_in_state(&mut draft, mm.who, mm.flag_name, mm.value);
            draft
        }
        Mutation::MutateExtensionState(mm) => {
            // TS: draft.extensions.find(e => e.definition.id === m.extensionId).state = m.newState;
            // TODO: ported GameState has no `extensions` field yet.
            let _ = mm;
            draft
        }
        Mutation::PushRoundSkillLog(mm) => {
            let key = mm.caller.definition.id;
            let who = get_entity_area(&draft, mm.caller.id)
                .map(|a| entity_area_who(&a))
                .unwrap_or_else(|| panic!("Character {} not found", mm.caller.id));
            draft.players[who as usize]
                .round_skill_log
                .entry(key)
                .or_default()
                .push(mm.skill_id);
            draft
        }
        Mutation::RemoveRoundSkillLog(mm) => {
            let key = mm.caller.definition.id;
            let who = get_entity_area(&draft, mm.caller.id)
                .map(|a| entity_area_who(&a))
                .unwrap_or_else(|| panic!("Character {} not found", mm.caller.id));
            draft.players[who as usize].round_skill_log.remove(&key);
            draft
        }
        Mutation::ClearRoundLogs(_) => {
            draft.players[0].round_skill_log.clear();
            draft.players[1].round_skill_log.clear();
            draft
        }
        Mutation::ClearRemovedEntities(_) => {
            draft.players[0].removed_entities.clear();
            draft.players[1].removed_entities.clear();
            draft
        }
        Mutation::PushPhaseDamageLog(mm) => {
            // TS: draft.players[m.damageEvent.targetWho].phaseDamageLog.push(m.damageEvent);
            // TODO: ported PlayerState has no `phaseDamageLog` field yet.
            let _ = mm;
            draft
        }
        Mutation::PushPhaseReactionLog(mm) => {
            // TS: draft.players[m.reactionEvent.viaWho].phaseReactionLog.push(m.reactionEvent);
            // TODO: ported PlayerState has no `phaseReactionLog` field yet.
            let _ = mm;
            draft
        }
        Mutation::ClearPhaseLogs(_) => {
            // TODO: ported PlayerState has no `phaseDamageLog`/`phaseReactionLog` fields yet.
            draft
        }
    }
}

/// `applyMutation(state, m)` from `base/mutation.ts`.
pub fn apply_mutation(state: &GameState, m: &mut Mutation) -> GameState {
    do_mutation(state, m)
}

fn plunging_status_value(status: PlungingStatus) -> u8 {
    // TS `enum PlungingStatus { NONE, ELIGIBLE, CONSUMED }`.
    match status {
        PlungingStatus::None => 0,
        PlungingStatus::Eligible => 1,
        PlungingStatus::Consumed => 2,
    }
}

/// `stringifyMutation(m)` from `base/mutation.ts`.
pub fn stringify_mutation(m: &Mutation) -> Option<String> {
    match m {
        Mutation::ChangePhase(mm) => Some(format!("Change phase to {}", mm.new_phase.as_str())),
        Mutation::StepRound(_) => Some("Step round number".to_string()),
        Mutation::SwitchTurn(_) => Some("Switch turn".to_string()),
        Mutation::SetWinner(mm) => Some(format!("Set winner to {}", mm.winner)),
        Mutation::SwitchActive(mm) => Some(format!(
            "Switch active of player {} to {}",
            mm.who,
            stringify_character_state(&mm.value)
        )),
        Mutation::SwapCharacterPosition(mm) => Some(format!(
            "Swap character position of player {}: {} and {}",
            mm.who,
            stringify_character_state(&mm.characters[0]),
            stringify_character_state(&mm.characters[1])
        )),
        Mutation::CreateCharacter(mm) => Some(format!(
            "Create character {} for player {}",
            stringify_character_state(&mm.value),
            mm.who
        )),
        Mutation::CreateEntity(mm) => Some(format!(
            "Create entity {} in {}",
            stringify_entity_state(&mm.value),
            mm.target.stringify()
        )),
        Mutation::CreateAttachment(mm) => Some(format!(
            "Create attachment {} in {}",
            stringify_attachment_state(&mm.value),
            mm.target.stringify()
        )),
        Mutation::MoveEntity(mm) => Some(format!(
            "Move entity {} to {} (index: {}) because {}",
            stringify_entity_state(&mm.value),
            mm.target.stringify(),
            mm.target_index
                .map(|i| i.to_string())
                .unwrap_or_else(|| "end".to_string()),
            mm.reason.as_str()
        )),
        Mutation::RemoveEntity(mm) => Some(format!(
            "Removed entity {} because {}",
            stringify_any_state(&mm.old_state),
            mm.reason.as_str()
        )),
        Mutation::ModifyEntityVar(mm) => Some(format!(
            "Modify variable {} of {} to {}",
            mm.var_name,
            stringify_any_state(&mm.state),
            mm.value
        )),
        Mutation::TransformDefinition(mm) => {
            let (def_type, def_id) = match &mm.new_definition {
                TransformDefinitionTarget::Character(d) => ("character", d.id),
                TransformDefinitionTarget::Entity(d) => (d.entity_type.as_str(), d.id),
            };
            Some(format!(
                "Transform definition of {} to [{}:{}]",
                stringify_any_state(&mm.state),
                def_type,
                def_id
            ))
        }
        Mutation::ResetVariables(mm) => Some(format!(
            "Reset variables of {} ({})",
            stringify_any_state(&mm.state),
            mm.scope.as_str()
        )),
        Mutation::ResetDice(mm) => Some(format!(
            "Reset dice of player {} to {}",
            mm.who,
            serde_json::to_string(&mm.value).unwrap_or_default()
        )),
        Mutation::SetPlungingStatus(mm) => Some(format!(
            "Set player {} plunging status to {}",
            mm.who,
            plunging_status_value(mm.value)
        )),
        Mutation::SetPlayerFlag(mm) => Some(format!(
            "Set player {} flag {} to {}",
            mm.who,
            mm.flag_name.as_str(),
            mm.value
        )),
        Mutation::PushRoundSkillLog(mm) => Some(format!(
            "Push round skill log {} into {}",
            mm.skill_id,
            stringify_character_state(&mm.caller)
        )),
        Mutation::RemoveRoundSkillLog(mm) => Some(format!(
            "Remove round skill log of [character:{}] from {}",
            mm.caller.definition.id,
            stringify_character_state(&mm.caller)
        )),
        Mutation::MutateExtensionState(mm) => Some(format!(
            "Mutate state of extension {} to {}",
            mm.extension_id,
            serde_json::to_string(&mm.new_state).unwrap_or_default()
        )),
        // TS default returns null (stepRandom, stepId, clear* and log-push mutations).
        _ => None,
    }
}
