//! Port of `packages/core/src/runtime/skill.ts` (piovium/genius-invokation).
//!
//! Contains the runtime skill/event plumbing:
//! * `ListenTo` relative listening constants (re-exported from `gts_vm` so both
//!   drafts share one enum),
//! * `checkRelative` area matching,
//! * `detailedEventDictionary`: mapping data-facing detailed event names onto
//!   internal engine `EventName`s plus predicate filters,
//! * `customEventDescriptor`,
//! * `buildTargetGetter` cartesian composition of target queries.
//!
//! Gaps (`TODO(runtime-glue)`):
//! * `ModifyAction*` filters in TS inspect an `ActionEventArg` carrying the
//!   *current mutated* cost map. The ported engine event data already stores a
//!   `cost` snapshot and exposes the same helpers; the helper layering differs
//!   slightly (documented in the predicate bodies).
//! * `customEventDescriptor` compares event identity in TS. Rust `CustomEvent`
//!   has `name` + `inline`, which is the equivalent identity available here.
#![allow(dead_code)]
#![allow(non_snake_case)]

use std::collections::HashMap;
use std::sync::Arc;

use crate::port::custom_event::CustomEvent;
use crate::port::draft::engine::contracts::{
    self, area_who, dice_cost_size, flip, get_active_character_index, get_entity_area,
    ActionInfo, ChangeDirection, DamageOrHealEventArgData, EngineError, EventArg, EventArgKind,
    EventName, InitiativeSkillEventArg, RemoveEntityReason, SkillArg, SkillInfo,
};
use crate::port::draft::engine::primitive_operations::PrimitiveOperations;
use crate::port::draft::runtime::skill_context::{SkillContext, SkillContextOptions};
use crate::port::entity::{EntityArea, USAGE_PER_ROUND_VARIABLE_NAMES};
use crate::port::enums::DamageType;
use crate::port::state::{AnyState, EntryStatus, GameState};

pub use crate::port::draft::gts_vm::ListenTo;

/// Rust equivalent of the `ListenTo` const object from skill.ts:
/// `{ Myself: "myself", SameArea: "sameArea", SamePlayer: "samePlayer", All: "all" }`.
pub mod listen_to {
    use super::ListenTo;
    pub const MYSELF: ListenTo = ListenTo::Myself;
    pub const SAME_AREA: ListenTo = ListenTo::SameArea;
    pub const SAME_PLAYER: ListenTo = ListenTo::SamePlayer;
    pub const ALL: ListenTo = ListenTo::All;
}

/// `RelativeArg` used by descriptor filters: identifies the listening skill's
/// caller and its configured `listenTo` scope.
#[derive(Clone)]
pub struct RelativeArg {
    pub caller_id: i64,
    pub caller_area: EntityArea,
    pub listen_to: ListenTo,
}

impl RelativeArg {
    pub fn new(caller_id: i64, caller_area: EntityArea, listen_to: ListenTo) -> Self {
        Self {
            caller_id,
            caller_area,
            listen_to,
        }
    }
}

/// Rust equivalent of the overloaded `number | { who } | EntityArea` argument
/// to `checkRelative`.
#[derive(Clone)]
pub enum RelativeTarget {
    Id(i64),
    Who(u8),
    Area(EntityArea),
}

impl From<i64> for RelativeTarget {
    fn from(value: i64) -> Self {
        RelativeTarget::Id(value)
    }
}

impl From<EntityArea> for RelativeTarget {
    fn from(value: EntityArea) -> Self {
        RelativeTarget::Area(value)
    }
}

/// Helper for the TS object literal `{ who: e.who }` passed to checkRelative.
/// Only the `who` matters to the logic.
pub fn relative_who(who: u8) -> RelativeTarget {
    RelativeTarget::Who(who)
}

/// `checkRelative(state, entityIdOrArea, r)` from skill.ts.
pub fn check_relative(
    state: &GameState,
    entity_id_or_area: RelativeTarget,
    r: &RelativeArg,
) -> bool {
    let entity_area = match &entity_id_or_area {
        RelativeTarget::Who(who) => {
            if r.listen_to == ListenTo::All {
                return true;
            } else {
                return r.caller_area.who() == *who;
            }
        }
        RelativeTarget::Id(id) => match get_entity_area(state, *id) {
            Ok(area) => area,
            Err(_) => return false,
        },
        RelativeTarget::Area(area) => area.clone(),
    };
    switch_listen(&entity_area, &entity_id_or_area, r)
}

fn switch_listen(
    entity_area: &EntityArea,
    original: &RelativeTarget,
    r: &RelativeArg,
) -> bool {
    match r.listen_to {
        ListenTo::Myself => match original {
            RelativeTarget::Id(id) => r.caller_id == *id,
            RelativeTarget::Area(area) => area_who(area) == area_who(&r.caller_area)
                && entity_area_eq_id(area, &r.caller_area, r.caller_id),
            RelativeTarget::Who(_) => false,
        },
        ListenTo::SameArea => {
            if matches!(r.caller_area, EntityArea::Characters { .. }) {
                if let (
                    EntityArea::Characters {
                        character_id: caller_ch, ..
                    },
                    EntityArea::Characters {
                        character_id: entity_ch,
                        ..
                    },
                ) = (&r.caller_area, entity_area)
                {
                    return caller_ch == entity_ch;
                }
                return false;
            }
            // TS fallthrough: SameArea -> SamePlayer when caller isn't in
            // characters area.
            r.caller_area.who() == entity_area.who()
        }
        ListenTo::SamePlayer => r.caller_area.who() == entity_area.who(),
        ListenTo::All => true,
    }
}

fn entity_area_eq_id(area: &EntityArea, _caller: &EntityArea, caller_id: i64) -> bool {
    // Id-level equality was already resolved into an EntityArea; for the
    // `Myself` branch with an Area argument TS compares `callerId === entity`
    // (which for an EntityArea argument is structurally false). Keeping the
    // explicit arm mirrors the TS type narrowing without inventing identity.
    let _ = (area, caller_id);
    false
}

/// Helper trait for areas (mirrors TS `area.who`).
pub trait AreaWhoExt {
    fn who(&self) -> u8;
}

impl AreaWhoExt for EntityArea {
    fn who(&self) -> u8 {
        area_who(self)
    }
}

// ---------------------------------------------------------------------------
// Descriptor plumbing
// ---------------------------------------------------------------------------

/// A descriptor filter receives the event arg, the listening-relative info and
/// the current state (the third arg is only used by `handCardInserted` /
/// `drawCard` in TS).
pub type DescriptorFilter =
    Arc<dyn Fn(&EventArg, &RelativeArg, &GameState) -> bool + Send + Sync>;

/// `Descriptor<E> = readonly [E, filter]` from skill.ts.
#[derive(Clone)]
pub struct EventDescriptor {
    pub name: EventName,
    pub filter: DescriptorFilter,
}

impl EventDescriptor {
    pub fn new<F>(name: EventName, filter: F) -> Self
    where
        F: Fn(&EventArg, &RelativeArg, &GameState) -> bool + Send + Sync + 'static,
    {
        Self {
            name,
            filter: Arc::new(filter),
        }
    }

    /// Invoke the descriptor filter (defaults to true when no predicate is
    /// supplied, matching `defineDescriptor`'s `filter ?? (() => true)`).
    pub fn matches(&self, e: &EventArg, listen: &RelativeArg, current: &GameState) -> bool {
        (self.filter)(e, listen, current)
    }

    /// The internal event name string.
    pub fn name_str(&self) -> &'static str {
        self.name.as_str()
    }
}

fn define_descriptor<F>(name: EventName, filter: F) -> EventDescriptor
where
    F: Fn(&EventArg, &RelativeArg, &GameState) -> bool + Send + Sync + 'static,
{
    EventDescriptor::new(name, filter)
}

// ---------------------------------------------------------------------------
// Event field accessors matching TS EventArg subclasses
// ---------------------------------------------------------------------------

/// `EventArg.who` (PlayerEventArg / ActionEventArg / CharacterEventArg...).
fn event_who(e: &EventArg) -> Option<u8> {
    e.who()
}

/// `ActionEventArg.action` / `ModifyActionEventArg.action`.
fn event_action(e: &EventArg) -> Option<&ActionInfo> {
    match &e.kind {
        EventArgKind::Action { action, .. } => Some(action),
        EventArgKind::ModifyAction(d) => Some(&d.action),
        _ => None,
    }
}

/// `e.onTimeState` (the snapshot stored on `EventArgBase`).
fn on_time_state(e: &EventArg) -> &GameState {
    &e.base.on_time_state
}

/// For PlayerEventArg-like events, TS passes `{ who: e.who }` to
/// `checkRelative(e.onTimeState, { who: e.who }, r)`.
fn check_who(e: &EventArg, r: &RelativeArg) -> bool {
    match event_who(e) {
        Some(who) => check_relative(on_time_state(e), RelativeTarget::Who(who), r),
        None => false,
    }
}

fn call_is_character_skill(e: &EventArg) -> bool {
    action_use_skill(e)
        .map(|info| contracts::is_character_initiative_skill(&info.skill, false))
        .unwrap_or(false)
}

fn action_use_skill(e: &EventArg) -> Option<&contracts::UseSkillInfo> {
    match event_action(e)? {
        ActionInfo::UseSkill(info) => Some(info),
        _ => None,
    }
}

fn action_is_technique(e: &EventArg) -> bool {
    action_use_skill(e)
        .map(|info| info.skill.definition.skill_type == Some(contracts::SkillType::Technique))
        .unwrap_or(false)
}

fn action_is_switch(e: &EventArg) -> bool {
    matches!(event_action(e), Some(ActionInfo::SwitchActive(_)))
}

fn action_is_play_card(e: &EventArg) -> bool {
    matches!(event_action(e), Some(ActionInfo::PlayCard(_)))
}

fn action_is_fast(e: &EventArg) -> bool {
    match &e.kind {
        EventArgKind::ModifyAction(d) => d.fast,
        _ => false,
    }
}

fn action_can_deduct_cost(e: &EventArg) -> bool {
    match &e.kind {
        EventArgKind::ModifyAction(d) => dice_cost_size(&d.cost) > 0,
        _ => false,
    }
}

fn action_can_deduct_void_cost(e: &EventArg) -> bool {
    match &e.kind {
        EventArgKind::ModifyAction(d) => d
            .cost
            .get(&crate::port::enums::DiceType::Void)
            .copied()
            .unwrap_or(0)
            > 0,
        _ => false,
    }
}

fn action_skill_caller_id(e: &EventArg) -> Option<i64> {
    match event_action(e)? {
        ActionInfo::UseSkill(info) => Some(info.skill.caller.id()),
        ActionInfo::PlayCard(info) => Some(info.skill.caller.id()),
        _ => None,
    }
}

fn action_target(skill: &contracts::SkillInfoRef) -> &contracts::SkillInfo {
    skill.as_ref()
}

fn modify_damage_info(e: &EventArg) -> Option<contracts::DamageInfo> {
    match &e.kind {
        EventArgKind::ModifyDamage(d) => Some(d.get_damage_info()),
        _ => None,
    }
}

fn is_debuff(state: &GameState, damage_info: &contracts::DamageInfo) -> bool {
    let source_who = get_entity_area(state, damage_info.source.id())
        .map(|a| area_who(&a))
        .unwrap_or(0);
    let target_who = get_entity_area(state, damage_info.target.id)
        .map(|a| area_who(&a))
        .unwrap_or(1);
    source_who == target_who
}

fn use_skill_event_arg(e: &EventArg) -> Option<&contracts::UseSkillEventArgData> {
    match &e.kind {
        EventArgKind::UseSkill(d) => Some(d),
        _ => None,
    }
}

fn skill_omit_events(e: &EventArg) -> bool {
    use_skill_event_arg(e)
        .and_then(|d| d.skill_info.definition.initiative_skill_config.as_ref())
        .map(|cfg| cfg.omit_events)
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// detailedEventDictionary
// ---------------------------------------------------------------------------

/// Build the Rust equivalent of `detailedEventDictionary` from skill.ts.
///
/// The returned map owns cloned `Arc` filters; callers can cache it or call
/// per-lookup helpers [`detailed_event_descriptor`] / [`event_descriptor_name`].
pub fn detailed_event_dictionary() -> HashMap<&'static str, EventDescriptor> {
    let mut d: HashMap<&'static str, EventDescriptor> = HashMap::new();

    d.insert(
        "roll",
        define_descriptor(EventName::ModifyRoll, |e, r, _cur| check_who(e, r)),
    );
    d.insert(
        "addDice",
        define_descriptor(EventName::ModifyAction0, |e, r, _cur| check_who(e, r)),
    );
    d.insert(
        "deductElementDice",
        define_descriptor(EventName::ModifyAction1, |e, r, _cur| check_who(e, r)),
    );
    d.insert(
        "deductOmniDice",
        define_descriptor(EventName::ModifyAction2, |e, r, _cur| {
            check_who(e, r) && action_can_deduct_cost(e)
        }),
    );
    d.insert(
        "deductOmniDiceSwitch",
        define_descriptor(EventName::ModifyAction2, |e, r, _cur| {
            check_who(e, r) && action_is_switch(e) && action_can_deduct_cost(e)
        }),
    );
    d.insert(
        "deductOmniDiceCard",
        define_descriptor(EventName::ModifyAction2, |e, r, _cur| {
            check_who(e, r) && action_is_play_card(e) && action_can_deduct_cost(e)
        }),
    );
    d.insert(
        "deductAllDiceCard",
        define_descriptor(EventName::ModifyAction3, |e, r, _cur| {
            check_who(e, r) && action_is_play_card(e) && action_can_deduct_cost(e)
        }),
    );
    d.insert(
        "deductVoidDiceSkill",
        define_descriptor(EventName::ModifyAction0, |e, r, _cur| {
            call_is_character_skill(e)
                && action_skill_caller_id(e)
                    .map(|id| check_relative(on_time_state(e), RelativeTarget::Id(id), r))
                    .unwrap_or(false)
                && action_can_deduct_void_cost(e)
        }),
    );
    d.insert(
        "deductElementDiceSkill",
        define_descriptor(EventName::ModifyAction1, |e, r, _cur| {
            call_is_character_skill(e)
                && action_skill_caller_id(e)
                    .map(|id| check_relative(on_time_state(e), RelativeTarget::Id(id), r))
                    .unwrap_or(false)
        }),
    );
    d.insert(
        "deductOmniDiceSkill",
        define_descriptor(EventName::ModifyAction2, |e, r, _cur| {
            call_is_character_skill(e)
                && action_skill_caller_id(e)
                    .map(|id| check_relative(on_time_state(e), RelativeTarget::Id(id), r))
                    .unwrap_or(false)
                && action_can_deduct_cost(e)
        }),
    );
    d.insert(
        "deductOmniDiceTechnique",
        define_descriptor(EventName::ModifyAction2, |e, r, _cur| {
            action_is_technique(e)
                && action_skill_caller_id(e)
                    .map(|id| check_relative(on_time_state(e), RelativeTarget::Id(id), r))
                    .unwrap_or(false)
                && action_can_deduct_cost(e)
        }),
    );
    d.insert(
        "beforeFastSwitch",
        define_descriptor(EventName::ModifyAction4, |e, r, _cur| {
            check_who(e, r) && action_is_switch(e) && !action_is_fast(e)
        }),
    );
    d.insert(
        "modifySkillDamageType",
        define_descriptor(EventName::ModifyDamage0, |e, r, _cur| {
            let Some(info) = modify_damage_info(e) else {
                return false;
            };
            info.damage_type != DamageType::Piercing
                && check_relative(on_time_state(e), RelativeTarget::Id(info.source.id()), r)
                && definition_type_of_any_ref(&info.source) == "character"
                && info.from_reaction.is_none()
        }),
    );
    d.insert(
        "increaseDamage",
        define_descriptor(EventName::ModifyDamage1, |e, r, _cur| {
            let Some(info) = modify_damage_info(e) else {
                return false;
            };
            info.damage_type != DamageType::Piercing
                && check_relative(on_time_state(e), RelativeTarget::Id(info.source.id()), r)
                && !is_debuff(on_time_state(e), &info)
        }),
    );
    d.insert(
        "increaseSkillDamage",
        define_descriptor(EventName::ModifyDamage1, |e, r, _cur| {
            let Some(info) = modify_damage_info(e) else {
                return false;
            };
            info.damage_type != DamageType::Piercing
                && check_relative(on_time_state(e), RelativeTarget::Id(info.source.id()), r)
                && definition_type_of_any_ref(&info.source) == "character"
                && info.from_reaction.is_none()
        }),
    );
    d.insert(
        "increaseTechniqueDamage",
        define_descriptor(EventName::ModifyDamage1, |e, r, _cur| {
            let Some(info) = modify_damage_info(e) else {
                return false;
            };
            info.damage_type != DamageType::Piercing
                && check_relative(on_time_state(e), RelativeTarget::Id(info.source.id()), r)
                && info.via.definition.skill_type == Some(contracts::SkillType::Technique)
                && info.from_reaction.is_none()
        }),
    );
    d.insert(
        "multiplySkillDamage",
        define_descriptor(EventName::ModifyDamage2, |e, r, _cur| {
            let Some(info) = modify_damage_info(e) else {
                return false;
            };
            info.damage_type != DamageType::Piercing
                && check_relative(on_time_state(e), RelativeTarget::Id(info.source.id()), r)
                && definition_type_of_any_ref(&info.source) == "character"
                && info.from_reaction.is_none()
        }),
    );
    d.insert(
        "increaseDamaged",
        define_descriptor(EventName::ModifyDamage1, |e, r, _cur| {
            let Some(info) = modify_damage_info(e) else {
                return false;
            };
            info.damage_type != DamageType::Piercing
                && check_relative(on_time_state(e), RelativeTarget::Id(info.target.id), r)
        }),
    );
    d.insert(
        "multiplyDamaged",
        define_descriptor(EventName::ModifyDamage2, |e, r, _cur| {
            let Some(info) = modify_damage_info(e) else {
                return false;
            };
            info.damage_type != DamageType::Piercing
                && check_relative(on_time_state(e), RelativeTarget::Id(info.target.id), r)
        }),
    );
    d.insert(
        "decreaseDamaged",
        define_descriptor(EventName::ModifyDamage3, |e, r, _cur| {
            let Some(info) = modify_damage_info(e) else {
                return false;
            };
            info.damage_type != DamageType::Piercing
                && info.value > 0
                && check_relative(on_time_state(e), RelativeTarget::Id(info.target.id), r)
        }),
    );
    d.insert(
        "cancelHealed",
        define_descriptor(EventName::ModifyHeal0, |e, r, _cur| match &e.kind {
            EventArgKind::ModifyHeal(d) => {
                check_relative(
                    on_time_state(e),
                    RelativeTarget::Id(d.heal_info.target.id),
                    r,
                ) && d.modifiable()
                    && !d.cancelled
            }
            _ => false,
        }),
    );
    d.insert(
        "decreaseHealed",
        define_descriptor(EventName::ModifyHeal1, |e, r, _cur| match &e.kind {
            EventArgKind::ModifyHeal(d) => {
                check_relative(
                    on_time_state(e),
                    RelativeTarget::Id(d.heal_info.target.id),
                    r,
                ) && d.modifiable()
                    && !d.cancelled
            }
            _ => false,
        }),
    );
    d.insert(
        "beforeDefeated",
        define_descriptor(EventName::ModifyZeroHealth, |e, r, _cur| match &e.kind {
            EventArgKind::ZeroHealth(d) => {
                check_relative(on_time_state(e), RelativeTarget::Id(d.character.id), r)
                    && d.immune_info.is_none()
            }
            _ => false,
        }),
    );
    d.insert(
        "roundBegin",
        define_descriptor(EventName::OnRoundBegin, |_e, _r, _cur| true),
    );
    d.insert(
        "roundEnd",
        define_descriptor(EventName::OnRoundEnd, |_e, _r, _cur| true),
    );
    d.insert(
        "actionPhase",
        define_descriptor(EventName::OnActionPhase, |_e, _r, _cur| true),
    );
    d.insert(
        "endPhase",
        define_descriptor(EventName::OnEndPhase, |_e, _r, _cur| true),
    );
    d.insert(
        "beforeAction",
        define_descriptor(EventName::OnBeforeAction, |e, r, _cur| check_who(e, r)),
    );
    d.insert(
        "replaceActionBySkill",
        define_descriptor(EventName::ReplaceAction, |e, r, _cur| {
            let Some(who) = event_who(e) else {
                return false;
            };
            let state = on_time_state(e);
            let player = &state.players[who as usize];
            let active_char = get_active_character_index(player)
                .ok()
                .and_then(|idx| player.characters.get(idx));
            match active_char {
                Some(active) => {
                    check_relative(state, RelativeTarget::Id(active.id), r)
                        && !contracts::is_skill_disabled(active)
                }
                None => false,
            }
        }),
    );
    d.insert(
        "action",
        define_descriptor(EventName::OnAction, |e, r, _cur| check_who(e, r)),
    );
    d.insert(
        "playCard",
        define_descriptor(EventName::OnPlayCard, |e, r, _cur| check_who(e, r)),
    );
    d.insert(
        "beforeSkill",
        define_descriptor(EventName::OnBeforeUseSkill, |e, r, _cur| {
            use_skill_event_arg(e)
                .map(|d| {
                    check_relative(on_time_state(e), RelativeTarget::Area(d.caller_area.clone()), r)
                        && contracts::is_character_initiative_skill(&d.skill_info, false)
                        && !skill_omit_events(e)
                })
                .unwrap_or(false)
        }),
    );
    d.insert(
        "beforeTechnique",
        define_descriptor(EventName::OnBeforeUseSkill, |e, r, _cur| {
            use_skill_event_arg(e)
                .map(|d| {
                    check_relative(on_time_state(e), RelativeTarget::Area(d.caller_area.clone()), r)
                        && d.skill_info.definition.skill_type == Some(contracts::SkillType::Technique)
                        && !skill_omit_events(e)
                })
                .unwrap_or(false)
        }),
    );
    d.insert(
        "useSkill",
        define_descriptor(EventName::OnUseSkill, |e, r, _cur| {
            use_skill_event_arg(e)
                .map(|d| {
                    check_relative(on_time_state(e), RelativeTarget::Area(d.caller_area.clone()), r)
                        && contracts::is_character_initiative_skill(&d.skill_info, false)
                        && !skill_omit_events(e)
                })
                .unwrap_or(false)
        }),
    );
    d.insert(
        "useTechnique",
        define_descriptor(EventName::OnUseSkill, |e, r, _cur| {
            use_skill_event_arg(e)
                .map(|d| {
                    check_relative(on_time_state(e), RelativeTarget::Area(d.caller_area.clone()), r)
                        && d.skill_info.definition.skill_type == Some(contracts::SkillType::Technique)
                        && !skill_omit_events(e)
                })
                .unwrap_or(false)
        }),
    );
    d.insert(
        "useSkillOrTechnique",
        define_descriptor(EventName::OnUseSkill, |e, r, _cur| {
            use_skill_event_arg(e)
                .map(|d| {
                    check_relative(on_time_state(e), RelativeTarget::Area(d.caller_area.clone()), r)
                        && contracts::is_character_initiative_skill(&d.skill_info, true)
                        && !skill_omit_events(e)
                })
                .unwrap_or(false)
        }),
    );
    d.insert(
        "declareEnd",
        define_descriptor(EventName::OnDeclareEnd, |e, r, _cur| check_who(e, r)),
    );
    d.insert(
        "switchActive",
        define_descriptor(EventName::OnSwitchActive, |e, r, _cur| match &e.kind {
            EventArgKind::SwitchActive(d) => {
                let state = on_time_state(e);
                (d.switch_info.from.as_ref().map(|from| {
                    check_relative(state, RelativeTarget::Id(from.id), r)
                }) == Some(true))
                    || check_relative(state, RelativeTarget::Id(d.switch_info.to.id), r)
            }
            _ => false,
        }),
    );
    d.insert(
        "discard",
        define_descriptor(EventName::OnDispose, |e, r, _cur| {
            dispose_is_discard(e) && check_who(e, r)
        }),
    );
    d.insert(
        "discardOrTuneCard",
        define_descriptor(EventName::OnDispose, |e, r, _cur| {
            dispose_is_discard_or_tuning(e) && check_who(e, r)
        }),
    );
    d.insert(
        "selfDiscard",
        define_descriptor(EventName::OnDispose, |e, r, _cur| {
            dispose_entity_id(e) == Some(r.caller_id) && dispose_is_discard(e)
        }),
    );
    d.insert(
        "dealDamage",
        define_descriptor(EventName::OnDamageOrHeal, |e, r, _cur| {
            e.is_damage()
                && e.as_damage()
                    .and_then(|d| d.damage_set.damages.first())
                    .map(|dmg| {
                        check_relative(on_time_state(e), RelativeTarget::Id(dmg.source.id()), r)
                    })
                    .unwrap_or(false)
        }),
    );
    d.insert(
        "skillDamage",
        define_descriptor(EventName::OnDamageOrHeal, |e, r, _cur| {
            if !e.is_damage() {
                return false;
            }
            let Some(d) = e.as_damage() else {
                return false;
            };
            let Some(first) = d.damage_set.damages.first() else {
                return false;
            };
            check_relative(on_time_state(e), RelativeTarget::Id(first.source.id()), r)
                && definition_type_of_any_ref(&first.source) == "character"
                && d.damage_set
                    .damages
                    .iter()
                    .all(|damage| damage.from_reaction.is_none())
        }),
    );
    d.insert(
        "damaged",
        define_descriptor(EventName::OnDamageOrHeal, |e, r, _cur| {
            e.is_damage()
                && e.as_damage()
                    .map(|d| {
                        check_relative(on_time_state(e), RelativeTarget::Id(d.target.id), r)
                    })
                    .unwrap_or(false)
        }),
    );
    d.insert(
        "healed",
        define_descriptor(EventName::OnDamageOrHeal, |e, r, _cur| {
            e.is_heal()
                && e.as_heal()
                    .map(|d| {
                        check_relative(
                            on_time_state(e),
                            RelativeTarget::Id(d.heal_info.target.id),
                            r,
                        )
                    })
                    .unwrap_or(false)
        }),
    );
    d.insert(
        "damagedOrHealed",
        define_descriptor(EventName::OnDamageOrHeal, |e, r, _cur| {
            let char_id = match &e.kind {
                EventArgKind::DamageOrHeal(DamageOrHealEventArgData::Damage(d)) => {
                    Some(d.target.id)
                }
                EventArgKind::DamageOrHeal(DamageOrHealEventArgData::Heal(d)) => {
                    Some(d.heal_info.target.id)
                }
                _ => None,
            };
            char_id
                .map(|id| check_relative(on_time_state(e), RelativeTarget::Id(id), r))
                .unwrap_or(false)
        }),
    );
    d.insert(
        "modifyReaction",
        define_descriptor(EventName::ModifyReaction, |e, r, _cur| match &e.kind {
            EventArgKind::ModifyReaction(d) => check_relative(
                on_time_state(e),
                RelativeTarget::Id(d.reaction_info.target.id),
                r,
            ),
            _ => false,
        }),
    );
    d.insert(
        "reaction",
        define_descriptor(EventName::OnReaction, |e, r, _cur| match &e.kind {
            EventArgKind::Reaction(d) => check_relative(
                on_time_state(e),
                RelativeTarget::Id(d.reaction_info.target.id),
                r,
            ),
            _ => false,
        }),
    );
    d.insert(
        "dealReaction",
        define_descriptor(EventName::OnReaction, |e, r, _cur| match &e.kind {
            EventArgKind::Reaction(d) => check_relative(
                on_time_state(e),
                RelativeTarget::Id(d.reaction_info.via.caller.id()),
                r,
            ),
            _ => false,
        }),
    );
    d.insert(
        "selfEnter",
        define_descriptor(EventName::OnEnter, |e, r, _cur| {
            enter_entity_id(e) == Some(r.caller_id)
        }),
    );
    d.insert(
        "entityEnter",
        define_descriptor(EventName::OnEnter, |e, r, _cur| {
            enter_entity_id(e)
                .map(|id| check_relative(on_time_state(e), RelativeTarget::Id(id), r))
                .unwrap_or(false)
        }),
    );
    d.insert(
        "selfDispose",
        define_descriptor(EventName::OnDispose, |e, r, _cur| {
            dispose_entity_id(e) == Some(r.caller_id)
        }),
    );
    d.insert(
        "entityDispose",
        define_descriptor(EventName::OnDispose, |e, r, _cur| {
            !dispose_is_discard_or_tuning(e)
                && dispose_entity_id(e)
                    .map(|id| check_relative(on_time_state(e), RelativeTarget::Id(id), r))
                    .unwrap_or(false)
        }),
    );
    d.insert(
        "defeated",
        define_descriptor(EventName::OnDamageOrHeal, |e, r, _cur| {
            e.as_damage()
                .map(|d| {
                    d.damage_set.cause_defeated
                        && check_relative(on_time_state(e), RelativeTarget::Id(d.target.id), r)
                })
                .unwrap_or(false)
        }),
    );
    d.insert(
        "generateDice",
        define_descriptor(EventName::OnGenerateDice, |e, r, _cur| check_who(e, r)),
    );
    d.insert(
        "cancelConsumeNightsoul",
        define_descriptor(EventName::ModifyChangeVariable, |e, r, _cur| {
            variable_matches(e, "nightsoul", ChangeDirection::Decrease, true, r)
        }),
    );
    d.insert(
        "consumeNightsoul",
        define_descriptor(EventName::OnChangeVariable, |e, r, _cur| {
            variable_matches(e, "nightsoul", ChangeDirection::Decrease, false, r)
        }),
    );
    d.insert(
        "gainNightsoul",
        define_descriptor(EventName::OnChangeVariable, |e, r, _cur| {
            variable_matches(e, "nightsoul", ChangeDirection::Increase, false, r)
        }),
    );
    d.insert(
        "consumeUsage",
        define_descriptor(EventName::OnChangeVariable, |e, r, _cur| {
            variable_matches(e, "usage", ChangeDirection::Decrease, false, r)
        }),
    );
    d.insert(
        "gainUsage",
        define_descriptor(EventName::OnChangeVariable, |e, r, _cur| {
            variable_matches(e, "usage", ChangeDirection::Increase, false, r)
        }),
    );
    d.insert(
        "consumeEffect",
        define_descriptor(EventName::OnChangeVariable, |e, r, _cur| {
            variable_matches(e, "effect", ChangeDirection::Decrease, false, r)
        }),
    );
    d.insert(
        "gainEffect",
        define_descriptor(EventName::OnChangeVariable, |e, r, _cur| {
            variable_matches(e, "effect", ChangeDirection::Increase, false, r)
        }),
    );
    d.insert(
        "selectCard",
        define_descriptor(EventName::OnSelectCard, |e, r, _cur| check_who(e, r)),
    );
    d.insert(
        "selectOption",
        define_descriptor(EventName::OnSelectOption, |e, r, _cur| match &e.kind {
            EventArgKind::SelectOption(d) => {
                check_relative(on_time_state(e), RelativeTarget::Id(d.via.caller.id()), r)
            }
            _ => false,
        }),
    );
    d.insert(
        "adventure",
        define_descriptor(EventName::OnAdventure, |e, r, _cur| check_who(e, r)),
    );
    d.insert(
        "selfActivated",
        define_descriptor(EventName::OnEntrySettled, |e, r, _cur| {
            entry_settled_entity_id(e) == Some(r.caller_id)
        }),
    );
    d.insert(
        "selfHandCardInserted",
        define_descriptor(EventName::OnEntrySettled, |e, r, _cur| {
            entry_is_hci(e)
                && entry_settled_entity_id(e) == Some(r.caller_id)
                && !matches!(r.caller_area, EntityArea::Pile { .. })
        }),
    );
    d.insert(
        "handCardInserted",
        define_descriptor(EventName::OnEntrySettled, |e, r, cur_state| {
            if !entry_is_hci(e) {
                return false;
            }
            let Some(entity_id) = entry_settled_entity_id(e) else {
                return false;
            };
            let area = get_entity_area(cur_state, entity_id);
            check_who(e, r)
                && area
                    .map(|a| {
                        let who = area_who(&a);
                        event_who(e) == Some(who) && !entry_overflowed(e)
                    })
                    .unwrap_or(false)
        }),
    );
    d.insert(
        "drawCard",
        define_descriptor(EventName::OnEntrySettled, |e, r, cur_state| {
            if !entry_is_hci(e) {
                return false;
            }
            let Some(entity_id) = entry_settled_entity_id(e) else {
                return false;
            };
            let area = get_entity_area(cur_state, entity_id);
            check_who(e, r)
                && entry_from_drawn(e)
                && (area
                    .map(|a| matches!(a, EntityArea::Hands { .. }))
                    .unwrap_or(false)
                    || entry_overflowed(e))
        }),
    );

    d
}

fn definition_type_of_any_ref(state: &AnyState) -> &'static str {
    contracts::definition_type_of_any(state)
}

fn dispose_is_discard(e: &EventArg) -> bool {
    matches!(
        &e.kind,
        EventArgKind::Dispose(d) if d.reason == RemoveEntityReason::Discarded
    )
}

fn dispose_is_discard_or_tuning(e: &EventArg) -> bool {
    matches!(
        &e.kind,
        EventArgKind::Dispose(d)
            if d.reason == RemoveEntityReason::Discarded
                || d.reason == RemoveEntityReason::ElementalTuning
    )
}

fn dispose_entity_id(e: &EventArg) -> Option<i64> {
    match &e.kind {
        EventArgKind::Dispose(d) => Some(d.entity.id()),
        _ => None,
    }
}

fn enter_entity_id(e: &EventArg) -> Option<i64> {
    match &e.kind {
        EventArgKind::Enter(d) => Some(d.new_state.id()),
        _ => None,
    }
}

fn entry_settled_entity_id(e: &EventArg) -> Option<i64> {
    match &e.kind {
        EventArgKind::EntrySettled(d) => Some(d.entity.id()),
        _ => None,
    }
}

fn entry_is_hci(e: &EventArg) -> bool {
    match &e.kind {
        EventArgKind::EntrySettled(d) => matches!(
            d.entity,
            AnyState::Character(_) | AnyState::Entity(_)
        ) && matches!(
            contracts::entry_status_of_any(&d.entity),
            Some(EntryStatus::Pending) | Some(EntryStatus::PendingFromDrawn)
        ),
        _ => false,
    }
}

fn entry_from_drawn(e: &EventArg) -> bool {
    matches!(&e.kind, EventArgKind::EntrySettled(d) if d.from_drawn)
}

fn entry_overflowed(e: &EventArg) -> bool {
    matches!(&e.kind, EventArgKind::EntrySettled(d) if d.overflowed)
}

fn variable_matches(
    e: &EventArg,
    var_name: &str,
    direction: ChangeDirection,
    require_not_cancelled: bool,
    r: &RelativeArg,
) -> bool {
    let data = match &e.kind {
        EventArgKind::BeforeVariable(d) | EventArgKind::Variable(d) => d,
        _ => return false,
    };
    data.info.var_name == var_name
        && check_relative(on_time_state(e), RelativeTarget::Area(data.area.clone()), r)
        && data.info.direction == direction
        && (!require_not_cancelled || !data.info.cancelled)
}

/// Look up a single detailed event descriptor by its TS key.
pub fn detailed_event_descriptor(name: &str) -> Option<EventDescriptor> {
    detailed_event_dictionary().remove(name)
}

/// Internal engine event name for a detailed event key.
pub fn event_descriptor_name(name: &str) -> Option<EventName> {
    detailed_event_descriptor(name).map(|d| d.name)
}

/// All detailed event names in TS definition order.
pub const DETAILED_EVENT_NAMES: &[&str] = &[
    "roll",
    "addDice",
    "deductElementDice",
    "deductOmniDice",
    "deductOmniDiceSwitch",
    "deductOmniDiceCard",
    "deductAllDiceCard",
    "deductVoidDiceSkill",
    "deductElementDiceSkill",
    "deductOmniDiceSkill",
    "deductOmniDiceTechnique",
    "beforeFastSwitch",
    "modifySkillDamageType",
    "increaseDamage",
    "increaseSkillDamage",
    "increaseTechniqueDamage",
    "multiplySkillDamage",
    "increaseDamaged",
    "multiplyDamaged",
    "decreaseDamaged",
    "cancelHealed",
    "decreaseHealed",
    "beforeDefeated",
    "roundBegin",
    "roundEnd",
    "actionPhase",
    "endPhase",
    "beforeAction",
    "replaceActionBySkill",
    "action",
    "playCard",
    "beforeSkill",
    "beforeTechnique",
    "useSkill",
    "useTechnique",
    "useSkillOrTechnique",
    "declareEnd",
    "switchActive",
    "discard",
    "discardOrTuneCard",
    "selfDiscard",
    "dealDamage",
    "skillDamage",
    "damaged",
    "healed",
    "damagedOrHealed",
    "modifyReaction",
    "reaction",
    "dealReaction",
    "selfEnter",
    "entityEnter",
    "selfDispose",
    "entityDispose",
    "defeated",
    "generateDice",
    "cancelConsumeNightsoul",
    "consumeNightsoul",
    "gainNightsoul",
    "consumeUsage",
    "gainUsage",
    "consumeEffect",
    "gainEffect",
    "selectCard",
    "selectOption",
    "adventure",
    "selfActivated",
    "selfHandCardInserted",
    "handCardInserted",
    "drawCard",
];

/// `customEventDescriptor(event)` from skill.ts.
///
/// The custom event identity is `(name, inline)` since the ported `CustomEvent`
/// only stores those fields.
pub fn custom_event_descriptor(event: CustomEvent) -> EventDescriptor {
    let expected_name = event.name.clone();
    let expected_inline = event.inline;
    define_descriptor(
        if event.inline {
            EventName::OnCustomEventInline
        } else {
            EventName::OnCustomEvent
        },
        move |e, r, _cur| match &e.kind {
            EventArgKind::CustomEvent(d) => {
                d.custom_event.name == expected_name
                    && d.custom_event.inline == expected_inline
                    && check_relative(on_time_state(e), RelativeTarget::Id(d.entity.id()), r)
            }
            _ => false,
        },
    )
}

// ---------------------------------------------------------------------------
// Target getter composition
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct SkillInfoGetter;

/// `TargetGetter = (context: SkillContext) => AnyState[]` from skill.ts.
pub type TargetGetter = std::rc::Rc<dyn Fn(&SkillContext) -> Vec<AnyState>>;

/// Build a wrapped target getter from a query callback (TS
/// `SkillContext.wrapCallback(options, query)`).
pub fn wrap_target_query<F>(
    _options: &SkillContextOptions,
    query: F,
) -> std::sync::Arc<
    dyn Fn(
        &PrimitiveOperations,
        &SkillInfo,
        &mut SkillArg,
    ) -> Result<Vec<AnyState>, EngineError>,
>
where
    F: Fn(&mut SkillContext) -> Vec<AnyState> + 'static,
{
    std::sync::Arc::new(move |ops, skill_info, skill_arg| {
        let mut cx = SkillContext::from_callback_args(
            ops,
            skill_info,
            skill_arg,
            SkillContextOptions::plain(),
        );
        Ok(query(&mut cx))
    })
}

/// `buildTargetGetter(targetQueries, options)` from skill.ts.
///
/// Composes target getter callbacks left-to-right by cartesian product:
/// `completeTargets({ targets: [] })` keeps appending the next getter's result
/// until all getters have run. Each step constructs a fresh `SkillContext`
/// carrying the current `InitiativeSkillEventArg` (matching the wrapped query
/// callback in TS).
pub fn build_target_getter(
    target_queries: Vec<TargetGetter>,
    options: SkillContextOptions,
) -> Arc<contracts::InitiativeTargetGetterFn> {
    let getters: Arc<Vec<TargetGetter>> = Arc::new(target_queries);
    let options = Arc::new(options);
    Arc::new(move |ops, skill_info| {
        fn complete(
            getters: &[TargetGetter],
            options: &SkillContextOptions,
            ops: &PrimitiveOperations,
            skill_info: &SkillInfo,
            targets: Vec<AnyState>,
        ) -> Vec<InitiativeSkillEventArg> {
            let index = targets.len();
            if index >= getters.len() {
                return vec![InitiativeSkillEventArg { targets }];
            }
            let skill_arg = SkillArg::Initiative(InitiativeSkillEventArg {
                targets: targets.clone(),
            });
            let mut cx = SkillContext::from_callback_args(
                ops,
                skill_info,
                &skill_arg,
                options.clone(),
            );
            let mut out = Vec::new();
            for target in (getters[index])(&mut cx) {
                let mut next = targets.clone();
                next.push(target);
                out.extend(complete(getters, options, ops, skill_info, next));
            }
            out
        }
        Ok(complete(
            &getters,
            &options,
            ops,
            skill_info,
            Vec::new(),
        ))
    })
}

/// Convenience: build a single target getter from a simple closure.
pub fn target_getter<F>(f: F) -> TargetGetter
where
    F: Fn(&SkillContext) -> Vec<AnyState> + 'static,
{
    std::rc::Rc::new(f)
}


// ---------------------------------------------------------------------------
// camelCase compatibility aliases mirroring the TS export names
// ---------------------------------------------------------------------------

/// TS name alias for [`detailed_event_dictionary`].
pub fn detailedEventDictionary() -> HashMap<&'static str, EventDescriptor> {
    detailed_event_dictionary()
}

/// TS name alias for [`check_relative`].
pub fn checkRelative(
    state: &GameState,
    entity_id_or_area: RelativeTarget,
    r: &RelativeArg,
) -> bool {
    check_relative(state, entity_id_or_area, r)
}

/// TS name alias for [`custom_event_descriptor`].
pub fn customEventDescriptor(event: CustomEvent) -> EventDescriptor {
    custom_event_descriptor(event)
}

/// TS name alias for [`build_target_getter`].
pub fn buildTargetGetter(
    target_queries: Vec<TargetGetter>,
    options: SkillContextOptions,
) -> Arc<contracts::InitiativeTargetGetterFn> {
    build_target_getter(target_queries, options)
}
