//! Port of `packages/core/src/runtime/reactive/character.ts`.
#![allow(dead_code)]

use super::base::{ReactiveKind, ReactiveStateBase};
use super::entity::Entity;
use super::utils::{
    element_of_character, get_active_character_index, is_skill_disabled, nation_of_character,
    weapon_of_character,
};
use crate::port::character::CharacterDefinition;
use crate::port::draft::engine::contracts::{get_entity_by_id, EngineError};
use crate::port::draft::engine::primitive_operations::CreateEntityOptions;
use crate::port::draft::query::utils::{Expression, IQuery, IUnorderedQuery};
use crate::port::draft::runtime::skill_context::{HealOption, SkillContext, Target};
use crate::port::entity::{EntityArea, EntityDefinition};
use crate::port::enums::{Aura, DamageType, DiceType};
use crate::port::state::{AnyState, CharacterState, EntityState, EntryStatus};

/// `CharacterPosition` from character.ts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharacterPosition {
    Active,
    Next,
    Prev,
    Standby,
}

impl CharacterPosition {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "active" => Some(CharacterPosition::Active),
            "next" => Some(CharacterPosition::Next),
            "prev" => Some(CharacterPosition::Prev),
            "standby" => Some(CharacterPosition::Standby),
            _ => None,
        }
    }
}

/// `CharacterBase<Vars>` / `ReadonlyCharacter` / `Character`.
///
/// TS splits readonly/read-write wrappers by `Meta["readonly"]`; Rust keeps a
/// single concrete `Character` with all helpers, mirroring the draft engine
/// pattern.
#[derive(Clone)]
pub struct Character {
    pub base: ReactiveStateBase,
}

impl Character {
    pub fn new(cx: &SkillContext, id: i64) -> Self {
        Self {
            base: ReactiveStateBase::new(cx.clone(), id, ReactiveKind::Character),
        }
    }

    pub fn from_base(base: ReactiveStateBase) -> Self {
        Self { base }
    }

    pub fn id(&self) -> i64 {
        self.base.id
    }

    pub fn skill_context(&self) -> &SkillContext {
        self.base.skill_context()
    }

    fn cx(&self) -> &SkillContext {
        self.base.skill_context()
    }

    /// `get [LatestStateSymbol]()`.
    pub fn latest(&self) -> Option<CharacterState> {
        match get_entity_by_id(&self.cx().raw_state(), self.base.id).ok()? {
            AnyState::Character(c) => Some(c),
            _ => None,
        }
    }

    pub fn state(&self) -> Option<CharacterState> {
        self.latest()
    }

    pub fn area(&self) -> Result<EntityArea, EngineError> {
        self.base.area()
    }

    pub fn who(&self) -> Option<u8> {
        self.base.who()
    }

    pub fn entry_status(&self) -> Option<EntryStatus> {
        self.latest().map(|s| s.entry_status)
    }

    /// Fetch a single variable; `CharacterVariables[Name]` in TS.
    pub fn get_variable(&self, name: &str) -> Option<i32> {
        self.cx().get_variable_of(self.base.id, name)
    }

    pub fn get_variable_or_zero(&self, name: &str) -> i32 {
        self.get_variable(name).unwrap_or(0)
    }

    pub fn set_variable(&self, name: &str, value: i32) -> Result<(), EngineError> {
        self.cx().set_variable_of(self.base.id, name, value)
    }

    pub fn add_variable(&self, name: &str, delta: i32) -> Result<(), EngineError> {
        self.cx().add_variable_of(self.base.id, name, delta)
    }

    /// Index of this character within its owner's `characters` array.
    pub fn position_index(&self) -> Result<usize, EngineError> {
        let who = self
            .who()
            .ok_or_else(|| EngineError::core("Invalid character index"))?;
        let state = self.cx().raw_state();
        let player = &state.players[who as usize];
        player
            .characters
            .iter()
            .position(|ch| ch.id == self.base.id)
            .ok_or_else(|| EngineError::core("Invalid character index"))
    }

    /// Port of `satisfyPosition(pos)`.
    pub fn satisfy_position(&self, pos: CharacterPosition) -> bool {
        let Some(who) = self.who() else {
            return false;
        };
        let state = self.cx().raw_state();
        let player = &state.players[who as usize];
        let Ok(active_idx) = get_active_character_index(player) else {
            return false;
        };
        let length = player.characters.len();
        if length == 0 {
            return false;
        }
        let is_active = player.active_character_id == self.base.id;
        let dx: isize = match pos {
            CharacterPosition::Active => return is_active,
            CharacterPosition::Standby => return !is_active,
            CharacterPosition::Next => {
                if is_active {
                    return false;
                }
                1
            }
            CharacterPosition::Prev => {
                if is_active {
                    return false;
                }
                -1
            }
        };
        let mut current_idx = active_idx as isize;
        // The loop terminates because the caller (this character) is alive, so
        // at worst it wraps back to itself.
        let alive = |idx: isize| -> bool {
            player.characters[(idx as usize) % length]
                .variables
                .get("alive")
                .map(|v| matches!(v, crate::port::state::VariableValue::Int(n) if *n != 0))
                .unwrap_or(true)
        };
        let mut guard = 0;
        loop {
            current_idx = (current_idx + dx + length as isize) % length as isize;
            if alive(current_idx) {
                return player.characters[current_idx as usize].id == self.base.id;
            }
            guard += 1;
            if guard > length {
                return false;
            }
        }
    }

    pub fn definition(&self) -> Option<CharacterDefinition> {
        self.latest().map(|s| s.definition)
    }

    /// Attached `status` / `equipment` entities wrapped reactively.
    pub fn entities(&self) -> Vec<Entity> {
        self.latest()
            .map(|state| {
                state
                    .entities
                    .iter()
                    .map(|e| Entity::new(self.cx(), e.id))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn raw_entities(&self) -> Vec<EntityState> {
        self.latest().map(|s| s.entities).unwrap_or_default()
    }

    pub fn health(&self) -> i32 {
        self.get_variable_or_zero("health")
    }

    pub fn energy(&self) -> i32 {
        self.get_variable_or_zero("energy")
    }

    pub fn aura(&self) -> Aura {
        crate::port::draft::engine::contracts::aura_from_i32(self.get_variable_or_zero("aura"))
    }

    pub fn max_health(&self) -> i32 {
        self.get_variable_or_zero("maxHealth")
    }

    pub fn max_energy(&self) -> i32 {
        self.get_variable_or_zero("maxEnergy")
    }

    pub fn is_active(&self) -> bool {
        self.satisfy_position(CharacterPosition::Active)
    }

    pub fn full_energy(&self) -> bool {
        self.energy() == self.max_energy()
    }

    pub fn element(&self) -> DiceType {
        self.definition()
            .as_ref()
            .map(element_of_character)
            .unwrap_or(DiceType::Void)
    }

    pub fn weapon_tag(&self) -> String {
        self.definition()
            .as_ref()
            .map(weapon_of_character)
            .unwrap_or_else(|| "otherWeapon".to_string())
    }

    pub fn nation_tags(&self) -> Vec<String> {
        self.definition()
            .as_ref()
            .map(nation_of_character)
            .unwrap_or_default()
    }

    pub fn is_mine(&self) -> bool {
        self.who() == Some(self.cx().self_who())
    }

    fn has_equipment_with_tag(&self, tag: &str) -> bool {
        self.raw_entities().iter().any(|e| {
            e.definition.entity_type == "equipment" && e.definition.tags.iter().any(|t| t == tag)
        })
    }

    pub fn has_artifact(&self) -> bool {
        self.has_equipment_with_tag("artifact")
    }

    pub fn has_weapon(&self) -> bool {
        self.has_equipment_with_tag("weapon")
    }

    pub fn has_technique(&self) -> bool {
        self.has_equipment_with_tag("technique")
    }

    pub fn has_equipment(&self, id: u32) -> bool {
        self.raw_entities()
            .iter()
            .any(|e| e.definition.entity_type == "equipment" && e.definition.id == id)
    }

    pub fn has_status(&self, id: u32) -> bool {
        self.raw_entities()
            .iter()
            .any(|e| e.definition.entity_type == "status" && e.definition.id == id)
    }

    pub fn has_nightsouls_blessing(&self) -> bool {
        self.raw_entities().iter().any(|e| {
            e.definition.entity_type == "status"
                && e.definition.tags.iter().any(|t| t == "nightsoulsBlessing")
        })
    }

    pub fn nightsouls_blessing(&self) -> Option<Entity> {
        self.raw_entities().iter().find_map(|e| {
            if e.definition.entity_type == "status"
                && e.definition.tags.iter().any(|t| t == "nightsoulsBlessing")
            {
                Some(Entity::new(self.cx(), e.id))
            } else {
                None
            }
        })
    }

    pub fn is_skill_disabled(&self) -> bool {
        self.latest()
            .map(|s| is_skill_disabled(&s))
            .unwrap_or(false)
    }

    pub fn gain_energy(&self, value: i32) -> Result<(), EngineError> {
        self.cx().gain_energy(value, Target::id(self.base.id))
    }

    pub fn heal(&self, value: i32, opt: Option<HealOption>) -> Result<(), EngineError> {
        self.cx().heal(value, Target::id(self.base.id), opt)
    }

    pub fn damage(&self, ty: DamageType, value: i32) -> Result<(), EngineError> {
        self.cx().damage(ty, value, Target::id(self.base.id))
    }

    pub fn apply(&self, ty: DamageType) -> Result<(), EngineError> {
        self.cx().apply(ty, Target::id(self.base.id))
    }

    pub fn add_status(
        &self,
        status: u32,
        opt: Option<CreateEntityOptions>,
    ) -> Result<Option<i64>, EngineError> {
        let area = self.area()?;
        self.cx()
            .create_entity("status", status, Some(area), opt.unwrap_or_default())
    }

    pub fn equip_id(
        &self,
        equipment: u32,
        opt: Option<CreateEntityOptions>,
    ) -> Result<(), EngineError> {
        self.cx()
            .equip_id(equipment, self.base.id, opt.unwrap_or_default())
    }

    pub fn equip_state(
        &self,
        equipment: &EntityState,
        opt: Option<CreateEntityOptions>,
    ) -> Result<(), EngineError> {
        self.cx()
            .equip_state(equipment.id, self.base.id, opt.unwrap_or_default())
    }

    pub fn unequip_artifact(&self) -> Result<(), EngineError> {
        let Some(entity) = self
            .raw_entities()
            .into_iter()
            .find(|e| e.definition.tags.iter().any(|t| t == "artifact"))
        else {
            return Ok(());
        };
        self.cx().unequip_entity(entity.id)
    }

    pub fn unequip_weapon(&self) -> Result<(), EngineError> {
        let Some(entity) = self
            .raw_entities()
            .into_iter()
            .find(|e| e.definition.tags.iter().any(|t| t == "weapon"))
        else {
            return Ok(());
        };
        self.cx().unequip_entity(entity.id)
    }

    /// `loseEnergy(count = 1)`: clamps at 0 and returns the actual loss.
    pub fn lose_energy(&self, count: i32) -> Result<i32, EngineError> {
        let original = self.energy();
        let final_value = (original - count).max(0);
        self.set_variable("energy", final_value)?;
        Ok(original - final_value)
    }

    /// Characters (and passive skills) cannot be disposed.
    pub fn dispose(&self) -> Result<(), EngineError> {
        Err(EngineError::data(
            "Cannot dispose character (or passive skill)",
        ))
    }

    pub fn variables(&self) -> super::variable::ReactiveVariables {
        self.base.variables()
    }

    pub fn to_expression_unordered(&self) -> Expression {
        self.base.to_expression_unordered()
    }
}

impl IUnorderedQuery for Character {
    fn toExpressionUnordered(&self) -> Expression {
        self.to_expression_unordered()
    }
}

impl IQuery for Character {
    fn toExpression(&self) -> Expression {
        self.to_expression_unordered()
    }
}

pub type ReadonlyCharacter = Character;
pub type TypedCharacter = Character;
pub type CharacterBase = Character;
