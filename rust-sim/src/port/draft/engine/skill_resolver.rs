//! Draft port of `packages/core/src/engine/skill_resolver.ts`.
#![allow(dead_code)]

use super::contracts::*;
use super::primitive_operations::PrimitiveOperations;
use super::state_mutator::{ImmediateOperations, StateMutator};
use super::super::super::entity::EntityArea;
use super::super::super::state::{
    AnyState, CharacterState, EntityState, GameState, PhaseType, PlungingStatus,
};
use std::sync::Arc;

pub struct SkillResolver {
    mutator: StateMutator,
    mode: ResolutionMode,
    im_ops: ImmediateOperations,
}

impl SkillResolver {
    pub fn new(mutator: StateMutator, mode: ResolutionMode) -> Self {
        let im_ops = mutator.create_immediate_operations(mode);
        Self {
            mutator,
            mode,
            im_ops,
        }
    }

    fn state(&self) -> GameState {
        self.mutator.state()
    }

    fn mutate(&self, mutation: Mutation) -> Result<(), EngineError> {
        self.mutator.mutate(mutation)?;
        Ok(())
    }

    fn invoke_skill(
        &mut self,
        skill_info: SkillInfoRef,
        arg: &mut SkillArg,
    ) -> Result<EventBatchResult, EngineError> {
        self.mutator.sub_log(
            DetailLogType::Skill,
            &format!("Using skill [skill:{}]", skill_info.definition.id),
        );
        self.mutator.log(
            DetailLogType::Other,
            &format!("skill caller: {}", skill_info.caller.stringify()),
        );
        let skill_def = skill_info.definition.clone();
        let caller_area = get_entity_area(&self.state(), skill_info.caller.id())?;
        let mut batch = self.mutator.create_batch_operation(self.mode);
        let action_result = (skill_def.action)(&batch.ops, &skill_info, arg);
        let finish_result = if action_result.is_ok() {
            batch.ops.finish_events()
        } else {
            Ok(EventBatchResult::default())
        };
        let ops_state = batch.ops.state();
        let state_changed = !states_equal(&ops_state, &self.state());
        let show_skill_used = skill_def.owner_type != OwnerType::Extension
            && skill_def.skill_type != Some(SkillType::PlayCard)
            && (skill_def.initiative_skill_config.is_some() || state_changed);
        let leading = if show_skill_used {
            vec![skill_used_mutation(&skill_info, &caller_area)]
        } else {
            Vec::new()
        };
        let commit_result = batch.commit(leading);
        action_result?;
        let result = finish_result?;
        commit_result?;

        if is_character_initiative_skill(&skill_info, false) {
            let who = area_who(&caller_area);
            let state = self.state();
            let next_status = if state.players[who as usize].plunging_status
                == PlungingStatus::Eligible
            {
                PlungingStatus::Consumed
            } else {
                PlungingStatus::None
            };
            self.mutate(Mutation::SetPlungingStatus {
                who,
                value: next_status,
            })?;
        }
        Ok(result)
    }

    pub async fn resolve_skill(
        &mut self,
        skill_info: SkillInfoRef,
        arg: &mut SkillArg,
    ) -> Result<(), EngineError> {
        if self.game_ended() {
            return Ok(());
        }
        let result = self.invoke_skill(skill_info.clone(), arg)?;
        let events_to_resolve = result.events_to_resolve;
        let caused_defeat = result.cause_defeated;
        if self.game_ended() {
            return Ok(());
        }
        if matches!(skill_info.caller, AnyState::Character(_))
            && matches!(skill_info.definition.trigger_on, TriggerOn::Initiative)
        {
            let fresh = get_character_by_id(&self.state(), skill_info.caller.id())?;
            let caller_character = match &skill_info.caller {
                AnyState::Character(c) => c.clone(),
                _ => unreachable!(),
            };
            self.mutate(Mutation::PushRoundSkillLog {
                caller: caller_character,
                skill_id: skill_info.definition.id,
            })?;
            if skill_info
                .definition
                .initiative_skill_config
                .as_ref()
                .map(|c| c.gain_energy)
                .unwrap_or(false)
            {
                if get_int_var(&fresh.variables, "alive") != 0
                    && fresh.definition.special_energy.is_none()
                {
                    self.mutator.log(
                        DetailLogType::Other,
                        &format!(
                            "using skill gain 1 energy for {}",
                            AnyState::Character(fresh.clone()).stringify()
                        ),
                    );
                    let current_energy = get_int_var(&fresh.variables, "energy");
                    let new_energy =
                        (current_energy + 1).min(get_int_var(&fresh.variables, "maxEnergy"));
                    self.mutate(Mutation::ModifyEntityVar {
                        state: AnyState::Character(fresh.clone()),
                        var_name: "energy".to_string(),
                        old_value: 0,
                        value: new_energy,
                        direction: Some(ChangeDirection::Increase),
                    })?;
                    self.mutator
                        .notify_and_pause(NotifyOptions::default())
                        .await?;
                }
            }
        }

        self.resolve_events(events_to_resolve).await?;

        if self.game_ended() || !caused_defeat {
            return Ok(());
        }

        let state = self.state();
        let saved_switching_flags = [
            state.players[0].defeated_switching,
            state.players[1].defeated_switching,
        ];
        let mut active_characters: Vec<CharacterState> = Vec::new();
        for player in &state.players {
            let idx = get_active_character_index(player)?;
            active_characters.push(player.characters[idx].clone());
        }
        let defeated_players: Vec<u8> = [0u8, 1u8]
            .into_iter()
            .filter(|who| {
                get_int_var(&active_characters[*who as usize].variables, "alive") == 0
            })
            .collect();
        for who in &defeated_players {
            self.mutator.log(
                DetailLogType::Other,
                &format!("Active character of player {who} is defeated. Waiting user choice"),
            );
            self.mutate(Mutation::SetPlayerFlag {
                who: *who,
                flag_name: PlayerFlag::DefeatedSwitching,
                value: true,
            })?;
        }
        let im_ops = self.im_ops.clone();
        let choices = im_ops.choose_active(&defeated_players, self).await?;
        let current_turn = self.state().current_turn;
        for who in [current_turn, flip(current_turn)] {
            let Some(pos) = defeated_players.iter().position(|w| *w == who) else {
                continue;
            };
            let to = choices[pos].clone();
            self.mutator.sub_log(
                DetailLogType::Primitive,
                &format!(
                    "Player {who} switch active from {} to {}",
                    AnyState::Character(active_characters[who as usize].clone()).stringify(),
                    AnyState::Character(to.clone()).stringify()
                ),
            );
            let im_ops = self.im_ops.clone();
            im_ops.switch_active(who, &to, self).await?;
        }
        for who in [0u8, 1u8] {
            self.mutate(Mutation::SetPlayerFlag {
                who,
                flag_name: PlayerFlag::DefeatedSwitching,
                value: saved_switching_flags[who as usize],
            })?;
        }
        Ok(())
    }

    pub fn find_replacement_skill(
        &mut self,
        event_arg: &EventArg,
    ) -> Result<Option<SkillInfoRef>, EngineError> {
        let skills = self
            .mutator
            .runtime()
            .all_skills(&self.state(), EventName::ReplaceAction);
        for CallerAndTriggeredSkill { caller, skill } in skills {
            let skill_info = Arc::new(SkillInfo {
                caller,
                definition: skill,
                request_by: None,
            });
            let query_ops = self.mutator.create_query_operations(self.mode);
            let mut arg = SkillArg::Event(event_arg.clone());
            arg.set_current_skill_info(skill_info.clone());
            if (skill_info.definition.filter)(&query_ops, &skill_info, &mut arg)? {
                return Ok(Some(skill_info));
            }
        }
        Ok(None)
    }

    fn collect_triggered_skills(
        &self,
        name: EventName,
        arg: &EventArg,
    ) -> Vec<CallerAndTriggeredSkill> {
        let mut caller_and_skills = Vec::new();
        if let EventArgKind::Dispose(d) = &arg.kind {
            let caller = d.entity.clone();
            for skill in self
                .mutator
                .runtime()
                .skills_of_any_state(&caller, name)
            {
                caller_and_skills.push(CallerAndTriggeredSkill { caller: caller.clone(), skill });
            }
        }
        caller_and_skills.extend(self.mutator.runtime().all_skills(&self.state(), name));
        caller_and_skills
    }

    fn open_event_notification(&self, name: &str) -> EventNotificationGuard {
        self.mutator.notify(NotifyOptions {
            exposed_mutations: vec![ExposedMutation::HandleEvent {
                is_close: false,
                event_name: name.to_string(),
            }],
            ..Default::default()
        });
        EventNotificationGuard {
            mutator: self.mutator.clone(),
            name: name.to_string(),
        }
    }

    async fn handle_play_card_request(
        &mut self,
        via: SkillInfoRef,
        who: u8,
        card: EntityState,
        request_option: PlayCardRequestOption,
        played: &mut bool,
    ) -> Result<bool, EngineError> {
        let Some(skill_def) = self.mutator.runtime().play_skill_of_card(&card.definition) else {
            self.mutator.log(
                DetailLogType::Other,
                &format!(
                    "Card {} has no play skill, skip playing",
                    AnyState::Entity(card.clone()).stringify()
                ),
            );
            return Ok(false);
        };
        let skill_info = Arc::new(SkillInfo {
            caller: AnyState::Entity(card.clone()),
            definition: skill_def,
            request_by: Some(via),
        });
        let Some(targets) = self.resolve_play_card_targets(
            who,
            &skill_info,
            &request_option.target,
        )?
        else {
            self.mutator.log(
                DetailLogType::Other,
                &format!(
                    "Card {} has no valid requested targets, skip playing",
                    AnyState::Entity(card.clone()).stringify()
                ),
            );
            return Ok(false);
        };
        let modified = self
            .mutator
            .runtime()
            .apply_attachment_modifications(&self.state(), &card);
        let play_card_info = PlayCardInfo {
            who,
            skill: skill_info.clone(),
            targets: targets.targets.clone(),
            will_be_effectless: modified.will_be_effectless,
            original_cost: modified.required_cost.clone(),
            cost: modified.required_cost,
            original_fast: modified.should_fast,
            fast: modified.should_fast,
            validity: ActionValidity::Valid,
            auto_selected_dice: Vec::new(),
            log: None,
            preview: Vec::new(),
        };
        if !request_option.via_select {
            let snapshot = self.state();
            let event = EventArg::play_card(&snapshot, play_card_info.clone());
            self.resolve_events(vec![EventOrRequest::event(
                EventName::OnBeforePlayCard,
                event,
            )])
            .await?;
        }
        if play_card_info.will_be_effectless {
            self.mutate(Mutation::RemoveEntity {
                from: EntityArea::Hands {
                    who,
                    card_id: card.id as u32,
                },
                old_state: AnyState::Entity(card.clone()),
                reason: RemoveEntityReason::EventCardPlayNoEffect,
            })?;
        } else {
            let mut arg = SkillArg::Initiative(targets);
            self.resolve_skill(skill_info.clone(), &mut arg).await?;
        }
        *played = true;
        if !request_option.via_select {
            let snapshot = self.state();
            let event = EventArg::play_card(&snapshot, play_card_info);
            self.resolve_events(vec![EventOrRequest::event(
                EventName::OnPlayCard,
                event,
            )])
            .await?;
        }
        Ok(true)
    }

    /// Handles queued events and requests recursively.
    pub fn resolve_events(
        &mut self,
        events: Vec<EventOrRequest>,
    ) -> LocalBoxFuture<'_, Result<(), EngineError>> {
        Box::pin(async move { self.resolve_events_inner(events).await })
    }

    async fn resolve_events_inner(
        &mut self,
        events: Vec<EventOrRequest>,
    ) -> Result<(), EngineError> {
        for event in events {
            if self.game_ended() {
                return Ok(());
            }
            let name_for_guard = event.name_str().to_string();
            let _guard = self.open_event_notification(&name_for_guard);
            match event {
                EventOrRequest::Request { name, arg } => match (name, arg) {
                    (RequestName::RequestReroll, RequestArg::Reroll { who, times, .. }) => {
                        self.mutator.sub_log(
                            DetailLogType::Event,
                            &format!("request player {who} to reroll"),
                        );
                        let im_ops = self.im_ops.clone();
                        im_ops.reroll(who, times, self).await?;
                    }
                    (RequestName::RequestSwitchHands, RequestArg::SwitchHands { who, .. }) => {
                        self.mutator.sub_log(
                            DetailLogType::Event,
                            &format!("request player {who} to switch hands"),
                        );
                        let im_ops = self.im_ops.clone();
                        im_ops.switch_hands(&[who], self).await?;
                    }
                    (
                        RequestName::RequestSelectOption,
                        RequestArg::SelectOption {
                            via,
                            who,
                            prompt,
                            options,
                        },
                    ) => {
                        let im_ops = self.im_ops.clone();
                        let selected_index = im_ops
                            .select_option(who, prompt.clone(), options.clone(), self)
                            .await?;
                        let snapshot = self.state();
                        let event_arg = EventArg::select_option(
                            &snapshot,
                            who,
                            via,
                            prompt,
                            options,
                            selected_index,
                        );
                        self.resolve_events(vec![EventOrRequest::event(
                            EventName::OnSelectOption,
                            event_arg,
                        )])
                        .await?;
                    }
                    (
                        RequestName::RequestSelectCard,
                        RequestArg::SelectCard { via, who, info },
                    ) => {
                        self.mutator.sub_log(
                            DetailLogType::Event,
                            &format!("request player {who} to select card"),
                        );
                        let im_ops = self.im_ops.clone();
                        im_ops.select_card(who, &via, info.clone(), self).await?;
                        let snapshot = self.state();
                        let event_arg = EventArg::select_card(&snapshot, who, info);
                        self.resolve_events(vec![EventOrRequest::event(
                            EventName::OnSelectCard,
                            event_arg,
                        )])
                        .await?;
                    }
                    (
                        RequestName::RequestUseSkill,
                        RequestArg::UseSkill {
                            via,
                            who,
                            requesting_skill_id,
                        },
                    ) => {
                        self.mutator.sub_log(
                            DetailLogType::Event,
                            &format!(
                                "another skill [skill:{requesting_skill_id}] is requested:"
                            ),
                        );
                        let state = self.state();
                        let player = state.players[who as usize].clone();
                        let available_skills = self
                            .mutator
                            .runtime()
                            .initiative_skills_of_player(&player, true);
                        let active_idx = get_active_character_index(&player)?;
                        let active_ch = player.characters[active_idx].clone();
                        if is_skill_disabled(&active_ch) {
                            self.mutator.log(
                                DetailLogType::Other,
                                &format!(
                                    "Skill [skill:{requesting_skill_id}] (requested by {}) is requested, but current active character {} is marked as skill-disabled",
                                    via.caller.stringify(),
                                    AnyState::Character(active_ch.clone()).stringify()
                                ),
                            );
                            continue;
                        }
                        let found = available_skills
                            .into_iter()
                            .find(|s| s.skill.id == requesting_skill_id);
                        let Some(CallerAndInitiativeSkill { caller, skill }) = found else {
                            self.mutator.log(
                                DetailLogType::Other,
                                &format!(
                                    "Skill [skill:{requesting_skill_id}] (requested by {}) is not available on current active character {}",
                                    via.caller.stringify(),
                                    AnyState::Character(active_ch.clone()).stringify()
                                ),
                            );
                            continue;
                        };
                        let skill_info = Arc::new(SkillInfo {
                            caller,
                            definition: skill,
                            request_by: Some(via),
                        });
                        let caller_area =
                            get_entity_area(&self.state(), skill_info.caller.id())?;
                        let snapshot = self.state();
                        let before_event = EventArg::use_skill(
                            &snapshot,
                            caller_area.clone(),
                            skill_info.clone(),
                        );
                        self.resolve_events(vec![EventOrRequest::event(
                            EventName::OnBeforeUseSkill,
                            before_event,
                        )])
                        .await?;
                        let mut arg = SkillArg::Initiative(InitiativeSkillEventArg {
                            targets: Vec::new(),
                        });
                        self.resolve_skill(skill_info.clone(), &mut arg).await?;
                        let snapshot = self.state();
                        let after_event =
                            EventArg::use_skill(&snapshot, caller_area, skill_info);
                        self.resolve_events(vec![EventOrRequest::event(
                            EventName::OnUseSkill,
                            after_event,
                        )])
                        .await?;
                    }
                    (
                        RequestName::RequestPlayCard,
                        RequestArg::PlayCard {
                            via,
                            who,
                            card,
                            request_option,
                        },
                    ) => {
                        self.mutator.sub_log(
                            DetailLogType::Event,
                            &format!(
                                "request player {who} to play card {}",
                                AnyState::Entity(card.clone()).stringify()
                            ),
                        );
                        let area = get_entity_area(&self.state(), card.id)?;
                        if !matches!(area, EntityArea::Hands { who: aw, .. } if aw == who) {
                            self.mutator.log(
                                DetailLogType::Other,
                                &format!(
                                    "Card {} is not in player {who}'s hands, skip playing",
                                    AnyState::Entity(card.clone()).stringify()
                                ),
                            );
                            continue;
                        }
                        let mut played = false;
                        let result = self
                            .handle_play_card_request(
                                via,
                                who,
                                card.clone(),
                                request_option.clone(),
                                &mut played,
                            )
                            .await;
                        if let Err(e) = result {
                            if request_option.via_select && !played {
                                let _ = self.mutate(Mutation::RemoveEntity {
                                    from: EntityArea::Hands {
                                        who,
                                        card_id: card.id as u32,
                                    },
                                    old_state: AnyState::Entity(card.clone()),
                                    reason: RemoveEntityReason::SelectedCardNotPlayed,
                                });
                            }
                            return Err(e);
                        }
                        if request_option.via_select && !played {
                            self.mutate(Mutation::RemoveEntity {
                                from: EntityArea::Hands {
                                    who,
                                    card_id: card.id as u32,
                                },
                                old_state: AnyState::Entity(card),
                                reason: RemoveEntityReason::SelectedCardNotPlayed,
                            })?;
                        }
                    }
                    (
                        RequestName::RequestAdventure,
                        RequestArg::Adventure { via, who },
                    ) => {
                        self.mutator.sub_log(
                            DetailLogType::Event,
                            &format!("request player {who} to adventure"),
                        );
                        let his_supports = self.state().players[who as usize].supports.clone();
                        let current_spot = his_supports
                            .iter()
                            .find(|et| et.definition.tags.iter().any(|t| t == "adventureSpot"))
                            .cloned();
                        if let Some(current_spot) = current_spot {
                            let exp = get_int_var(&current_spot.variables, "exp");
                            self.mutate(Mutation::ModifyEntityVar {
                                state: AnyState::Entity(current_spot.clone()),
                                var_name: "exp".to_string(),
                                old_value: 0,
                                value: exp + 1,
                                direction: Some(ChangeDirection::Increase),
                            })?;
                            let snapshot = self.state();
                            let event = EventArg::entity(
                                &snapshot,
                                AnyState::Entity(current_spot),
                            );
                            self.resolve_events(vec![EventOrRequest::event(
                                EventName::OnAdventure,
                                event,
                            )])
                            .await?;
                        } else {
                            let spots = self.mutator.runtime().adventure_spot_definitions();
                            let count = self
                                .state()
                                .config
                                .adventure_spot_candidates_count as i32;
                            let cards = self.mutator.random_subset(&spots, count);
                            let select_card_info = SelectCardInfo::RequestPlayCard {
                                cards,
                                target: PlayCardTarget::SkipIfRequired,
                            };
                            let im_ops = self.im_ops.clone();
                            im_ops
                                .select_card(who, &via, select_card_info.clone(), self)
                                .await?;
                            let snapshot = self.state();
                            let event = EventArg::select_card(&snapshot, who, select_card_info);
                            self.resolve_events(vec![EventOrRequest::event(
                                EventName::OnSelectCard,
                                event,
                            )])
                            .await?;
                        }
                    }
                    (
                        RequestName::RequestTriggerEndPhaseSkill,
                        RequestArg::TriggerEndPhaseSkill {
                            via,
                            who: _,
                            requested_entity,
                        },
                    ) => {
                        self.mutator.sub_log(
                            DetailLogType::Event,
                            &format!(
                                "Triggering end phase skills of {}",
                                AnyState::Entity(requested_entity.clone()).stringify()
                            ),
                        );
                        let skills = self.mutator.runtime().skills_of_any_state(
                            &AnyState::Entity(requested_entity.clone()),
                            EventName::OnEndPhase,
                        );
                        for skill in skills {
                            let skill_info = Arc::new(SkillInfo {
                                caller: AnyState::Entity(requested_entity.clone()),
                                definition: skill,
                                request_by: Some(via.clone()),
                            });
                            let snapshot = self.state();
                            let event_arg = EventArg::plain(&snapshot);
                            let mut skill_arg = SkillArg::Event(event_arg);
                            skill_arg.set_current_skill_info(skill_info.clone());
                            let query_ops = self.mutator.create_query_operations(self.mode);
                            if !(skill_info.definition.filter)(
                                &query_ops,
                                &skill_info,
                                &mut skill_arg,
                            )? {
                                continue;
                            }
                            self.resolve_skill(skill_info, &mut skill_arg).await?;
                        }
                    }
                    _ => {
                        // Mismatched name/arg pairs are not constructible in TS.
                        return Err(EngineError::core(format!(
                            "Invalid event/request pair: {name:?}"
                        )));
                    }
                },
                EventOrRequest::Event { name, arg } => {
                    self.mutator.sub_log(
                        DetailLogType::Event,
                        &format!(
                            "Handling event {} ({}):",
                            name.as_str(),
                            arg.to_string_impl()
                        ),
                    );
                    let caller_and_skills = self.collect_triggered_skills(name, &arg);
                    let mut skill_arg = SkillArg::Event(arg);
                    for CallerAndTriggeredSkill { caller, skill } in caller_and_skills {
                        let skill_info = Arc::new(SkillInfo {
                            caller,
                            definition: skill,
                            request_by: None,
                        });
                        skill_arg.set_current_skill_info(skill_info.clone());
                        let query_ops = self.mutator.create_query_operations(self.mode);
                        if !(skill_info.definition.filter)(
                            &query_ops,
                            &skill_info,
                            &mut skill_arg,
                        )? {
                            continue;
                        }
                        self.resolve_skill(skill_info, &mut skill_arg).await?;
                    }
                    if name == EventName::OnUseSkill {
                        let who = skill_arg.as_event().and_then(|e| e.who());
                        if let Some(who) = who {
                            if self.state().players[who as usize].plunging_status
                                == PlungingStatus::Consumed
                            {
                                self.mutate(Mutation::SetPlungingStatus {
                                    who,
                                    value: PlungingStatus::None,
                                })?;
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn game_ended(&self) -> bool {
        self.state().phase == PhaseType::GameEnd
    }

    fn resolve_play_card_targets(
        &mut self,
        who: u8,
        skill_info: &SkillInfoRef,
        target: &PlayCardTarget,
    ) -> Result<Option<InitiativeSkillEventArg>, EngineError> {
        let matches_filter = |this: &mut SkillResolver,
                              arg: &InitiativeSkillEventArg|
         -> Result<bool, EngineError> {
            let query_ops = this.mutator.create_query_operations(this.mode);
            let mut skill_arg = SkillArg::Initiative(arg.clone());
            (skill_info.definition.filter)(&query_ops, skill_info, &mut skill_arg)
        };
        if let PlayCardTarget::Targets(targets) = target {
            let arg = InitiativeSkillEventArg {
                targets: targets.clone(),
            };
            return Ok(if matches_filter(self, &arg)? {
                Some(arg)
            } else {
                None
            });
        }
        let candidates = {
            let query_ops = self.mutator.create_query_operations(self.mode);
            self.mutator
                .runtime()
                .get_play_card_target_candidates(&query_ops, who, skill_info)?
        };
        let mut filtered = Vec::new();
        for arg in candidates {
            if matches_filter(self, &arg)? {
                filtered.push(arg);
            }
        }
        match target {
            PlayCardTarget::SkipIfRequired => {}
            PlayCardTarget::First => {}
            PlayCardTarget::Random => {}
            PlayCardTarget::Targets(_) => unreachable!(),
        }
        match target {
            PlayCardTarget::SkipIfRequired => {
                Ok(filtered.into_iter().find(|arg| arg.targets.is_empty()))
            }
            PlayCardTarget::First => Ok(filtered.into_iter().next()),
            PlayCardTarget::Random => {
                if filtered.is_empty() {
                    Ok(None)
                } else {
                    let random_value = self.mutator.step_random();
                    let index = random_value.rem_euclid(filtered.len() as i64) as usize;
                    Ok(Some(filtered.swap_remove(index)))
                }
            }
            PlayCardTarget::Targets(_) => unreachable!(),
        }
    }
}

impl EventResolver for SkillResolver {
    fn resolve_events<'a>(
        &'a mut self,
        events: Vec<EventOrRequest>,
    ) -> LocalBoxFuture<'a, Result<(), EngineError>> {
        SkillResolver::resolve_events(self, events)
    }
}

pub struct EventNotificationGuard {
    mutator: StateMutator,
    name: String,
}

impl Drop for EventNotificationGuard {
    fn drop(&mut self) {
        self.mutator.notify(NotifyOptions {
            exposed_mutations: vec![ExposedMutation::HandleEvent {
                is_close: true,
                event_name: self.name.clone(),
            }],
            ..Default::default()
        });
    }
}

fn skill_used_mutation(
    skill_info: &SkillInfo,
    caller_area: &EntityArea,
) -> ExposedMutation {
    let definition = &skill_info.definition;
    let skill_type = match definition.skill_type {
        Some(SkillType::Normal) => PbSkillType::Normal,
        Some(SkillType::Elemental) => PbSkillType::Elemental,
        Some(SkillType::Burst) => PbSkillType::Burst,
        Some(SkillType::Technique) => PbSkillType::Technique,
        _ => match &skill_info.caller {
            AnyState::Character(_) => PbSkillType::CharacterPassive,
            AnyState::Attachment(_) => PbSkillType::TriggeredFromItsAttachment,
            AnyState::Entity(_) => PbSkillType::Triggered,
        },
    };
    let caller_id = if matches!(skill_info.caller, AnyState::Attachment(_)) {
        match caller_area {
            EntityArea::Hands { card_id, .. } | EntityArea::Pile { card_id, .. } => {
                *card_id as i64
            }
            _ => skill_info.caller.id(),
        }
    } else {
        skill_info.caller.id()
    };
    ExposedMutation::SkillUsed {
        who: area_who(caller_area),
        caller_id,
        caller_definition_id: definition_id_of_any(&skill_info.caller),
        skill_definition_id: definition.id as i64,
        skill_type,
        triggered_on: definition.trigger_on.as_str().to_string(),
    }
}
