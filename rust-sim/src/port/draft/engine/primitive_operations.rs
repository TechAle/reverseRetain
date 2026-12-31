//! Draft port of `packages/core/src/engine/primitive_operations.ts`.
#![allow(dead_code)]

use super::contracts::*;
use super::event_batch::EventBatch;
use super::state_mutator::StateMutator;
use super::super::super::attachment::AttachmentDefinition;
use super::super::super::custom_event::CustomEvent;
use super::super::super::enums::{Aura, DamageType, DiceType, Reaction};
use super::super::super::entity::{
    EntityArea, EntityDefinition, VariableRecreateBehavior,
};
use super::super::super::state::{
    AnyState, AttachmentState, CharacterState, EntityState, EntryStatus, GameState, PlungingStatus,
    VariableValue, Variables,
};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct InsertEntityResult {
    pub old_state: Option<EntityState>,
    pub new_state: Option<EntityState>,
}

#[derive(Clone, Default)]
pub struct SwitchActiveOption {
    pub via: Option<SkillInfoRef>,
    pub fast: Option<bool>,
    pub from_reaction: Option<Reaction>,
}

#[derive(Clone)]
pub struct ApplyAuraOptions {
    pub via: SkillInfoRef,
    pub enabled_lunar_reactions: Vec<Reaction>,
    pub from_damage: Option<DamageInfo>,
}

#[derive(Clone)]
pub struct PrimitiveHealOptions {
    pub via: SkillInfoRef,
    pub kind: HealKind,
}

#[derive(Clone, Default)]
pub struct DisposeOption {
    pub reason: Option<RemoveEntityReason>,
    pub direct: Option<bool>,
}

#[derive(Clone)]
pub struct PrimitiveDisposeOptions {
    pub reason: Option<RemoveEntityReason>,
    pub direct: Option<bool>,
    pub via: SkillInfoRef,
}

impl PrimitiveDisposeOptions {
    pub fn from_via(via: SkillInfoRef) -> Self {
        Self {
            reason: None,
            direct: None,
            via,
        }
    }
}

#[derive(Clone, Default)]
pub struct InsertHandCardOption {
    /// Temporarily put into hand for immediate play, skipping overflow and
    /// on-enter-hand events.
    pub for_immediate_play: bool,
}

#[derive(Clone)]
pub enum InsertHandPayload {
    Create { who: u8, value: EntityState },
    Move {
        who: u8,
        from: EntityArea,
        value: EntityState,
        reason: MoveReason,
    },
}

impl InsertHandPayload {
    fn into_mutation(self) -> Mutation {
        match self {
            InsertHandPayload::Create { who, value } => Mutation::CreateEntity {
                target: EntityArea::Hands {
                    who,
                    card_id: value.id as u32,
                },
                target_index: None,
                value,
            },
            InsertHandPayload::Move {
                who,
                from,
                value,
                reason,
            } => Mutation::MoveEntity {
                value: value.clone(),
                from,
                target: EntityArea::Hands {
                    who,
                    card_id: value.id as u32,
                },
                target_index: None,
                reason,
            },
        }
    }
}

#[derive(Clone)]
pub enum InsertPilePayload {
    Create { value: EntityState },
    Move {
        from: EntityArea,
        value: EntityState,
        reason: MoveReason,
    },
}

impl InsertPilePayload {
    fn into_mutation(self, target: EntityArea, target_index: Option<usize>) -> Mutation {
        match self {
            InsertPilePayload::Create { value } => Mutation::CreateEntity {
                target,
                target_index,
                value,
            },
            InsertPilePayload::Move { from, value, reason } => Mutation::MoveEntity {
                value,
                from,
                target,
                target_index,
                reason,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InsertPileStrategy {
    Top,
    Bottom,
    Random,
    SpaceAround,
    TopRange(usize),
    TopIndex(usize),
}

impl InsertPileStrategy {
    pub fn parse(s: &str) -> Result<Self, EngineError> {
        match s {
            "top" => Ok(InsertPileStrategy::Top),
            "bottom" => Ok(InsertPileStrategy::Bottom),
            "random" => Ok(InsertPileStrategy::Random),
            "spaceAround" => Ok(InsertPileStrategy::SpaceAround),
            _ => {
                if let Some(rest) = s.strip_prefix("topRange") {
                    rest.parse::<usize>()
                        .map(InsertPileStrategy::TopRange)
                        .map_err(|_| EngineError::data(format!("Invalid strategy {s}")))
                } else if let Some(rest) = s.strip_prefix("topIndex") {
                    rest.parse::<usize>()
                        .map(InsertPileStrategy::TopIndex)
                        .map_err(|_| EngineError::data(format!("Invalid strategy {s}")))
                } else {
                    Err(EngineError::data(format!("Invalid strategy {s}")))
                }
            }
        }
    }
}

#[derive(Clone, Default)]
pub struct CreateEntityOptions {
    pub modify_overridden_variables_only: bool,
    pub override_variables: Option<Variables>,
}

#[derive(Clone, Default)]
pub struct InsertEntityOptions {
    pub create: CreateEntityOptions,
    pub move_reason: Option<MoveReason>,
}

impl InsertEntityOptions {
    pub fn override_variables(&self) -> Option<&Variables> {
        self.create.override_variables.as_ref()
    }
    pub fn modify_overridden_variables_only(&self) -> bool {
        self.create.modify_overridden_variables_only
    }
}

#[derive(Clone)]
pub enum EntityStateOrDefinition {
    State(EntityState),
    Definition(EntityDefinition),
}

impl EntityStateOrDefinition {
    pub fn definition(&self) -> &EntityDefinition {
        match self {
            EntityStateOrDefinition::State(s) => &s.definition,
            EntityStateOrDefinition::Definition(d) => d,
        }
    }
    pub fn state_id(&self) -> Option<i64> {
        match self {
            EntityStateOrDefinition::State(s) => Some(s.id),
            EntityStateOrDefinition::Definition(_) => None,
        }
    }
    pub fn state(&self) -> Option<&EntityState> {
        match self {
            EntityStateOrDefinition::State(s) => Some(s),
            EntityStateOrDefinition::Definition(_) => None,
        }
    }
}

#[derive(Clone, Default)]
pub struct CreateAttachmentResult {
    pub old_state: Option<AttachmentState>,
    pub new_state: Option<AttachmentState>,
}

#[derive(Clone)]
pub struct PrimitiveOperations {
    pub mutator: StateMutator,
    pub mode: ResolutionMode,
    events: EventBatch,
}

impl PrimitiveOperations {
    pub fn new(mutator: StateMutator, mode: ResolutionMode) -> Self {
        let events = EventBatch::new(mutator.clone());
        Self {
            mutator,
            mode,
            events,
        }
    }

    pub fn state(&self) -> GameState {
        self.mutator.state()
    }

    fn expose(&self, mutation: ExposedMutation) {
        self.mutator.notify(NotifyOptions {
            exposed_mutations: vec![mutation],
            ..Default::default()
        });
    }

    pub fn event_boundary(&self) -> Result<(), EngineError> {
        self.events.settle_boundary(self)
    }

    pub fn enqueue_event(&self, name: EventName, arg: EventArg) {
        self.events.enqueue_event(name, arg);
    }

    pub fn enqueue_request(&self, name: RequestName, arg: RequestArg) {
        self.events.enqueue_request(name, arg);
    }

    pub fn dispatch_custom_event_inline(
        &self,
        caller: AnyState,
        event: CustomEvent,
        arg: serde_json::Value,
    ) -> Result<(), EngineError> {
        let state = self.state();
        let mut event_arg = EventArg::custom_event(&state, caller, event, arg);
        self.events
            .dispatch_inline_event(self, EventName::OnCustomEventInline, &mut event_arg)
    }

    pub fn finish_events(&self) -> Result<EventBatchResult, EngineError> {
        self.events.settle_boundary(self)?;
        Ok(self.events.result())
    }

    pub fn dispose(
        &self,
        target: AnyState,
        opt: PrimitiveDisposeOptions,
    ) -> Result<(), EngineError> {
        let reason = opt.reason.unwrap_or(RemoveEntityReason::Unspecified);
        let direct = opt.direct.unwrap_or(false);
        let mut target = get_entity_by_id(&self.state(), target.id())?;
        if matches!(target, AnyState::Character(_)) {
            return Err(EngineError::data(
                "Character caller cannot be disposed. You may forget an argument when calling `dispose`",
            ));
        }
        self.mutator.sub_log(
            DetailLogType::Primitive,
            &format!(
                "Dispose {} for {}",
                target.stringify(),
                reason.as_str()
            ),
        );
        if !direct {
            if let AnyState::Entity(entity) = &target {
                let usage = get_int_var(&entity.variables, "usage");
                if entity.definition.entity_type != "attachment"
                    && usage > 0
                    && entity.definition.dispose_when_usage_is_zero
                {
                    self.set_variable(
                        target.clone(),
                        VariableValueChangeInfo {
                            var_name: "usage".to_string(),
                            old_value: usage,
                            diff_value: -usage,
                            new_value: 0,
                            direction: ChangeDirection::Decrease,
                            cancelled: false,
                        },
                        opt.via.clone(),
                    )?;
                    target = get_entity_by_id(&self.state(), target.id())?;
                }
            }
        }
        let from = get_entity_area(&self.state(), target.id())?;
        let state = self.state();
        let event_arg = EventArg::dispose(
            &state,
            target.clone(),
            reason,
            from.clone(),
            Some(opt.via.clone()),
        );
        self.events.enqueue_event(EventName::OnDispose, event_arg);
        self.mutator.mutate(Mutation::RemoveEntity {
            from,
            old_state: target.clone(),
            reason,
        })?;
        self.mutator.mutate(Mutation::MarkEntryStatus {
            value: target,
            status: EntryStatus::Settled,
        })?;
        Ok(())
    }

    pub fn set_variable(
        &self,
        target: AnyState,
        mut info: VariableValueChangeInfo,
        via: SkillInfoRef,
    ) -> Result<(), EngineError> {
        self.mutator.sub_log(
            DetailLogType::Primitive,
            &format!(
                "Set {}'s variable {} to {} (diff: {}, direction: {})",
                target.stringify(),
                info.var_name,
                info.new_value,
                info.diff_value,
                info.direction.as_str()
            ),
        );
        let mut state = get_entity_by_id(&self.state(), target.id())?;
        if ["usage", "nightsoul", "effect"].contains(&info.var_name.as_str()) {
            let snapshot = self.state();
            let mut modify_event = EventArg::before_variable(&snapshot, state.clone(), info.clone());
            self.events
                .dispatch_inline_event(self, EventName::ModifyChangeVariable, &mut modify_event)?;
            match modify_event.before_variable_result() {
                Some((new_info, cancelled)) => {
                    info = new_info;
                    if cancelled {
                        return Ok(());
                    }
                }
                None => {}
            }
        }
        self.mutator.mutate(Mutation::ModifyEntityVar {
            state: state.clone(),
            var_name: info.var_name.clone(),
            old_value: 0,
            value: info.new_value,
            direction: Some(info.direction),
        })?;
        state = get_entity_by_id(&self.state(), target.id())?;
        let snapshot = self.state();
        let event_arg = EventArg::variable(&snapshot, state, info);
        self.events
            .enqueue_event(EventName::OnChangeVariable, event_arg);
        let _ = via;
        Ok(())
    }

    fn record_reaction(&self, info: ReactionInfo) -> Result<(), EngineError> {
        let snapshot = self.state();
        let reaction_event = EventArg::reaction(&snapshot, info);
        self.mutator.mutate(Mutation::PushPhaseReactionLog {
            reaction_event: reaction_event.clone(),
        })?;
        self.events
            .enqueue_event(EventName::OnReaction, reaction_event);
        Ok(())
    }

    pub fn apply(
        &self,
        target: &CharacterState,
        damage_type: DamageType,
        opt: ApplyAuraOptions,
    ) -> Result<(), EngineError> {
        let target = get_character_by_id(&self.state(), target.id).unwrap_or_else(|_| target.clone());
        if get_int_var(&target.variables, "alive") == 0 {
            return Ok(());
        }
        let aura = aura_from_i32(get_int_var(&target.variables, "aura"));
        let (new_aura, reaction) = get_reaction_typed(
            aura,
            damage_type,
            &opt.enabled_lunar_reactions,
        );
        let apply_aura = |ops: &PrimitiveOperations| -> Result<(), EngineError> {
            ops.mutator.mutate(Mutation::ModifyEntityVar {
                state: AnyState::Character(target.clone()),
                var_name: "aura".to_string(),
                old_value: 0,
                value: aura_to_i32(new_aura),
                direction: None,
            })?;
            if opt.from_damage.is_none() {
                ops.expose(ExposedMutation::ApplyAura {
                    element_type: damage_type,
                    target_id: target.id,
                    target_definition_id: target.definition.id,
                    reaction_type: reaction,
                    old_aura: aura,
                    new_aura,
                });
            }
            Ok(())
        };
        if let Some(reaction) = reaction {
            self.mutator.log(
                DetailLogType::Other,
                &format!(
                    "Apply reaction {:?} to {}",
                    reaction,
                    AnyState::Character(target.clone()).stringify()
                ),
            );
            let reaction_info = ReactionInfo {
                reaction_type: reaction,
                target: target.clone(),
                via: opt.via.clone(),
                from_damage: opt.from_damage.clone(),
            };
            if opt.from_damage.is_none() {
                self.record_reaction(reaction_info.clone())?;
            }
            let snapshot = self.state();
            let data = ModifyReactionEventArgData::new(&snapshot, reaction_info);
            let mut modify_event = EventArg::modify_reaction(&snapshot, data);
            self.events.dispatch_inline_event(
                self,
                EventName::ModifyReaction,
                &mut modify_event,
            )?;
            let (cancel_apply_aura, cancel_core_effects) = modify_event
                .modify_reaction_data()
                .map(|d| (d.cancel_apply_aura, d.cancel_core_effects))
                .unwrap_or((false, false));
            if !cancel_apply_aura {
                apply_aura(self)?;
            }
            if !cancel_core_effects {
                if let Some(reaction_skill) = self.mutator.runtime().reaction_skill(reaction) {
                    self.events.run_inline_skill(
                        self,
                        opt.via.caller.clone(),
                        reaction_skill,
                        &mut modify_event,
                    )?;
                }
            }
        } else {
            apply_aura(self)?;
        }
        Ok(())
    }

    pub fn heal(
        &self,
        value: i32,
        target_state: &CharacterState,
        opt: PrimitiveHealOptions,
    ) -> Result<(), EngineError> {
        let mut target_state =
            get_character_by_id(&self.state(), target_state.id).unwrap_or_else(|_| target_state.clone());
        let alive = get_int_var(&target_state.variables, "alive") != 0;
        if !alive {
            if opt.kind == HealKind::Revive {
                self.mutator.log(
                    DetailLogType::Other,
                    &format!(
                        "Before healing {}, revive him.",
                        AnyState::Character(target_state.clone()).stringify()
                    ),
                );
                self.mutator.mutate(Mutation::ModifyEntityVar {
                    state: AnyState::Character(target_state.clone()),
                    var_name: "alive".to_string(),
                    old_value: 0,
                    value: 1,
                    direction: Some(ChangeDirection::Increase),
                })?;
                self.mutator.mutate(Mutation::MarkEntryStatus {
                    value: AnyState::Character(target_state.clone()),
                    status: EntryStatus::Pending,
                })?;
                target_state = get_character_by_id(&self.state(), target_state.id)?;
            } else {
                return Ok(());
            }
        } else {
            let health = get_int_var(&target_state.variables, "health");
            if (health == 0) != (opt.kind == HealKind::ImmuneDefeated) {
                return Err(EngineError::core(format!(
                    "Cannot apply heal kind '{}' on character with health {}.",
                    opt.kind.as_str(),
                    health
                )));
            }
        }
        self.mutator.sub_log(
            DetailLogType::Primitive,
            &format!(
                "Heal {value} to {}",
                AnyState::Character(target_state.clone()).stringify()
            ),
        );
        let max_health = get_int_var(&target_state.variables, "maxHealth");
        let current_health = get_int_var(&target_state.variables, "health");
        let target_injury = max_health - current_health;
        let final_value = value.min(target_injury);
        let heal_id = self.mutator.step_id();
        let initial_heal_info = HealInfo {
            id: heal_id,
            damage_type: DamageType::Heal,
            cancelled: false,
            expected_value: value,
            value: final_value,
            heal_kind: opt.kind,
            source: opt.via.caller.clone(),
            via: opt.via.clone(),
            target: target_state.clone(),
            log: None,
        };
        let snapshot = self.state();
        let data = ModifyHealEventArgData::new(&snapshot, initial_heal_info.clone());
        let mut modifier = EventArg::modify_heal(&snapshot, data);
        self.events
            .dispatch_inline_event(self, EventName::ModifyHeal0, &mut modifier)?;
        self.events
            .dispatch_inline_event(self, EventName::ModifyHeal1, &mut modifier)?;
        if modifier.heal_info().map(|i| i.cancelled).unwrap_or(false) {
            return Ok(());
        }
        let heal_info = modifier.heal_info().unwrap_or(initial_heal_info);
        let fresh_target = get_character_by_id(&self.state(), target_state.id)?;
        let old_health = get_int_var(&fresh_target.variables, "health");
        let new_health = if opt.kind == HealKind::ImmuneDefeated {
            heal_info.value
        } else {
            old_health + heal_info.value
        };
        let old_aura = aura_from_i32(get_int_var(&fresh_target.variables, "aura"));
        self.mutator.mutate(Mutation::ModifyEntityVar {
            state: AnyState::Character(fresh_target.clone()),
            var_name: "health".to_string(),
            old_value: 0,
            value: new_health,
            direction: Some(ChangeDirection::Increase),
        })?;
        self.expose(ExposedMutation::Damage {
            damage_type: DamageType::Heal,
            source_id: opt.via.caller.id(),
            source_definition_id: definition_id_of_any(&opt.via.caller),
            value: heal_info.value,
            target_id: fresh_target.id,
            target_definition_id: fresh_target.definition.id,
            is_skill_main_damage: false,
            reaction_type: None,
            cause_defeated: false,
            old_aura,
            new_aura: old_aura,
            old_health,
            new_health: old_health + heal_info.value,
            heal_kind: expose_heal_kind(heal_info.heal_kind),
        });
        let snapshot = self.state();
        let heal_event = EventArg::heal(&snapshot, heal_info);
        self.events
            .enqueue_event(EventName::OnDamageOrHeal, heal_event);
        Ok(())
    }

    pub fn damage(&self, mut damage_info: DamageInfo) -> Result<DamageInfo, EngineError> {
        if let Ok(target) = get_character_by_id(&self.state(), damage_info.target.id) {
            damage_info.target = target;
        }
        self.mutator.sub_log(
            DetailLogType::Primitive,
            &format!(
                "Deal {} [damage:{:?}] damage to {}",
                damage_info.value,
                damage_info.damage_type,
                AnyState::Character(damage_info.target.clone()).stringify()
            ),
        );
        let mut damage_log = String::new();
        if damage_info.damage_type != DamageType::Piercing {
            let snapshot = self.state();
            let data = ModifyDamageEventArgData::new(&snapshot, damage_info.clone());
            let mut modifier = EventArg::modify_damage(&snapshot, data);
            let steps = [
                Some(EventName::ModifyDamage0),
                None, // $REACTION
                Some(EventName::ModifyDamage1),
                Some(EventName::ModifyDamage2),
                Some(EventName::ModifyDamage3),
            ];
            for step in steps {
                match step {
                    None => {
                        let reaction = modifier.increase_damage_by_reaction();
                        if let Some(reaction) = reaction {
                            let from_damage =
                                modifier.damage_info().unwrap_or_else(|| damage_info.clone());
                            self.record_reaction(ReactionInfo {
                                reaction_type: reaction,
                                target: damage_info.target.clone(),
                                via: damage_info.via.clone(),
                                from_damage: Some(from_damage),
                            })?;
                        }
                    }
                    Some(event_name) => {
                        self.events
                            .dispatch_inline_event(self, event_name, &mut modifier)?;
                    }
                }
            }
            if let Some(info) = modifier.damage_info() {
                damage_info = info;
            }
            if let EventArgKind::ModifyDamage(d) = &modifier.kind {
                damage_log = d.log.clone();
            }
        }
        self.mutator.log(
            DetailLogType::Other,
            &format!(
                "Damage info: {}",
                if damage_log.is_empty() {
                    "(no modification)".to_string()
                } else {
                    damage_log.clone()
                }
            ),
        );
        let recorded = self
            .events
            .record_damage(damage_info.clone(), &damage_log)?;
        let fresh_target = get_character_by_id(&self.state(), damage_info.target.id)
            .unwrap_or_else(|_| damage_info.target.clone());
        let old_health = get_int_var(&fresh_target.variables, "health");
        self.mutator.mutate(Mutation::ModifyEntityVar {
            state: AnyState::Character(fresh_target.clone()),
            var_name: "health".to_string(),
            old_value: 0,
            value: recorded.new_health,
            direction: Some(ChangeDirection::Decrease),
        })?;
        self.expose(ExposedMutation::Damage {
            damage_type: damage_info.damage_type,
            source_id: damage_info.source.id(),
            source_definition_id: definition_id_of_any(&damage_info.source),
            value: damage_info.value,
            target_id: damage_info.target.id,
            target_definition_id: damage_info.target.definition.id,
            is_skill_main_damage: recorded.is_skill_main_damage,
            reaction_type: recorded.reaction,
            cause_defeated: recorded.new_health == 0,
            old_aura: damage_info.target_aura,
            new_aura: recorded.new_aura,
            old_health,
            new_health: recorded.new_health,
            heal_kind: PbHealKind::NotAHeal,
        });
        if damage_info.damage_type != DamageType::Physical
            && damage_info.damage_type != DamageType::Piercing
        {
            let target = get_character_by_id(&self.state(), damage_info.target.id)
                .unwrap_or_else(|_| damage_info.target.clone());
            self.apply(
                &target,
                damage_info.damage_type,
                ApplyAuraOptions {
                    from_damage: Some(damage_info.clone()),
                    via: damage_info.via.clone(),
                    enabled_lunar_reactions: damage_info.enabled_lunar_reactions.clone(),
                },
            )?;
        }
        Ok(damage_info)
    }

    pub fn insert_hand_card(
        &self,
        payload: InsertHandPayload,
        opt: InsertHandCardOption,
    ) -> Result<EntityState, EngineError> {
        let who = match &payload {
            InsertHandPayload::Create { who, .. } | InsertHandPayload::Move { who, .. } => *who,
        };
        let mutation = self.mutator.mutate(payload.into_mutation())?;
        let inserted = match &mutation {
            Mutation::CreateEntity { value, .. } | Mutation::MoveEntity { value, .. } => {
                value.clone()
            }
            _ => return Err(EngineError::core("Unexpected mutation for insert_hand_card")),
        };
        if opt.for_immediate_play {
            return Ok(inserted);
        }
        let state = self.state();
        if state.players[who as usize].hands.len() > state.config.max_hands_count {
            self.mutator.mutate(Mutation::RemoveEntity {
                from: EntityArea::Hands {
                    who,
                    card_id: inserted.id as u32,
                },
                old_state: AnyState::Entity(inserted.clone()),
                reason: RemoveEntityReason::Overflow,
            })?;
        }
        Ok(inserted)
    }

    pub fn draw_cards(&self, who: u8, count: i32) -> Result<Vec<EntityState>, EngineError> {
        let mut cards = Vec::new();
        for _ in 0..count.max(0) {
            let card = match self.state().players[who as usize].pile.first() {
                Some(c) => c.clone(),
                None => break,
            };
            cards.push(card.clone());
            let from = EntityArea::Pile {
                who,
                card_id: card.id as u32,
            };
            self.insert_hand_card(
                InsertHandPayload::Move {
                    who,
                    from,
                    value: card,
                    reason: MoveReason::Draw,
                },
                InsertHandCardOption::default(),
            )?;
        }
        Ok(cards)
    }

    pub fn create_hand_card(
        &self,
        who: u8,
        definition: EntityDefinition,
        opt: InsertHandCardOption,
    ) -> Result<EntityState, EngineError> {
        if !["support", "equipment", "eventCard"].contains(&definition.entity_type.as_str()) {
            return Err(EngineError::data(format!(
                "Cannot create entity of type '{}' in hand.",
                definition.entity_type
            )));
        }
        self.mutator.sub_log(
            DetailLogType::Primitive,
            &format!("Create hand card [card:{}]", definition.id),
        );
        let variables: Variables = definition
            .var_configs
            .iter()
            .map(|(name, cfg)| (name.clone(), VariableValue::Int(cfg.initial_value)))
            .collect();
        let card_state = EntityState {
            id: 0,
            definition,
            entry_status: if opt.for_immediate_play {
                EntryStatus::Settled
            } else {
                EntryStatus::Pending
            },
            variables,
            attachments: Vec::new(),
        };
        self.insert_hand_card(
            InsertHandPayload::Create {
                who,
                value: card_state,
            },
            opt,
        )
    }

    pub fn insert_pile_cards(
        &self,
        mut payloads: Vec<InsertPilePayload>,
        strategy: InsertPileStrategy,
        who: u8,
    ) -> Result<(), EngineError> {
        let target = EntityArea::Pile { who, card_id: 0 };
        let state = self.state();
        let player = state.players[who as usize].clone();
        let pile_count = player.pile.len();
        let max_add = state.config.max_pile_count.saturating_sub(pile_count);
        if payloads.len() > max_add {
            payloads.truncate(max_add);
        }
        if payloads.is_empty() {
            return Ok(());
        }
        let count = payloads.len();
        match strategy {
            InsertPileStrategy::Top => {
                for payload in payloads {
                    self.mutator
                        .mutate(payload.into_mutation(target.clone(), Some(0)))?;
                }
            }
            InsertPileStrategy::Bottom => {
                for payload in payloads {
                    self.mutator
                        .mutate(payload.into_mutation(target.clone(), Some(pile_count)))?;
                }
            }
            InsertPileStrategy::Random => {
                for payload in payloads.into_iter().take(count) {
                    let rv = self.mutator.step_random();
                    let index =
                        rv.rem_euclid((pile_count as i64) + 1) as usize;
                    self.mutator
                        .mutate(payload.into_mutation(target.clone(), Some(index)))?;
                }
            }
            InsertPileStrategy::SpaceAround => {
                let spaces = count + 1;
                let step = pile_count / spaces;
                let rest = pile_count % spaces;
                let mut j = step;
                for (i, payload) in payloads.into_iter().take(count).enumerate() {
                    if i < rest {
                        j += 1;
                    }
                    self.mutator
                        .mutate(payload.into_mutation(target.clone(), Some(i + j)))?;
                    j += step;
                }
            }
            InsertPileStrategy::TopRange(mut range) => {
                if range == 0 {
                    return Err(EngineError::data(format!(
                        "Invalid strategy topRange{range}"
                    )));
                }
                range = range.min(pile_count);
                let range = range.max(1);
                for payload in payloads.into_iter().take(count) {
                    let rv = self.mutator.step_random();
                    let index = rv.rem_euclid(range as i64) as usize;
                    self.mutator
                        .mutate(payload.into_mutation(target.clone(), Some(index)))?;
                }
            }
            InsertPileStrategy::TopIndex(mut index) => {
                index = index.min(pile_count);
                for payload in payloads.into_iter().take(count) {
                    self.mutator
                        .mutate(payload.into_mutation(target.clone(), Some(index)))?;
                }
            }
        }
        Ok(())
    }

    pub fn insert_entity_on_stage(
        &self,
        state_or_def: EntityStateOrDefinition,
        area: EntityArea,
        via: SkillInfoRef,
        opt: InsertEntityOptions,
    ) -> Result<InsertEntityResult, EngineError> {
        if matches!(area, EntityArea::Hands { .. } | EntityArea::Pile { .. }) {
            return Err(EngineError::data(
                "insertEntityOnStage is for the 'on stage' area, not for hands or pile.\n- For action cards, use createHandCard or insertPileCards instead.\n- For attachments, use createAttachment instead.",
            ));
        }
        let definition = state_or_def.definition().clone();
        self.mutator.sub_log(
            DetailLogType::Primitive,
            &format!(
                "Insert entity [{}:{}] at {}",
                definition.entity_type,
                definition.id,
                area.stringify()
            ),
        );
        let mut entities_at_area = all_entities_at_area(&self.state(), &area)?;
        let immune_control = entities_at_area.iter().any(|e| {
            matches!(e, AnyState::Entity(ent) if ent.definition.entity_type == "status"
                && ent.definition.tags.iter().any(|t| t == "immuneControl"))
        });
        if immune_control
            && definition.entity_type == "status"
            && definition.tags.iter().any(|t| t == "disableSkill")
        {
            self.mutator.log(
                DetailLogType::Other,
                "Because of immuneControl, entities with disableSkill cannot be created",
            );
            return Ok(InsertEntityResult {
                old_state: None,
                new_state: None,
            });
        }
        let old_state =
            should_enter_override_entity(&entities_at_area, &definition.entity_type, definition.id);
        if let Some(conflict) = &definition.conflict_with {
            let candidates: Vec<AnyState> = if conflict.cross_character
                && matches!(area, EntityArea::Characters { .. })
            {
                let who = area_who(&area) as usize;
                self.state().players[who]
                    .characters
                    .iter()
                    .flat_map(|ch| {
                        ch.entities
                            .iter()
                            .cloned()
                            .map(AnyState::Entity)
                            .collect::<Vec<_>>()
                    })
                    .collect()
            } else {
                entities_at_area.clone()
            };
            for entity in candidates {
                if old_state.as_ref().map(|s| s.id()) == Some(entity.id()) {
                    continue;
                }
                if let Some(sid) = state_or_def.state_id() {
                    if sid == entity.id() {
                        continue;
                    }
                }
                if conflict
                    .ids
                    .contains(&definition_id_of_any(&entity))
                {
                    self.dispose(
                        entity,
                        PrimitiveDisposeOptions {
                            reason: None,
                            direct: None,
                            via: via.clone(),
                        },
                    )?;
                }
            }
            entities_at_area = all_entities_at_area(&self.state(), &area)?;
        }
        let old_vars = old_state.as_ref().map(state_variables);
        let incoming_vars = match &state_or_def {
            EntityStateOrDefinition::State(s) => Some(&s.variables),
            EntityStateOrDefinition::Definition(_) => opt.override_variables(),
        };
        let new_variables = get_inserted_state_variables(
            &self.state(),
            &definition.var_configs,
            old_vars.as_ref(),
            incoming_vars,
            opt.modify_overridden_variables_only(),
        );
        let move_from = state_or_def.state_id().and_then(|id| try_get_entity_area(&self.state(), id));
        let new_state_id: i64;
        if let Some(old) = &old_state {
            if self.mode == ResolutionMode::Preview {
                match definition.entity_type.as_str() {
                    "summon" => self.expose(ExposedMutation::PreviewHint {
                        who: area_who(&area),
                        hint_type: PreviewHintType::RefreshSummon,
                    }),
                    "equipment" => self.expose(ExposedMutation::PreviewHint {
                        who: area_who(&area),
                        hint_type: PreviewHintType::RefreshEquipment,
                    }),
                    _ => {}
                }
            }
            if let Some(move_from) = &move_from {
                if opt.move_reason != Some(MoveReason::Equip) {
                    return Err(EngineError::core(
                        "Override existing state by moving entity is only allowed for reason=equip.",
                    ));
                }
                let old_entity = state_or_def
                    .state()
                    .ok_or_else(|| EngineError::core("Missing state for moved entity"))?
                    .clone();
                self.mutator.mutate(Mutation::RemoveEntity {
                    from: move_from.clone(),
                    old_state: AnyState::Entity(old_entity),
                    reason: RemoveEntityReason::EquipOverridden,
                })?;
            }
            self.mutator.log(
                DetailLogType::Other,
                &format!(
                    "Found existing entity {} at same area. Rewriting variables",
                    old.stringify()
                ),
            );
            for (var_name, value) in new_variables {
                if let VariableValue::Int(value) = value {
                    self.mutator.mutate(Mutation::ModifyEntityVar {
                        state: old.clone(),
                        var_name,
                        old_value: 0,
                        value,
                        direction: Some(ChangeDirection::Increase),
                    })?;
                }
            }
            new_state_id = old.id();
        } else {
            if let EntityArea::Summons { who } = &area {
                if entities_at_area.len() >= self.state().config.max_summons_count {
                    if self.mode == ResolutionMode::Preview {
                        self.expose(ExposedMutation::PreviewHint {
                            who: *who,
                            hint_type: PreviewHintType::SummonZoneFull,
                        });
                    }
                    return Ok(InsertEntityResult {
                        old_state: None,
                        new_state: None,
                    });
                }
            }
            if let EntityArea::Supports { .. } = &area {
                if entities_at_area.len() >= self.state().config.max_supports_count {
                    return Ok(InsertEntityResult {
                        old_state: None,
                        new_state: None,
                    });
                }
            }
            if let Some(move_from) = &move_from {
                let state = state_or_def
                    .state()
                    .ok_or_else(|| EngineError::core("Missing state for moved entity"))?
                    .clone();
                for attachment in &state.attachments {
                    self.mutator.mutate(Mutation::RemoveEntity {
                        from: move_from.clone(),
                        old_state: AnyState::Attachment(attachment.clone()),
                        reason: RemoveEntityReason::ParentMoved,
                    })?;
                }
                self.mutator.mutate(Mutation::MoveEntity {
                    from: move_from.clone(),
                    target: area.clone(),
                    value: state.clone(),
                    target_index: None,
                    reason: opt.move_reason.unwrap_or(MoveReason::Unspecified),
                })?;
                new_state_id = state.id;
            } else {
                let state_template = EntityState {
                    id: 0,
                    definition,
                    entry_status: EntryStatus::Settled,
                    variables: new_variables,
                    attachments: Vec::new(),
                };
                let mutated = self.mutator.mutate(Mutation::CreateEntity {
                    target: area.clone(),
                    target_index: None,
                    value: state_template,
                })?;
                new_state_id = match mutated {
                    Mutation::CreateEntity { value, .. } => value.id,
                    _ => return Err(EngineError::core("Unexpected mutation")),
                };
            }
        }
        let new_state = get_entity_state_by_id(&self.state(), new_state_id)?;
        if move_from.is_none() {
            let snapshot = self.state();
            let enter_event = EventArg::enter(
                &snapshot,
                AnyState::Entity(new_state.clone()),
                old_state.clone(),
            );
            self.events.enqueue_event(EventName::OnEnter, enter_event);
        }
        let old_entity = old_state.and_then(|s| match s {
            AnyState::Entity(e) => Some(e),
            _ => None,
        });
        Ok(InsertEntityResult {
            old_state: old_entity,
            new_state: Some(new_state),
        })
    }

    pub fn equip(
        &self,
        state_or_def: EntityStateOrDefinition,
        target: &CharacterState,
        via: SkillInfoRef,
        opt: CreateEntityOptions,
    ) -> Result<InsertEntityResult, EngineError> {
        let area = get_entity_area(&self.state(), target.id)?;
        let tags = state_or_def.definition().tags.clone();
        for tag in ["artifact", "weapon", "technique"] {
            if tags.iter().any(|t| t == tag) {
                let current_target = get_character_by_id(&self.state(), target.id)
                    .unwrap_or_else(|_| target.clone());
                let exist = current_target.entities.iter().find(|v| {
                    v.definition.entity_type == "equipment"
                        && v.definition.tags.iter().any(|t| t == tag)
                }).cloned();
                if let Some(exist) = exist {
                    if self.mode == ResolutionMode::Preview {
                        self.expose(ExposedMutation::PreviewHint {
                            who: area_who(&area),
                            hint_type: PreviewHintType::ReplaceEquipment,
                        });
                    }
                    self.dispose(
                        AnyState::Entity(exist),
                        PrimitiveDisposeOptions {
                            reason: Some(RemoveEntityReason::EquipmentReplaced),
                            direct: Some(true),
                            via: via.clone(),
                        },
                    )?;
                }
            }
        }
        self.insert_entity_on_stage(
            state_or_def,
            area,
            via,
            InsertEntityOptions {
                create: opt,
                move_reason: Some(MoveReason::Equip),
            },
        )
    }

    pub fn settle_entry(&self, is_battle_begin: bool) -> Result<(), EngineError> {
        let phase = self.state().phase;
        if matches!(
            phase,
            super::super::super::state::PhaseType::InitHands
                | super::super::super::state::PhaseType::InitActives
                | super::super::super::state::PhaseType::Roll
        ) {
            return Ok(());
        }
        let host_who = self.state().config.host_who;
        for who in [host_who, flip(host_who)] {
            let state = self.state();
            let player = state.players[who as usize].clone();
            for ch in player.characters {
                if ch.entry_status != EntryStatus::Settled {
                    let entity = AnyState::Character(ch.clone());
                    let snapshot = self.state();
                    let event = EventArg::entry_settled(&snapshot, entity.clone(), is_battle_begin);
                    self.events.enqueue_event(EventName::OnEntrySettled, event);
                    self.mutator.mutate(Mutation::MarkEntryStatus {
                        value: entity,
                        status: EntryStatus::Settled,
                    })?;
                }
            }
            let state = self.state();
            for ent in state.players[who as usize].hands.clone() {
                if ent.entry_status != EntryStatus::Settled {
                    let entity = AnyState::Entity(ent.clone());
                    let snapshot = self.state();
                    let event = EventArg::entry_settled(&snapshot, entity.clone(), is_battle_begin);
                    self.events.enqueue_event(EventName::OnEntrySettled, event);
                    self.mutator.mutate(Mutation::MarkEntryStatus {
                        value: entity,
                        status: EntryStatus::Settled,
                    })?;
                }
            }
            let state = self.state();
            for st in state.players[who as usize].removed_entities.clone() {
                if let Some(status) = entry_status_of_any(&st) {
                    if status != EntryStatus::Settled {
                        let snapshot = self.state();
                        let event =
                            EventArg::entry_settled(&snapshot, st.clone(), is_battle_begin);
                        self.events.enqueue_event(EventName::OnEntrySettled, event);
                        self.mutator.mutate(Mutation::MarkEntryStatus {
                            value: st.clone(),
                            status: EntryStatus::Settled,
                        })?;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn create_attachment(
        &self,
        host: &EntityState,
        definition: AttachmentDefinition,
        opt: CreateEntityOptions,
    ) -> Result<CreateAttachmentResult, EngineError> {
        self.mutator.sub_log(
            DetailLogType::Primitive,
            &format!(
                "Create attachment [attachment:{}] on {}",
                definition.id,
                AnyState::Entity(host.clone()).stringify()
            ),
        );
        let target = get_entity_area(&self.state(), host.id)?;
        if !matches!(target, EntityArea::Hands { .. } | EntityArea::Pile { .. }) {
            return Err(EngineError::data(
                "Attachments can only be created on hand or pile entities.",
            ));
        }
        let old_state = host
            .attachments
            .iter()
            .find(|a| a.definition.id == definition.id)
            .cloned();
        let new_variables = get_inserted_state_variables(
            &self.state(),
            &definition.var_configs,
            old_state.as_ref().map(|a| &a.variables),
            opt.override_variables.as_ref(),
            opt.modify_overridden_variables_only,
        );
        let new_state_id: i64;
        if let Some(old) = &old_state {
            self.mutator.log(
                DetailLogType::Other,
                &format!(
                    "Found existing attachment {} on same host. Rewriting variables",
                    AnyState::Attachment(old.clone()).stringify()
                ),
            );
            for (var_name, value) in new_variables {
                if let VariableValue::Int(value) = value {
                    self.mutator.mutate(Mutation::ModifyEntityVar {
                        state: AnyState::Attachment(old.clone()),
                        var_name,
                        old_value: 0,
                        value,
                        direction: Some(ChangeDirection::Increase),
                    })?;
                }
            }
            new_state_id = old.id;
        } else {
            let state_template = AttachmentState {
                id: 0,
                definition,
                variables: new_variables,
            };
            let mutated = self.mutator.mutate(Mutation::CreateAttachment {
                target,
                value: state_template,
            })?;
            new_state_id = match mutated {
                Mutation::CreateAttachment { value, .. } => value.id,
                _ => return Err(EngineError::core("Unexpected mutation")),
            };
        }
        let new_state = get_attachment_by_id(&self.state(), new_state_id)?;
        let snapshot = self.state();
        let enter_event = EventArg::enter(
            &snapshot,
            AnyState::Attachment(new_state.clone()),
            old_state.clone().map(AnyState::Attachment),
        );
        self.events.enqueue_event(EventName::OnEnter, enter_event);
        Ok(CreateAttachmentResult {
            old_state,
            new_state: Some(new_state),
        })
    }

    pub fn switch_active(
        &self,
        who: u8,
        target: &CharacterState,
        opt: SwitchActiveOption,
    ) -> Result<(), EngineError> {
        let state = self.state();
        let player = &state.players[who as usize];
        let from = if player.active_character_id == 0 {
            None
        } else {
            let idx = get_active_character_index(player)?;
            Some(player.characters[idx].clone())
        };
        if let Some(f) = &from {
            if f.id == target.id {
                return Ok(());
            }
        }
        if opt.via.is_some() {
            if let Some(f) = &from {
                if let Some(immune) = f
                    .entities
                    .iter()
                    .find(|st| st.definition.tags.iter().any(|t| t == "immuneControl"))
                {
                    self.mutator.log(
                        DetailLogType::Other,
                        &format!(
                            "Switch active from {} to {}, but {} disabled this!",
                            AnyState::Character(f.clone()).stringify(),
                            AnyState::Character(target.clone()).stringify(),
                            AnyState::Entity(immune.clone()).stringify()
                        ),
                    );
                    return Ok(());
                }
            }
        }
        self.mutator.sub_log(
            DetailLogType::Primitive,
            &format!(
                "Switch active from {} to {}",
                from.as_ref()
                    .map(|f| AnyState::Character(f.clone()).stringify())
                    .unwrap_or_else(|| "(null)".to_string()),
                AnyState::Character(target.clone()).stringify()
            ),
        );
        // Refresh target from state if present.
        let target = get_character_by_id(&self.state(), target.id).unwrap_or_else(|_| target.clone());
        self.mutator.mutate(Mutation::SwitchActive {
            who,
            value: target.clone(),
        })?;
        let switch_info = SwitchActiveInfo {
            who,
            from,
            via: opt.via.clone(),
            to: target,
            from_reaction: opt.from_reaction.is_some(),
            fast: opt.fast,
        };
        self.post_switch_active(&switch_info);
        let snapshot = self.state();
        let event_arg = EventArg::switch_active(&snapshot, switch_info);
        self.events
            .enqueue_event(EventName::OnSwitchActive, event_arg);
        Ok(())
    }

    fn post_switch_active(&self, switch_info: &SwitchActiveInfo) {
        let via_skill_definition_id = if switch_info.from_reaction {
            Some(Reaction::Overloaded as i64)
        } else {
            switch_info
                .via
                .as_ref()
                .map(|v| v.definition.id as i64)
        };
        let from_action = match switch_info.fast {
            None => SwitchActiveFromAction::None,
            Some(true) => SwitchActiveFromAction::Fast,
            Some(false) => SwitchActiveFromAction::Slow,
        };
        self.expose(ExposedMutation::SwitchActive {
            who: switch_info.who,
            character_id: switch_info.to.id,
            character_definition_id: switch_info.to.definition.id,
            via_skill_definition_id,
            from_action,
        });
        let _ = self.mutator.mutate(Mutation::SetPlungingStatus {
            who: switch_info.who,
            value: PlungingStatus::Eligible,
        });
    }

    // --- ASYNC OPERATIONS ---

    pub async fn reroll(&self, who: u8, times: i32) -> Result<(), EngineError> {
        let io = self
            .mutator
            .io()
            .ok_or(EngineError::IoNotProvide)?;
        for _ in 0..times.max(0) {
            let mut old_dice = self.state().players[who as usize].dice.clone();
            let dice_to_reroll = io.how_to_reroll(who).await?;
            if dice_to_reroll.is_empty() {
                return Ok(());
            }
            for dice in &dice_to_reroll {
                let index = old_dice.iter().position(|d| d == dice);
                match index {
                    Some(idx) => {
                        old_dice.remove(idx);
                    }
                    None => {
                        return Err(EngineError::io(
                            who,
                            format!("Requested to-be-rerolled dice {dice} does not exists"),
                        ));
                    }
                }
            }
            let mut combined: Vec<DiceType> =
                old_dice.iter().map(|v| dice_from_i32(*v)).collect();
            combined.extend(self.mutator.random_dice(dice_to_reroll.len() as i32, false));
            let player = self.state().players[who as usize].clone();
            let sorted = sort_dice(&player, &combined);
            self.mutator.mutate(Mutation::ResetDice {
                who,
                value: sorted,
                reason: ResetDiceReason::Roll,
                conversion_target_hint: None,
            })?;
            self.mutator.notify(NotifyOptions::default());
        }
        Ok(())
    }

    pub async fn switch_hands(&self, players: &[u8]) -> Result<(), EngineError> {
        for who in players {
            self.switch_hands_by_player(*who).await?;
        }
        Ok(())
    }

    async fn switch_hands_by_player(&self, who: u8) -> Result<(), EngineError> {
        let io = self
            .mutator
            .io()
            .ok_or(EngineError::IoNotProvide)?;
        let removed_hands = io.how_to_switch_hands(who).await?;
        let state = self.state();
        let player = state.players[who as usize].clone();
        let mut swap_in_cards = Vec::new();
        for id in &removed_hands {
            let card = player
                .hands
                .iter()
                .find(|c| c.id == *id)
                .cloned()
                .ok_or_else(|| {
                    EngineError::io(who, format!("switchHands return unknown card {id}"))
                })?;
            swap_in_cards.push(card);
        }
        let swap_in_card_ids: Vec<u32> = swap_in_cards
            .iter()
            .map(|c| c.definition.id)
            .collect();
        let count = removed_hands.len();
        for card in &swap_in_cards {
            let rv = self.mutator.step_random();
            let pile_len = self.state().players[who as usize].pile.len();
            let index = rv.rem_euclid((pile_len as i64) + 1) as usize;
            self.mutator.mutate(Mutation::MoveEntity {
                value: card.clone(),
                from: EntityArea::Hands {
                    who,
                    card_id: card.id as u32,
                },
                target: EntityArea::Pile {
                    who,
                    card_id: card.id as u32,
                },
                target_index: Some(index),
                reason: MoveReason::Switch,
            })?;
        }
        let mut top_index = 0usize;
        for _ in 0..count {
            let pile = self.state().players[who as usize].pile.clone();
            while top_index < pile.len()
                && swap_in_card_ids.contains(&pile[top_index].definition.id)
            {
                top_index += 1;
            }
            if pile.is_empty() {
                break;
            }
            let candidate = if top_index >= pile.len() {
                pile[0].clone()
            } else {
                pile[top_index].clone()
            };
            self.mutator.mutate(Mutation::MoveEntity {
                value: candidate.clone(),
                from: EntityArea::Pile {
                    who,
                    card_id: candidate.id as u32,
                },
                target: EntityArea::Hands {
                    who,
                    card_id: candidate.id as u32,
                },
                target_index: None,
                reason: MoveReason::Switch,
            })?;
        }
        self.mutator.notify(NotifyOptions::default());
        Ok(())
    }

    pub async fn select_option(
        &self,
        who: u8,
        prompt: String,
        options: Vec<SelectOption>,
    ) -> Result<usize, EngineError> {
        let io = self
            .mutator
            .io()
            .ok_or(EngineError::IoNotProvide)?;
        io.how_to_select_option(who, prompt, options).await
    }

    pub async fn select_card(
        &self,
        who: u8,
        via: &SkillInfoRef,
        info: SelectCardInfo,
    ) -> Result<(), EngineError> {
        let io = self
            .mutator
            .io()
            .ok_or(EngineError::IoNotProvide)?;
        let candidates: Vec<u32> = info.cards().iter().map(|def| def.id).collect();
        let selected = io.how_to_select_card(who, candidates).await?;
        match info {
            SelectCardInfo::CreateHandCard { .. } => {
                let def = self.mutator.runtime().entity_definition(selected).ok_or_else(|| {
                    EngineError::data(format!("Unknown card definition id {selected}"))
                })?;
                assert_valid_action_card(&def)?;
                self.create_hand_card(who, def, InsertHandCardOption::default())?;
            }
            SelectCardInfo::CreateEntity { .. } => {
                let def = self.mutator.runtime().entity_definition(selected).ok_or_else(|| {
                    EngineError::data(format!("Unknown card definition id {selected}"))
                })?;
                if def.entity_type != "summon" {
                    return Err(EngineError::data(format!(
                        "Entity type {} not supported now",
                        def.entity_type
                    )));
                }
                self.insert_entity_on_stage(
                    EntityStateOrDefinition::Definition(def),
                    EntityArea::Summons { who },
                    via.clone(),
                    InsertEntityOptions::default(),
                )?;
            }
            SelectCardInfo::RequestPlayCard { target, .. } => {
                let card_def = self.mutator.runtime().entity_definition(selected).ok_or_else(|| {
                    EngineError::data(format!("Unknown card definition id {selected}"))
                })?;
                let state = self.create_hand_card(
                    who,
                    card_def,
                    InsertHandCardOption {
                        for_immediate_play: true,
                    },
                )?;
                self.events.enqueue_request(
                    RequestName::RequestPlayCard,
                    RequestArg::PlayCard {
                        via: via.clone(),
                        who,
                        card: state,
                        request_option: PlayCardRequestOption {
                            target,
                            via_select: true,
                        },
                    },
                );
            }
        }
        Ok(())
    }

    pub async fn choose_active(
        &self,
        players: &[u8],
    ) -> Result<Vec<CharacterState>, EngineError> {
        let mut choices = Vec::new();
        for who in players {
            choices.push(self.choose_active_by_player(*who).await?);
        }
        for (index, character) in choices.iter().enumerate() {
            self.expose(ExposedMutation::ChooseActiveDone {
                who: players[index],
                character_id: character.id,
                character_definition_id: character.definition.id,
            });
        }
        Ok(choices)
    }

    async fn choose_active_by_player(&self, who: u8) -> Result<CharacterState, EngineError> {
        let io = self
            .mutator
            .io()
            .ok_or(EngineError::IoNotProvide)?;
        let state = self.state();
        let player = state.players[who as usize].clone();
        let candidates: Vec<CharacterState> = player
            .characters
            .iter()
            .filter(|ch| {
                get_int_var(&ch.variables, "alive") != 0 && ch.id != player.active_character_id
            })
            .cloned()
            .collect();
        if candidates.is_empty() {
            return Err(EngineError::core(format!(
                "No available candidate active character for player {who}."
            )));
        }
        let candidate_ids = candidates.iter().map(|c| c.id).collect();
        let active_ch_id = io.how_to_choose_active(who, candidate_ids).await?;
        get_character_by_id(&self.state(), active_ch_id)
    }
}

fn state_variables(state: &AnyState) -> Variables {
    match state {
        AnyState::Character(c) => c.variables.clone(),
        AnyState::Entity(e) => e.variables.clone(),
        AnyState::Attachment(a) => a.variables.clone(),
    }
}

pub fn assert_valid_action_card(entity: &EntityDefinition) -> Result<(), EngineError> {
    if !["support", "equipment", "eventCard"].contains(&entity.entity_type.as_str()) {
        return Err(EngineError::core(format!(
            "Invalid action card type: {}",
            entity.entity_type
        )));
    }
    Ok(())
}
