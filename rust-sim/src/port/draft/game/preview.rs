//! Draft port of `packages/core/src/game/preview.ts`
//! (piovium/genius-invokation).
//!
//! Notes on integration gaps:
//! - `SkillResolver::resolve_events` in the engine draft consumes the
//!   `EventArg` by value and resolves skills against clones, so mutations made
//!   by `modifyActionN` / `modifyRoll` listeners are not reflected back into
//!   the caller's `EventArg`. The preview replay below therefore runs the
//!   precalculation events for side effects/logging, but cannot copy modified
//!   cost/fast/log fields back yet. Marked with `TODO(event-mutation)`.
//! - Protobuf `PreviewData` is not ported; previews are JSON values with
//!   `$case` discriminants (same as `io.rs`).
#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use super::super::engine::contracts::{
    self, ActionInfo as EngineActionInfo, DetailLogType, EngineError, EventArg, EventArgKind,
    EventName, EventOrRequest, ExposedMutation, LocalBoxFuture, ModifyActionEventArgData,
    ModifiedHandCardInformation, Mutation, NotifyOptions, PlayCardInfo, ResolutionMode,
    SkillArg, SkillInfo, SkillInfoRef, SkillRuntime, StateNotification,
};
use super::super::engine::skill_resolver::SkillResolver;
use super::super::engine::state_mutator::{ImmediateOperations, StateMutator, StateMutatorConfig};
use super::super::error::GiTcgError;
use super::super::io::PlayerStatus;
use super::super::log::DetailLogger;
use super::super::skill::ActionValidity;
use super::super::utils;
use super::action::{ActionInfo, ActionInfoBase};
use super::player::PlayerConfig;
use crate::port::state::{GameState, PhaseType};

/// `ModifiedActionInfo = ActionInfo & { eventArg: GenericModifyActionEventArg }`.
#[derive(Clone)]
pub struct ModifiedActionInfo {
    pub action: ActionInfo,
    /// Replayed when the player chooses this action.
    pub event_arg: EventArg,
}

impl std::ops::Deref for ModifiedActionInfo {
    type Target = ActionInfo;
    fn deref(&self) -> &Self::Target {
        &self.action
    }
}

impl std::ops::DerefMut for ModifiedActionInfo {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.action
    }
}

/// `PreviewOptions` from `preview.ts`.
#[derive(Clone, Copy, Debug)]
pub struct PreviewOptions {
    pub skip_error: bool,
    pub player_config: PlayerConfig,
}

/// Build the `GenericModifyActionEventArg` equivalent (`EventArgKind::ModifyAction`).
pub fn generic_modify_action_event_arg(state: &GameState, action: &ActionInfo) -> EventArg {
    let engine_action = action.to_engine_action();
    EventArg::new(
        state,
        EventArgKind::ModifyAction(ModifyActionEventArgData {
            who: action.who(),
            action: engine_action,
            cost: action.cost.clone(),
            fast: action.fast,
            log: action.log.clone().unwrap_or_default(),
        }),
    )
}

struct PreviewSimulation {
    logger: DetailLogger,
    mutator: StateMutator,
    im_ops: ImmediateOperations,
    state_mutations: Rc<RefCell<Vec<Mutation>>>,
    exposed_mutations: Rc<RefCell<Vec<ExposedMutation>>>,
    aborted: bool,
    skip_error: bool,
    runtime: Rc<dyn SkillRuntime>,
}

impl PreviewSimulation {
    fn new(
        initial_state: GameState,
        skip_error: bool,
        runtime: Rc<dyn SkillRuntime>,
    ) -> Self {
        let logger = DetailLogger::new();
        let state_mutations: Rc<RefCell<Vec<Mutation>>> = Rc::new(RefCell::new(Vec::new()));
        let exposed_mutations: Rc<RefCell<Vec<ExposedMutation>>> =
            Rc::new(RefCell::new(Vec::new()));
        let sm = state_mutations.clone();
        let em = exposed_mutations.clone();
        let logger_trait: Rc<dyn contracts::DetailLogger> = Rc::new(logger.clone());
        let config = StateMutatorConfig {
            logger: Some(logger_trait),
            on_notify: Rc::new(move |notification: &StateNotification| {
                sm.borrow_mut()
                    .extend(notification.state_mutations.clone());
                em.borrow_mut()
                    .extend(notification.exposed_mutations.clone());
            }),
            on_pause: Rc::new(|_| Box::pin(async { Ok(()) })),
            io: None,
            runtime: runtime.clone(),
        };
        let mutator = StateMutator::new(initial_state, config);
        let im_ops = mutator.create_immediate_operations(ResolutionMode::Preview);
        Self {
            logger,
            mutator,
            im_ops,
            state_mutations,
            exposed_mutations,
            aborted: false,
            skip_error,
            runtime,
        }
    }

    fn state(&self) -> GameState {
        self.mutator.state()
    }

    fn mutate(&self, mutation: Mutation) {
        let _ = self.mutator.mutate(mutation);
    }

    async fn preview_action(
        &mut self,
        action_info: &ActionInfo,
    ) -> Result<ActionInfo, GiTcgError> {
        // Precalculate action modification events. See module TODO about
        // EventArg mutation propagation.
        let precalc_arg = generic_modify_action_event_arg(&self.state(), action_info);
        for event_name in [
            EventName::ModifyAction0,
            EventName::ModifyAction1,
            EventName::ModifyAction2,
            EventName::ModifyAction3,
            EventName::ModifyAction4,
        ] {
            self.precalculate_event(EventOrRequest::event(event_name, precalc_arg.clone()))
                .await?;
        }
        let mut modified_action = action_info.clone();
        let who = modified_action.who();
        let state = self.state();
        let active_idx = utils::get_active_character_index(&state.players[who as usize])?;
        let active_ch = state.players[who as usize].characters[active_idx].clone();

        match &modified_action.base {
            ActionInfoBase::UseSkill { skill, targets, .. } => {
                let skill = skill.clone();
                let targets = targets.clone();
                let caller_area = utils::get_entity_area(&state, active_ch.id)?;
                self.preview_event(EventOrRequest::event(
                    EventName::OnBeforeUseSkill,
                    EventArg::use_skill(&self.state(), caller_area.clone(), skill.clone()),
                ))
                .await?;
                self.preview_skill(
                    skill.clone(),
                    contracts::InitiativeSkillEventArg { targets },
                )
                .await?;
                self.preview_event(EventOrRequest::event(
                    EventName::OnUseSkill,
                    EventArg::use_skill(&self.state(), caller_area, skill),
                ))
                .await?;
                modified_action.main_damage_target_id = self.get_main_damage_target_id();
            }
            ActionInfoBase::PlayCard {
                skill,
                targets,
                will_be_effectless,
                ..
            } => {
                let skill = skill.clone();
                let targets = targets.clone();
                let will_be_effectless = *will_be_effectless;
                let card = match &skill.caller {
                    crate::port::state::AnyState::Entity(e) => e.clone(),
                    _ => {
                        return Err(GiTcgError::core_internal(
                            "PlayCard skill caller is not an entity",
                        ))
                    }
                };
                if modified_action
                    .cost
                    .get(&crate::port::enums::DiceType::Legend)
                    .copied()
                    .unwrap_or(0)
                    > 0
                {
                    self.mutate(Mutation::SetPlayerFlag {
                        who,
                        flag_name: contracts::PlayerFlag::LegendUsed,
                        value: true,
                    });
                }
                let play_info = match modified_action.to_engine_action() {
                    EngineActionInfo::PlayCard(info) => info,
                    _ => unreachable!(),
                };
                self.preview_event(EventOrRequest::event(
                    EventName::OnBeforePlayCard,
                    EventArg::play_card(&self.state(), play_info.clone()),
                ))
                .await?;
                if will_be_effectless {
                    self.mutate(Mutation::RemoveEntity {
                        from: crate::port::entity::EntityArea::Hands {
                            who,
                            card_id: card.id as u32,
                        },
                        old_state: crate::port::state::AnyState::Entity(card.clone()),
                        reason: contracts::RemoveEntityReason::EventCardPlayNoEffect,
                    });
                } else {
                    self.preview_skill(
                        skill.clone(),
                        contracts::InitiativeSkillEventArg { targets },
                    )
                    .await?;
                }
                self.preview_event(EventOrRequest::event(
                    EventName::OnPlayCard,
                    EventArg::play_card(&self.state(), play_info),
                ))
                .await?;
            }
            ActionInfoBase::SwitchActive { to, .. } => {
                let to = to.clone();
                let im_ops = self.im_ops.clone();
                im_ops
                    .switch_active(who, &to, self)
                    .await
                    .map_err(GiTcgError::from)?;
            }
            ActionInfoBase::ElementalTuning { card, .. } => {
                let card = card.clone();
                let dispose_arg = EventArg::dispose(
                    &self.state(),
                    crate::port::state::AnyState::Entity(card.clone()),
                    contracts::RemoveEntityReason::ElementalTuning,
                    crate::port::entity::EntityArea::Hands {
                        who,
                        card_id: card.id as u32,
                    },
                    None,
                );
                self.mutate(Mutation::RemoveEntity {
                    from: crate::port::entity::EntityArea::Hands {
                        who,
                        card_id: card.id as u32,
                    },
                    old_state: crate::port::state::AnyState::Entity(card.clone()),
                    reason: contracts::RemoveEntityReason::ElementalTuning,
                });
                self.preview_event(EventOrRequest::event(
                    EventName::OnDispose,
                    dispose_arg,
                ))
                .await?;
            }
            ActionInfoBase::DeclareEnd { .. } => {
                self.mutate(Mutation::SetPlayerFlag {
                    who,
                    flag_name: contracts::PlayerFlag::DeclaredEnd,
                    value: true,
                });
                self.preview_event(EventOrRequest::event(
                    EventName::OnDeclareEnd,
                    EventArg::player(&self.state(), who),
                ))
                .await?;
            }
        }
        self.preview_event(EventOrRequest::event(
            EventName::OnAction,
            EventArg::new(
                &self.state(),
                EventArgKind::Action {
                    who,
                    action: modified_action.to_engine_action(),
                },
            ),
        ))
        .await?;
        modified_action.preview = self.get_preview_data();
        Ok(modified_action)
    }

    async fn preview_skill(
        &mut self,
        skill_info: SkillInfoRef,
        arg: contracts::InitiativeSkillEventArg,
    ) -> Result<(), GiTcgError> {
        if self.aborted {
            return Ok(());
        }
        self.logger.set_environment(ResolutionMode::Preview);
        let mut resolver = SkillResolver::new(self.mutator.clone(), ResolutionMode::Preview);
        let mut skill_arg = SkillArg::Initiative(arg);
        match resolver.resolve_skill(skill_info, &mut skill_arg).await {
            Ok(()) => Ok(()),
            Err(e) if is_preview_aborted(&e) => {
                self.aborted = true;
                Ok(())
            }
            Err(e) if self.skip_error => {
                let _ = e;
                Ok(())
            }
            Err(e) => Err(e.into()),
        }
    }

    async fn preview_event(&mut self, event: EventOrRequest) -> Result<(), GiTcgError> {
        if self.aborted {
            return Ok(());
        }
        self.logger.set_environment(ResolutionMode::Preview);
        let mut resolver = SkillResolver::new(self.mutator.clone(), ResolutionMode::Preview);
        match resolver.resolve_events(vec![event]).await {
            Ok(()) => Ok(()),
            Err(e) if is_preview_aborted(&e) => {
                self.aborted = true;
                Ok(())
            }
            Err(e) if self.skip_error => {
                let _ = e;
                Ok(())
            }
            Err(e) => Err(e.into()),
        }
    }

    async fn precalculate_event(&mut self, event: EventOrRequest) -> Result<(), GiTcgError> {
        self.logger.set_environment(ResolutionMode::Precalculate);
        let mut resolver = SkillResolver::new(self.mutator.clone(), ResolutionMode::Precalculate);
        match resolver.resolve_events(vec![event]).await {
            Ok(()) => Ok(()),
            Err(EngineError::IoNotProvide) => Ok(()),
            Err(e) if self.skip_error => {
                let _ = e;
                Ok(())
            }
            Err(e) => Err(e.into()),
        }
    }

    fn get_main_damage_target_id(&self) -> Option<i64> {
        for em in self.exposed_mutations.borrow().iter() {
            if let ExposedMutation::Damage {
                target_id,
                is_skill_main_damage: true,
                ..
            } = em
            {
                return Some(*target_id);
            }
        }
        None
    }

    fn get_preview_data(&self) -> Vec<serde_json::Value> {
        let mut result: Vec<serde_json::Value> = Vec::new();
        let mut new_actives: std::collections::HashMap<u8, serde_json::Value> =
            std::collections::HashMap::new();
        for em in self.exposed_mutations.borrow().iter() {
            match em {
                ExposedMutation::Damage { .. }
                | ExposedMutation::ApplyAura { .. }
                | ExposedMutation::PreviewHint { .. } => {
                    result.push(super::super::io::expose_engine_mutation(em));
                }
                ExposedMutation::SwitchActive { who, .. } => {
                    new_actives.insert(*who, super::super::io::expose_engine_mutation(em));
                }
                _ => {}
            }
        }
        // State mutations: expose create/move/remove entities and summarize
        // visible variable changes (health/energy/aura/alive/visibleVar).
        let state = self.state();
        for m in self.state_mutations.borrow().iter() {
            match m {
                Mutation::CreateEntity { .. }
                | Mutation::MoveEntity { .. }
                | Mutation::RemoveEntity { .. } => {
                    if let Some(em) = super::super::io::expose_mutation(&state.config, m, 255) {
                        result.push(em);
                    }
                }
                Mutation::ModifyEntityVar {
                    state: entity,
                    var_name,
                    old_value,
                    value,
                    direction,
                } => {
                    let type_str = contracts::definition_type_of_any(entity);
                    let visible = match entity {
                        crate::port::state::AnyState::Character(_) => None,
                        crate::port::state::AnyState::Entity(e) => {
                            e.definition.visible_var_name.clone()
                        }
                        crate::port::state::AnyState::Attachment(_) => None,
                    };
                    if type_str == "character" || visible.as_deref() == Some(var_name.as_str()) {
                        result.push(serde_json::json!({
                            "$case": "modifyEntityVar",
                            "entityId": entity.id(),
                            "entityDefinitionId": contracts::definition_id_of_any(entity),
                            "variableName": var_name,
                            "variableValue": value,
                            "oldValue": old_value,
                            "direction": match direction {
                                None => "UNSPECIFIED",
                                Some(contracts::ChangeDirection::Increase) => "INCREASE",
                                Some(contracts::ChangeDirection::Decrease) => "DECREASE",
                            },
                        }));
                    }
                }
                _ => {}
            }
        }
        result.extend(new_actives.into_values());
        result
            .into_iter()
            .map(|r| serde_json::json!({ "mutation": r }))
            .collect()
    }
}

impl contracts::EventResolver for PreviewSimulation {
    fn resolve_events<'a>(
        &'a mut self,
        events: Vec<EventOrRequest>,
    ) -> LocalBoxFuture<'a, Result<(), EngineError>> {
        Box::pin(async move {
            for event in events {
                self.preview_event(event)
                    .await
                    .map_err(EngineError::from)?;
            }
            Ok(())
        })
    }
}

fn is_preview_aborted(err: &EngineError) -> bool {
    matches!(err, EngineError::PreviewAborted(_) | EngineError::IoNotProvide)
}

/// `modifyAndPreview` from `preview.ts` using the empty runtime.
pub async fn modify_and_preview(
    state: &GameState,
    action_info: &ActionInfo,
    options: PreviewOptions,
) -> Result<ModifiedActionInfo, GiTcgError> {
    modify_and_preview_with_runtime(
        state,
        action_info,
        options,
        Rc::new(contracts::EmptySkillRuntime),
    )
    .await
}

/// Runtime-aware variant used by the game orchestration.
pub async fn modify_and_preview_with_runtime(
    state: &GameState,
    action_info: &ActionInfo,
    options: PreviewOptions,
    runtime: Rc<dyn SkillRuntime>,
) -> Result<ModifiedActionInfo, GiTcgError> {
    let who = action_info.who();
    let initial_player_state = state.players[who as usize].clone();
    let event_arg = generic_modify_action_event_arg(state, action_info);
    if action_info.validity != ActionValidity::Valid {
        return Ok(ModifiedActionInfo {
            action: action_info.clone(),
            event_arg,
        });
    }
    let mut sim = PreviewSimulation::new(state.clone(), options.skip_error, runtime);
    let mut modified = sim.preview_action(action_info).await?;
    utils::apply_auto_selected_dice_to_action(
        &mut modified,
        &initial_player_state,
        &options.player_config,
    );
    Ok(ModifiedActionInfo {
        action: modified,
        event_arg,
    })
}
