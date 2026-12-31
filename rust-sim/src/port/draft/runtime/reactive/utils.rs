//! Port of `packages/core/src/runtime/reactive/utils.ts`.
//!
//! Provides `getEntityArea` / `getEntityById` wrappers that unwrap reactive
//! handles before calling the shared utils, plus the re-exports used by
//! reactive wrappers and `SkillContext`.
#![allow(dead_code)]

use crate::port::character::{
    CharacterDefinition, ARKHE_TAGS, ELEMENT_TAGS, NATION_TAGS, WEAPON_TAGS,
};
use crate::port::draft::engine::contracts::{
    self, get_active_character_index as contract_active_index, get_entity_area as contract_area,
    get_entity_by_id as contract_by_id, is_skill_disabled as contract_is_skill_disabled,
    sort_dice as contract_sort_dice, EngineError,
};
use crate::port::draft::runtime::skill_context::SkillContext;
use crate::port::entity::{EntityArea, EntityDefinition};
use crate::port::enums::{DamageType, DiceType};
use crate::port::state::{
    AnyState, AttachmentState, CharacterState, EntityState, GameState, PlayerState,
};

/// `getEntityArea(state, id)` with raw-state unwrapping.
pub fn get_entity_area(state: &GameState, id: i64) -> Result<EntityArea, EngineError> {
    contract_area(state, id)
}

/// `getEntityById(state, id)` with raw-state unwrapping.
pub fn get_entity_by_id(state: &GameState, id: i64) -> Result<AnyState, EngineError> {
    contract_by_id(state, id)
}

pub fn element_of_character(definition: &CharacterDefinition) -> DiceType {
    contracts::element_of_character(definition)
}

/// `getActiveCharacterIndex(player)` from utils.ts. Returns `Err` when the
/// active character id is not found, matching the TS throw in the engine
/// draft helper.
pub fn get_active_character_index(player: &PlayerState) -> Result<usize, EngineError> {
    contract_active_index(player)
}

/// `nationOfCharacter(definition)`: first tag that is a nation tag.
pub fn nation_of_character(definition: &CharacterDefinition) -> Vec<String> {
    definition
        .tags
        .iter()
        .filter(|tag| NATION_TAGS.contains(&tag.as_str()))
        .cloned()
        .collect()
}

/// `weaponOfCharacter(definition)`: first weapon tag, or `"otherWeapon"`.
pub fn weapon_of_character(definition: &CharacterDefinition) -> String {
    definition
        .tags
        .iter()
        .find(|tag| WEAPON_TAGS.contains(&tag.as_str()))
        .cloned()
        .unwrap_or_else(|| "otherWeapon".to_string())
}

/// Arkhe tag helper (pneuma/ousia) used by cards/characters.
pub fn arkhe_of_character(definition: &CharacterDefinition) -> Option<String> {
    definition
        .tags
        .iter()
        .find(|tag| ARKHE_TAGS.contains(&tag.as_str()))
        .cloned()
}

/// `elementOfCharacter` tag sanity helper (some call sites iterate tags).
pub fn element_tags_of_character(definition: &CharacterDefinition) -> Vec<String> {
    definition
        .tags
        .iter()
        .filter(|tag| ELEMENT_TAGS.contains(&tag.as_str()))
        .cloned()
        .collect()
}

/// `allSkills(state, stateOrId, ...)`: collect skills attached to the runtime
/// skill registry for an entity. The ported `GameState` definitions only hold
/// `skill_ids`, so definition closures are supplied through
/// [`crate::port::draft::engine::contracts::SkillRuntime`].
///
/// TODO(runtime-glue): mirror the TS skill lookup helpers (`allSkills`,
/// `isCharacterInitiativeSkill`, `initiativeSkillsOfPlayer`) once the registry
/// is wired into `SkillRuntime`.
pub fn all_skills(
    cx: &SkillContext,
    state: &AnyState,
    trigger_on: contracts::EventName,
) -> Vec<std::sync::Arc<contracts::SkillDefinition>> {
    cx.ops
        .mutator
        .runtime()
        .skills_of_any_state(state, trigger_on)
}

/// `diceCostSizeOfCard(state, card)`.
///
/// TS computes the card's skill cost, applies attachment modifications and
/// returns `diceCostSize`. Draft approximation: ask the runtime for the play
/// skill definition and apply the base cost. Returns 0 when no play skill is
/// available.
pub fn dice_cost_size_of_card(state: &GameState, card: &EntityState) -> i32 {
    let _ = state;
    let _ = card;
    // TODO(runtime-glue): needs the `SkillRuntime` handle held by the mutator,
    // which the state-only signature does not carry. Callers inside
    // `SkillContext` should use `SkillContext::dice_cost_size_of_card` instead.
    0
}

/// `isCharacterInitiativeSkill(skill, allowTechnique)`.
pub fn is_character_initiative_skill(
    skill: &contracts::SkillInfo,
    allow_technique: bool,
) -> bool {
    contracts::is_character_initiative_skill(skill, allow_technique)
}

/// `sortDice(player, dice)`.
pub fn sort_dice(player: &PlayerState, dice: &[DiceType]) -> Vec<DiceType> {
    contract_sort_dice(player, dice)
}

/// `isSkillDisabled(state)`: checks the character's `disableSkill` status.
pub fn is_skill_disabled(character: &CharacterState) -> bool {
    contract_is_skill_disabled(character)
}

/// `diceCostSizeOfCard` using a `SkillRuntime`.
pub fn dice_cost_size_of_card_with_runtime(
    runtime: &dyn contracts::SkillRuntime,
    state: &GameState,
    card: &EntityState,
) -> i32 {
    let info = runtime.apply_attachment_modifications(state, card);
    contracts::dice_cost_size(&info.required_cost)
}

/// Plain state views (`PlainCharacterState` etc.) are simply the owned state
/// structs in Rust; aliases keep TS names discoverable.
pub type PlainCharacterState = CharacterState;
pub type PlainEntityState = EntityState;
pub type PlainAttachmentState = AttachmentState;
pub type PlainAnyState = AnyState;
pub type ExPlainEntityState = AnyState;
pub type EntityDefinitionFilterFn = Box<dyn Fn(&EntityDefinition) -> bool>;

/// Helper used by callers that need a character's element from a state.
pub fn element_of_character_state(character: &CharacterState) -> DiceType {
    element_of_character(&character.definition)
}

/// Helper for `DamageType` / `DiceType` conversions used in reactive modules.
pub fn is_elemental_damage(ty: DamageType) -> bool {
    matches!(
        ty,
        DamageType::Cryo
            | DamageType::Hydro
            | DamageType::Pyro
            | DamageType::Electro
            | DamageType::Anemo
            | DamageType::Geo
            | DamageType::Dendro
    )
}
