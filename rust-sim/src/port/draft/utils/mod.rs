//! Draft port of `packages/core/src/utils.ts` (piovium/genius-invokation)
//! plus the dice helpers from `@gi-tcg/utils` (`packages/utils/src/dice.ts`).
//!
//! Reuses the ported state/enums/query/engine draft shapes. Functions that in
//! TS read skills straight off `state.definitions` take a `&dyn SkillRuntime`
//! because the current `GameState` / `CharacterDefinition` port carries only
//! `skill_ids`; see the TODOs at each such function.
#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::port::attachment::AttachmentModification;
use crate::port::character::{
    CharacterDefinition, CharacterTag, SpecialEnergyConfig, NATION_TAGS, WEAPON_TAGS,
};
use crate::port::entity::{
    EntityArea, EntityDefinition, EntityType, VariableConfig, VariableConfigs,
};
use crate::port::enums::DiceType;
use crate::port::state::{
    AnyState, CharacterState, EntityState, GameState, PlayerState, PlungingStatus, VariableValue,
    Variables,
};

use super::engine::contracts::{
    self, ActionInfo as EngineActionInfo, CallerAndInitiativeSkill, CallerAndTriggeredSkill,
    DiceRequirement as EngineDiceRequirement, EngineError, EventName, ModifiedHandCardInformation,
    PlayCardSkillInfo, SkillDefinition, SkillInfo, SkillRuntime, SkillType,
};
use super::engine::primitive_operations::PrimitiveOperations;
use super::error::GiTcgError;

pub use super::engine::contracts::{
    ModifiedHandCardInformation as HandCardInformation, PlayCardSkillInfo as CardPlaySkillInfo,
};

// ---------------------------------------------------------------------------
// Dice helpers (@gi-tcg/utils)
// ---------------------------------------------------------------------------

pub type DiceRequirement = HashMap<DiceType, i32>;
pub type ReadonlyDiceRequirement = HashMap<DiceType, i32>;

/// `diceIndex` from `@gi-tcg/utils`: official display order is
/// Cryo, Hydro, Pyro, Electro, Geo, Dendro, Anemo; the project's enum order
/// puts Anemo before Geo, so Anemo is mapped after Omni (as in the TS helper).
pub fn dice_index(dice: DiceType) -> i32 {
    match dice {
        DiceType::Void => 0,
        DiceType::Cryo => 1,
        DiceType::Hydro => 2,
        DiceType::Pyro => 3,
        DiceType::Electro => 4,
        DiceType::Anemo => 9,
        DiceType::Geo => 6,
        DiceType::Dendro => 7,
        DiceType::Omni => 8,
        DiceType::Aligned => 8,
        DiceType::Energy => 10,
        DiceType::Legend => 11,
        DiceType::SpecialEnergy => 12,
    }
}

/// `flip` from `@gi-tcg/utils`.
pub fn flip(who: u8) -> u8 {
    if who == 0 {
        1
    } else {
        0
    }
}

/// `toSortedBy` (single numeric or multi-key lexicographic, NaN sorts last).
pub fn to_sorted_by<T: Clone, K: AsRef<[f64]>>(arr: &[T], projection: impl Fn(&T) -> K) -> Vec<T> {
    let mut out = arr.to_vec();
    out.sort_by(|a, b| {
        let pa = projection(a);
        let pb = projection(b);
        let pa = pa.as_ref();
        let pb = pb.as_ref();
        let size = pa.len().min(pb.len());
        for i in 0..size {
            let an = pa[i].is_nan();
            let bn = pb[i].is_nan();
            if an != bn {
                return if an { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Less };
            }
            if pa[i] < pb[i] {
                return std::cmp::Ordering::Less;
            }
            if pa[i] > pb[i] {
                return std::cmp::Ordering::Greater;
            }
        }
        pa.len().cmp(&pb.len())
    });
    out
}

/// `isDiceCost` from `utils.ts`.
pub fn is_dice_cost(ty: DiceType) -> bool {
    matches!(
        ty,
        DiceType::Void
            | DiceType::Cryo
            | DiceType::Hydro
            | DiceType::Pyro
            | DiceType::Electro
            | DiceType::Anemo
            | DiceType::Geo
            | DiceType::Dendro
            | DiceType::Omni
            | DiceType::Aligned
    )
}

/// `isDiceOrNormalEnergyCost` (private in `utils.ts`).
pub fn is_dice_or_normal_energy_cost(ty: DiceType) -> bool {
    is_dice_cost(ty) || ty == DiceType::Energy
}

/// `normalizeCost` from `utils.ts`.
pub fn normalize_cost(req: &mut DiceRequirement) -> &mut DiceRequirement {
    req.retain(|_, v| *v != 0);
    if req.is_empty() {
        req.insert(DiceType::Aligned, 0);
    }
    req
}

/// Owned convenience wrapper around `normalizeCost`.
pub fn normalized_cost(mut req: DiceRequirement) -> DiceRequirement {
    normalize_cost(&mut req);
    req
}

/// `EMPTY_MAP` from `utils.ts` (`{ Aligned: 0 }`).
pub fn empty_map() -> DiceRequirement {
    let mut m = HashMap::new();
    m.insert(DiceType::Aligned, 0);
    m
}

/// `costSize`.
pub fn cost_size(req: &ReadonlyDiceRequirement) -> i32 {
    req.iter()
        .filter(|(ty, _)| is_dice_or_normal_energy_cost(**ty))
        .map(|(_, count)| *count)
        .sum()
}

/// `diceCostSize`.
pub fn dice_cost_size(req: &ReadonlyDiceRequirement) -> i32 {
    req.iter()
        .filter(|(ty, _)| is_dice_cost(**ty))
        .map(|(_, count)| *count)
        .sum()
}

/// `deductCost`.
pub fn deduct_cost<'a>(
    cost: &'a mut DiceRequirement,
    available_type: &[DiceType],
    mut count: i32,
) -> &'a mut DiceRequirement {
    for ty in available_type {
        let current_count = cost.get(ty).copied().unwrap_or(0);
        cost.insert(*ty, 0.max(current_count - count));
        count -= current_count;
        if count <= 0 {
            return cost;
        }
    }
    cost
}

/// `appendCost`.
pub fn append_cost<'a>(
    cost: &'a mut DiceRequirement,
    available_type: &[DiceType],
    count: i32,
) -> &'a mut DiceRequirement {
    for ty in available_type {
        if let Some(current_entry) = cost.get(ty).copied() {
            cost.insert(*ty, current_entry + count);
            return cost;
        }
    }
    cost.insert(DiceType::Aligned, count);
    cost
}

/// `chooseDiceValue` from `@gi-tcg/utils/src/dice.ts` (smart dice selection;
/// does not validate energy/legend).
pub fn choose_dice_value(
    required: &ReadonlyDiceRequirement,
    dice: &[DiceType],
    useful_dice: &HashSet<DiceType>,
    target_dice: &HashSet<DiceType>,
    disallow_dice: &HashSet<DiceType>,
) -> Vec<DiceType> {
    const OMNI: DiceType = DiceType::Omni;
    const ALIGNED: DiceType = DiceType::Aligned;
    const VOID: DiceType = DiceType::Void;
    let mut result: Vec<DiceType> = Vec::new();
    let mut omni_dice_count = if disallow_dice.contains(&OMNI) {
        0
    } else {
        dice.iter().filter(|d| **d == OMNI).count() as i32
    };

    // Group dice by type, removing disallowed and Omni dice.
    let mut count_map: Vec<(DiceType, i32)> = Vec::new();
    for d in dice {
        if let Some(entry) = count_map.iter_mut().find(|(t, _)| *t == *d) {
            entry.1 += 1;
        } else {
            count_map.push((*d, 1));
        }
    }
    let mut remaining: Vec<(DiceType, i32)> = count_map
        .into_iter()
        .filter(|(t, _)| !(disallow_dice.contains(t) || *t == OMNI))
        .collect();

    // Required specific base element dice.
    let mut required_base: Vec<(DiceType, i32)> = required
        .iter()
        .filter(|(k, _)| {
            !matches!(
                k,
                DiceType::Void
                    | DiceType::Omni
                    | DiceType::Aligned
                    | DiceType::Energy
                    | DiceType::Legend
                    | DiceType::SpecialEnergy
            )
        })
        .map(|(k, v)| (*k, *v))
        .collect();
    required_base.sort_by_key(|(k, _)| dice_index(*k));
    for (required_type, required_count) in required_base {
        if let Some(target) = remaining.iter_mut().find(|(t, _)| *t == required_type) {
            if target.1 + omni_dice_count >= required_count {
                let target_count = target.1.min(required_count);
                let omni_count = required_count - target_count;
                result.extend(std::iter::repeat(target.0).take(target_count as usize));
                result.extend(std::iter::repeat(OMNI).take(omni_count as usize));
                target.1 -= target_count;
                omni_dice_count -= omni_count;
                continue;
            }
        }
        if omni_dice_count >= required_count {
            result.extend(std::iter::repeat(OMNI).take(required_count as usize));
            omni_dice_count -= required_count;
        } else {
            return Vec::new();
        }
    }

    // Required aligned (same-color) dice.
    if let Some(&required_count) = required.get(&ALIGNED) {
        let sorted_dice = to_sorted_by(&remaining, |(ty, count)| {
            vec![
                if useful_dice.contains(ty) { 1.0 } else { 0.0 },
                if *count >= required_count { -1.0 } else { 0.0 },
                if target_dice.contains(ty) { 1.0 } else { 0.0 },
                (*count - required_count).abs() as f64,
                dice_index(*ty) as f64,
            ]
        });
        let min_same_count = 0.max(required_count - omni_dice_count);
        if let Some((target_type, target_count_available)) = sorted_dice
            .iter()
            .copied()
            .find(|(_, count)| *count >= min_same_count)
        {
            let target_count = target_count_available.min(required_count);
            let omni_count = required_count - target_count;
            result.extend(std::iter::repeat(target_type).take(target_count as usize));
            result.extend(std::iter::repeat(OMNI).take(omni_count as usize));
            if let Some(target) = remaining.iter_mut().find(|(t, _)| *t == target_type) {
                target.1 -= target_count;
            }
            omni_dice_count -= omni_count;
        } else if omni_dice_count >= required_count {
            result.extend(std::iter::repeat(OMNI).take(required_count as usize));
            omni_dice_count -= required_count;
        } else {
            return Vec::new();
        }
    }

    // Required void (any-color) dice.
    if let Some(&required_count) = required.get(&VOID) {
        let sorted_dice = to_sorted_by(&remaining, |(ty, count)| {
            vec![
                if useful_dice.contains(ty) { 1.0 } else { 0.0 },
                if target_dice.contains(ty) { 1.0 } else { 0.0 },
                *count as f64,
                dice_index(*ty) as f64,
            ]
        });
        let mut flat_remaining: Vec<DiceType> = Vec::new();
        for (ty, count) in &sorted_dice {
            flat_remaining.extend(std::iter::repeat(*ty).take((*count).max(0) as usize));
        }
        flat_remaining.extend(std::iter::repeat(OMNI).take(omni_dice_count.max(0) as usize));
        if flat_remaining.len() >= required_count as usize {
            result.extend(flat_remaining.into_iter().take(required_count as usize));
        } else {
            return Vec::new();
        }
    }
    result
}

/// `checkDice` from `@gi-tcg/utils/src/dice.ts`.
pub fn check_dice(required: &ReadonlyDiceRequirement, chosen: &[DiceType]) -> bool {
    if let Some(&required_count) = required.get(&DiceType::Aligned) {
        if required_count as usize != chosen.len() {
            return false;
        }
        let chosen_map: HashSet<DiceType> = chosen.iter().copied().collect();
        return (chosen_map.is_empty() && required_count == 0)
            || chosen_map.len() == 1
            || (chosen_map.len() == 2 && chosen_map.contains(&DiceType::Omni));
    }
    let mut required_array: Vec<DiceType> = Vec::new();
    for (ty, count) in required {
        if is_dice_cost(*ty) {
            required_array.extend(std::iter::repeat(*ty).take((*count).max(0) as usize));
        }
    }
    let mut chosen2: Vec<DiceType> = chosen.to_vec();
    let mut void_count = 0usize;
    for r in required_array {
        if r == DiceType::Void {
            void_count += 1;
            continue;
        }
        if let Some(index) = chosen2.iter().position(|d| *d == r) {
            chosen2.remove(index);
            continue;
        }
        if let Some(omni_index) = chosen2.iter().position(|d| *d == DiceType::Omni) {
            chosen2.remove(omni_index);
            continue;
        }
        return false;
    }
    chosen2.len() == void_count
}

// ---------------------------------------------------------------------------
// Cost helpers reading definitions through SkillRuntime
// ---------------------------------------------------------------------------

/// `playSkillOfCard` from `utils.ts`.
///
/// TODO(definitions): `EntityDefinition` in the port does not embed skills yet,
/// so this resolves through `SkillRuntime::play_skill_of_card`.
pub fn play_skill_of_card(
    runtime: &dyn SkillRuntime,
    card: &EntityDefinition,
) -> Option<Arc<SkillDefinition>> {
    runtime.play_skill_of_card(card)
}

/// `costOfCard` from `utils.ts`.
pub fn cost_of_card(runtime: &dyn SkillRuntime, card: &EntityDefinition) -> ReadonlyDiceRequirement {
    play_skill_of_card(runtime, card)
        .and_then(|s| s.initiative_skill_config.as_ref().map(|c| c.required_cost.clone()))
        .unwrap_or_else(empty_map)
}

/// `originalDiceCostSizeOfCard`.
pub fn original_dice_cost_size_of_card(
    runtime: &dyn SkillRuntime,
    definition: &EntityDefinition,
) -> i32 {
    play_skill_of_card(runtime, definition)
        .and_then(|s| {
            s.initiative_skill_config
                .as_ref()
                .map(|c| c.computed_dice_cost_size)
        })
        .unwrap_or(0)
}

/// `applyAttachmentModifications` from `utils.ts`.
///
/// Reuses the runtime hook because the ported `AttachmentDefinition` does not
/// yet carry `modifications: AttachmentModification[]`. The pure cost-folding
/// part is implemented in `apply_modifications_to_cost` below so it can be
/// wired once the definition field exists.
pub fn apply_attachment_modifications(
    state: &GameState,
    runtime: &dyn SkillRuntime,
    card: &EntityState,
) -> ModifiedHandCardInformation {
    runtime.apply_attachment_modifications(state, card)
}

/// Pure port of the modification loop in `applyAttachmentModifications`.
/// `mods` are the flattened `at.definition.modifications(state, at.id)` list.
pub fn apply_modifications_to_cost(
    runtime: &dyn SkillRuntime,
    card: &EntityState,
    base_cost: Option<ReadonlyDiceRequirement>,
    base_should_fast: bool,
    mods: &[AttachmentModification],
    initially_effectless: bool,
) -> ModifiedHandCardInformation {
    let mut costs: DiceRequirement = base_cost
        .unwrap_or_else(empty_map);
    let should_fast = base_should_fast;
    let mut disable_tuning = card.definition.disable_tuning;
    let mut will_be_effectless = initially_effectless;
    let mut tuned_to_type: Option<DiceType> = None;
    let mut changed_cost_type: Option<DiceType> = None;
    let priority = [
        DiceType::Aligned,
        DiceType::Cryo,
        DiceType::Hydro,
        DiceType::Pyro,
        DiceType::Electro,
        DiceType::Anemo,
        DiceType::Geo,
        DiceType::Dendro,
        DiceType::Void,
    ];
    for m in mods {
        match m {
            AttachmentModification::IncreaseCardCost { value } => {
                append_cost(&mut costs, &priority, *value);
            }
            AttachmentModification::DecreaseCardCost { value } => {
                deduct_cost(&mut costs, &priority, *value);
            }
            AttachmentModification::ChangeCardCostType { to_type } => {
                changed_cost_type = Some(*to_type);
            }
            AttachmentModification::ChangeCardTuningTarget { tuning_target } => {
                tuned_to_type = Some(*tuning_target);
            }
            AttachmentModification::DisableCardTuning => {
                disable_tuning = true;
            }
            AttachmentModification::MakeEffectless => {
                will_be_effectless = true;
            }
        }
    }
    if let Some(new_type) = changed_cost_type {
        let dice_total = dice_cost_size(&costs);
        let passthrough: Vec<(DiceType, i32)> = costs
            .iter()
            .filter(|(ty, _)| !is_dice_cost(**ty))
            .map(|(ty, v)| (*ty, *v))
            .collect();
        let mut next = HashMap::new();
        next.insert(new_type, dice_total);
        for (ty, v) in passthrough {
            next.insert(ty, v);
        }
        costs = next;
    }
    let _ = runtime;
    normalize_cost(&mut costs);
    ModifiedHandCardInformation {
        required_cost: costs,
        should_fast,
        disable_tuning,
        will_be_effectless,
        tuned_to_type,
    }
}

/// `diceCostSizeOfCard` from `utils.ts`.
pub fn dice_cost_size_of_card(
    state: &GameState,
    runtime: &dyn SkillRuntime,
    card: &EntityState,
) -> i32 {
    if !state.version_behavior.dice_cost_apply_attachments || card.attachments.is_empty() {
        return original_dice_cost_size_of_card(runtime, &card.definition);
    }
    let info = apply_attachment_modifications(state, runtime, card);
    dice_cost_size(&info.required_cost)
}

/// `assertValidActionCard`.
pub fn assert_valid_action_card(entity: &EntityDefinition) -> Result<(), GiTcgError> {
    match entity.entity_type.as_str() {
        "support" | "equipment" | "eventCard" => Ok(()),
        other => Err(GiTcgError::core_internal(format!(
            "Invalid action card type: {other}"
        ))),
    }
}

// ---------------------------------------------------------------------------
// Energy
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnergyStatus {
    pub current_energy: i32,
    pub required_energy: i32,
    pub energy_name: String,
}

/// `getEnergyStatus` from `utils.ts`.
pub fn get_energy_status(cost: &ReadonlyDiceRequirement, character: &CharacterState) -> EnergyStatus {
    let (energy_type, required_energy) = if let Some(v) = cost.get(&DiceType::SpecialEnergy) {
        (DiceType::SpecialEnergy, *v)
    } else {
        (DiceType::Energy, cost.get(&DiceType::Energy).copied().unwrap_or(0))
    };
    let special_energy_name = character
        .definition
        .special_energy
        .as_ref()
        .map(|s| s.variable_name.clone());
    let current_energy = if energy_type == DiceType::SpecialEnergy {
        if let Some(name) = &special_energy_name {
            get_var_int(&character.variables, name)
        } else {
            get_var_int(&character.variables, "energy")
        }
    } else {
        get_var_int(&character.variables, "energy")
    };
    EnergyStatus {
        current_energy,
        required_energy,
        energy_name: special_energy_name.unwrap_or_else(|| "energy".to_string()),
    }
}

pub fn get_var_int(vars: &Variables, name: &str) -> i32 {
    match vars.get(name) {
        Some(VariableValue::Int(v)) => *v,
        _ => 0,
    }
}

// ---------------------------------------------------------------------------
// Entity lookup / area helpers
// ---------------------------------------------------------------------------

fn map_engine_err(e: EngineError) -> GiTcgError {
    e.into()
}

/// `getEntityById` from `utils.ts`.
pub fn get_entity_by_id(state: &GameState, id: i64) -> Result<AnyState, GiTcgError> {
    contracts::get_entity_by_id(state, id).map_err(map_engine_err)
}

/// `EntityWithArea` from `utils.ts`.
pub type EntityWithArea = crate::port::draft::query::runtime::EntityWithArea;

/// `getAllEntitiesWithArea` from `utils.ts` (reuses the ported query runtime
/// implementation, which has the same response ordering).
pub fn get_all_entities_with_area(state: &GameState, incl_removed: bool) -> Vec<EntityWithArea> {
    crate::port::draft::query::runtime::getAllEntitiesWithArea(state, incl_removed)
}

/// `getAllEntities` from `utils.ts`.
pub fn get_all_entities(state: &GameState, incl_removed: bool) -> Vec<AnyState> {
    get_all_entities_with_area(state, incl_removed)
        .into_iter()
        .map(|e| e.state)
        .collect()
}

/// `initiativeSkillsOfPlayer` from `utils.ts`.
///
/// TODO(definitions): takes the runtime because the ported definitions only
/// store `skill_ids`.
pub fn initiative_skills_of_player(
    player: &PlayerState,
    runtime: &dyn SkillRuntime,
    includes_hidden: bool,
) -> Vec<CallerAndInitiativeSkill> {
    runtime.initiative_skills_of_player(player, includes_hidden)
}

/// `allSkills` from `utils.ts`.
///
/// TODO(state-shape): extensions are not stored on the ported `GameState`;
/// runtime `all_skills` supplies entity skills and (once wired) extensions.
pub fn all_skills(
    state: &GameState,
    runtime: &dyn SkillRuntime,
    trigger_on: EventName,
) -> Vec<CallerAndTriggeredSkill> {
    runtime.all_skills(state, trigger_on)
}

/// `getEntityArea` from `utils.ts`.
pub fn get_entity_area(state: &GameState, id: i64) -> Result<EntityArea, GiTcgError> {
    contracts::get_entity_area(state, id).map_err(map_engine_err)
}

/// `allEntitiesAtArea` from `utils.ts`.
pub fn all_entities_at_area(state: &GameState, area: &EntityArea) -> Result<Vec<AnyState>, GiTcgError> {
    contracts::all_entities_at_area(state, area).map_err(map_engine_err)
}

/// `removeEntity` from `utils.ts` (mutating version of the state port).
pub fn remove_entity(state: &mut GameState, id: i64) -> Result<AnyState, GiTcgError> {
    for player in state.players.iter_mut() {
        for ch in player.characters.iter_mut() {
            if let Some(idx) = ch.entities.iter().position(|e| e.id == id) {
                return Ok(AnyState::Entity(ch.entities.remove(idx)));
            }
        }
        for area_name in 0..5 {
            let area: &mut Vec<EntityState> = match area_name {
                0 => &mut player.combat_statuses,
                1 => &mut player.summons,
                2 => &mut player.supports,
                3 => &mut player.hands,
                _ => &mut player.pile,
            };
            for i in 0..area.len() {
                if area[i].id == id {
                    return Ok(AnyState::Entity(area.remove(i)));
                }
                if area_name == 3 || area_name == 4 {
                    if let Some(att_idx) = area[i].attachments.iter().position(|a| a.id == id) {
                        return Ok(AnyState::Attachment(area[i].attachments.remove(att_idx)));
                    }
                }
            }
        }
    }
    Err(GiTcgError::internal_entity_not_found(id))
}

/// `isCharacterInitiativeSkill` from `utils.ts`.
pub fn is_character_initiative_skill(skill: &SkillInfo, allow_technique: bool) -> bool {
    contracts::is_character_initiative_skill(skill, allow_technique)
}

/// `getActiveCharacterIndex`.
pub fn get_active_character_index(player: &PlayerState) -> Result<usize, GiTcgError> {
    contracts::get_active_character_index(player).map_err(map_engine_err)
}

/// `isSkillDisabled`.
pub fn is_skill_disabled(character: &CharacterState) -> bool {
    contracts::is_skill_disabled(character)
}

/// `shouldEnterOverride`: status/equipment/combatStatus/summon stack by id;
/// characters and supports never override.
pub fn should_enter_override(
    exists: &[AnyState],
    incoming: &EntityDefinition,
) -> Option<AnyState> {
    contracts::should_enter_override_entity(
        exists,
        incoming.entity_type.as_str(),
        incoming.id,
    )
}

/// `getInsertedStateVariables` from `utils.ts`.
pub fn get_inserted_state_variables(
    state: &GameState,
    var_configs: &VariableConfigs,
    old_variables: Option<&Variables>,
    incoming_variables: Option<&Variables>,
    modify_overridden_variables_only: bool,
) -> Variables {
    contracts::get_inserted_state_variables(
        state,
        var_configs,
        old_variables,
        incoming_variables,
        modify_overridden_variables_only,
    )
}

pub fn test_default_variable_config(initial: i32) -> VariableConfig {
    VariableConfig {
        initial_value: initial,
        lower_bound: i32::MIN,
        upper_bound: i32::MAX,
        recreate_behavior: crate::port::entity::VariableRecreateBehavior::Default,
    }
}

// ---------------------------------------------------------------------------
// Charged / plunging
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChargedPlunging {
    pub charged: bool,
    pub plunging: bool,
}

/// `isChargedPlunging` from `utils.ts`.
pub fn is_charged_plunging(
    skill: &SkillDefinition,
    player: &PlayerState,
    plunging_status: PlungingStatus,
) -> ChargedPlunging {
    let Some(cfg) = &skill.initiative_skill_config else {
        return ChargedPlunging {
            charged: false,
            plunging: false,
        };
    };
    let mut charged = cfg.always_charged;
    let mut plunging = cfg.always_plunging;
    if skill.skill_type != Some(SkillType::Normal) {
        return ChargedPlunging { charged, plunging };
    }
    let active_idx = get_active_character_index(player).unwrap_or(0);
    let active_ch = &player.characters[active_idx];
    let as_plunging = active_ch
        .entities
        .iter()
        .any(|et| et.definition.tags.iter().any(|t| t == "normalAsPlunging"));
    charged |= player.can_charged;
    plunging |= player.plunging_status == plunging_status || as_plunging;
    ChargedPlunging { charged, plunging }
}

// ---------------------------------------------------------------------------
// Auto dice selection
// ---------------------------------------------------------------------------

/// `applyAutoSelectedDiceToAction` from `utils.ts`.
///
/// Operates on the game action draft (`game/action.rs`) so the full
/// `ActionValidity` set (`NO_DICE`/`NO_ENERGY`/`NO_LEGEND`) is preserved.
pub fn apply_auto_selected_dice_to_action(
    action: &mut crate::port::draft::game::action::ActionInfo,
    player: &PlayerState,
    config: &crate::port::draft::game::player::PlayerConfig,
) -> bool {
    use crate::port::draft::game::action::ActionInfoBase;
    use crate::port::draft::skill::ActionValidity as Validity;

    if action.validity != Validity::Valid {
        return false;
    }
    let active_ch = &player.characters[get_active_character_index(player).unwrap_or(0)];
    let target_def: &CharacterDefinition = match &action.base {
        ActionInfoBase::SwitchActive { to, .. } => &to.definition,
        _ => &active_ch.definition,
    };
    let mut active_char_dice = HashSet::new();
    active_char_dice.insert(element_of_character(target_def));
    let useful_dice = player_useful_dice(player);
    let mut disallowed = HashSet::new();
    if matches!(&action.base, ActionInfoBase::ElementalTuning { .. }) && !config.allow_tuning_any_dice {
        if let ActionInfoBase::ElementalTuning { result, .. } = &action.base {
            disallowed.insert(*result);
        }
        disallowed.insert(DiceType::Omni);
    }
    let auto_selected = choose_dice_value(
        &action.cost,
        &player.dice.iter().map(|d| dice_from_i32(*d)).collect::<Vec<_>>(),
        &useful_dice,
        &active_char_dice,
        &disallowed,
    );
    let ok = check_dice(&action.cost, &auto_selected);
    if !ok {
        action.validity = Validity::NoDice;
        return false;
    }
    let energy = get_energy_status(&action.cost, active_ch);
    if energy.current_energy < energy.required_energy {
        action.validity = Validity::NoEnergy;
        return false;
    }
    let required_legend = action.cost.get(&DiceType::Legend).copied().unwrap_or(0);
    if player.legend_used && required_legend > 0 {
        action.validity = Validity::NoLegend;
        return false;
    }
    action.auto_selected_dice = auto_selected;
    true
}

fn dice_from_i32(v: i32) -> DiceType {
    contracts::dice_from_i32(v)
}

// ---------------------------------------------------------------------------
// Target candidates
// ---------------------------------------------------------------------------

/// `getPlayCardTargetCandidates` from `utils.ts`.
pub fn get_play_card_target_candidates(
    ops: &PrimitiveOperations,
    who: u8,
    skill_info: &PlayCardSkillInfo,
) -> Result<Vec<contracts::InitiativeSkillEventArg>, GiTcgError> {
    let state = ops.state();
    let player = &state.players[who as usize];
    let caller_is_support = match &skill_info.caller {
        AnyState::Entity(e) => e.definition.entity_type == "support",
        _ => false,
    };
    if caller_is_support && player.supports.len() == state.config.max_supports_count {
        return Ok(player
            .supports
            .iter()
            .cloned()
            .map(|support| contracts::InitiativeSkillEventArg {
                targets: vec![AnyState::Entity(support)],
            })
            .collect());
    }
    match &skill_info.definition.initiative_skill_config {
        Some(cfg) => (cfg.get_target)(ops, skill_info).map_err(map_engine_err),
        None => Ok(Vec::new()),
    }
}

// ---------------------------------------------------------------------------
// Character element / weapon / nation
// ---------------------------------------------------------------------------

/// `elementOfCharacter`.
pub fn element_of_character(ch: &CharacterDefinition) -> DiceType {
    contracts::element_of_character(ch)
}

/// `weaponOfCharacter`.
pub fn weapon_of_character(ch: &CharacterDefinition) -> CharacterTag {
    ch.tags
        .iter()
        .find(|tag| WEAPON_TAGS.contains(&tag.as_str()))
        .cloned()
        .unwrap_or_else(|| "otherWeapon".to_string())
}

/// `nationOfCharacter`.
pub fn nation_of_character(ch: &CharacterDefinition) -> Vec<CharacterTag> {
    ch.tags
        .iter()
        .filter(|tag| NATION_TAGS.contains(&tag.as_str()))
        .cloned()
        .collect()
}

/// `playerUsefulDice`.
pub fn player_useful_dice(player: &PlayerState) -> HashSet<DiceType> {
    player
        .characters
        .iter()
        .filter(|ch| get_var_int(&ch.variables, "alive") == 1)
        .map(|ch| element_of_character(&ch.definition))
        .collect()
}

/// `sortDice` from `utils.ts`.
pub fn sort_dice(player: &PlayerState, dice: &[DiceType]) -> Vec<DiceType> {
    let useful = player_useful_dice(player);
    let mut count_map: HashMap<DiceType, i32> = HashMap::new();
    for d in dice {
        *count_map.entry(*d).or_insert(0) += 1;
    }
    to_sorted_by(dice, |d| {
        vec![
            if *d == DiceType::Omni { -1.0 } else { 0.0 },
            if useful.contains(d) { -1.0 } else { 0.0 },
            -(*count_map.get(d).unwrap_or(&0) as f64),
            dice_index(*d) as f64,
        ]
    })
}

/// `computeConvertDice` from `utils.ts`.
pub fn compute_convert_dice(player: &PlayerState, target: DiceType, count: Option<usize>) -> Vec<DiceType> {
    let dice: Vec<DiceType> = player.dice.iter().map(|d| dice_from_i32(*d)).collect();
    let protect_dice: Vec<DiceType> = dice
        .iter()
        .copied()
        .filter(|d| *d == DiceType::Omni || *d == target)
        .collect();
    let mut remaining: Vec<DiceType> = dice
        .iter()
        .copied()
        .filter(|d| !protect_dice.contains(d))
        .collect();
    let useful = player_useful_dice(player);
    let mut count_map: HashMap<DiceType, i32> = HashMap::new();
    for d in &remaining {
        *count_map.entry(*d).or_insert(0) += 1;
    }
    remaining = to_sorted_by(&remaining, |d| {
        vec![
            if useful.contains(d) { 1.0 } else { 0.0 },
            count_map.get(d).copied().unwrap_or(0) as f64,
            dice_index(*d) as f64,
        ]
    });
    let take = match count {
        None => remaining.len(),
        Some(c) => c.min(remaining.len()),
    };
    let old_dice = remaining[take..].to_vec();
    let new_dice = vec![target; take];
    let mut final_dice = protect_dice;
    final_dice.extend(old_dice);
    final_dice.extend(new_dice);
    sort_dice(player, &final_dice)
}

// ---------------------------------------------------------------------------
// Array helpers
// ---------------------------------------------------------------------------

/// `shiftLeft` from `utils.ts`.
pub fn shift_left<T: Clone>(arr: &[T], idx: usize) -> Vec<T> {
    if arr.is_empty() {
        return Vec::new();
    }
    let idx = idx % arr.len();
    let mut out = Vec::with_capacity(arr.len());
    out.extend_from_slice(&arr[idx..]);
    out.extend_from_slice(&arr[..idx]);
    out
}

/// `shuffle` from `utils.ts`. Uses host RNG, not the game state generator
/// (matching the TS comment "No use of state random generator").
pub fn shuffle<T: Clone>(arr: &[T]) -> Vec<T> {
    let mut result = arr.to_vec();
    for i in (1..result.len()).rev() {
        let j = (rand::random::<f64>() * (i + 1) as f64).floor() as usize;
        result.swap(i, j);
    }
    result
}

/// Helper: check whether a state is a character and return a copy.
pub fn as_character(state: &AnyState) -> Option<CharacterState> {
    match state {
        AnyState::Character(c) => Some(c.clone()),
        _ => None,
    }
}

/// Helper: check `EntityType` union string used by TS types.
pub fn entity_type_of_definition(def: &EntityDefinition) -> EntityType {
    match def.entity_type.as_str() {
        "eventCard" => "eventCard",
        "status" => "status",
        "combatStatus" => "combatStatus",
        "equipment" => "equipment",
        "support" => "support",
        "summon" => "summon",
        _ => "eventCard",
    }
}

/// Unused marker re-exports keeping parity with TS utility helper types.
pub type _SpecialEnergyConfig = SpecialEnergyConfig;
pub type _EngineActionInfo = EngineActionInfo;
pub type _EngineDiceRequirement = EngineDiceRequirement;
