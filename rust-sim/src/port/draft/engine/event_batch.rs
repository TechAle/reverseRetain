//! Draft port of `packages/core/src/engine/event_batch.ts`.
#![allow(dead_code)]

use super::contracts::*;
use super::primitive_operations::PrimitiveOperations;
use super::state_mutator::StateMutator;
use super::super::super::enums::{DamageType, DiceType, Reaction};
use super::super::super::state::{AnyState, CharacterState, EntryStatus, GameState, PhaseType, PlungingStatus};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone)]
struct DamageRecordDraft {
    damages: Vec<RecordedDamage>,
    total_value: i32,
    cause_defeated: bool,
}

impl DamageRecordDraft {
    fn to_set(&self) -> RecordedDamageSet {
        RecordedDamageSet {
            damages: self.damages.clone(),
            total_value: self.total_value,
            cause_defeated: self.cause_defeated,
        }
    }
}

struct EventBatchInner {
    pending_events: Vec<EventOrRequest>,
    pending_damage_targets: Vec<i64>,
    pending_damage_target_set: HashSet<i64>,
    damage_by_target: HashMap<i64, DamageRecordDraft>,
    events_to_resolve: Vec<EventOrRequest>,
    cause_defeated: bool,
    has_main_damage: bool,
}

/// Collects damage and events, then settles them at a boundary.
#[derive(Clone)]
pub struct EventBatch {
    mutator: StateMutator,
    inner: Rc<RefCell<EventBatchInner>>,
}

impl EventBatch {
    pub fn new(mutator: StateMutator) -> Self {
        Self {
            mutator,
            inner: Rc::new(RefCell::new(EventBatchInner {
                pending_events: Vec::new(),
                pending_damage_targets: Vec::new(),
                pending_damage_target_set: HashSet::new(),
                damage_by_target: HashMap::new(),
                events_to_resolve: Vec::new(),
                cause_defeated: false,
                has_main_damage: false,
            })),
        }
    }

    pub fn record_damage(
        &self,
        damage: DamageInfo,
        log: &str,
    ) -> Result<RecordedDamage, EngineError> {
        let target = damage.target.clone();
        let old_health = get_int_var(&target.variables, "health");
        let new_health = (old_health - damage.value).max(0);
        let (new_aura, reaction) = get_reaction_typed(
            damage.target_aura,
            damage.damage_type,
            &damage.enabled_lunar_reactions,
        );
        let mut inner = self.inner.borrow_mut();
        let is_skill_main_damage = !inner.has_main_damage
            && is_character_initiative_skill(&damage.via, true)
            && damage.from_reaction.is_none()
            && damage.damage_type != DamageType::Piercing;
        let recorded = recorded_from_damage(
            &damage,
            reaction,
            new_health,
            new_aura,
            is_skill_main_damage,
            log.to_string(),
        );
        if is_skill_main_damage {
            inner.has_main_damage = true;
        }
        let target_id = target.id;
        let record = inner
            .damage_by_target
            .entry(target_id)
            .or_insert_with(|| DamageRecordDraft {
                damages: Vec::new(),
                total_value: 0,
                cause_defeated: false,
            });
        record.damages.push(recorded.clone());
        record.total_value += damage.value;
        record.cause_defeated |= old_health > 0 && new_health == 0;
        if inner.pending_damage_target_set.insert(target_id) {
            inner.pending_damage_targets.push(target_id);
        }
        Ok(recorded)
    }

    pub fn enqueue_event(&self, name: EventName, arg: EventArg) {
        if let Some(logger) = self.mutator.logger() {
            logger.log(
                DetailLogType::Other,
                &format!("Event {} ({}) emitted", name.as_str(), arg.to_string_impl()),
            );
        }
        self.inner
            .borrow_mut()
            .pending_events
            .push(EventOrRequest::Event { name, arg });
    }

    pub fn enqueue_request(&self, name: RequestName, arg: RequestArg) {
        if let Some(logger) = self.mutator.logger() {
            logger.log(
                DetailLogType::Other,
                &format!("Event {} ({}) emitted", name.as_str(), arg.who()),
            );
        }
        self.inner
            .borrow_mut()
            .pending_events
            .push(EventOrRequest::Request { name, arg });
    }

    pub fn dispatch_inline_event(
        &self,
        ops: &PrimitiveOperations,
        name: EventName,
        arg: &mut EventArg,
    ) -> Result<(), EngineError> {
        self.mutator
            .sub_log(DetailLogType::Event, &format!("Handling inline event {} ({})", name.as_str(), arg.to_string_impl()));
        let skills = self.mutator.runtime().all_skills(&ops.state(), name);
        for CallerAndTriggeredSkill { caller, skill } in skills {
            self.run_inline_skill(ops, caller, skill, arg)?;
        }
        Ok(())
    }

    pub fn run_inline_skill(
        &self,
        ops: &PrimitiveOperations,
        caller: AnyState,
        definition: Arc<SkillDefinition>,
        arg: &mut EventArg,
    ) -> Result<(), EngineError> {
        let info = Arc::new(SkillInfo {
            caller,
            definition: definition.clone(),
            request_by: None,
        });
        let mut skill_arg = SkillArg::Event(arg.clone());
        skill_arg.set_current_skill_info(info.clone());
        let filter_result = (definition.filter)(ops, &info, &mut skill_arg);
        let passed = matches!(filter_result, Ok(true));
        if !matches!(filter_result, Ok(_)) {
            if let SkillArg::Event(e) = skill_arg {
                *arg = e;
            }
            return filter_result.map(|_| ());
        }
        if !passed {
            if let SkillArg::Event(e) = skill_arg {
                *arg = e;
            }
            return Ok(());
        }
        self.mutator.sub_log(
            DetailLogType::Skill,
            &format!("Using skill [skill:{}]", definition.id),
        );
        let action_result = (definition.action)(ops, &info, &mut skill_arg);
        if let SkillArg::Event(e) = skill_arg {
            *arg = e;
        }
        action_result
    }

    pub fn settle_boundary(&self, ops: &PrimitiveOperations) -> Result<(), EngineError> {
        let mut failed_players: Vec<u8> = Vec::new();
        let mut safe_damage_events: Vec<EventOrRequest> = Vec::new();
        let mut critical_damage_events: Vec<EventOrRequest> = Vec::new();
        let targets = self.inner.borrow().pending_damage_targets.clone();
        for target_id in targets {
            let (mut cause_defeated, damage_set_before) = {
                let inner = self.inner.borrow();
                match inner.damage_by_target.get(&target_id) {
                    Some(rec) => (rec.cause_defeated, rec.to_set()),
                    None => continue,
                }
            };
            let target = get_character_by_id(&ops.state(), target_id)?;
            if cause_defeated {
                let mut zero_health_event = EventArg::zero_health(&ops.state(), target.clone());
                self.dispatch_inline_event(
                    ops,
                    EventName::ModifyZeroHealth,
                    &mut zero_health_event,
                )?;
                if zero_health_event.zero_health_immune().is_none() {
                    self.defeat_character(ops, target.id, &mut failed_players)?;
                    self.inner.borrow_mut().cause_defeated = true;
                } else {
                    cause_defeated = false;
                    if let Some(rec) = self
                        .inner
                        .borrow_mut()
                        .damage_by_target
                        .get_mut(&target_id)
                    {
                        rec.cause_defeated = false;
                    }
                }
            }
            let target_after = get_character_by_id(&ops.state(), target_id).unwrap_or(target);
            let mut damage_set = damage_set_before;
            damage_set.cause_defeated = cause_defeated;
            let damage_event = EventArg::damage(&ops.state(), target_after, damage_set);
            let event = EventOrRequest::Event {
                name: EventName::OnDamageOrHeal,
                arg: damage_event.clone(),
            };
            if cause_defeated {
                critical_damage_events.push(event);
            } else {
                safe_damage_events.push(event);
            }
            ops.mutator.mutate(Mutation::PushPhaseDamageLog {
                damage_event,
            })?;
        }
        ops.settle_entry(false)?;

        if !failed_players.is_empty() {
            let who = failed_players[0];
            let winner = if failed_players.len() == 1 {
                Some(flip(who))
            } else {
                None
            };
            match winner {
                None => self.mutator.log(
                    DetailLogType::Other,
                    "Both players have no living characters",
                ),
                Some(w) => self.mutator.log(
                    DetailLogType::Other,
                    &format!("Player {who} has no living characters, player {w} wins"),
                ),
            }
            self.mutator.mutate(Mutation::ChangePhase {
                has_change: false,
                new_phase: PhaseType::GameEnd,
            })?;
            if let Some(w) = winner {
                self.mutator.mutate(Mutation::SetWinner { winner: w })?;
            }
        }

        let mut inner = self.inner.borrow_mut();
        let pending = std::mem::take(&mut inner.pending_events);
        inner.events_to_resolve.extend(pending);
        inner.events_to_resolve.extend(safe_damage_events);
        inner.events_to_resolve.extend(critical_damage_events);
        inner.pending_damage_targets.clear();
        inner.pending_damage_target_set.clear();
        Ok(())
    }

    pub fn result(&self) -> EventBatchResult {
        let inner = self.inner.borrow();
        EventBatchResult {
            events_to_resolve: inner.events_to_resolve.clone(),
            cause_defeated: inner.cause_defeated,
        }
    }

    fn defeat_character(
        &self,
        ops: &PrimitiveOperations,
        id: i64,
        failed_players: &mut Vec<u8>,
    ) -> Result<(), EngineError> {
        let character = get_character_by_id(&ops.state(), id)?;
        if get_int_var(&character.variables, "alive") == 0 {
            return Ok(());
        }
        self.mutator.log(
            DetailLogType::Primitive,
            &format!(
                "{} is defeated (and no immune available)",
                AnyState::Character(character.clone()).stringify()
            ),
        );
        let special_energy_var = character
            .definition
            .special_energy
            .as_ref()
            .map(|s| s.variable_name.clone())
            .unwrap_or_else(|| "energy".to_string());
        for var_name in ["alive", special_energy_var.as_str(), "aura"] {
            ops.mutator.mutate(Mutation::ModifyEntityVar {
                state: AnyState::Character(character.clone()),
                var_name: var_name.to_string(),
                old_value: 0,
                value: if var_name == "aura" { 0 } else { 0 },
                direction: if var_name == "aura" {
                    None
                } else {
                    Some(ChangeDirection::Decrease)
                },
            })?;
        }
        let area = get_entity_area(&ops.state(), id)?;
        let who = area_who(&area);
        ops.mutator.mutate(Mutation::SetPlayerFlag {
            who,
            flag_name: PlayerFlag::HasDefeated,
            value: true,
        })?;
        ops.mutator.mutate(Mutation::RemoveRoundSkillLog {
            caller: character.clone(),
        })?;
        let state = ops.state();
        let any_alive = state.players[who as usize]
            .characters
            .iter()
            .any(|ch| get_int_var(&ch.variables, "alive") != 0);
        if !any_alive && !failed_players.contains(&who) {
            failed_players.push(who);
        }
        Ok(())
    }
}
