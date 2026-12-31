//! Shared drafts of the core contracts referenced by the engine modules:
//! `base/skill.ts`, `base/mutation.ts` helpers, `base/reaction.ts`, typings,
//! errors and IO hooks. This file is intentionally self-contained so the
//! engine drafts can be compiled without touching `src/port/mod.rs`.
#![allow(dead_code)]

use super::super::super::attachment::AttachmentDefinition;
use super::super::super::character::CharacterDefinition;
use super::super::super::custom_event::CustomEvent;
use super::super::super::enums::{Aura, DamageType, DiceType, Reaction};
use super::super::super::entity::{
    EntityArea, EntityDefinition, VariableConfig, VariableConfigs, VariableRecreateBehavior,
    USAGE_PER_ROUND_VARIABLE_NAMES,
};
use super::super::super::random::next_random;
use super::super::super::state::{
    AnyState, AttachmentState, CharacterState, EntityState, EntryStatus, GameState, PhaseType,
    PlayerState, PlungingStatus, VariableValue, Variables,
};
use super::primitive_operations::PrimitiveOperations;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T>>>;
pub type LocalBoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

pub fn flip(who: u8) -> u8 {
    if who == 0 {
        1
    } else {
        0
    }
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum EngineError {
    CoreInternalError(String),
    DataError(String),
    IoError { who: u8, message: String },
    IoNotProvide,
    PreviewAborted(String),
    InternalEntityNotFound { id: i64 },
}

impl EngineError {
    pub fn core(e: impl Into<String>) -> Self {
        EngineError::CoreInternalError(e.into())
    }
    pub fn data(e: impl Into<String>) -> Self {
        EngineError::DataError(e.into())
    }
    pub fn io(who: u8, e: impl Into<String>) -> Self {
        EngineError::IoError { who, message: e.into() }
    }
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::CoreInternalError(m) => write!(f, "CoreInternalError: {m}"),
            EngineError::DataError(m) => write!(f, "DataError: {m}"),
            EngineError::IoError { who, message } => write!(f, "IoError(player {who}): {message}"),
            EngineError::IoNotProvide => write!(f, "IO is not provided."),
            EngineError::PreviewAborted(m) => write!(f, "Preview aborted: {m}"),
            EngineError::InternalEntityNotFound { id } => write!(f, "Cannot found entity {id}"),
        }
    }
}

impl std::error::Error for EngineError {}

// ---------------------------------------------------------------------------
// Logging
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailLogType {
    Phase,
    Skill,
    Event,
    Primitive,
    Mutation,
    Other,
}

impl DetailLogType {
    pub fn as_str(&self) -> &'static str {
        match self {
            DetailLogType::Phase => "phase",
            DetailLogType::Skill => "skill",
            DetailLogType::Event => "event",
            DetailLogType::Primitive => "primitive",
            DetailLogType::Mutation => "mutation",
            DetailLogType::Other => "other",
        }
    }
}

pub trait DetailLogger {
    fn log(&self, ty: DetailLogType, value: &str);
    /// Draft simplification: nested scopes are reported as ordinary log entries.
    /// TODO(runtime-glue): restore scoped sub-log guards.
    fn sub_log(&self, ty: DetailLogType, value: &str) {
        self.log(ty, value);
    }
}

// ---------------------------------------------------------------------------
// Dice / costs / aura helpers
// ---------------------------------------------------------------------------

pub type DiceRequirement = HashMap<DiceType, i32>;

pub fn dice_index(d: DiceType) -> i32 {
    match d {
        DiceType::Void => 0,
        DiceType::Cryo => 1,
        DiceType::Hydro => 2,
        DiceType::Pyro => 3,
        DiceType::Electro => 4,
        DiceType::Anemo => 5,
        DiceType::Geo => 6,
        DiceType::Dendro => 7,
        DiceType::Omni => 8,
        DiceType::Aligned => 9,
        DiceType::Energy => 10,
        DiceType::Legend => 11,
        DiceType::SpecialEnergy => 12,
    }
}

pub fn dice_to_i32(d: DiceType) -> i32 {
    dice_index(d)
}

pub fn dice_from_i32(v: i32) -> DiceType {
    match v {
        0 => DiceType::Void,
        1 => DiceType::Cryo,
        2 => DiceType::Hydro,
        3 => DiceType::Pyro,
        4 => DiceType::Electro,
        5 => DiceType::Anemo,
        6 => DiceType::Geo,
        7 => DiceType::Dendro,
        8 => DiceType::Omni,
        9 => DiceType::Aligned,
        10 => DiceType::Energy,
        11 => DiceType::Legend,
        12 => DiceType::SpecialEnergy,
        _ => DiceType::Void,
    }
}

pub fn is_dice_cost(ty: DiceType) -> bool {
    dice_index(ty) <= dice_index(DiceType::Aligned)
}

pub fn is_dice_or_normal_energy_cost(ty: DiceType) -> bool {
    dice_index(ty) <= dice_index(DiceType::Energy)
}

pub fn empty_cost() -> DiceRequirement {
    let mut m = HashMap::new();
    m.insert(DiceType::Aligned, 0);
    m
}

pub fn normalize_cost(mut req: DiceRequirement) -> DiceRequirement {
    req.retain(|_, v| *v != 0);
    if req.is_empty() {
        req.insert(DiceType::Aligned, 0);
    }
    req
}

pub fn cost_size(req: &DiceRequirement) -> i32 {
    req.iter()
        .filter(|(ty, _)| is_dice_or_normal_energy_cost(**ty))
        .map(|(_, count)| *count)
        .sum()
}

pub fn dice_cost_size(req: &DiceRequirement) -> i32 {
    req.iter()
        .filter(|(ty, _)| is_dice_cost(**ty))
        .map(|(_, count)| *count)
        .sum()
}

pub fn deduct_cost(cost: &mut DiceRequirement, available_types: &[DiceType], mut count: i32) {
    for ty in available_types {
        let current = *cost.get(ty).unwrap_or(&0);
        cost.insert(*ty, (current - count).max(0));
        count -= current;
        if count <= 0 {
            return;
        }
    }
}

pub fn append_cost(cost: &mut DiceRequirement, available_types: &[DiceType], count: i32) {
    for ty in available_types {
        if let Some(current) = cost.get(ty) {
            cost.insert(*ty, current + count);
            return;
        }
    }
    cost.insert(DiceType::Aligned, count);
}

pub fn aura_to_i32(a: Aura) -> i32 {
    match a {
        Aura::None => 0,
        Aura::Cryo => 1,
        Aura::Hydro => 2,
        Aura::Pyro => 3,
        Aura::Electro => 4,
        Aura::Dendro => 5,
        Aura::CryoDendro => 6,
    }
}

pub fn aura_from_i32(v: i32) -> Aura {
    match v {
        1 => Aura::Cryo,
        2 => Aura::Hydro,
        3 => Aura::Pyro,
        4 => Aura::Electro,
        5 => Aura::Dendro,
        6 => Aura::CryoDendro,
        _ => Aura::None,
    }
}

pub fn element_of_character(ch: &CharacterDefinition) -> DiceType {
    for tag in &ch.tags {
        match tag.as_str() {
            "cryo" => return DiceType::Cryo,
            "hydro" => return DiceType::Hydro,
            "pyro" => return DiceType::Pyro,
            "electro" => return DiceType::Electro,
            "anemo" => return DiceType::Anemo,
            "geo" => return DiceType::Geo,
            "dendro" => return DiceType::Dendro,
            _ => {}
        }
    }
    DiceType::Void
}

pub fn player_useful_dice(player: &PlayerState) -> HashSet<DiceType> {
    player
        .characters
        .iter()
        .filter(|ch| get_int_var(&ch.variables, "alive") == 1)
        .map(|ch| element_of_character(&ch.definition))
        .collect()
}

/// Port of `sortDice` from utils.ts.
pub fn sort_dice(player: &PlayerState, dice: &[DiceType]) -> Vec<DiceType> {
    let useful = player_useful_dice(player);
    let mut count_map: HashMap<DiceType, i32> = HashMap::new();
    for d in dice {
        *count_map.entry(*d).or_insert(0) += 1;
    }
    let mut out = dice.to_vec();
    out.sort_by_key(|d| {
        (
            if *d == DiceType::Omni { -1 } else { 0 },
            if useful.contains(d) { -1 } else { 0 },
            -count_map.get(d).copied().unwrap_or(0),
            dice_index(*d),
        )
    });
    out
}

// ---------------------------------------------------------------------------
// Variable helpers
// ---------------------------------------------------------------------------

pub fn get_int_var(vars: &Variables, name: &str) -> i32 {
    match vars.get(name) {
        Some(VariableValue::Int(v)) => *v,
        _ => 0,
    }
}

pub fn set_int_var(vars: &mut Variables, name: &str, value: i32) {
    vars.insert(name.to_string(), VariableValue::Int(value));
}

pub fn clamp_variable(value: i32, config: &VariableConfig) -> i32 {
    value.clamp(config.lower_bound, config.upper_bound)
}

// ---------------------------------------------------------------------------
// Entity / state helpers (ported subset of utils.ts)
// ---------------------------------------------------------------------------

pub fn definition_type_of_any(state: &AnyState) -> &'static str {
    match state {
        AnyState::Character(_) => "character",
        AnyState::Entity(e) => match e.definition.entity_type.as_str() {
            "eventCard" => "eventCard",
            "status" => "status",
            "combatStatus" => "combatStatus",
            "equipment" => "equipment",
            "support" => "support",
            "summon" => "summon",
            _ => "entity",
        },
        AnyState::Attachment(_) => "attachment",
    }
}

pub fn definition_id_of_any(state: &AnyState) -> u32 {
    match state {
        AnyState::Character(c) => c.definition.id,
        AnyState::Entity(e) => e.definition.id,
        AnyState::Attachment(a) => a.definition.id,
    }
}

pub fn definition_tags_of_any(state: &AnyState) -> Vec<String> {
    match state {
        AnyState::Character(c) => c.definition.tags.clone(),
        AnyState::Entity(e) => e.definition.tags.clone(),
        AnyState::Attachment(a) => a.definition.tags.clone(),
    }
}

pub fn entry_status_of_any(state: &AnyState) -> Option<EntryStatus> {
    match state {
        AnyState::Character(c) => Some(c.entry_status),
        AnyState::Entity(e) => Some(e.entry_status),
        AnyState::Attachment(_) => None,
    }
}


/// Port of `getEntityArea`. Note: in the TS model `cardId` identifies the host
/// card for both `hands` and `pile` entities/attachments.
pub fn get_entity_area(state: &GameState, id: i64) -> Result<EntityArea, EngineError> {
    for who in [0u8, 1u8] {
        let player = &state.players[who as usize];
        for ch in &player.characters {
            if ch.id == id {
                return Ok(EntityArea::Characters { who, character_id: ch.id as u32 });
            }
            for e in &ch.entities {
                if e.id == id {
                    return Ok(EntityArea::Characters { who, character_id: ch.id as u32 });
                }
                if e.attachments.iter().any(|a| a.id == id) {
                    return Ok(EntityArea::Characters { who, character_id: ch.id as u32 });
                }
            }
        }
        for e in &player.combat_statuses {
            if e.id == id || e.attachments.iter().any(|a| a.id == id) {
                return Ok(EntityArea::CombatStatuses { who });
            }
        }
        for e in &player.summons {
            if e.id == id || e.attachments.iter().any(|a| a.id == id) {
                return Ok(EntityArea::Summons { who });
            }
        }
        for e in &player.supports {
            if e.id == id || e.attachments.iter().any(|a| a.id == id) {
                return Ok(EntityArea::Supports { who });
            }
        }
        for e in &player.hands {
            if e.id == id || e.attachments.iter().any(|a| a.id == id) {
                return Ok(EntityArea::Hands { who, card_id: e.id as u32 });
            }
        }
        for e in &player.pile {
            if e.id == id || e.attachments.iter().any(|a| a.id == id) {
                return Ok(EntityArea::Pile { who, card_id: e.id as u32 });
            }
        }
        for st in &player.removed_entities {
            if st.id() == id {
                return Ok(EntityArea::RemovedEntities { who });
            }
            if let AnyState::Entity(e) = st {
                if e.attachments.iter().any(|a| a.id == id) {
                    return Ok(EntityArea::RemovedEntities { who });
                }
            }
        }
    }
    Err(EngineError::InternalEntityNotFound { id })
}

pub fn try_get_entity_area(state: &GameState, id: i64) -> Option<EntityArea> {
    get_entity_area(state, id).ok()
}

pub fn get_entity_by_id(state: &GameState, id: i64) -> Result<AnyState, EngineError> {
    for who in [0u8, 1u8] {
        let player = &state.players[who as usize];
        for ch in &player.characters {
            if ch.id == id {
                return Ok(AnyState::Character(ch.clone()));
            }
            for e in &ch.entities {
                if e.id == id {
                    return Ok(AnyState::Entity(e.clone()));
                }
                for a in &e.attachments {
                    if a.id == id {
                        return Ok(AnyState::Attachment(a.clone()));
                    }
                }
            }
        }
        for area in [
            &player.combat_statuses,
            &player.summons,
            &player.supports,
            &player.hands,
            &player.pile,
        ] {
            for e in area {
                if e.id == id {
                    return Ok(AnyState::Entity(e.clone()));
                }
                for a in &e.attachments {
                    if a.id == id {
                        return Ok(AnyState::Attachment(a.clone()));
                    }
                }
            }
        }
        for st in &player.removed_entities {
            if st.id() == id {
                return Ok(st.clone());
            }
            if let AnyState::Entity(e) = st {
                for a in &e.attachments {
                    if a.id == id {
                        return Ok(AnyState::Attachment(a.clone()));
                    }
                }
            }
        }
    }
    Err(EngineError::InternalEntityNotFound { id })
}

pub fn get_character_by_id(state: &GameState, id: i64) -> Result<CharacterState, EngineError> {
    match get_entity_by_id(state, id)? {
        AnyState::Character(c) => Ok(c),
        _ => Err(EngineError::core(format!("Entity {id} is not a character"))),
    }
}

pub fn get_entity_state_by_id(state: &GameState, id: i64) -> Result<EntityState, EngineError> {
    match get_entity_by_id(state, id)? {
        AnyState::Entity(e) => Ok(e),
        _ => Err(EngineError::core(format!("Entity {id} is not an entity"))),
    }
}

pub fn get_attachment_by_id(
    state: &GameState,
    id: i64,
) -> Result<AttachmentState, EngineError> {
    for player in &state.players {
        for ch in &player.characters {
            for e in &ch.entities {
                for a in &e.attachments {
                    if a.id == id {
                        return Ok(a.clone());
                    }
                }
            }
        }
        for area in [
            &player.combat_statuses,
            &player.summons,
            &player.supports,
            &player.hands,
            &player.pile,
        ] {
            for e in area {
                for a in &e.attachments {
                    if a.id == id {
                        return Ok(a.clone());
                    }
                }
            }
        }
        for st in &player.removed_entities {
            if let AnyState::Attachment(a) = st {
                if a.id == id {
                    return Ok(a.clone());
                }
            }
        }
    }
    Err(EngineError::InternalEntityNotFound { id })
}

pub fn get_active_character_index(player: &PlayerState) -> Result<usize, EngineError> {
    player
        .characters
        .iter()
        .position(|ch| ch.id == player.active_character_id)
        .ok_or_else(|| {
            EngineError::core(format!(
                "Invalid active character id {}",
                player.active_character_id
            ))
        })
}

pub fn is_skill_disabled(character: &CharacterState) -> bool {
    character
        .entities
        .iter()
        .any(|st| st.definition.tags.iter().any(|t| t == "disableSkill"))
}

pub fn all_entities_at_area(
    state: &GameState,
    area: &EntityArea,
) -> Result<Vec<AnyState>, EngineError> {
    let who = area_who(area) as usize;
    let player = &state.players[who];
    let mut result = Vec::new();
    match area {
        EntityArea::Characters { character_id, .. } => {
            let ch = player
                .characters
                .iter()
                .find(|c| c.id as u32 == *character_id)
                .ok_or_else(|| EngineError::InternalEntityNotFound { id: *character_id as i64 })?;
            result.push(AnyState::Character(ch.clone()));
            result.extend(ch.entities.iter().cloned().map(AnyState::Entity));
        }
        EntityArea::Hands { card_id, .. } => {
            let card = player
                .hands
                .iter()
                .find(|c| c.id as u32 == *card_id)
                .ok_or_else(|| EngineError::InternalEntityNotFound { id: *card_id as i64 })?;
            result.push(AnyState::Entity(card.clone()));
            result.extend(card.attachments.iter().cloned().map(AnyState::Attachment));
        }
        EntityArea::Pile { card_id, .. } => {
            let card = player
                .pile
                .iter()
                .find(|c| c.id as u32 == *card_id)
                .ok_or_else(|| EngineError::InternalEntityNotFound { id: *card_id as i64 })?;
            result.push(AnyState::Entity(card.clone()));
            result.extend(card.attachments.iter().cloned().map(AnyState::Attachment));
        }
        EntityArea::CombatStatuses { .. } => {
            result.extend(player.combat_statuses.iter().cloned().map(AnyState::Entity));
        }
        EntityArea::Supports { .. } => {
            result.extend(player.supports.iter().cloned().map(AnyState::Entity));
        }
        EntityArea::Summons { .. } => {
            result.extend(player.summons.iter().cloned().map(AnyState::Entity));
        }
        EntityArea::RemovedEntities { .. } => {
            result.extend(player.removed_entities.iter().cloned());
        }
    }
    Ok(result)
}

pub fn area_who(area: &EntityArea) -> u8 {
    match area {
        EntityArea::CombatStatuses { who }
        | EntityArea::Supports { who }
        | EntityArea::Summons { who }
        | EntityArea::RemovedEntities { who }
        | EntityArea::Pile { who, .. }
        | EntityArea::Hands { who, .. }
        | EntityArea::Characters { who, .. } => *who,
    }
}

/// `shouldEnterOverride`: support/character never stack; status/equipment/
/// combatStatus/summon with the same definition id stack.
pub fn should_enter_override_entity(
    exists: &[AnyState],
    incoming_type: &str,
    incoming_id: u32,
) -> Option<AnyState> {
    if incoming_type == "character" || incoming_type == "support" {
        return None;
    }
    exists
        .iter()
        .find(|et| definition_id_of_any(et) == incoming_id)
        .cloned()
}

/// Port of `getInsertedStateVariables` for entity/attachment-like definitions.
pub fn get_inserted_state_variables(
    state: &GameState,
    var_configs: &VariableConfigs,
    old_variables: Option<&Variables>,
    incoming_variables: Option<&Variables>,
    modify_overridden_variables_only: bool,
) -> Variables {
    if let Some(old_vars) = old_variables {
        let mut new_values: HashMap<String, i32> = HashMap::new();
        for (name, config) in var_configs {
            if modify_overridden_variables_only
                && !incoming_variables
                    .map(|v| v.contains_key(name))
                    .unwrap_or(false)
            {
                continue;
            }
            let mut initial_value = config.initial_value;
            let incoming_here = incoming_variables
                .and_then(|v| match v.get(name) {
                    Some(VariableValue::Int(i)) => Some(*i),
                    _ => None,
                });
            if let Some(v) = incoming_here {
                initial_value = v;
            }
            let old_value = old_vars
                .get(name)
                .and_then(|v| match v {
                    VariableValue::Int(i) => Some(*i),
                    _ => None,
                })
                .unwrap_or(0);
            match &config.recreate_behavior {
                VariableRecreateBehavior::Default => {
                    if state.version_behavior.default_recreate_behavior_take_max {
                        new_values.insert(name.clone(), initial_value.max(old_value));
                    } else {
                        new_values.insert(name.clone(), initial_value);
                    }
                }
                VariableRecreateBehavior::Keep => {}
                VariableRecreateBehavior::Overwrite => {
                    new_values.insert(name.clone(), initial_value);
                }
                VariableRecreateBehavior::TakeMax => {
                    new_values.insert(name.clone(), initial_value.max(old_value));
                }
                VariableRecreateBehavior::Append {
                    append_limit,
                    append_value,
                } => {
                    if old_value > *append_limit {
                        continue;
                    }
                    let av = incoming_here.unwrap_or(*append_value);
                    new_values.insert(
                        name.clone(),
                        (av + old_value).min(*append_limit),
                    );
                }
            }
        }
        new_values
            .into_iter()
            .map(|(k, v)| {
                let clamped = clamp_variable(v, &var_configs[&k]);
                (k, VariableValue::Int(clamped))
            })
            .collect()
    } else {
        var_configs
            .iter()
            .map(|(name, config)| {
                let incoming_here = incoming_variables.and_then(|v| match v.get(name) {
                    Some(VariableValue::Int(i)) => Some(*i),
                    _ => None,
                });
                let value = clamp_variable(incoming_here.unwrap_or(config.initial_value), config);
                (name.clone(), VariableValue::Int(value))
            })
            .collect()
    }
}

pub fn states_equal(a: &GameState, b: &GameState) -> bool {
    // TODO(runtime-glue): replace with structural equality once ported state
    // types derive PartialEq / compare semantically.
    format!("{a:?}") == format!("{b:?}")
}

// ---------------------------------------------------------------------------
// Mutations (base/mutation.ts)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveReason {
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

impl MoveReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            MoveReason::Switch => "switch",
            MoveReason::Draw => "draw",
            MoveReason::Undraw => "undraw",
            MoveReason::Steal => "steal",
            MoveReason::Swap => "swap",
            MoveReason::Equip => "equip",
            MoveReason::CreateSupport => "createSupport",
            MoveReason::Unequip => "unequip",
            MoveReason::Unsupport => "unsupport",
            MoveReason::Unspecified => "unspecified",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoveEntityReason {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetDiceReason {
    Roll,
    Consume,
    ElementalTuning,
    Generate,
    Convert,
    Absorb,
    Unspecified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetVariablesScope {
    All,
    UsagePerRound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerFlag {
    DeclaredEnd,
    HasDefeated,
    CanCharged,
    LegendUsed,
    SkipNextTurn,
    DefeatedSwitching,
}

#[derive(Clone, Debug)]
pub enum Definition {
    Character(CharacterDefinition),
    Entity(EntityDefinition),
}

#[derive(Clone)]
pub enum Mutation {
    StepRandom { value: i64 },
    StepId { value: i64 },
    ChangePhase { has_change: bool, new_phase: PhaseType },
    StepRound,
    SwitchTurn,
    SetWinner { winner: u8 },
    SwitchActive { who: u8, value: CharacterState },
    SwapCharacterPosition { who: u8, characters: [CharacterState; 2] },
    CreateCharacter { who: u8, value: CharacterState },
    CreateEntity {
        target: EntityArea,
        target_index: Option<usize>,
        value: EntityState,
    },
    CreateAttachment {
        target: EntityArea,
        value: AttachmentState,
    },
    MoveEntity {
        value: EntityState,
        from: EntityArea,
        target: EntityArea,
        target_index: Option<usize>,
        reason: MoveReason,
    },
    MarkEntryStatus { value: AnyState, status: EntryStatus },
    RemoveEntity {
        from: EntityArea,
        old_state: AnyState,
        reason: RemoveEntityReason,
    },
    ModifyEntityVar {
        state: AnyState,
        var_name: String,
        old_value: i32,
        value: i32,
        direction: Option<ChangeDirection>,
    },
    TransformDefinition { state: AnyState, new_definition: Definition },
    ResetVariables { state: AnyState, scope: ResetVariablesScope },
    ResetDice {
        who: u8,
        value: Vec<DiceType>,
        reason: ResetDiceReason,
        conversion_target_hint: Option<DiceType>,
    },
    SetPlungingStatus { who: u8, value: PlungingStatus },
    SetPlayerFlag { who: u8, flag_name: PlayerFlag, value: bool },
    MutateExtensionState { extension_id: u32, new_state: serde_json::Value },
    PushRoundSkillLog { caller: CharacterState, skill_id: u32 },
    RemoveRoundSkillLog { caller: CharacterState },
    ClearRoundLogs,
    PushPhaseDamageLog { damage_event: EventArg },
    PushPhaseReactionLog { reaction_event: EventArg },
    ClearPhaseLogs,
    ClearRemovedEntities,
}

impl Mutation {
    pub fn type_name(&self) -> &'static str {
        match self {
            Mutation::StepRandom { .. } => "stepRandom",
            Mutation::StepId { .. } => "stepId",
            Mutation::ChangePhase { .. } => "changePhase",
            Mutation::StepRound => "stepRound",
            Mutation::SwitchTurn => "switchTurn",
            Mutation::SetWinner { .. } => "setWinner",
            Mutation::SwitchActive { .. } => "switchActive",
            Mutation::SwapCharacterPosition { .. } => "swapCharacterPosition",
            Mutation::CreateCharacter { .. } => "createCharacter",
            Mutation::CreateEntity { .. } => "createEntity",
            Mutation::CreateAttachment { .. } => "createAttachment",
            Mutation::MoveEntity { .. } => "moveEntity",
            Mutation::MarkEntryStatus { .. } => "markEntryStatus",
            Mutation::RemoveEntity { .. } => "removeEntity",
            Mutation::ModifyEntityVar { .. } => "modifyEntityVar",
            Mutation::TransformDefinition { .. } => "transformDefinition",
            Mutation::ResetVariables { .. } => "resetVariables",
            Mutation::ResetDice { .. } => "resetDice",
            Mutation::SetPlungingStatus { .. } => "setPlungingStatus",
            Mutation::SetPlayerFlag { .. } => "setPlayerFlag",
            Mutation::MutateExtensionState { .. } => "mutateExtensionState",
            Mutation::PushRoundSkillLog { .. } => "pushRoundSkillLog",
            Mutation::RemoveRoundSkillLog { .. } => "removeRoundSkillLog",
            Mutation::ClearRoundLogs => "clearRoundLogs",
            Mutation::PushPhaseDamageLog { .. } => "pushPhaseDamageLog",
            Mutation::PushPhaseReactionLog { .. } => "pushPhaseReactionLog",
            Mutation::ClearPhaseLogs => "clearPhaseLogs",
            Mutation::ClearRemovedEntities => "clearRemovedEntities",
        }
    }
}

#[derive(Clone, Debug)]
pub struct IteratorState {
    pub random: u64,
    pub id: i64,
}

impl Default for IteratorState {
    fn default() -> Self {
        Self {
            random: 1,
            id: -1,
        }
    }
}

impl IteratorState {
    pub fn step_random_value(&mut self) -> i64 {
        let next = next_random(self.random);
        self.random = next;
        next as i64
    }
    pub fn step_id_value(&mut self) -> i64 {
        let v = self.id;
        self.id -= 1;
        v
    }
}

// Placeholder for `applyMutation`; the actual implementation lives in
// `state_mutator.rs` where iterators are tracked next to the state.
pub fn stringify_mutation(m: &Mutation) -> Option<String> {
    match m {
        Mutation::ChangePhase { new_phase, .. } => {
            Some(format!("Change phase to {}", new_phase.as_str()))
        }
        Mutation::StepRound => Some("Step round number".to_string()),
        Mutation::SwitchTurn => Some("Switch turn".to_string()),
        Mutation::SetWinner { winner } => Some(format!("Set winner to {winner}")),
        Mutation::SwitchActive { who, value } => Some(format!(
            "Switch active of player {who} to {}",
            AnyState::Character(value.clone()).stringify()
        )),
        Mutation::SwapCharacterPosition { who, characters } => Some(format!(
            "Swap character position of player {who}: {} and {}",
            AnyState::Character(characters[0].clone()).stringify(),
            AnyState::Character(characters[1].clone()).stringify()
        )),
        Mutation::CreateCharacter { who, value } => Some(format!(
            "Create character {} for player {who}",
            AnyState::Character(value.clone()).stringify()
        )),
        Mutation::CreateEntity { target, value, .. } => Some(format!(
            "Create entity {} in {}",
            AnyState::Entity(value.clone()).stringify(),
            target.stringify()
        )),
        Mutation::CreateAttachment { target, value } => Some(format!(
            "Create attachment {} in {}",
            AnyState::Attachment(value.clone()).stringify(),
            target.stringify()
        )),
        Mutation::MoveEntity {
            value,
            target,
            target_index,
            reason,
            ..
        } => Some(format!(
            "Move entity {} to {} (index: {}) because {}",
            AnyState::Entity(value.clone()).stringify(),
            target.stringify(),
            target_index
                .map(|i| i.to_string())
                .unwrap_or_else(|| "end".to_string()),
            reason.as_str()
        )),
        Mutation::RemoveEntity { old_state, reason, .. } => Some(format!(
            "Removed entity {} because {}",
            old_state.stringify(),
            reason.as_str()
        )),
        Mutation::ModifyEntityVar {
            state,
            var_name,
            value,
            ..
        } => Some(format!(
            "Modify variable {var_name} of {} to {value}",
            state.stringify()
        )),
        Mutation::TransformDefinition { state, new_definition } => match new_definition {
            Definition::Character(c) => Some(format!(
                "Transform definition of {} to [character:{}]",
                state.stringify(),
                c.id
            )),
            Definition::Entity(e) => Some(format!(
                "Transform definition of {} to [{}:{}]",
                state.stringify(),
                e.entity_type,
                e.id
            )),
        },
        Mutation::ResetVariables { state, scope } => Some(format!(
            "Reset variables of {} ({})",
            state.stringify(),
            match scope {
                ResetVariablesScope::All => "all",
                ResetVariablesScope::UsagePerRound => "usagePerRound",
            }
        )),
        Mutation::ResetDice { who, value, .. } => Some(format!(
            "Reset dice of player {who} to {:?}",
            value.iter().map(|d| dice_index(*d)).collect::<Vec<_>>()
        )),
        Mutation::SetPlungingStatus { who, value } => Some(format!(
            "Set player {who} plunging status to {value:?}"
        )),
        Mutation::SetPlayerFlag { who, flag_name, value } => Some(format!(
            "Set player {who} flag {flag_name:?} to {value}"
        )),
        Mutation::PushRoundSkillLog { caller, skill_id } => Some(format!(
            "Push round skill log {skill_id} into {}",
            AnyState::Character(caller.clone()).stringify()
        )),
        Mutation::RemoveRoundSkillLog { caller } => Some(format!(
            "Remove round skill log of [character:{}] from {}",
            caller.definition.id,
            AnyState::Character(caller.clone()).stringify()
        )),
        Mutation::MutateExtensionState { extension_id, new_state } => Some(format!(
            "Mutate state of extension {extension_id} to {new_state}"
        )),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Exposed mutations / typings
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewHintType {
    RefreshSummon,
    RefreshEquipment,
    ReplaceEquipment,
    SummonZoneFull,
}

impl PreviewHintType {
    pub fn as_str(&self) -> &'static str {
        match self {
            PreviewHintType::RefreshSummon => "REFRESH_SUMMON",
            PreviewHintType::RefreshEquipment => "REFRESH_EQUIPMENT",
            PreviewHintType::ReplaceEquipment => "REPLACE_EQUIPMENT",
            PreviewHintType::SummonZoneFull => "SUMMON_ZONE_FULL",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PbSkillType {
    Normal,
    Elemental,
    Burst,
    Technique,
    CharacterPassive,
    TriggeredFromItsAttachment,
    Triggered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PbHealKind {
    NotAHeal,
    Common,
    ImmuneDefeated,
    Revive,
    Distribution,
    IncreaseMaxHealth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchActiveFromAction {
    None,
    Fast,
    Slow,
}

#[derive(Clone)]
pub enum ExposedMutation {
    Damage {
        damage_type: DamageType,
        source_id: i64,
        source_definition_id: u32,
        value: i32,
        target_id: i64,
        target_definition_id: u32,
        is_skill_main_damage: bool,
        reaction_type: Option<Reaction>,
        cause_defeated: bool,
        old_aura: Aura,
        new_aura: Aura,
        old_health: i32,
        new_health: i32,
        heal_kind: PbHealKind,
    },
    ApplyAura {
        element_type: DamageType,
        target_id: i64,
        target_definition_id: u32,
        reaction_type: Option<Reaction>,
        old_aura: Aura,
        new_aura: Aura,
    },
    PreviewHint {
        who: u8,
        hint_type: PreviewHintType,
    },
    SwitchActive {
        who: u8,
        character_id: i64,
        character_definition_id: u32,
        via_skill_definition_id: Option<i64>,
        from_action: SwitchActiveFromAction,
    },
    SkillUsed {
        who: u8,
        caller_id: i64,
        caller_definition_id: u32,
        skill_definition_id: i64,
        skill_type: PbSkillType,
        triggered_on: String,
    },
    HandleEvent {
        is_close: bool,
        event_name: String,
    },
    ChooseActiveDone {
        who: u8,
        character_id: i64,
        character_definition_id: u32,
    },
}

// ---------------------------------------------------------------------------
// Skills / actions / events / requests (base/skill.ts)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolutionMode {
    Normal,
    Precalculate,
    Preview,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnerType {
    Character,
    Attachment,
    Extension,
    Entity(String),
}

impl OwnerType {
    pub fn is_character(&self) -> bool {
        matches!(self, OwnerType::Character)
    }
    pub fn is_attachment(&self) -> bool {
        matches!(self, OwnerType::Attachment)
    }
    pub fn as_str(&self) -> &str {
        match self {
            OwnerType::Character => "character",
            OwnerType::Attachment => "attachment",
            OwnerType::Extension => "extension",
            OwnerType::Entity(t) => t.as_str(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillType {
    Normal,
    Elemental,
    Burst,
    Technique,
    PlayCard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommonSkillType {
    Normal,
    Elemental,
    Burst,
    Technique,
}

impl SkillType {
    pub fn common(&self) -> Option<CommonSkillType> {
        match self {
            SkillType::Normal => Some(CommonSkillType::Normal),
            SkillType::Elemental => Some(CommonSkillType::Elemental),
            SkillType::Burst => Some(CommonSkillType::Burst),
            SkillType::Technique => Some(CommonSkillType::Technique),
            SkillType::PlayCard => None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            SkillType::Normal => "normal",
            SkillType::Elemental => "elemental",
            SkillType::Burst => "burst",
            SkillType::Technique => "technique",
            SkillType::PlayCard => "playCard",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EventName {
    OnRoundBegin,
    OnRoundEnd,
    ModifyRoll,
    OnActionPhase,
    OnEndPhase,
    ReplaceAction,
    OnBeforeAction,
    ModifyAction0,
    ModifyAction1,
    ModifyAction2,
    ModifyAction3,
    ModifyAction4,
    OnAction,
    OnBeforeUseSkill,
    OnUseSkill,
    OnBeforePlayCard,
    OnPlayCard,
    OnDeclareEnd,
    OnSwitchActive,
    OnReaction,
    OnGenerateDice,
    ModifyChangeVariable,
    OnChangeVariable,
    OnSelectCard,
    OnSelectOption,
    OnAdventure,
    ModifyDamage0,
    ModifyDamage1,
    ModifyDamage2,
    ModifyDamage3,
    ModifyHeal0,
    ModifyHeal1,
    ModifyReaction,
    OnDamageOrHeal,
    OnEnter,
    OnDispose,
    ModifyZeroHealth,
    OnEntrySettled,
    OnCustomEvent,
    OnCustomEventInline,
}

impl EventName {
    pub fn as_str(&self) -> &'static str {
        match self {
            EventName::OnRoundBegin => "onRoundBegin",
            EventName::OnRoundEnd => "onRoundEnd",
            EventName::ModifyRoll => "modifyRoll",
            EventName::OnActionPhase => "onActionPhase",
            EventName::OnEndPhase => "onEndPhase",
            EventName::ReplaceAction => "replaceAction",
            EventName::OnBeforeAction => "onBeforeAction",
            EventName::ModifyAction0 => "modifyAction0",
            EventName::ModifyAction1 => "modifyAction1",
            EventName::ModifyAction2 => "modifyAction2",
            EventName::ModifyAction3 => "modifyAction3",
            EventName::ModifyAction4 => "modifyAction4",
            EventName::OnAction => "onAction",
            EventName::OnBeforeUseSkill => "onBeforeUseSkill",
            EventName::OnUseSkill => "onUseSkill",
            EventName::OnBeforePlayCard => "onBeforePlayCard",
            EventName::OnPlayCard => "onPlayCard",
            EventName::OnDeclareEnd => "onDeclareEnd",
            EventName::OnSwitchActive => "onSwitchActive",
            EventName::OnReaction => "onReaction",
            EventName::OnGenerateDice => "onGenerateDice",
            EventName::ModifyChangeVariable => "modifyChangeVariable",
            EventName::OnChangeVariable => "onChangeVariable",
            EventName::OnSelectCard => "onSelectCard",
            EventName::OnSelectOption => "onSelectOption",
            EventName::OnAdventure => "onAdventure",
            EventName::ModifyDamage0 => "modifyDamage0",
            EventName::ModifyDamage1 => "modifyDamage1",
            EventName::ModifyDamage2 => "modifyDamage2",
            EventName::ModifyDamage3 => "modifyDamage3",
            EventName::ModifyHeal0 => "modifyHeal0",
            EventName::ModifyHeal1 => "modifyHeal1",
            EventName::ModifyReaction => "modifyReaction",
            EventName::OnDamageOrHeal => "onDamageOrHeal",
            EventName::OnEnter => "onEnter",
            EventName::OnDispose => "onDispose",
            EventName::ModifyZeroHealth => "modifyZeroHealth",
            EventName::OnEntrySettled => "onEntrySettled",
            EventName::OnCustomEvent => "onCustomEvent",
            EventName::OnCustomEventInline => "onCustomEventInline",
        }
    }

    pub fn is_inline(&self) -> bool {
        matches!(
            self,
            EventName::OnCustomEventInline
                | EventName::ModifyDamage0
                | EventName::ModifyDamage1
                | EventName::ModifyDamage2
                | EventName::ModifyDamage3
                | EventName::ModifyHeal0
                | EventName::ModifyHeal1
                | EventName::ModifyChangeVariable
                | EventName::ModifyReaction
                | EventName::ModifyZeroHealth
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RequestName {
    RequestSwitchHands,
    RequestSelectCard,
    RequestSelectOption,
    RequestAdventure,
    RequestReroll,
    RequestUseSkill,
    RequestPlayCard,
    RequestTriggerEndPhaseSkill,
}

impl RequestName {
    pub fn as_str(&self) -> &'static str {
        match self {
            RequestName::RequestSwitchHands => "requestSwitchHands",
            RequestName::RequestSelectCard => "requestSelectCard",
            RequestName::RequestSelectOption => "requestSelectOption",
            RequestName::RequestAdventure => "requestAdventure",
            RequestName::RequestReroll => "requestReroll",
            RequestName::RequestUseSkill => "requestUseSkill",
            RequestName::RequestPlayCard => "requestPlayCard",
            RequestName::RequestTriggerEndPhaseSkill => "requestTriggerEndPhaseSkill",
        }
    }
}

pub type SkillInfoRef = Arc<SkillInfo>;
pub type SkillActionFn = dyn Fn(
        &PrimitiveOperations,
        &SkillInfo,
        &mut SkillArg,
    ) -> Result<(), EngineError>;
pub type SkillFilterFn = dyn Fn(
        &PrimitiveOperations,
        &SkillInfo,
        &mut SkillArg,
    ) -> Result<bool, EngineError>;
pub type InitiativeTargetGetterFn = dyn Fn(
        &PrimitiveOperations,
        &SkillInfo,
    ) -> Result<Vec<InitiativeSkillEventArg>, EngineError>;

#[derive(Clone)]
pub struct InitiativeSkillConfig {
    pub required_cost: DiceRequirement,
    pub computed_cost_size: i32,
    pub computed_dice_cost_size: i32,
    pub get_target: Arc<InitiativeTargetGetterFn>,
    /// Whether using the skill grants 1 energy. (TS `gainEnergy`)
    pub gain_energy: bool,
    pub should_fast: bool,
    pub always_charged: bool,
    pub always_plunging: bool,
    pub hidden: bool,
    pub omit_events: bool,
}

#[derive(Clone)]
pub enum TriggerOn {
    Initiative,
    Event(EventName),
}

impl TriggerOn {
    pub fn as_str(&self) -> &str {
        match self {
            TriggerOn::Initiative => "initiative",
            TriggerOn::Event(e) => e.as_str(),
        }
    }
    pub fn is_event(&self, name: EventName) -> bool {
        matches!(self, TriggerOn::Event(e) if *e == name)
    }
}

#[derive(Clone)]
pub struct SkillDefinition {
    pub owner_type: OwnerType,
    pub skill_type: Option<SkillType>,
    pub id: u32,
    pub action: Arc<SkillActionFn>,
    pub filter: Arc<SkillFilterFn>,
    pub usage_per_round_variable_name: Option<String>,
    pub trigger_on: TriggerOn,
    pub initiative_skill_config: Option<InitiativeSkillConfig>,
}

impl SkillDefinition {
    pub fn is_initiative(&self) -> bool {
        matches!(self.trigger_on, TriggerOn::Initiative)
    }
}

#[derive(Clone)]
pub struct SkillInfo {
    pub caller: AnyState,
    pub definition: Arc<SkillDefinition>,
    pub request_by: Option<SkillInfoRef>,
}

pub type InitiativeSkillInfo = SkillInfo;
pub type PlayCardSkillInfo = SkillInfo;

#[derive(Clone)]
pub struct CallerAndTriggeredSkill {
    pub caller: AnyState,
    pub skill: Arc<SkillDefinition>,
}

#[derive(Clone)]
pub struct CallerAndInitiativeSkill {
    pub caller: AnyState,
    pub skill: Arc<SkillDefinition>,
}

pub fn is_character_initiative_skill(skill: &SkillInfo, allow_technique: bool) -> bool {
    if !matches!(skill.definition.trigger_on, TriggerOn::Initiative) {
        return false;
    }
    match skill.definition.skill_type {
        Some(SkillType::Normal) | Some(SkillType::Elemental) | Some(SkillType::Burst) => true,
        Some(SkillType::Technique) => allow_technique,
        _ => false,
    }
}

#[derive(Clone)]
pub struct InitiativeSkillEventArg {
    pub targets: Vec<AnyState>,
}

#[derive(Clone)]
pub enum SkillArg {
    Event(EventArg),
    Initiative(InitiativeSkillEventArg),
}

impl SkillArg {
    pub fn set_current_skill_info(&mut self, info: SkillInfoRef) {
        if let SkillArg::Event(arg) = self {
            arg.base.current_skill_info = Some(info);
        }
    }
    pub fn current_skill_info(&self) -> Option<&SkillInfoRef> {
        match self {
            SkillArg::Event(arg) => arg.base.current_skill_info.as_ref(),
            SkillArg::Initiative(_) => None,
        }
    }
    pub fn as_event(&self) -> Option<&EventArg> {
        match self {
            SkillArg::Event(arg) => Some(arg),
            _ => None,
        }
    }
    pub fn as_event_mut(&mut self) -> Option<&mut EventArg> {
        match self {
            SkillArg::Event(arg) => Some(arg),
            _ => None,
        }
    }
    pub fn as_initiative(&self) -> Option<&InitiativeSkillEventArg> {
        match self {
            SkillArg::Initiative(arg) => Some(arg),
            _ => None,
        }
    }
    pub fn to_string_impl(&self) -> String {
        match self {
            SkillArg::Event(arg) => arg.to_string_impl(),
            SkillArg::Initiative(arg) => format!(
                "targets: [{}]",
                arg.targets
                    .iter()
                    .map(|t| t.stringify())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
}

// ---------------------------------------------------------------------------
// Damage / heal / reactions
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct DamageInfo {
    pub damage_type: DamageType,
    pub value: i32,
    pub source: AnyState,
    pub via: SkillInfoRef,
    pub target: CharacterState,
    pub target_aura: Aura,
    pub from_reaction: Option<Reaction>,
    pub enabled_lunar_reactions: Vec<Reaction>,
}

impl DamageInfo {
    /// TS field name alias.
    pub fn type_(&self) -> DamageType {
        self.damage_type
    }
}

#[derive(Clone)]
pub struct RecordedDamage {
    pub damage_type: DamageType,
    pub value: i32,
    pub source: AnyState,
    pub via: SkillInfoRef,
    pub target: CharacterState,
    pub target_aura: Aura,
    pub from_reaction: Option<Reaction>,
    pub enabled_lunar_reactions: Vec<Reaction>,
    pub reaction: Option<Reaction>,
    pub new_health: i32,
    pub new_aura: Aura,
    pub is_skill_main_damage: bool,
    pub log: String,
}

pub fn recorded_from_damage(
    damage: &DamageInfo,
    reaction: Option<Reaction>,
    new_health: i32,
    new_aura: Aura,
    is_skill_main_damage: bool,
    log: String,
) -> RecordedDamage {
    RecordedDamage {
        damage_type: damage.damage_type,
        value: damage.value,
        source: damage.source.clone(),
        via: damage.via.clone(),
        target: damage.target.clone(),
        target_aura: damage.target_aura,
        from_reaction: damage.from_reaction,
        enabled_lunar_reactions: damage.enabled_lunar_reactions.clone(),
        reaction,
        new_health,
        new_aura,
        is_skill_main_damage,
        log,
    }
}

#[derive(Clone, Default)]
pub struct RecordedDamageSet {
    pub damages: Vec<RecordedDamage>,
    pub total_value: i32,
    pub cause_defeated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealKind {
    Common,
    ImmuneDefeated,
    Revive,
    Distribution,
    IncreaseMaxHealth,
}

impl HealKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            HealKind::Common => "common",
            HealKind::ImmuneDefeated => "immuneDefeated",
            HealKind::Revive => "revive",
            HealKind::Distribution => "distribution",
            HealKind::IncreaseMaxHealth => "increaseMaxHealth",
        }
    }
    pub fn is_fixed(&self) -> bool {
        matches!(self, HealKind::ImmuneDefeated | HealKind::Revive)
    }
}

pub fn expose_heal_kind(kind: HealKind) -> PbHealKind {
    match kind {
        HealKind::Common => PbHealKind::Common,
        HealKind::ImmuneDefeated => PbHealKind::ImmuneDefeated,
        HealKind::Revive => PbHealKind::Revive,
        HealKind::Distribution => PbHealKind::Distribution,
        HealKind::IncreaseMaxHealth => PbHealKind::IncreaseMaxHealth,
    }
}

#[derive(Clone)]
pub struct HealInfo {
    pub id: i64,
    pub damage_type: DamageType, // always DamageType::Heal (TS `type`)
    pub cancelled: bool,
    pub expected_value: i32,
    pub value: i32,
    pub heal_kind: HealKind,
    pub source: AnyState,
    pub via: SkillInfoRef,
    pub target: CharacterState,
    pub log: Option<String>,
}

impl HealInfo {
    pub fn type_(&self) -> DamageType {
        self.damage_type
    }
}

#[derive(Clone)]
pub struct ReactionInfo {
    pub reaction_type: Reaction,
    pub via: SkillInfoRef,
    pub target: CharacterState,
    pub from_damage: Option<DamageInfo>,
}

#[derive(Clone)]
pub struct ImmuneInfo {
    pub skill: SkillInfoRef,
}

#[derive(Clone)]
pub struct SwitchActiveInfo {
    pub who: u8,
    pub from: Option<CharacterState>,
    pub via: Option<SkillInfoRef>,
    pub to: CharacterState,
    pub from_reaction: bool,
    pub fast: Option<bool>,
}

// ---------------------------------------------------------------------------
// Actions
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionValidity {
    Valid,
    Invalid,
}

#[derive(Clone)]
pub struct UseSkillInfo {
    pub who: u8,
    pub skill: SkillInfoRef,
    pub targets: Vec<AnyState>,
    pub main_damage_target_id: Option<i64>,
    pub original_cost: DiceRequirement,
    pub cost: DiceRequirement,
    pub original_fast: bool,
    pub fast: bool,
    pub validity: ActionValidity,
    pub auto_selected_dice: Vec<DiceType>,
    pub log: Option<String>,
    pub preview: Vec<serde_json::Value>,
}

#[derive(Clone)]
pub struct PlayCardInfo {
    pub who: u8,
    pub skill: SkillInfoRef,
    pub targets: Vec<AnyState>,
    pub will_be_effectless: bool,
    pub original_cost: DiceRequirement,
    pub cost: DiceRequirement,
    pub original_fast: bool,
    pub fast: bool,
    pub validity: ActionValidity,
    pub auto_selected_dice: Vec<DiceType>,
    pub log: Option<String>,
    pub preview: Vec<serde_json::Value>,
}

#[derive(Clone)]
pub struct ElementalTuningInfo {
    pub who: u8,
    pub card: EntityState,
    pub result: DiceType,
    pub allow_tuning_any_dice: bool,
}

#[derive(Clone)]
pub struct DeclareEndInfo {
    pub who: u8,
}

#[derive(Clone)]
pub enum ActionInfo {
    UseSkill(UseSkillInfo),
    PlayCard(PlayCardInfo),
    SwitchActive(SwitchActiveInfo),
    ElementalTuning(ElementalTuningInfo),
    DeclareEnd(DeclareEndInfo),
}

impl ActionInfo {
    pub fn who(&self) -> u8 {
        match self {
            ActionInfo::UseSkill(a) => a.who,
            ActionInfo::PlayCard(a) => a.who,
            ActionInfo::SwitchActive(a) => a.who,
            ActionInfo::ElementalTuning(a) => a.who,
            ActionInfo::DeclareEnd(a) => a.who,
        }
    }
    pub fn type_name(&self) -> &'static str {
        match self {
            ActionInfo::UseSkill(_) => "useSkill",
            ActionInfo::PlayCard(_) => "playCard",
            ActionInfo::SwitchActive(_) => "switchActive",
            ActionInfo::ElementalTuning(_) => "elementalTuning",
            ActionInfo::DeclareEnd(_) => "declareEnd",
        }
    }
}

#[derive(Clone)]
pub struct VariableValueChangeInfo {
    pub var_name: String,
    pub old_value: i32,
    pub diff_value: i32,
    pub new_value: i32,
    pub direction: ChangeDirection,
    pub cancelled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeDirection {
    Increase,
    Decrease,
}

impl ChangeDirection {
    pub fn as_str(&self) -> &'static str {
        match self {
            ChangeDirection::Increase => "increase",
            ChangeDirection::Decrease => "decrease",
        }
    }
}

#[derive(Clone)]
pub struct SelectOption {
    pub key: String,
    pub text: String,
    pub title: Option<String>,
    pub image: Option<String>,
    pub ui_type: i32,
}

#[derive(Clone)]
pub enum PlayCardTarget {
    Targets(Vec<AnyState>),
    SkipIfRequired,
    First,
    Random,
}

#[derive(Clone)]
pub enum SelectCardInfo {
    CreateHandCard { cards: Vec<EntityDefinition> },
    CreateEntity { cards: Vec<EntityDefinition> },
    RequestPlayCard {
        cards: Vec<EntityDefinition>,
        target: PlayCardTarget,
    },
}

impl SelectCardInfo {
    pub fn cards(&self) -> &[EntityDefinition] {
        match self {
            SelectCardInfo::CreateHandCard { cards } => cards,
            SelectCardInfo::CreateEntity { cards } => cards,
            SelectCardInfo::RequestPlayCard { cards, .. } => cards,
        }
    }
}

#[derive(Clone)]
pub struct PlayCardRequestOption {
    pub target: PlayCardTarget,
    pub via_select: bool,
}

#[derive(Clone)]
pub enum RequestArg {
    SwitchHands {
        via: SkillInfoRef,
        who: u8,
    },
    SelectCard {
        via: SkillInfoRef,
        who: u8,
        info: SelectCardInfo,
    },
    SelectOption {
        via: SkillInfoRef,
        who: u8,
        prompt: String,
        options: Vec<SelectOption>,
    },
    Adventure {
        via: SkillInfoRef,
        who: u8,
    },
    Reroll {
        via: SkillInfoRef,
        who: u8,
        times: i32,
    },
    UseSkill {
        via: SkillInfoRef,
        who: u8,
        requesting_skill_id: u32,
    },
    PlayCard {
        via: SkillInfoRef,
        who: u8,
        card: EntityState,
        request_option: PlayCardRequestOption,
    },
    TriggerEndPhaseSkill {
        via: SkillInfoRef,
        who: u8,
        requested_entity: EntityState,
    },
}

impl RequestArg {
    pub fn via(&self) -> &SkillInfoRef {
        match self {
            RequestArg::SwitchHands { via, .. }
            | RequestArg::SelectCard { via, .. }
            | RequestArg::SelectOption { via, .. }
            | RequestArg::Adventure { via, .. }
            | RequestArg::Reroll { via, .. }
            | RequestArg::UseSkill { via, .. }
            | RequestArg::PlayCard { via, .. }
            | RequestArg::TriggerEndPhaseSkill { via, .. } => via,
        }
    }
    pub fn who(&self) -> u8 {
        match self {
            RequestArg::SwitchHands { who, .. }
            | RequestArg::SelectCard { who, .. }
            | RequestArg::SelectOption { who, .. }
            | RequestArg::Adventure { who, .. }
            | RequestArg::Reroll { who, .. }
            | RequestArg::UseSkill { who, .. }
            | RequestArg::PlayCard { who, .. }
            | RequestArg::TriggerEndPhaseSkill { who, .. } => *who,
        }
    }
}

#[derive(Clone)]
pub enum EventOrRequest {
    Event { name: EventName, arg: EventArg },
    Request { name: RequestName, arg: RequestArg },
}

impl EventOrRequest {
    pub fn event(name: EventName, arg: EventArg) -> Self {
        EventOrRequest::Event { name, arg }
    }
    pub fn request(name: RequestName, arg: RequestArg) -> Self {
        EventOrRequest::Request { name, arg }
    }
    pub fn name_str(&self) -> &'static str {
        match self {
            EventOrRequest::Event { name, .. } => name.as_str(),
            EventOrRequest::Request { name, .. } => name.as_str(),
        }
    }
    pub fn as_event(&self) -> Option<(EventName, &EventArg)> {
        match self {
            EventOrRequest::Event { name, arg } => Some((*name, arg)),
            _ => None,
        }
    }
    pub fn as_request(&self) -> Option<(RequestName, &RequestArg)> {
        match self {
            EventOrRequest::Request { name, arg } => Some((*name, arg)),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Event args
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct EventArgBase {
    pub on_time_state: GameState,
    pub current_skill_info: Option<SkillInfoRef>,
}

#[derive(Clone)]
pub struct ModifyRollEventArgData {
    pub who: u8,
    pub fixed_dice: Vec<DiceType>,
    pub extra_reroll_count: i32,
    pub log: String,
}

#[derive(Clone)]
pub struct DamageEventArgData {
    pub who: u8,
    pub target: CharacterState,
    pub damage_set: RecordedDamageSet,
}

#[derive(Clone)]
pub struct HealEventArgData {
    pub who: u8,
    pub source_who: u8,
    pub heal_info: HealInfo,
}

#[derive(Clone)]
pub struct ModifyDamageEventArgData {
    pub who: u8,
    pub source_who: u8,
    pub target: CharacterState,
    pub damage_info: DamageInfo,
    pub new_damage_type: Option<DamageType>,
    pub increased: i32,
    pub multiplied: Option<i32>,
    pub divider: i32,
    pub decreased: i32,
    pub log: String,
}

impl ModifyDamageEventArgData {
    pub fn new(state: &GameState, damage_info: DamageInfo) -> Self {
        let who = get_entity_area(state, damage_info.target.id)
            .map(|a| area_who(&a))
            .unwrap_or(0);
        let source_who = get_entity_area(state, damage_info.source.id())
            .map(|a| area_who(&a))
            .unwrap_or(0);
        Self {
            who,
            source_who,
            target: damage_info.target.clone(),
            damage_info,
            new_damage_type: None,
            increased: 0,
            multiplied: None,
            divider: 1,
            decreased: 0,
            log: String::new(),
        }
    }

    pub fn get_damage_info(&self) -> DamageInfo {
        let ty = self.new_damage_type.unwrap_or(self.damage_info.damage_type);
        let mut value = self.damage_info.value + self.increased;
        let multiplier = (self.multiplied.unwrap_or(1) as f64) / (self.divider as f64);
        value = ((value as f64) * multiplier).ceil() as i32;
        value = (value - self.decreased).max(0);
        let mut info = self.damage_info.clone();
        info.damage_type = ty;
        info.value = value;
        info
    }

    pub fn get_reaction(&self) -> Option<Reaction> {
        let info = &self.damage_info;
        let ty = self.new_damage_type.unwrap_or(info.damage_type);
        get_reaction_typed(
            info.target_aura,
            ty,
            &info.enabled_lunar_reactions,
        )
        .1
    }

    pub fn increase_damage_by_reaction(&mut self) -> Option<Reaction> {
        let reaction = self.get_reaction();
        if let Some(r) = reaction {
            match r {
                Reaction::Melt
                | Reaction::Vaporize
                | Reaction::Overloaded => {
                    self.increased += 2;
                    self.log += &format!("Reaction ({r:?}) increase damage by 2\n");
                }
                Reaction::Superconduct
                | Reaction::ElectroCharged
                | Reaction::Frozen
                | Reaction::CrystallizeCryo
                | Reaction::CrystallizeHydro
                | Reaction::CrystallizePyro
                | Reaction::CrystallizeElectro
                | Reaction::Burning
                | Reaction::Bloom
                | Reaction::Quicken
                | Reaction::LunarBloom
                | Reaction::LunarCrystallizeHydro => {
                    self.increased += 1;
                    self.log += &format!("Reaction ({r:?}) increase damage by 1");
                }
                _ => {}
            }
        }
        reaction
    }
}

#[derive(Clone)]
pub struct ModifyHealEventArgData {
    pub who: u8,
    pub source_who: u8,
    pub heal_info: HealInfo,
    pub increased: i32,
    pub decreased: i32,
    pub cancelled: bool,
    pub log: String,
}

impl ModifyHealEventArgData {
    pub fn new(state: &GameState, heal_info: HealInfo) -> Self {
        let who = get_entity_area(state, heal_info.target.id)
            .map(|a| area_who(&a))
            .unwrap_or(0);
        let source_who = get_entity_area(state, heal_info.source.id())
            .map(|a| area_who(&a))
            .unwrap_or(0);
        let log = heal_info.log.clone().unwrap_or_default();
        Self {
            who,
            source_who,
            heal_info,
            increased: 0,
            decreased: 0,
            cancelled: false,
            log,
        }
    }

    pub fn modifiable(&self) -> bool {
        !self.heal_info.heal_kind.is_fixed()
    }

    pub fn get_heal_info(&self) -> HealInfo {
        let base = &self.heal_info;
        let expected_value =
            ((base.expected_value + self.increased - self.decreased) as f64).ceil() as i32;
        let expected_value = expected_value.max(0);
        let target_loss = get_int_var(&base.target.variables, "maxHealth")
            - get_int_var(&base.target.variables, "health");
        let value = expected_value.min(target_loss);
        let mut info = base.clone();
        info.expected_value = expected_value;
        info.value = value;
        info.cancelled = self.cancelled;
        info.log = Some(self.log.clone());
        info
    }
}

#[derive(Clone)]
pub struct ReactionEventArgData {
    pub who: u8,
    pub caller_area: EntityArea,
    pub reaction_info: ReactionInfo,
}

#[derive(Clone)]
pub struct ModifyReactionEventArgData {
    pub who: u8,
    pub caller_area: EntityArea,
    pub reaction_info: ReactionInfo,
    pub where_: &'static str,
    pub here: &'static str,
    pub cancel_apply_aura: bool,
    pub cancel_core_effects: bool,
}

impl ModifyReactionEventArgData {
    pub fn new(state: &GameState, reaction_info: ReactionInfo) -> Self {
        let who = get_entity_area(state, reaction_info.target.id)
            .map(|a| area_who(&a))
            .unwrap_or(0);
        let caller_area = get_entity_area(state, reaction_info.via.caller.id())
            .unwrap_or(EntityArea::Characters { who, character_id: 0 });
        let via_who = area_who(&caller_area);
        let (where_, here) = if via_who == who {
            ("my", "opp")
        } else {
            ("opp", "my")
        };
        Self {
            who,
            caller_area,
            reaction_info,
            where_,
            here,
            cancel_apply_aura: false,
            cancel_core_effects: false,
        }
    }
}

#[derive(Clone)]
pub struct SwitchActiveEventArgData {
    pub who: u8,
    pub switch_info: SwitchActiveInfo,
}

#[derive(Clone)]
pub struct UseSkillEventArgData {
    pub who: u8,
    pub caller_area: EntityArea,
    pub skill_info: SkillInfoRef,
}

#[derive(Clone)]
pub struct EntityEventArgData {
    pub entity: AnyState,
    pub area: EntityArea,
    pub who: u8,
}

#[derive(Clone)]
pub struct EnterEventArgData {
    pub new_state: AnyState,
    pub overridden: Option<AnyState>,
}

#[derive(Clone)]
pub struct DisposeEventArgData {
    pub entity: AnyState,
    pub reason: RemoveEntityReason,
    pub from: EntityArea,
    pub via: Option<SkillInfoRef>,
    pub area: EntityArea,
    pub who: u8,
}

#[derive(Clone)]
pub struct EntrySettledEventArgData {
    pub entity: AnyState,
    pub is_battle_begin: bool,
    pub from_drawn: bool,
    pub overflowed: bool,
    pub area: EntityArea,
    pub who: u8,
}

#[derive(Clone)]
pub struct GenerateDiceEventArgData {
    pub who: u8,
    pub via: SkillInfoRef,
    pub dice: DiceType,
}

#[derive(Clone)]
pub struct VariableEventArgData {
    pub entity: AnyState,
    pub area: EntityArea,
    pub who: u8,
    pub info: VariableValueChangeInfo,
    pub cancelled: bool,
}

#[derive(Clone)]
pub struct SelectCardEventArgData {
    pub who: u8,
    pub select_info: SelectCardInfo,
}

#[derive(Clone)]
pub struct SelectOptionEventArgData {
    pub who: u8,
    pub via: SkillInfoRef,
    pub prompt: String,
    pub options: Vec<SelectOption>,
    pub selected_index: usize,
}

impl SelectOptionEventArgData {
    pub fn selected_key(&self) -> &str {
        &self.options[self.selected_index].key
    }
    pub fn selected_option(&self) -> &str {
        &self.options[self.selected_index].text
    }
}

#[derive(Clone)]
pub struct CustomEventEventArgData {
    pub entity: AnyState,
    pub area: EntityArea,
    pub who: u8,
    pub custom_event: CustomEvent,
    pub arg: serde_json::Value,
}

#[derive(Clone)]
pub struct ZeroHealthEventArgData {
    pub who: u8,
    pub character: CharacterState,
    pub immune_info: Option<ImmuneInfo>,
    pub log: String,
}

#[derive(Clone)]
pub struct ModifyActionEventArgData {
    pub who: u8,
    pub action: ActionInfo,
    pub cost: DiceRequirement,
    pub fast: bool,
    pub log: String,
}

#[derive(Clone)]
pub enum DamageOrHealEventArgData {
    Damage(DamageEventArgData),
    Heal(HealEventArgData),
}

#[derive(Clone)]
pub enum EventArgKind {
    Plain,
    Player { who: u8 },
    ModifyRoll(ModifyRollEventArgData),
    Action { who: u8, action: ActionInfo },
    ModifyAction(ModifyActionEventArgData),
    SwitchActive(SwitchActiveEventArgData),
    UseSkill(UseSkillEventArgData),
    PlayCard { who: u8, play_card_info: PlayCardInfo },
    DamageOrHeal(DamageOrHealEventArgData),
    ModifyDamage(ModifyDamageEventArgData),
    ModifyHeal(ModifyHealEventArgData),
    Reaction(ReactionEventArgData),
    ModifyReaction(ModifyReactionEventArgData),
    Entity(EntityEventArgData),
    Enter(EnterEventArgData),
    Dispose(DisposeEventArgData),
    EntrySettled(EntrySettledEventArgData),
    GenerateDice(GenerateDiceEventArgData),
    BeforeVariable(VariableEventArgData),
    Variable(VariableEventArgData),
    SelectCard(SelectCardEventArgData),
    SelectOption(SelectOptionEventArgData),
    CustomEvent(CustomEventEventArgData),
    ZeroHealth(ZeroHealthEventArgData),
}

#[derive(Clone)]
pub struct EventArg {
    pub base: EventArgBase,
    pub kind: EventArgKind,
}

impl EventArg {
    pub fn new(state: &GameState, kind: EventArgKind) -> Self {
        Self {
            base: EventArgBase {
                on_time_state: state.clone(),
                current_skill_info: None,
            },
            kind,
        }
    }

    pub fn plain(state: &GameState) -> Self {
        Self::new(state, EventArgKind::Plain)
    }

    pub fn player(state: &GameState, who: u8) -> Self {
        Self::new(state, EventArgKind::Player { who })
    }

    pub fn damage(state: &GameState, target: CharacterState, damage_set: RecordedDamageSet) -> Self {
        let who = get_entity_area(state, target.id)
            .map(|a| area_who(&a))
            .unwrap_or(0);
        Self::new(
            state,
            EventArgKind::DamageOrHeal(DamageOrHealEventArgData::Damage(DamageEventArgData {
                who,
                target,
                damage_set,
            })),
        )
    }

    pub fn heal(state: &GameState, heal_info: HealInfo) -> Self {
        let who = get_entity_area(state, heal_info.target.id)
            .map(|a| area_who(&a))
            .unwrap_or(0);
        let source_who = get_entity_area(state, heal_info.source.id())
            .map(|a| area_who(&a))
            .unwrap_or(0);
        Self::new(
            state,
            EventArgKind::DamageOrHeal(DamageOrHealEventArgData::Heal(HealEventArgData {
                who,
                source_who,
                heal_info,
            })),
        )
    }

    pub fn modify_damage(state: &GameState, data: ModifyDamageEventArgData) -> Self {
        Self::new(state, EventArgKind::ModifyDamage(data))
    }

    pub fn modify_heal(state: &GameState, data: ModifyHealEventArgData) -> Self {
        Self::new(state, EventArgKind::ModifyHeal(data))
    }

    pub fn reaction(state: &GameState, reaction_info: ReactionInfo) -> Self {
        let who = get_entity_area(state, reaction_info.target.id)
            .map(|a| area_who(&a))
            .unwrap_or(0);
        let caller_area = get_entity_area(state, reaction_info.via.caller.id())
            .unwrap_or(EntityArea::Characters { who, character_id: 0 });
        Self::new(
            state,
            EventArgKind::Reaction(ReactionEventArgData {
                who,
                caller_area,
                reaction_info,
            }),
        )
    }

    pub fn modify_reaction(state: &GameState, data: ModifyReactionEventArgData) -> Self {
        Self::new(state, EventArgKind::ModifyReaction(data))
    }

    pub fn switch_active(state: &GameState, switch_info: SwitchActiveInfo) -> Self {
        let who = switch_info.who;
        Self::new(
            state,
            EventArgKind::SwitchActive(SwitchActiveEventArgData { who, switch_info }),
        )
    }

    pub fn use_skill(state: &GameState, caller_area: EntityArea, skill_info: SkillInfoRef) -> Self {
        let who = area_who(&caller_area);
        Self::new(
            state,
            EventArgKind::UseSkill(UseSkillEventArgData {
                who,
                caller_area,
                skill_info,
            }),
        )
    }

    pub fn play_card(state: &GameState, play_card_info: PlayCardInfo) -> Self {
        let who = play_card_info.who;
        Self::new(
            state,
            EventArgKind::PlayCard { who, play_card_info },
        )
    }

    pub fn entity(state: &GameState, entity: AnyState) -> Self {
        let area = get_entity_area(state, entity.id()).unwrap_or(EntityArea::CombatStatuses { who: 0 });
        let who = area_who(&area);
        Self::new(
            state,
            EventArgKind::Entity(EntityEventArgData { entity, area, who }),
        )
    }

    pub fn enter(state: &GameState, new_state: AnyState, overridden: Option<AnyState>) -> Self {
        Self::new(
            state,
            EventArgKind::Enter(EnterEventArgData {
                new_state,
                overridden,
            }),
        )
    }

    pub fn dispose(
        state: &GameState,
        entity: AnyState,
        reason: RemoveEntityReason,
        from: EntityArea,
        via: Option<SkillInfoRef>,
    ) -> Self {
        let area = get_entity_area(state, entity.id()).unwrap_or(from.clone());
        let who = area_who(&area);
        Self::new(
            state,
            EventArgKind::Dispose(DisposeEventArgData {
                entity,
                reason,
                from,
                via,
                area,
                who,
            }),
        )
    }

    pub fn entry_settled(
        state: &GameState,
        entity: AnyState,
        is_battle_begin: bool,
    ) -> Self {
        let entry_status = entry_status_of_any(&entity).unwrap_or(EntryStatus::Settled);
        let area = get_entity_area(state, entity.id()).unwrap_or(EntityArea::CombatStatuses { who: 0 });
        let who = area_who(&area);
        let from_drawn = entry_status == EntryStatus::PendingFromDrawn;
        let overflowed = matches!(area, EntityArea::RemovedEntities { .. });
        Self::new(
            state,
            EventArgKind::EntrySettled(EntrySettledEventArgData {
                entity,
                is_battle_begin,
                from_drawn,
                overflowed,
                area,
                who,
            }),
        )
    }

    pub fn generate_dice(state: &GameState, who: u8, via: SkillInfoRef, dice: DiceType) -> Self {
        Self::new(
            state,
            EventArgKind::GenerateDice(GenerateDiceEventArgData { who, via, dice }),
        )
    }

    pub fn before_variable(state: &GameState, entity: AnyState, info: VariableValueChangeInfo) -> Self {
        let area = get_entity_area(state, entity.id()).unwrap_or(EntityArea::CombatStatuses { who: 0 });
        let who = area_who(&area);
        Self::new(
            state,
            EventArgKind::BeforeVariable(VariableEventArgData {
                entity,
                area,
                who,
                info,
                cancelled: false,
            }),
        )
    }

    pub fn variable(state: &GameState, entity: AnyState, info: VariableValueChangeInfo) -> Self {
        let area = get_entity_area(state, entity.id()).unwrap_or(EntityArea::CombatStatuses { who: 0 });
        let who = area_who(&area);
        Self::new(
            state,
            EventArgKind::Variable(VariableEventArgData {
                entity,
                area,
                who,
                info,
                cancelled: false,
            }),
        )
    }

    pub fn select_card(state: &GameState, who: u8, select_info: SelectCardInfo) -> Self {
        Self::new(
            state,
            EventArgKind::SelectCard(SelectCardEventArgData { who, select_info }),
        )
    }

    pub fn select_option(
        state: &GameState,
        who: u8,
        via: SkillInfoRef,
        prompt: String,
        options: Vec<SelectOption>,
        selected_index: usize,
    ) -> Self {
        Self::new(
            state,
            EventArgKind::SelectOption(SelectOptionEventArgData {
                who,
                via,
                prompt,
                options,
                selected_index,
            }),
        )
    }

    pub fn custom_event(
        state: &GameState,
        entity: AnyState,
        custom_event: CustomEvent,
        arg: serde_json::Value,
    ) -> Self {
        let area = get_entity_area(state, entity.id()).unwrap_or(EntityArea::CombatStatuses { who: 0 });
        let who = area_who(&area);
        Self::new(
            state,
            EventArgKind::CustomEvent(CustomEventEventArgData {
                entity,
                area,
                who,
                custom_event,
                arg,
            }),
        )
    }

    pub fn zero_health(state: &GameState, character: CharacterState) -> Self {
        let who = get_entity_area(state, character.id)
            .map(|a| area_who(&a))
            .unwrap_or(0);
        Self::new(
            state,
            EventArgKind::ZeroHealth(ZeroHealthEventArgData {
                who,
                character,
                immune_info: None,
                log: String::new(),
            }),
        )
    }

    pub fn who(&self) -> Option<u8> {
        match &self.kind {
            EventArgKind::Player { who }
            | EventArgKind::Action { who, .. }
            | EventArgKind::ModifyAction(ModifyActionEventArgData { who, .. })
            | EventArgKind::PlayCard { who, .. } => Some(*who),
            EventArgKind::ModifyRoll(d) => Some(d.who),
            EventArgKind::SwitchActive(d) => Some(d.who),
            EventArgKind::UseSkill(d) => Some(d.who),
            EventArgKind::DamageOrHeal(DamageOrHealEventArgData::Damage(d)) => Some(d.who),
            EventArgKind::DamageOrHeal(DamageOrHealEventArgData::Heal(d)) => Some(d.who),
            EventArgKind::ModifyDamage(d) => Some(d.who),
            EventArgKind::ModifyHeal(d) => Some(d.who),
            EventArgKind::Reaction(d) => Some(d.who),
            EventArgKind::ModifyReaction(d) => Some(d.who),
            EventArgKind::Entity(d) => Some(d.who),
            EventArgKind::Dispose(d) => Some(d.who),
            EventArgKind::EntrySettled(d) => Some(d.who),
            EventArgKind::GenerateDice(d) => Some(d.who),
            EventArgKind::BeforeVariable(d) => Some(d.who),
            EventArgKind::Variable(d) => Some(d.who),
            EventArgKind::SelectCard(d) => Some(d.who),
            EventArgKind::SelectOption(d) => Some(d.who),
            EventArgKind::CustomEvent(d) => Some(d.who),
            EventArgKind::ZeroHealth(d) => Some(d.who),
            EventArgKind::Enter(EnterEventArgData { new_state, .. }) => {
                get_entity_area(&self.base.on_time_state, new_state.id())
                    .ok()
                    .map(|a| area_who(&a))
            }
            EventArgKind::Plain => None,
        }
    }

    pub fn is_damage(&self) -> bool {
        matches!(
            self.kind,
            EventArgKind::DamageOrHeal(DamageOrHealEventArgData::Damage(_))
        )
    }
    pub fn is_heal(&self) -> bool {
        matches!(
            self.kind,
            EventArgKind::DamageOrHeal(DamageOrHealEventArgData::Heal(_))
        )
    }
    pub fn as_damage(&self) -> Option<&DamageEventArgData> {
        match &self.kind {
            EventArgKind::DamageOrHeal(DamageOrHealEventArgData::Damage(d)) => Some(d),
            _ => None,
        }
    }
    pub fn as_heal(&self) -> Option<&HealEventArgData> {
        match &self.kind {
            EventArgKind::DamageOrHeal(DamageOrHealEventArgData::Heal(d)) => Some(d),
            _ => None,
        }
    }

    pub fn cancel_variable(&mut self) {
        if let EventArgKind::BeforeVariable(d) = &mut self.kind {
            d.cancelled = true;
            d.info.cancelled = true;
        }
    }
    pub fn before_variable_result(&self) -> Option<(VariableValueChangeInfo, bool)> {
        match &self.kind {
            EventArgKind::BeforeVariable(d) => {
                let mut info = d.info.clone();
                info.cancelled = d.cancelled;
                Some((info, d.cancelled))
            }
            _ => None,
        }
    }

    pub fn cancel_heal(&mut self) {
        if let EventArgKind::ModifyHeal(d) = &mut self.kind {
            d.log += &format!(
                "{} cancel the heal.\n",
                caller_to_string(&self.base.current_skill_info)
            );
            d.cancelled = true;
        }
    }
    pub fn decrease_heal(&mut self, value: i32) {
        if let EventArgKind::ModifyHeal(d) = &mut self.kind {
            if d.cancelled {
                return;
            }
            d.log += &format!(
                "{} decrease heal by {value}.\n",
                caller_to_string(&self.base.current_skill_info)
            );
            d.decreased += value;
        }
    }
    pub fn heal_info(&self) -> Option<HealInfo> {
        match &self.kind {
            EventArgKind::ModifyHeal(d) => Some(d.get_heal_info()),
            EventArgKind::DamageOrHeal(DamageOrHealEventArgData::Heal(d)) => Some(d.heal_info.clone()),
            _ => None,
        }
    }

    pub fn change_damage_type(&mut self, ty: DamageType) {
        if let EventArgKind::ModifyDamage(d) = &mut self.kind {
            d.log += &format!(
                "{} change damage type from [damage:{:?}] to [damage:{:?}].\n",
                caller_to_string(&self.base.current_skill_info),
                d.get_damage_info().damage_type,
                ty
            );
            d.new_damage_type = Some(ty);
        }
    }
    pub fn increase_damage(&mut self, value: i32) {
        if let EventArgKind::ModifyDamage(d) = &mut self.kind {
            d.log += &format!(
                "{} increase damage by {value}.\n",
                caller_to_string(&self.base.current_skill_info)
            );
            d.increased += value;
        }
    }
    pub fn multiply_damage(&mut self, multiplier: i32) {
        if let EventArgKind::ModifyDamage(d) = &mut self.kind {
            d.log += &format!(
                "{} multiply damage by {multiplier}.\n",
                caller_to_string(&self.base.current_skill_info)
            );
            d.multiplied = Some(d.multiplied.unwrap_or(0) + multiplier);
        }
    }
    pub fn divide_damage(&mut self, divider: i32) {
        if let EventArgKind::ModifyDamage(d) = &mut self.kind {
            d.log += &format!(
                "{} divide damage by {divider}.\n",
                caller_to_string(&self.base.current_skill_info)
            );
            d.divider *= divider;
        }
    }
    pub fn decrease_damage(&mut self, value: i32) {
        if let EventArgKind::ModifyDamage(d) = &mut self.kind {
            d.log += &format!(
                "{} decrease damage by {value}.\n",
                caller_to_string(&self.base.current_skill_info)
            );
            d.decreased += value;
        }
    }
    pub fn increase_damage_by_reaction(&mut self) -> Option<Reaction> {
        match &mut self.kind {
            EventArgKind::ModifyDamage(d) => d.increase_damage_by_reaction(),
            _ => None,
        }
    }
    pub fn damage_info(&self) -> Option<DamageInfo> {
        match &self.kind {
            EventArgKind::ModifyDamage(d) => Some(d.get_damage_info()),
            EventArgKind::DamageOrHeal(DamageOrHealEventArgData::Damage(d)) => {
                d.damage_set.damages.first().map(|rd| DamageInfo {
                    damage_type: rd.damage_type,
                    value: rd.value,
                    source: rd.source.clone(),
                    via: rd.via.clone(),
                    target: rd.target.clone(),
                    target_aura: rd.target_aura,
                    from_reaction: rd.from_reaction,
                    enabled_lunar_reactions: rd.enabled_lunar_reactions.clone(),
                })
            }
            _ => None,
        }
    }

    pub fn cancel_apply_aura(&mut self) {
        if let EventArgKind::ModifyReaction(d) = &mut self.kind {
            d.cancel_apply_aura = true;
        }
    }
    pub fn cancel_core_effects(&mut self) {
        if let EventArgKind::ModifyReaction(d) = &mut self.kind {
            d.cancel_core_effects = true;
        }
    }
    pub fn modify_reaction_data(&self) -> Option<&ModifyReactionEventArgData> {
        match &self.kind {
            EventArgKind::ModifyReaction(d) => Some(d),
            _ => None,
        }
    }

    pub fn mark_immune(&mut self) -> i32 {
        if let EventArgKind::ZeroHealth(d) = &mut self.kind {
            d.log += &format!(
                "{} makes the character immune to defeated.\n",
                caller_to_string(&self.base.current_skill_info)
            );
            if let Some(skill) = self.base.current_skill_info.clone() {
                d.immune_info = Some(ImmuneInfo { skill });
            }
        }
        0
    }
    pub fn zero_health_immune(&self) -> Option<&ImmuneInfo> {
        match &self.kind {
            EventArgKind::ZeroHealth(d) => d.immune_info.as_ref(),
            _ => None,
        }
    }

    pub fn to_string_impl(&self) -> String {
        match &self.kind {
            EventArgKind::Plain => String::new(),
            EventArgKind::Player { who } => format!("player {who}"),
            EventArgKind::DamageOrHeal(DamageOrHealEventArgData::Damage(d)) => d
                .damage_set
                .damages
                .iter()
                .map(stringify_recorded_damage)
                .collect::<Vec<_>>()
                .join(", "),
            EventArgKind::DamageOrHeal(DamageOrHealEventArgData::Heal(d)) => {
                stringify_heal_info(&d.heal_info)
            }
            EventArgKind::ModifyDamage(d) => stringify_damage_info(&d.get_damage_info()),
            EventArgKind::ModifyHeal(d) => stringify_heal_info(&d.get_heal_info()),
            EventArgKind::Reaction(d) => format!(
                "[reaction:{:?}] occurred on {} via skill [skill:{}]",
                d.reaction_info.reaction_type,
                AnyState::Character(d.reaction_info.target.clone()).stringify(),
                d.reaction_info.via.definition.id
            ),
            EventArgKind::ModifyReaction(d) => format!(
                "[reaction:{:?}] occurred on {} via skill [skill:{}]",
                d.reaction_info.reaction_type,
                AnyState::Character(d.reaction_info.target.clone()).stringify(),
                d.reaction_info.via.definition.id
            ),
            EventArgKind::SwitchActive(d) => format!(
                "player {}, switch from {} to {}",
                d.who,
                d.switch_info
                    .from
                    .as_ref()
                    .map(|c| AnyState::Character(c.clone()).stringify())
                    .unwrap_or_else(|| "(null)".to_string()),
                AnyState::Character(d.switch_info.to.clone()).stringify()
            ),
            EventArgKind::UseSkill(d) => format!("use skill [skill:{}]", d.skill_info.definition.id),
            EventArgKind::PlayCard { play_card_info, .. } => format!(
                "play card {}",
                AnyState::Entity(
                    match &play_card_info.skill.caller {
                        AnyState::Entity(e) => e.clone(),
                        AnyState::Character(c) => EntityState {
                            id: c.id,
                            definition: EntityDefinition::default(),
                            entry_status: c.entry_status,
                            variables: c.variables.clone(),
                            attachments: Vec::new(),
                        },
                        AnyState::Attachment(a) => EntityState {
                            id: a.id,
                            definition: EntityDefinition::default(),
                            entry_status: EntryStatus::Settled,
                            variables: a.variables.clone(),
                            attachments: Vec::new(),
                        },
                    }
                )
                .stringify()
            ),
            EventArgKind::Entity(d) => d.entity.stringify(),
            EventArgKind::Enter(d) => format!(
                "{}, overridden: {}",
                d.new_state.stringify(),
                d.overridden.is_some()
            ),
            EventArgKind::Dispose(d) => format!(
                "player {} {} card {}",
                d.who,
                d.reason.as_str(),
                d.entity.stringify()
            ),
            EventArgKind::EntrySettled(d) => format!(
                "settling entry state of player {}'s entity {} {} {}",
                d.who,
                d.entity.stringify(),
                if d.is_battle_begin { "(battle begin)" } else { "" },
                if d.from_drawn { "(from drawn)" } else { "" },
            ),
            EventArgKind::GenerateDice(d) => format!(
                "player {} generate dice [dice:{:?}]",
                d.who, d.dice
            ),
            EventArgKind::SelectOption(d) => format!(
                "select option {} ({})",
                d.selected_index,
                d.options
                    .get(d.selected_index)
                    .map(|o| o.text.as_str())
                    .unwrap_or("")
            ),
            EventArgKind::ZeroHealth(d) => AnyState::Character(d.character.clone()).stringify(),
            _ => String::new(),
        }
    }
}

fn caller_to_string(info: &Option<SkillInfoRef>) -> String {
    info.as_ref()
        .map(|i| i.caller.stringify())
        .unwrap_or_else(|| "(no caller)".to_string())
}

pub fn stringify_recorded_damage(damage: &RecordedDamage) -> String {
    format!(
        "{} deal {} [damage:{:?}] to {}, via skill [skill:{}]",
        damage.source.stringify(),
        damage.value,
        damage.damage_type,
        AnyState::Character(damage.target.clone()).stringify(),
        damage.via.definition.id
    )
}

pub fn stringify_damage_info(damage: &DamageInfo) -> String {
    format!(
        "{} deal {} [damage:{:?}] to {}, via skill [skill:{}]",
        damage.source.stringify(),
        damage.value,
        damage.damage_type,
        AnyState::Character(damage.target.clone()).stringify(),
        damage.via.definition.id
    )
}

pub fn stringify_heal_info(heal: &HealInfo) -> String {
    format!(
        "{} heal {} to {}, via skill [skill:{}] ({})",
        heal.source.stringify(),
        heal.value,
        AnyState::Character(heal.target.clone()).stringify(),
        heal.via.definition.id,
        heal.heal_kind.as_str()
    )
}

// ---------------------------------------------------------------------------
// EventBatch result
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
pub struct EventBatchResult {
    pub events_to_resolve: Vec<EventOrRequest>,
    pub cause_defeated: bool,
}

// ---------------------------------------------------------------------------
// State updates / notifications / hooks
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct StateUpdate {
    pub state: GameState,
    pub can_resume: bool,
    pub state_mutations: Vec<Mutation>,
}

#[derive(Clone, Default)]
pub struct NotifyOptions {
    pub force: bool,
    pub can_resume: Option<bool>,
    pub exposed_mutations: Vec<ExposedMutation>,
}

#[derive(Clone)]
pub struct StateNotification {
    pub state: GameState,
    pub can_resume: bool,
    pub state_mutations: Vec<Mutation>,
    pub exposed_mutations: Vec<ExposedMutation>,
}

/// Optional IO hooks corresponding to `StateMutatorConfig.howTo*`.
/// Implementations provide asynchronous user input.
pub trait MutatorIo {
    fn how_to_switch_hands(&self, _who: u8) -> BoxFuture<Result<Vec<i64>, EngineError>> {
        Box::pin(async { Err(EngineError::IoNotProvide) })
    }
    fn how_to_reroll(&self, _who: u8) -> BoxFuture<Result<Vec<i32>, EngineError>> {
        Box::pin(async { Err(EngineError::IoNotProvide) })
    }
    fn how_to_select_card(
        &self,
        _who: u8,
        _cards: Vec<u32>,
    ) -> BoxFuture<Result<u32, EngineError>> {
        Box::pin(async { Err(EngineError::IoNotProvide) })
    }
    fn how_to_select_option(
        &self,
        _who: u8,
        _prompt: String,
        _options: Vec<SelectOption>,
    ) -> BoxFuture<Result<usize, EngineError>> {
        Box::pin(async { Err(EngineError::IoNotProvide) })
    }
    fn how_to_choose_active(
        &self,
        _who: u8,
        _candidates: Vec<i64>,
    ) -> BoxFuture<Result<i64, EngineError>> {
        Box::pin(async { Err(EngineError::IoNotProvide) })
    }
}

/// Runtime glue for skill/definition lookup. The existing `src/port/` state
/// drafts only store `skill_ids` on definitions, so callbacks can be supplied
/// later without changing the engine algorithms.
pub trait SkillRuntime {
    fn all_skills(&self, _state: &GameState, _trigger_on: EventName) -> Vec<CallerAndTriggeredSkill> {
        Vec::new()
    }
    fn skills_of_any_state(
        &self,
        _state: &AnyState,
        _trigger_on: EventName,
    ) -> Vec<Arc<SkillDefinition>> {
        Vec::new()
    }
    fn reaction_skill(&self, _reaction: Reaction) -> Option<Arc<SkillDefinition>> {
        None
    }
    fn play_skill_of_card(&self, _card: &EntityDefinition) -> Option<Arc<SkillDefinition>> {
        None
    }
    fn entity_definition(&self, _id: u32) -> Option<EntityDefinition> {
        None
    }
    fn adventure_spot_definitions(&self) -> Vec<EntityDefinition> {
        Vec::new()
    }
    fn initiative_skills_of_player(
        &self,
        _player: &PlayerState,
        _includes_hidden: bool,
    ) -> Vec<CallerAndInitiativeSkill> {
        Vec::new()
    }

    fn apply_attachment_modifications(
        &self,
        _state: &GameState,
        card: &EntityState,
    ) -> ModifiedHandCardInformation {
        let play_skill = self.play_skill_of_card(&card.definition);
        let (required_cost, should_fast) = match play_skill
            .as_ref()
            .and_then(|d| d.initiative_skill_config.as_ref())
        {
            Some(cfg) => (normalize_cost(cfg.required_cost.clone()), cfg.should_fast),
            None => (empty_cost(), false),
        };
        ModifiedHandCardInformation {
            required_cost,
            should_fast,
            disable_tuning: card.definition.disable_tuning,
            will_be_effectless: false,
            tuned_to_type: None,
        }
    }

    fn get_play_card_target_candidates(
        &self,
        ops: &PrimitiveOperations,
        who: u8,
        skill_info: &PlayCardSkillInfo,
    ) -> Result<Vec<InitiativeSkillEventArg>, EngineError> {
        let state = ops.state();
        let player = &state.players[who as usize];
        if let AnyState::Entity(caller) = &skill_info.caller {
            if caller.definition.entity_type == "support"
                && player.supports.len() >= state.config.max_supports_count
            {
                return Ok(player
                    .supports
                    .iter()
                    .cloned()
                    .map(|s| InitiativeSkillEventArg {
                        targets: vec![AnyState::Entity(s)],
                    })
                    .collect());
            }
        }
        match &skill_info.definition.initiative_skill_config {
            Some(cfg) => (cfg.get_target)(ops, skill_info),
            None => Ok(Vec::new()),
        }
    }
}

pub struct EmptySkillRuntime;
impl SkillRuntime for EmptySkillRuntime {}

#[derive(Clone, Default)]
pub struct ModifiedHandCardInformation {
    pub required_cost: DiceRequirement,
    pub should_fast: bool,
    pub disable_tuning: bool,
    pub will_be_effectless: bool,
    pub tuned_to_type: Option<DiceType>,
}

// ---------------------------------------------------------------------------
// Reaction wrapper using the ported reaction table
// ---------------------------------------------------------------------------

pub fn get_reaction_typed(
    target_aura: Aura,
    damage_type: DamageType,
    enabled_lunar_reactions: &[Reaction],
) -> (Aura, Option<Reaction>) {
    super::super::super::reaction::get_reaction(
        target_aura,
        damage_type,
        enabled_lunar_reactions,
    )
}

pub fn is_reaction_related_to(
    target_aura: Aura,
    damage_type: DamageType,
    target: DamageType,
) -> bool {
    super::super::super::reaction::is_reaction_related_to(target_aura, damage_type, target)
}

pub fn get_swirled_element(reaction: Option<Reaction>) -> Option<DamageType> {
    super::super::super::reaction::get_swirled_element(reaction)
}

// ---------------------------------------------------------------------------
// Mutual recursion hook for ImmediateOperations
// ---------------------------------------------------------------------------

pub trait EventResolver {
    fn resolve_events<'a>(
        &'a mut self,
        events: Vec<EventOrRequest>,
    ) -> LocalBoxFuture<'a, Result<(), EngineError>>;
}
