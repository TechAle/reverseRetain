//! Draft port of `packages/core/src/runtime/skill_context.ts`
//! (piovium/genius-invokation).
//!
//! TS `SkillContext` is a per-call façade over `PrimitiveOperations` exposing
//! reactive Immer proxies and a large domain primitive surface used by GTS
//! closures. The Rust port keeps the same structure:
//! * `ops` is the existing draft `engine::primitive_operations::PrimitiveOperations`,
//! * event arguments are the concrete `engine::contracts::EventArg` values,
//! * reactive accesses return owned wrapper handles (`reactive::RxEntityState`)
//!   that read the latest state from the shared mutator on each call.
//!
//! Known gaps are marked `TODO(runtime-glue)`:
//! * `GameState` in `src/port/state.rs` does not yet carry extension state,
//!   `phaseDamageLog` / `phaseReactionLog`, `initialPile`, or a definition
//!   registry; methods touching those degrade gracefully or return data errors.
//! * `SkillRuntime` exposes single-definition lookup only, so operations that
//!   need to enumerate all definitions (`allCardDefinitions`) return empty.
#![allow(dead_code)]
#![allow(clippy::too_many_arguments)]

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::port::attachment::AttachmentDefinition;
use crate::port::draft::engine::contracts::{
    self, area_who, aura_from_i32, aura_to_i32, definition_type_of_any, dice_cost_size,
    dice_index, flip, get_character_by_id, get_entity_area, get_entity_by_id, get_int_var,
    sort_dice, ChangeDirection, DamageInfo, DetailLogType, EngineError, EventArg, EventArgKind,
    EventName, InitiativeSkillEventArg, MoveReason, PlayCardRequestOption, PlayCardTarget,
    RemoveEntityReason, RequestArg, RequestName, ResetDiceReason,
    ResetVariablesScope, SelectCardInfo, SelectOption as ContractSelectOption, SkillArg,
    SkillInfo, SkillInfoRef, VariableValueChangeInfo,
};
use crate::port::draft::engine::primitive_operations::{
    ApplyAuraOptions, CreateEntityOptions, DisposeOption, EntityStateOrDefinition,
    InsertEntityOptions, InsertHandCardOption, InsertHandPayload, InsertPilePayload,
    InsertPileStrategy, PrimitiveDisposeOptions, PrimitiveHealOptions, PrimitiveOperations,
    SwitchActiveOption as OpsSwitchActiveOption,
};
use crate::port::draft::query::runtime::run_sexpr_query;
use crate::port::draft::query::utils::{Expression, IQuery};
use crate::port::draft::query::dollar::Dollar;
use crate::port::draft::runtime::reactive::{
    Attachment, Character, Entity, ReactiveVariables, RxEntityState,
};
use crate::port::entity::{EntityArea, EntityDefinition, EntityType, VariableConfig};
use crate::port::enums::{Aura, DamageType, DiceType, LunarReaction, Reaction};
use crate::port::state::{
    AnyState, AttachmentState, CharacterState, EntityState, EntryStatus, GameState, PhaseType,
    PlayerState, PlungingStatus, VariableValue, Variables,
};

// ---------------------------------------------------------------------------
// Types / options
// ---------------------------------------------------------------------------

/// `CallingAreaType` from skill_context.ts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CallingAreaType {
    OnStage,
    OffStage,
    Disposed,
}

impl CallingAreaType {
    pub fn as_str(&self) -> &'static str {
        match self {
            CallingAreaType::OnStage => "onStage",
            CallingAreaType::OffStage => "offStage",
            CallingAreaType::Disposed => "disposed",
        }
    }
}

/// TS `ENABLE_SHORTCUT = Symbol("withShortcut")`. Kept as a marker type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnableShortcut;

/// Snippet callback stored in `SkillContextOptions.gtsSnippets`.
pub type SnippetOperation = Arc<dyn Fn(&mut SkillContext)>;

/// `SkillContextOptions` from `base/skill.ts` / `skill_context.ts`.
#[derive(Clone, Default)]
pub struct SkillContextOptions {
    pub associated_extension_id: Option<u32>,
    pub gts_snippets: HashMap<String, SnippetOperation>,
}

impl SkillContextOptions {
    pub fn plain() -> Self {
        Self::default()
    }

    pub fn from_ext_id(ext_id: Option<u32>) -> Self {
        Self {
            associated_extension_id: ext_id,
            gts_snippets: HashMap::new(),
        }
    }
}

/// `SelectOptionInput`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectOptionInput {
    pub key: String,
    pub text: String,
    pub image: Option<String>,
    pub title: Option<String>,
    pub card_face_ui: bool,
}

/// `SelectOptionOpt`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectOptionOpt {
    pub who: Option<Who>,
}

/// `"my" | "opp"` player selector used throughout skill_context.ts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    My,
    Opp,
}

impl Who {
    pub fn is_my(&self) -> bool {
        matches!(self, Who::My)
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "my" => Some(Who::My),
            "opp" => Some(Who::Opp),
            _ => None,
        }
    }
}

impl Default for Who {
    fn default() -> Self {
        Who::My
    }
}

/// `MaxCostHandsOpt`.
pub struct MaxCostHandsOpt {
    pub who: Option<Who>,
    pub filter: Option<Box<dyn Fn(&EntityState) -> bool>>,
}

impl Default for MaxCostHandsOpt {
    fn default() -> Self {
        Self {
            who: None,
            filter: None,
        }
    }
}

/// `SelectOptionOpt` helper constructor.
pub fn select_option_opt(who: Option<Who>) -> SelectOptionOpt {
    SelectOptionOpt { who }
}

/// `DrawCardsOpt`.
#[derive(Clone, Debug, Default)]
pub struct DrawCardsOpt {
    pub who: Option<Who>,
    pub with_type: Option<EntityType>,
    pub with_one_of_tag: Option<Vec<String>>,
    pub with_tag: Option<String>,
    pub with_attachment: Option<u32>,
    pub with_definition: Option<u32>,
}

/// `HealOption`.
#[derive(Clone, Debug, Default)]
pub struct HealOption {
    pub kind: Option<contracts::HealKind>,
}

/// `GenerateDiceOption`.
#[derive(Clone, Debug, Default)]
pub struct GenerateDiceOption {
    pub random_include_omni: Option<bool>,
    pub random_allow_duplicate: Option<bool>,
}

/// `IncreaseMaxHealthOption`.
#[derive(Clone, Debug)]
pub struct IncreaseMaxHealthOption {
    /// Whether to also heal the same amount (default true).
    pub heal: bool,
}

impl Default for IncreaseMaxHealthOption {
    fn default() -> Self {
        Self { heal: true }
    }
}

/// A target argument accepted by TS target-taking methods:
/// `PlainCharacterState | PlainCharacterState[] | IQuery | QueryFn`.
///
/// In Rust this is an owned enum with constructors for each TS overload.
#[derive(Clone)]
pub enum Target {
    /// `PlainEntityState` / `PlainCharacterState` (by entity id).
    Id(i64),
    /// `PlainEntityState[]` / `PlainCharacterState[]`.
    Ids(Vec<i64>),
    /// Already-resolved raw states.
    States(Vec<AnyState>),
    /// A `$` query / `PrimaryQuery` / reactive entity query, already compiled
    /// to its S-expression form.
    Query(Expression),
}

impl Default for Target {
    fn default() -> Self {
        Target::Query(Dollar::new().opp().active().toExpression())
    }
}

impl Target {
    pub fn id(id: i64) -> Self {
        Target::Id(id)
    }

    pub fn ids(ids: impl IntoIterator<Item = i64>) -> Self {
        Target::Ids(ids.into_iter().collect())
    }

    pub fn state(state: &AnyState) -> Self {
        Target::States(vec![state.clone()])
    }

    pub fn states(states: impl IntoIterator<Item = AnyState>) -> Self {
        Target::States(states.into_iter().collect())
    }

    pub fn query(query: &dyn IQuery) -> Self {
        Target::Query(query.toExpression())
    }

    pub fn expression(expr: Expression) -> Self {
        Target::Query(expr)
    }

    /// Default target `$.opp.active` used by `damage`.
    pub fn opp_active() -> Self {
        Target::query(&Dollar::new().opp().active())
    }

    pub fn my_active() -> Self {
        Target::query(&Dollar::new().my().active())
    }

    pub fn opp_next() -> Self {
        Target::query(&Dollar::new().opp().next())
    }

    pub fn my_next() -> Self {
        Target::query(&Dollar::new().my().next())
    }
}

/// Extension state payload alias (the TS extension schema is generated).
pub type ExtensionState = serde_json::Value;

// ---------------------------------------------------------------------------
// SkillContext
// ---------------------------------------------------------------------------

/// `SkillContext<Meta>` from skill_context.ts.
#[derive(Clone)]
pub struct SkillContext {
    pub(crate) ops: PrimitiveOperations,
    pub skill_info: SkillInfoRef,
    /// TS `rawEventArg`: the non-reactive concrete event argument.
    pub raw_event_arg: EventArg,
    /// For initiative skills the raw event arg is `InitiativeSkillEventArg`.
    pub initiative_event_arg: Option<InitiativeSkillEventArg>,
    pub options: SkillContextOptions,
    /// Set by `defineReactionSkill` wrappers (`CALLED_FROM_REACTION`).
    pub called_from_reaction: Option<Reaction>,
    /// Root state id of the current caller (`self.id`).
    pub self_id_value: i64,
}

impl SkillContext {
    pub fn new(
        ops: PrimitiveOperations,
        skill_info: SkillInfoRef,
        raw_event_arg: EventArg,
        options: SkillContextOptions,
    ) -> Self {
        let self_id_value = skill_info.caller.id();
        Self {
            ops,
            skill_info,
            raw_event_arg,
            initiative_event_arg: None,
            options,
            called_from_reaction: None,
            self_id_value,
        }
    }

    /// Build a context from engine callback arguments (`ops`, `skillInfo`,
    /// `eventArg`). This is the Rust counterpart of `new SkillContext(...)`
    /// inside `wrapCallback`.
    pub fn from_callback_args(
        ops: &PrimitiveOperations,
        skill_info: &SkillInfo,
        skill_arg: &SkillArg,
        options: SkillContextOptions,
    ) -> Self {
        let info_ref = Arc::new(skill_info.clone());
        let (raw_event_arg, initiative) = match skill_arg {
            SkillArg::Event(arg) => (arg.clone(), None),
            SkillArg::Initiative(arg) => (
                EventArg::plain(&ops.state()),
                Some(arg.clone()),
            ),
        };
        let mut cx = SkillContext::new(ops.clone(), info_ref, raw_event_arg, options);
        cx.initiative_event_arg = initiative;
        cx
    }

    /// `SkillContext.wrapCallback(options, cb)` for actions.
    ///
    /// Returns the engine `SkillActionFn` signature. Any mutation of the
    /// event argument (e.g. `increaseDamage`) is copied back into `SkillArg`.
    pub fn wrap_action_callback<F>(
        options: SkillContextOptions,
        ctx_cb: F,
    ) -> Arc<contracts::SkillActionFn>
    where
        F: Fn(&mut SkillContext) -> Result<(), EngineError> + 'static,
    {
        Arc::new(move |ops, skill_info, skill_arg| {
            let mut cx =
                SkillContext::from_callback_args(ops, skill_info, skill_arg, options.clone());
            let result = ctx_cb(&mut cx);
            if let SkillArg::Event(arg) = skill_arg {
                *arg = cx.raw_event_arg.clone();
            }
            result
        })
    }

    /// `SkillContext.wrapCallback` for filters.
    pub fn wrap_filter_callback<F>(
        options: SkillContextOptions,
        ctx_cb: F,
    ) -> Arc<contracts::SkillFilterFn>
    where
        F: Fn(&mut SkillContext) -> Result<bool, EngineError> + 'static,
    {
        Arc::new(move |ops, skill_info, skill_arg| {
            let mut cx =
                SkillContext::from_callback_args(ops, skill_info, skill_arg, options.clone());
            let result = ctx_cb(&mut cx);
            if let SkillArg::Event(arg) = skill_arg {
                *arg = cx.raw_event_arg.clone();
            }
            result
        })
    }

    /// Compatibility alias for the TS static name `wrapCallback`, producing a
    /// void-returning action callback.
    pub fn wrap_callback<F>(
        options: SkillContextOptions,
        ctx_cb: F,
    ) -> Arc<contracts::SkillActionFn>
    where
        F: Fn(&mut SkillContext) -> Result<(), EngineError> + 'static,
    {
        Self::wrap_action_callback(options, ctx_cb)
    }

    pub fn ops(&self) -> &PrimitiveOperations {
        &self.ops
    }

    pub fn mutator(&self) -> &crate::port::draft::engine::state_mutator::StateMutator {
        &self.ops.mutator
    }

    pub fn get_entity_area(&self, id: i64) -> Result<EntityArea, EngineError> {
        self.ops.mutator.get_entity_area(id)
    }

    pub fn _get_entity_area(&self, id: i64) -> Result<EntityArea, EngineError> {
        self.get_entity_area(id)
    }

    pub fn event_arg(&self) -> &EventArg {
        &self.raw_event_arg
    }

    pub fn raw_event_arg(&self) -> &EventArg {
        &self.raw_event_arg
    }

    pub fn raw_event_arg_mut(&mut self) -> &mut EventArg {
        &mut self.raw_event_arg
    }

    pub fn e(&self) -> &EventArg {
        self.event_arg()
    }

    pub fn initiative_event_arg(&self) -> Option<&InitiativeSkillEventArg> {
        self.initiative_event_arg.as_ref()
    }

    /// Write the event arg back after a mutable operation; helper for callers
    /// that hold an `EventArg` clone.
    pub fn set_event_arg(&mut self, event_arg: EventArg) {
        self.raw_event_arg = event_arg;
    }

    pub fn mutate(
        &self,
        mutation: contracts::Mutation,
    ) -> Result<contracts::Mutation, EngineError> {
        self.ops.mutator.mutate(mutation)
    }

    pub fn is_preview(&self) -> bool {
        self.ops.mode == contracts::ResolutionMode::Preview
    }

    /// Reactive `state` getter. The Rust port returns an owned `GameState`
    /// clone; callers needing reactive entity handles use [`Self::query`] or
    /// [`Self::get`].
    pub fn state(&self) -> GameState {
        self.ops.state()
    }

    pub fn raw_state(&self) -> GameState {
        self.ops.state()
    }

    pub fn player(&self) -> PlayerState {
        self.raw_state().players[self.self_who() as usize].clone()
    }

    pub fn opp_player(&self) -> PlayerState {
        self.raw_state().players[flip(self.self_who()) as usize].clone()
    }

    pub fn player_of(&self, who: Who) -> PlayerState {
        let who = match who {
            Who::My => self.self_who(),
            Who::Opp => flip(self.self_who()),
        };
        self.raw_state().players[who as usize].clone()
    }

    fn raw_player_of(&self, who: Who) -> PlayerState {
        self.player_of(who)
    }

    pub fn round_number(&self) -> u32 {
        self.raw_state().round_number
    }

    pub fn phase(&self) -> PhaseType {
        self.raw_state().phase
    }

    /// TS `data`: `GameData`. The ported engine exposes definitions through
    /// `SkillRuntime`, so this returns the runtime handle instead.
    pub fn runtime(&self) -> std::rc::Rc<dyn contracts::SkillRuntime> {
        self.ops.mutator.runtime()
    }

    pub fn is_my_turn(&self) -> bool {
        self.raw_state().current_turn == self.self_who()
    }

    // --- self / reactive access -------------------------------------------

    pub fn self_id(&self) -> i64 {
        self.skill_info.caller.id()
    }

    pub fn self_who(&self) -> u8 {
        get_entity_area(&self.raw_state(), self.self_id())
            .map(|a| area_who(&a))
            .unwrap_or(0)
    }

    pub fn self_state(&self) -> AnyState {
        self.skill_info.caller.clone()
    }

    pub fn self_definition_type(&self) -> &'static str {
        definition_type_of_any(&self.skill_info.caller)
    }

    pub fn self_is_character(&self) -> bool {
        matches!(self.skill_info.caller, AnyState::Character(_))
    }

    /// Reactive `self` handle. TS accesses `this.self.variables`, `.area`,
    /// `.master`, etc. without creating a borrow-holding field.
    pub fn self_entity(&self) -> RxEntityState {
        RxEntityState::from_state(self, &self.skill_info.caller)
    }

    pub fn self_character(&self) -> Option<Character> {
        if matches!(self.skill_info.caller, AnyState::Character(_)) {
            Some(Character::new(self, self.self_id()))
        } else {
            None
        }
    }

    pub fn self_entity_handle(&self) -> Option<Entity> {
        if matches!(self.skill_info.caller, AnyState::Entity(_)) {
            Some(Entity::new(self, self.self_id()))
        } else {
            None
        }
    }

    pub fn self_variables(&self) -> ReactiveVariables {
        ReactiveVariables::new(self.clone(), self.self_id())
    }

    pub fn variables(&self) -> ReactiveVariables {
        self.self_variables()
    }

    pub fn latest_self(&self) -> AnyState {
        get_entity_by_id(&self.raw_state(), self.self_id()).unwrap_or_else(|_| self.self_state())
    }

    // --- variable helpers -------------------------------------------------

    pub fn get_variable_of(&self, id: i64, name: &str) -> Option<i32> {
        let state = get_entity_by_id(&self.raw_state(), id).ok()?;
        match state {
            AnyState::Character(c) => int_var(&c.variables, name),
            AnyState::Entity(e) => int_var(&e.variables, name),
            AnyState::Attachment(a) => int_var(&a.variables, name),
        }
    }

    pub fn set_variable_of(&self, id: i64, name: &str, value: i32) -> Result<(), EngineError> {
        let target = get_entity_by_id(&self.raw_state(), id)?;
        let clamped = clamp_for_state(&target, name, value);
        let old_value = self.get_variable_of(id, name).unwrap_or(0);
        let direction = if clamped >= old_value {
            ChangeDirection::Increase
        } else {
            ChangeDirection::Decrease
        };
        self.ops.set_variable(
            target,
            VariableValueChangeInfo {
                var_name: name.to_string(),
                old_value,
                new_value: clamped,
                diff_value: clamped - old_value,
                direction,
                cancelled: false,
            },
            self.skill_info.clone(),
        )
    }

    pub fn add_variable_of(&self, id: i64, name: &str, delta: i32) -> Result<(), EngineError> {
        let current = self.get_variable_of(id, name).unwrap_or(0);
        self.set_variable_of(id, name, current + delta)
    }

    pub fn consume_usage_of(&self, id: i64, count: i32) -> Result<(), EngineError> {
        let target = get_entity_by_id(&self.raw_state(), id)?;
        self.consume_usage_state(&target, count)
    }

    pub fn reset_usage_per_round_of(&self, id: i64) -> Result<(), EngineError> {
        let target = get_entity_by_id(&self.raw_state(), id)?;
        self.mutate(contracts::Mutation::ResetVariables {
            state: target,
            scope: ResetVariablesScope::UsagePerRound,
        })?;
        Ok(())
    }

    pub fn dispose_of(&self, id: i64, opt: DisposeOption) -> Result<(), EngineError> {
        let target = get_entity_by_id(&self.raw_state(), id)?;
        self.ops.dispose(
            target,
            PrimitiveDisposeOptions {
                reason: opt.reason,
                direct: opt.direct,
                via: self.skill_info.clone(),
            },
        )
    }

    // --- queries ----------------------------------------------------------

    /// First result of a query (`query(arg)` from skill_context.ts).
    pub fn query(&self, query: &dyn IQuery) -> Option<RxEntityState> {
        self.query_result(query).ok().flatten()
    }

    /// Expression form used internally when targets are already compiled.
    pub fn query_expr(&self, expr: &Expression) -> Option<RxEntityState> {
        let results = run_sexpr_query(&self.raw_state(), self.self_who(), expr).ok()?;
        results
            .first()
            .map(|state| RxEntityState::from_state(self, state))
    }

    /// All results of a query, wrapped reactively (`queryAll(arg)`).
    pub fn query_all(&self, query: &dyn IQuery) -> Vec<RxEntityState> {
        self.query_all_result(query).unwrap_or_default()
    }

    pub fn query_result(&self, query: &dyn IQuery) -> Result<Option<RxEntityState>, EngineError> {
        self.query_all_result(query)
            .map(|mut v| if v.is_empty() { None } else { Some(v.remove(0)) })
    }

    pub fn query_all_result(&self, query: &dyn IQuery) -> Result<Vec<RxEntityState>, EngineError> {
        let expr = query.toExpression();
        let results = run_sexpr_query(&self.raw_state(), self.self_who(), &expr)
            .map_err(|e| EngineError::data(e.to_string()))?;
        Ok(results
            .iter()
            .map(|s| RxEntityState::from_state(self, s))
            .collect())
    }

    /// `get(id)` / `get(state)` returning a reactive wrapper.
    pub fn get(&self, id: i64) -> Option<RxEntityState> {
        get_entity_by_id(&self.raw_state(), id)
            .ok()
            .map(|state| RxEntityState::from_state(self, &state))
    }

    pub fn get_raw_opt(&self, id: i64) -> Option<AnyState> {
        get_entity_by_id(&self.raw_state(), id).ok()
    }

    pub fn get_state(&self, state: &AnyState) -> RxEntityState {
        RxEntityState::from_state(self, state)
    }

    pub fn get_entity_state(&self, id: i64) -> Result<AnyState, EngineError> {
        get_entity_by_id(&self.raw_state(), id)
    }

    fn resolve_states(&self, target: Target) -> Result<Vec<AnyState>, EngineError> {
        match target {
            Target::Id(id) => Ok(vec![get_entity_by_id(&self.raw_state(), id)?]),
            Target::Ids(ids) => ids
                .into_iter()
                .map(|id| get_entity_by_id(&self.raw_state(), id))
                .collect(),
            Target::States(states) => Ok(states),
            Target::Query(expr) => run_sexpr_query(&self.raw_state(), self.self_who(), &expr)
                .map_err(|e| EngineError::data(e.to_string())),
        }
    }

    fn resolve_characters(&self, target: Target) -> Result<Vec<CharacterState>, EngineError> {
        let states = self.resolve_states(target)?;
        states
            .into_iter()
            .map(|state| match state {
                AnyState::Character(c) => Ok(c),
                _ => Err(EngineError::data(
                    "Expected character target, but query found noncharacter entities",
                )),
            })
            .collect()
    }

    fn resolve_entities(&self, target: Target) -> Result<Vec<AnyState>, EngineError> {
        self.resolve_states(target)
    }

    // --- reactions / damage helpers --------------------------------------

    pub fn from_reaction(&self) -> Option<Reaction> {
        self.called_from_reaction
    }

    fn get_enabled_lunar_reactions(&self, target_who: u8) -> Vec<LunarReaction> {
        let lunar_lookup_who = flip(target_who);
        self.raw_state().players[lunar_lookup_who as usize]
            .characters
            .iter()
            .flat_map(|ch| ch.definition.enabled_lunar_reactions.clone())
            .collect()
    }

    // --- extension state --------------------------------------------------

    pub fn get_extension_state(&self) -> Result<ExtensionState, EngineError> {
        if self.options.associated_extension_id.is_none() {
            return Err(EngineError::data("No associated extension registered"));
        }
        // TODO(runtime-glue): `GameState` has no `extensions` slot yet. Track
        // per-extension state in `SkillContextOptions` or the state draft.
        Err(EngineError::data(
            "Associated extension state storage is not ported yet",
        ))
    }

    pub fn set_extension_state(
        &self,
        _setter: impl FnOnce(&mut ExtensionState),
    ) -> Result<(), EngineError> {
        let ext_id = self
            .options
            .associated_extension_id
            .ok_or_else(|| EngineError::data("No associated extension registered"))?;
        let old = self.get_extension_state().unwrap_or(serde_json::Value::Null);
        let mut new_state = old;
        _setter(&mut new_state);
        self.mutate(contracts::Mutation::MutateExtensionState {
            extension_id: ext_id,
            new_state,
        })?;
        Ok(())
    }

    /// `countOfSkill()` / `countOfSkill(characterId, skillId)`.
    pub fn count_of_skill(&self, character_id: Option<u32>, skill_id: Option<u32>) -> usize {
        let character_id = character_id.unwrap_or_else(|| {
            match &self.skill_info.caller {
                AnyState::Character(c) => c.definition.id,
                _ => 0,
            }
        });
        let skill_id = skill_id.unwrap_or_else(|| self.skill_info.definition.id);
        self.player()
            .round_skill_log
            .get(&character_id)
            .map(|entries| entries.iter().filter(|e| **e == skill_id).count())
            .unwrap_or(0)
    }

    /// `hasPhaseDamage(scope, filter)`. `GameState` currently has no
    /// `phaseDamageLog`; this returns false until the state draft adds it.
    pub fn has_phase_damage(
        &self,
        _scope: &str,
        _filter: &dyn Fn(&contracts::EventArg) -> bool,
    ) -> bool {
        // TODO(runtime-glue): port `PlayerState.phaseDamageLog` storage.
        false
    }

    /// `hasPhaseReaction(scope, filter)`. Same state-draft gap as
    /// [`Self::has_phase_damage`].
    pub fn has_phase_reaction(
        &self,
        _scope: &str,
        _filter: &dyn Fn(&contracts::EventArg) -> bool,
    ) -> bool {
        false
    }

    pub fn is_using_charged_skill(&self, _skill_info: &SkillInfo) -> bool {
        // TODO(runtime-glue): `isChargedPlunging` port.
        false
    }

    pub fn is_used_charged_skill(&self, skill_info: &SkillInfo) -> bool {
        self.is_using_charged_skill(skill_info)
    }

    pub fn is_using_plunging_skill(&self, _skill_info: &SkillInfo) -> bool {
        false
    }

    pub fn is_used_plunging_skill(&self, _skill_info: &SkillInfo) -> bool {
        false
    }

    // --- card / hand helpers ---------------------------------------------

    pub fn dice_cost_size_of_card(&self, card: &EntityState) -> i32 {
        let runtime = self.runtime();
        let state = self.raw_state();
        contracts::cost_size(&runtime.apply_attachment_modifications(&state, card).required_cost)
    }

    fn cost_sorted_hands(&self, who: Who, filter: Option<&dyn Fn(&EntityState) -> bool>) -> Vec<EntityState> {
        let player = self.raw_player_of(who);
        let mut cards: Vec<(EntityState, i32)> = player
            .hands
            .iter()
            .filter(|card| filter.map(|f| f(card)).unwrap_or(true))
            .map(|card| (card.clone(), -self.dice_cost_size_of_card(card)))
            .collect();
        cards.sort_by_key(|(_, cost)| *cost);
        cards.into_iter().map(|(c, _)| c).collect()
    }

    pub fn max_cost_hands(&self, count: usize, opt: MaxCostHandsOpt) -> Vec<EntityState> {
        let who = opt.who.unwrap_or(Who::My);
        let filter = opt.filter;
        let mut cards = self.cost_sorted_hands(who, filter.as_deref());
        cards.truncate(count);
        cards
    }

    pub fn is_in_initial_pile(&self, card: &EntityState, who: Who) -> bool {
        // TODO(runtime-glue): `PlayerState` draft lacks `initialPile`; the
        // original pile remains the best available approximation.
        self.raw_player_of(who)
            .pile
            .iter()
            .any(|c| c.definition.id == card.definition.id)
    }

    pub fn remaining_support_count(&self, who: Who) -> usize {
        let state = self.raw_state();
        let max = state.config.max_supports_count;
        let count = self.raw_player_of(who).supports.len();
        max.saturating_sub(count)
    }

    pub fn eligible_event_card_filter(&self, card: &EntityDefinition) -> bool {
        card.entity_type == "eventCard"
            && !card.tags.iter().any(|t| t == "food" || t == "legend")
    }

    /// `allCardDefinitions(filterArg)`.
    ///
    /// TODO(runtime-glue): needs an enumerable definition registry on
    /// `SkillRuntime`; currently no definitions are returned.
    pub fn all_card_definitions(
        &self,
        _filter: Option<Box<dyn Fn(&EntityDefinition) -> bool>>,
    ) -> Vec<EntityDefinition> {
        Vec::new()
    }

    /// TS helper heuristic used by self-dispose-via-defeated triggers.
    pub fn is_self_dispose_caused_by_defeated_heuristically(
        &self,
        extra_dmg_cond: &dyn Fn(&contracts::EventArg) -> bool,
    ) -> bool {
        let from = match &self.raw_event_arg.kind {
            EventArgKind::Dispose(d) => d.from.clone(),
            _ => return false,
        };
        let EntityArea::Characters { character_id, .. } = from else {
            return false;
        };
        if self
            .get_variable_of(character_id as i64, "alive")
            .unwrap_or(0)
            != 0
        {
            return false;
        }
        self.has_phase_damage("all", &|e| {
            extra_dmg_cond(e)
                && e.as_damage()
                    .map(|d| d.target.id == character_id as i64 && d.damage_set.cause_defeated)
                    .unwrap_or(false)
        })
    }

    // --- events / snippets ------------------------------------------------

    pub fn event_boundary(&self) -> Result<(), EngineError> {
        self.ops.event_boundary()
    }

    pub fn enqueue_event(&self, name: EventName, arg: EventArg) {
        self.ops.enqueue_event(name, arg);
    }

    pub fn enqueue_request(&self, name: RequestName, arg: RequestArg) {
        self.ops.enqueue_request(name, arg);
    }

    pub fn emit_custom_event(&self, event: &crate::port::custom_event::CustomEvent, arg: serde_json::Value) -> Result<(), EngineError> {
        if event.inline {
            return Err(EngineError::data(format!(
                "Inline custom event {} requires handleCustomEventInline",
                event.name
            )));
        }
        let state = self.raw_state();
        let event_arg = EventArg::custom_event(
            &state,
            self.latest_self(),
            event.clone(),
            arg,
        );
        self.ops
            .enqueue_event(EventName::OnCustomEvent, event_arg);
        Ok(())
    }

    pub fn handle_custom_event_inline(
        &self,
        event: &crate::port::custom_event::CustomEvent,
        arg: serde_json::Value,
    ) -> Result<(), EngineError> {
        self.ops
            .dispatch_custom_event_inline(self.latest_self(), event.clone(), arg)
    }

    pub fn abort_preview(&self) -> Result<(), EngineError> {
        if self.is_preview() {
            Err(EngineError::PreviewAborted(
                "Preview aborted by abortPreview()".to_string(),
            ))
        } else {
            Ok(())
        }
    }

    /// Execute `callSnippet` / `callSnippet.name(arg)`.
    pub fn call_snippet(&mut self, name: &str, arg: Option<EventArg>) -> Result<(), EngineError> {
        let snippet = self
            .options
            .gts_snippets
            .get(name)
            .cloned()
            .ok_or_else(|| EngineError::data(format!("Snippet {name} not found")))?;
        let previous = self.raw_event_arg.clone();
        let previous_initiative = self.initiative_event_arg.clone();
        if let Some(arg) = arg {
            self.raw_event_arg = arg;
            self.initiative_event_arg = None;
        }
        snippet(self);
        self.raw_event_arg = previous;
        self.initiative_event_arg = previous_initiative;
        Ok(())
    }

    pub fn call_snippet_default(&mut self, arg: Option<EventArg>) -> Result<(), EngineError> {
        self.call_snippet("default", arg)
    }

    // --- mutations --------------------------------------------------------

    pub fn switch_active(&self, target: Target) -> Result<(), EngineError> {
        let targets = self.resolve_characters(target)?;
        if targets.is_empty() {
            return Ok(());
        }
        if targets.len() > 1 {
            return Err(EngineError::data(
                "Expected exactly one target when switching active",
            ));
        }
        let target = &targets[0];
        let who = self
            .entity_who(target.id)
            .ok_or_else(|| EngineError::core("Missing target player"))?;
        self.ops.switch_active(
            who,
            target,
            OpsSwitchActiveOption {
                via: Some(self.skill_info.clone()),
                fast: None,
                from_reaction: self.from_reaction(),
            },
        )
    }

    pub fn gain_energy(&self, value: i32, target: Target) -> Result<(), EngineError> {
        for t in self.resolve_characters(target)? {
            let energy = get_int_var(&t.variables, "energy");
            let max_energy = get_int_var(&t.variables, "maxEnergy");
            let final_value = value.min(max_energy - energy);
            self.mutate(contracts::Mutation::ModifyEntityVar {
                state: AnyState::Character(t),
                var_name: "energy".to_string(),
                old_value: 0,
                value: energy + final_value,
                direction: Some(ChangeDirection::Increase),
            })?;
        }
        Ok(())
    }

    pub fn heal(
        &self,
        value: i32,
        target: Target,
        opt: Option<HealOption>,
    ) -> Result<(), EngineError> {
        let kind = opt
            .and_then(|o| o.kind)
            .unwrap_or(contracts::HealKind::Common);
        for t in self.resolve_characters(target)? {
            self.ops.heal(
                value,
                &t,
                PrimitiveHealOptions {
                    via: self.skill_info.clone(),
                    kind,
                },
            )?;
        }
        Ok(())
    }

    /// `immune(newHealth)`: only valid inside `on beforeDefeated`.
    pub fn immune(&mut self, new_health: i32) -> Result<(), EngineError> {
        let character = match &self.raw_event_arg.kind {
            EventArgKind::ZeroHealth(d) => d.character.clone(),
            _ => {
                return Err(EngineError::data(
                    "The .immune() must be called in .on(\"beforeDefeated\")",
                ))
            }
        };
        let target = get_character_by_id(&self.raw_state(), character.id).unwrap_or(character);
        self.ops.heal(
            new_health,
            &target,
            PrimitiveHealOptions {
                via: self.skill_info.clone(),
                kind: contracts::HealKind::ImmuneDefeated,
            },
        )?;
        self.raw_event_arg.mark_immune();
        Ok(())
    }

    pub fn increase_max_health(
        &self,
        value: i32,
        target: Target,
        opt: IncreaseMaxHealthOption,
    ) -> Result<(), EngineError> {
        for t in self.resolve_characters(target)? {
            let max_health = get_int_var(&t.variables, "maxHealth");
            self.mutate(contracts::Mutation::ModifyEntityVar {
                state: AnyState::Character(t.clone()),
                var_name: "maxHealth".to_string(),
                old_value: 0,
                value: max_health + value,
                direction: Some(ChangeDirection::Increase),
            })?;
            if opt.heal {
                let fresh = get_character_by_id(&self.raw_state(), t.id)?;
                self.ops.heal(
                    value,
                    &fresh,
                    PrimitiveHealOptions {
                        via: self.skill_info.clone(),
                        kind: contracts::HealKind::IncreaseMaxHealth,
                    },
                )?;
            }
        }
        Ok(())
    }

    pub fn damage(
        &self,
        ty: DamageType,
        value: i32,
        target: Target,
    ) -> Result<(), EngineError> {
        if ty == DamageType::Heal {
            return self.heal(value, target, None);
        }
        let targets = self.resolve_characters(target)?;
        for t in targets {
            let aura = aura_from_i32(get_int_var(&t.variables, "aura"));
            let who = self.entity_who(t.id).unwrap_or(self.self_who());
            let damage = DamageInfo {
                damage_type: ty,
                value,
                source: self.skill_info.caller.clone(),
                via: self.skill_info.clone(),
                target: t.clone(),
                target_aura: aura,
                from_reaction: self.from_reaction(),
                enabled_lunar_reactions: self.get_enabled_lunar_reactions(who),
            };
            self.ops.damage(damage)?;
        }
        Ok(())
    }

    pub fn apply(&self, ty: DamageType, target: Target) -> Result<(), EngineError> {
        for ch in self.resolve_characters(target)? {
            let who = self.entity_who(ch.id).unwrap_or(self.self_who());
            self.ops.apply(
                &ch,
                ty,
                ApplyAuraOptions {
                    from_damage: None,
                    via: self.skill_info.clone(),
                    enabled_lunar_reactions: self.get_enabled_lunar_reactions(who),
                },
            )?;
        }
        Ok(())
    }

    pub fn clean_aura(&self, what: AuraOrAll, target: Target) -> Result<(), EngineError> {
        // TS accepts `Aura | "all"`; `Aura::None` is invalid.
        if matches!(what, AuraOrAll::Aura(Aura::None)) {
            return Err(EngineError::data("Invalid: cleaning Aura.None"));
        }
        for ch in self.resolve_characters(target)? {
            let old_aura = aura_from_i32(get_int_var(&ch.variables, "aura"));
            let new_aura = match what {
                AuraOrAll::All => Aura::None,
                AuraOrAll::Aura(a) => clean_aura_value(old_aura, a),
            };
            self.mutate(contracts::Mutation::ModifyEntityVar {
                state: AnyState::Character(ch),
                var_name: "aura".to_string(),
                old_value: 0,
                value: aura_to_i32(new_aura),
                direction: Some(ChangeDirection::Decrease),
            })?;
        }
        Ok(())
    }

    pub fn clean_aura_all(&self, target: Target) -> Result<(), EngineError> {
        self.clean_aura(AuraOrAll::All, target)
    }

    // --- entity creation / movement --------------------------------------

    pub fn create_entity(
        &self,
        entity_type: &str,
        id: u32,
        area: Option<EntityArea>,
        opt: CreateEntityOptions,
    ) -> Result<Option<i64>, EngineError> {
        let def = self
            .runtime()
            .entity_definition(id)
            .ok_or_else(|| EngineError::data(format!("Unknown entity definition id {id}")))?;
        if !def.entity_type.is_empty() && def.entity_type != entity_type {
            return Err(EngineError::data(format!(
                "Definition {id} has type {}, expected {entity_type}",
                def.entity_type
            )));
        }
        let area = match area {
            Some(a) => a,
            None => match entity_type {
                "combatStatus" => EntityArea::CombatStatuses {
                    who: self.self_who(),
                },
                "summon" => EntityArea::Summons { who: self.self_who() },
                "support" => EntityArea::Supports { who: self.self_who() },
                _ => {
                    return Err(EngineError::data(format!(
                        "Creating entity of type {entity_type} requires explicit area"
                    )))
                }
            },
        };
        let result = self.ops.insert_entity_on_stage(
            EntityStateOrDefinition::Definition(def),
            area,
            self.skill_info.clone(),
            InsertEntityOptions {
                create: opt,
                move_reason: None,
            },
        )?;
        Ok(result.new_state.map(|s| s.id))
    }

    pub fn move_entity(
        &self,
        state: &EntityState,
        area: EntityArea,
        reason: MoveReason,
    ) -> Result<Option<i64>, EngineError> {
        let fresh = get_entity_by_id(&self.raw_state(), state.id)
            .ok()
            .and_then(|s| match s {
                AnyState::Entity(e) => Some(e),
                _ => None,
            })
            .unwrap_or_else(|| state.clone());
        let result = self.ops.insert_entity_on_stage(
            EntityStateOrDefinition::State(fresh),
            area,
            self.skill_info.clone(),
            InsertEntityOptions {
                create: CreateEntityOptions::default(),
                move_reason: Some(reason),
            },
        )?;
        Ok(result.new_state.map(|s| s.id))
    }

    pub fn summon(
        &self,
        id: u32,
        where_: Who,
        opt: CreateEntityOptions,
    ) -> Result<Option<i64>, EngineError> {
        match where_ {
            Who::My => self.create_entity("summon", id, None, opt),
            Who::Opp => self.create_entity(
                "summon",
                id,
                Some(EntityArea::Summons {
                    who: flip(self.self_who()),
                }),
                opt,
            ),
        }
    }

    pub fn character_status(
        &self,
        id: u32,
        target: Option<Target>,
        opt: CreateEntityOptions,
    ) -> Result<Vec<Option<i64>>, EngineError> {
        let target = target.unwrap_or_else(|| {
            if matches!(self.skill_info.caller, AnyState::Character(_)) {
                Target::id(self.self_id())
            } else {
                // self should be a character in this context; searching by id
                // still yields the right character if it is one.
                Target::id(self.self_id())
            }
        });
        let targets = self.resolve_characters(target)?;
        let mut out = Vec::new();
        for t in targets {
            let area = self.get_entity_area(t.id)?;
            out.push(self.create_entity("status", id, Some(area), opt.clone())?);
        }
        Ok(out)
    }

    pub fn equip_id(
        &self,
        equipment: u32,
        target_id: i64,
        opt: CreateEntityOptions,
    ) -> Result<(), EngineError> {
        let def = self.runtime().entity_definition(equipment).ok_or_else(|| {
            EngineError::data(format!("Unknown equipment definition id {equipment}"))
        })?;
        let target = get_character_by_id(&self.raw_state(), target_id)?;
        self.ops.equip(
            EntityStateOrDefinition::Definition(def),
            &target,
            self.skill_info.clone(),
            opt,
        )?;
        Ok(())
    }

    pub fn equip_state(
        &self,
        state_id: i64,
        target_id: i64,
        opt: CreateEntityOptions,
    ) -> Result<(), EngineError> {
        let entity_state = match get_entity_by_id(&self.raw_state(), state_id)? {
            AnyState::Entity(e) => e,
            AnyState::Attachment(a) => EntityState {
                id: a.id,
                definition: EntityDefinition::default(),
                entry_status: EntryStatus::Settled,
                variables: a.variables,
                attachments: vec![],
            },
            AnyState::Character(c) => {
                return Err(EngineError::data(format!(
                    "Cannot equip character {}",
                    c.id
                )))
            }
        };
        let target = get_character_by_id(&self.raw_state(), target_id)?;
        self.ops.equip(
            EntityStateOrDefinition::State(entity_state),
            &target,
            self.skill_info.clone(),
            opt,
        )?;
        Ok(())
    }

    pub fn unequip(&self, equipment: &EntityState) -> Result<(), EngineError> {
        self.unequip_entity(equipment.id)
    }

    pub fn unequip_entity(&self, equipment_id: i64) -> Result<(), EngineError> {
        let state = get_entity_by_id(&self.raw_state(), equipment_id)?;
        let AnyState::Entity(entity) = state.clone() else {
            return Err(EngineError::data("Can only unequip entity from characters"));
        };
        let area = self.get_entity_area(equipment_id)?;
        if !matches!(area, EntityArea::Characters { .. }) {
            return Err(EngineError::data("Can only unequip from characters"));
        }
        self.mutate(contracts::Mutation::ResetVariables {
            state,
            scope: ResetVariablesScope::All,
        })?;
        let who = area_who(&area);
        self.mutate(contracts::Mutation::MoveEntity {
            from: area,
            target: EntityArea::Hands {
                who,
                card_id: entity.id as u32,
            },
            value: entity,
            target_index: None,
            reason: MoveReason::Unequip,
        })?;
        Ok(())
    }

    pub fn combat_status(
        &self,
        id: u32,
        where_: Who,
        opt: CreateEntityOptions,
    ) -> Result<Option<i64>, EngineError> {
        match where_ {
            Who::My => self.create_entity("combatStatus", id, None, opt),
            Who::Opp => self.create_entity(
                "combatStatus",
                id,
                Some(EntityArea::CombatStatuses {
                    who: flip(self.self_who()),
                }),
                opt,
            ),
        }
    }

    pub fn attach(
        &self,
        def: u32,
        target: &EntityState,
        opt: CreateEntityOptions,
    ) -> Result<(), EngineError> {
        let definition = self.attachment_definition(def).ok_or_else(|| {
            EngineError::data(format!("Unknown attachment definition id {def}"))
        })?;
        let fresh = get_entity_by_id(&self.raw_state(), target.id)
            .ok()
            .and_then(|s| match s {
                AnyState::Entity(e) => Some(e),
                _ => None,
            })
            .unwrap_or_else(|| target.clone());
        self.ops.create_attachment(
            &fresh,
            definition,
            crate::port::draft::engine::primitive_operations::CreateEntityOptions {
                modify_overridden_variables_only: opt.modify_overridden_variables_only,
                override_variables: opt.override_variables,
            },
        )?;
        Ok(())
    }

    /// TODO(runtime-glue): `SkillRuntime` does not expose attachment
    /// definitions yet (the state draft stores none).
    fn attachment_definition(&self, _id: u32) -> Option<AttachmentDefinition> {
        None
    }

    fn attach_cost_change(
        &self,
        target: &EntityState,
        mut value: i32,
        is_increase: bool,
    ) -> Result<(), EngineError> {
        const COST_INCREASE: u32 = 201;
        const COST_REDUCTION: u32 = 202;
        let (consume_def, incoming_def) = if is_increase {
            (COST_REDUCTION, COST_INCREASE)
        } else {
            (COST_INCREASE, COST_REDUCTION)
        };
        let existed = self
            .query_expr(
                &Dollar::new()
                    .def(consume_def as i64)
                    .on(&Dollar::new().id(target.id))
                    .toExpression(),
            )
            .filter(|rx| {
                rx.kind() == crate::port::draft::runtime::reactive::ReactiveKind::Attachment
            });
        if let Some(existed) = existed {
            let existed_layer = existed.get_variable("layer").unwrap_or(0);
            if existed_layer > value {
                self.set_variable_of(existed.id(), "layer", existed_layer - value)?;
            } else {
                let area = existed.area()?;
                let old_state = existed.latest().unwrap_or_else(|| {
                    AnyState::Entity(EntityState {
                        id: existed.id(),
                        definition: EntityDefinition::default(),
                        entry_status: EntryStatus::Settled,
                        variables: HashMap::new(),
                        attachments: vec![],
                    })
                });
                self.mutate(contracts::Mutation::RemoveEntity {
                    from: area,
                    old_state,
                    reason: RemoveEntityReason::CostAttachmentNeutralized,
                })?;
            }
            value -= existed_layer;
            let _ = incoming_def;
        }
        if value > 0 {
            let mut vars = Variables::new();
            vars.insert("layer".to_string(), VariableValue::Int(value));
            self.attach(
                incoming_def,
                target,
                CreateEntityOptions {
                    modify_overridden_variables_only: false,
                    override_variables: Some(vars),
                },
            )?;
        }
        Ok(())
    }

    pub fn attach_cost_increase(&self, target: Target, value: i32) -> Result<(), EngineError> {
        for t in self.resolve_entities(target)? {
            if let AnyState::Entity(e) = t {
                self.attach_cost_change(&e, value, true)?;
            }
        }
        Ok(())
    }

    pub fn attach_cost_increase_default(&self, target: Target) -> Result<(), EngineError> {
        self.attach_cost_increase(target, 1)
    }

    pub fn attach_cost_reduction(&self, target: Target, value: i32) -> Result<(), EngineError> {
        for t in self.resolve_entities(target)? {
            if let AnyState::Entity(e) = t {
                self.attach_cost_change(&e, value, false)?;
            }
        }
        Ok(())
    }

    pub fn attach_cost_reduction_default(&self, target: Target) -> Result<(), EngineError> {
        self.attach_cost_reduction(target, 1)
    }

    pub fn dispose(&self, target: Option<Target>, opt: DisposeOption) -> Result<(), EngineError> {
        let target = target.unwrap_or_else(|| Target::id(self.self_id()));
        for t in self.resolve_entities(target)? {
            self.ops.dispose(
                t,
                PrimitiveDisposeOptions {
                    reason: opt.reason,
                    direct: opt.direct,
                    via: self.skill_info.clone(),
                },
            )?;
        }
        Ok(())
    }

    pub fn dispose_self(&self) -> Result<(), EngineError> {
        self.dispose(None, DisposeOption::default())
    }

    pub fn get_variable(&self, prop: &str, target: Option<Target>) -> i32 {
        match target {
            None => self.get_variable_of(self.self_id(), prop).unwrap_or(0),
            Some(Target::Id(id)) => self.get_variable_of(id, prop).unwrap_or(0),
            Some(t) => self
                .resolve_states(t)
                .ok()
                .and_then(|mut v| v.pop())
                .and_then(|s| self.get_variable_of(s.id(), prop))
                .unwrap_or(0),
        }
    }

    pub fn set_variable(&self, prop: &str, value: i32, target: Option<Target>) -> Result<(), EngineError> {
        let target_id = match target {
            None => self.self_id(),
            Some(Target::Id(id)) => id,
            Some(t) => self
                .resolve_states(t)?
                .pop()
                .map(|s| s.id())
                .ok_or_else(|| EngineError::core("Missing variable target"))?,
        };
        self.set_variable_of(target_id, prop, value)
    }

    pub fn add_variable(&self, prop: &str, value: i32, target: Option<Target>) -> Result<(), EngineError> {
        let target_id = match target {
            None => self.self_id(),
            Some(Target::Id(id)) => id,
            Some(t) => self
                .resolve_states(t)?
                .pop()
                .map(|s| s.id())
                .ok_or_else(|| EngineError::core("Missing variable target"))?,
        };
        self.add_variable_of(target_id, prop, value)
    }

    pub fn get_variable_of_state(&self, prop: &str, state: &AnyState) -> i32 {
        self.get_variable_of(state.id(), prop).unwrap_or(0)
    }

    pub fn set_variable_of_state(&self, prop: &str, value: i32, state: &AnyState) -> Result<(), EngineError> {
        self.set_variable_of(state.id(), prop, value)
    }

    pub fn add_variable_of_state(&self, prop: &str, delta: i32, state: &AnyState) -> Result<(), EngineError> {
        self.add_variable_of(state.id(), prop, delta)
    }

    fn consume_usage_state(&self, target: &AnyState, count: i32) -> Result<(), EngineError> {
        if matches!(target, AnyState::Character(_)) {
            return Err(EngineError::data("Cannot consume usage of character"));
        }
        let has_usage = match target {
            AnyState::Entity(e) => e.definition.var_configs.contains_key("usage"),
            _ => false,
        };
        if !has_usage {
            return Ok(());
        }
        let current = self.get_variable_of(target.id(), "usage").unwrap_or(0);
        if current > 0 {
            self.add_variable_of(target.id(), "usage", -count.min(current))?;
            let dispose_when_zero = match target {
                AnyState::Entity(e) => e.definition.dispose_when_usage_is_zero,
                _ => false,
            };
            if dispose_when_zero && self.get_variable_of(target.id(), "usage").unwrap_or(0) <= 0 {
                self.dispose(
                    Some(Target::id(target.id())),
                    DisposeOption {
                        direct: Some(true),
                        ..Default::default()
                    },
                )?;
            }
        }
        Ok(())
    }

    pub fn consume_usage(&self, count: i32, target: Option<Target>) -> Result<(), EngineError> {
        let target = target.unwrap_or_else(|| Target::id(self.self_id()));
        for t in self.resolve_states(target)? {
            self.consume_usage_state(&t, count)?;
        }
        Ok(())
    }

    pub fn consume_usage_per_round(&self, count: i32) -> Result<(), EngineError> {
        let var_name = self
            .skill_info
            .definition
            .usage_per_round_variable_name
            .clone()
            .ok_or_else(|| {
                EngineError::data(format!(
                    "This skill {} do not have usagePerRound",
                    self.skill_info.definition.id
                ))
            })?;
        let current = self.get_variable_of(self.self_id(), &var_name).unwrap_or(0);
        if current > 0 {
            self.add_variable_of(self.self_id(), &var_name, -count.min(current))?;
        }
        Ok(())
    }

    pub fn transform_definition(
        &self,
        target: Target,
        new_def_id: u32,
    ) -> Result<(), EngineError> {
        for t in self.resolve_states(target)? {
            let old_type = definition_type_of_any(&t);
            let definition = if old_type == "character" {
                if let Some(runtime) = Some(self.runtime()) {
                    // Character definitions are not separately exposed by the
                    // current SkillRuntime trait; TODO(runtime-glue).
                    let _ = runtime;
                }
                return Err(EngineError::data(
                    "Transform character definition is not ported yet",
                ));
            } else {
                self.runtime()
                    .entity_definition(new_def_id)
                    .ok_or_else(|| {
                        EngineError::data(format!("Unknown definition id {new_def_id}"))
                    })?
            };
            self.mutate(contracts::Mutation::TransformDefinition {
                state: t,
                new_definition: contracts::Definition::Entity(definition),
            })?;
        }
        Ok(())
    }

    pub fn swap_character_position(
        &self,
        a: Target,
        b: Target,
    ) -> Result<(), EngineError> {
        let characters0 = self.resolve_characters(a)?;
        let characters1 = self.resolve_characters(b)?;
        if characters0.len() != 1 || characters1.len() != 1 {
            return Err(EngineError::data(
                "Expected exactly one target for swapping character",
            ));
        }
        let a0 = &characters0[0];
        let b0 = &characters1[0];
        let who_a = self.entity_who(a0.id).unwrap_or(0);
        let who_b = self.entity_who(b0.id).unwrap_or(1);
        if who_a != who_b {
            return Err(EngineError::data(
                "Cannot swap characters of different players",
            ));
        }
        self.mutate(contracts::Mutation::SwapCharacterPosition {
            who: who_a,
            characters: [a0.clone(), b0.clone()],
        })?;
        Ok(())
    }

    // --- dice -------------------------------------------------------------

    pub fn absorb_dice(&self, strategy: &str, count: i32) -> Result<Vec<DiceType>, EngineError> {
        let player = self.player();
        let dice: Vec<DiceType> = player.dice.iter().map(|d| contracts::dice_from_i32(*d)).collect();
        let mut count_map: HashMap<DiceType, i32> = HashMap::new();
        for d in &dice {
            *count_map.entry(*d).or_insert(0) += 1;
        }
        let mut sorted = dice.clone();
        sorted.sort_by_key(|d| {
            (
                if *d == DiceType::Omni { 0 } else { 1 },
                -count_map.get(d).copied().unwrap_or(0),
                dice_index(*d),
            )
        });
        match strategy {
            "seq" => {
                let new_dice: Vec<DiceType> =
                    sorted.iter().copied().take(count.max(0) as usize).collect();
                let remaining: Vec<DiceType> =
                    sorted.iter().copied().skip(count.max(0) as usize).collect();
                self.mutate(contracts::Mutation::ResetDice {
                    who: self.self_who(),
                    value: remaining,
                    reason: ResetDiceReason::Absorb,
                    conversion_target_hint: None,
                })?;
                Ok(new_dice)
            }
            "diff" => {
                let mut collected = Vec::new();
                let mut remaining = sorted.clone();
                for _ in 0..count.max(0) {
                    let found_idx = remaining.iter().position(|d| {
                        *d == DiceType::Omni || !collected.contains(d)
                    });
                    match found_idx {
                        Some(j) => {
                            let d = remaining.remove(j);
                            collected.push(d);
                        }
                        None => break,
                    }
                }
                self.mutate(contracts::Mutation::ResetDice {
                    who: self.self_who(),
                    value: remaining,
                    reason: ResetDiceReason::Absorb,
                    conversion_target_hint: None,
                })?;
                Ok(collected)
            }
            other => Err(EngineError::data(format!("Invalid strategy {other}"))),
        }
    }

    pub fn convert_dice(&self, target: DiceType, count: ConvertDiceCount, where_: Who) -> Result<(), EngineError> {
        let player = self.raw_player_of(where_);
        let who = match where_ {
            Who::My => self.self_who(),
            Who::Opp => flip(self.self_who()),
        };
        let count = match count {
            ConvertDiceCount::All => player.dice.len() as i32,
            ConvertDiceCount::Count(n) => n,
        };
        let mut dice: Vec<DiceType> = player.dice.iter().map(|d| contracts::dice_from_i32(*d)).collect();
        // Prefer non-useful dice, then void/omni; simple stable conversion.
        let mut converted = 0;
        for d in dice.iter_mut() {
            if converted >= count {
                break;
            }
            if *d != target {
                *d = target;
                converted += 1;
            }
        }
        self.mutate(contracts::Mutation::ResetDice {
            who,
            value: dice,
            reason: ResetDiceReason::Convert,
            conversion_target_hint: Some(target),
        })?;
        Ok(())
    }

    pub fn generate_dice(
        &self,
        ty: GenerateDiceType,
        count: i32,
        option: GenerateDiceOption,
    ) -> Result<(), EngineError> {
        let state = self.raw_state();
        let max_count = state.config.max_dice_count as i32 - self.player().dice.len() as i32;
        let random_include_omni = option
            .random_include_omni
            .unwrap_or(state.config.random_element_includes_omni);
        let random_allow_duplicate = option.random_allow_duplicate.unwrap_or(false);
        let count = count.min(max_count).max(0);
        let inserted: Vec<DiceType> = match ty {
            GenerateDiceType::RandomElement => {
                let mut dice_types = vec![
                    DiceType::Anemo,
                    DiceType::Cryo,
                    DiceType::Dendro,
                    DiceType::Electro,
                    DiceType::Geo,
                    DiceType::Hydro,
                    DiceType::Pyro,
                ];
                if random_include_omni {
                    dice_types.push(DiceType::Omni);
                }
                let mut out = Vec::new();
                for _ in 0..count {
                    if dice_types.is_empty() {
                        break;
                    }
                    let idx = self.random_index(dice_types.len());
                    let generated = dice_types[idx];
                    out.push(generated);
                    if !random_allow_duplicate {
                        dice_types.remove(idx);
                    }
                }
                out
            }
            GenerateDiceType::Type(t) => vec![t; count as usize],
        };
        let player = self.raw_player_of(Who::My);
        let mut existing: Vec<DiceType> =
            player.dice.iter().map(|d| contracts::dice_from_i32(*d)).collect();
        existing.extend(inserted.iter().copied());
        let new_dice = sort_dice(&player, &existing);
        self.mutate(contracts::Mutation::ResetDice {
            who: self.self_who(),
            value: new_dice,
            reason: ResetDiceReason::Generate,
            conversion_target_hint: None,
        })?;
        for d in inserted {
            let snapshot = self.raw_state();
            let event = EventArg::generate_dice(
                &snapshot,
                self.self_who(),
                self.skill_info.clone(),
                d,
            );
            self.ops.enqueue_event(EventName::OnGenerateDice, event);
        }
        Ok(())
    }

    // --- cards ------------------------------------------------------------

    pub fn create_hand_card(
        &self,
        card_id: u32,
        where_: Who,
    ) -> Result<Option<i64>, EngineError> {
        let player = self.raw_player_of(where_);
        let who = match where_ {
            Who::My => self.self_who(),
            Who::Opp => flip(self.self_who()),
        };
        let card_def = self
            .runtime()
            .entity_definition(card_id)
            .ok_or_else(|| EngineError::data(format!("Unknown card definition id {card_id}")))?;
        if player.hands.len() >= self.raw_state().config.max_hands_count {
            return Ok(None);
        }
        let state = self.ops.create_hand_card(
            who,
            card_def,
            InsertHandCardOption::default(),
        )?;
        Ok(Some(state.id))
    }

    pub fn draw_cards(&self, count: i32, opt: DrawCardsOpt) -> Result<Vec<EntityState>, EngineError> {
        let who = match opt.who.unwrap_or(Who::My) {
            Who::My => self.self_who(),
            Who::Opp => flip(self.self_who()),
        };
        let mut drawn_cards: Vec<EntityState> = Vec::new();
        let no_filters = opt.with_type.is_none()
            && opt.with_one_of_tag.is_none()
            && opt.with_tag.is_none()
            && opt.with_attachment.is_none()
            && opt.with_definition.is_none();
        if no_filters {
            drawn_cards.extend(self.ops.draw_cards(who, count)?);
        } else {
            let check = |card: &EntityState| -> bool {
                (opt.with_type.is_none()
                    || Some(card.definition.entity_type.as_str()) == opt.with_type)
                    && opt
                        .with_one_of_tag
                        .as_ref()
                        .map(|tags| tags.iter().any(|tag| card.definition.tags.contains(tag)))
                        .unwrap_or(true)
                    && opt
                        .with_definition
                        .map(|id| card.definition.id == id)
                        .unwrap_or(true)
                    && opt
                        .with_tag
                        .as_ref()
                        .map(|tag| card.definition.tags.contains(tag))
                        .unwrap_or(true)
                    && opt
                        .with_attachment
                        .map(|id| card.attachments.iter().any(|a| a.definition.id == id))
                        .unwrap_or(true)
            };
            for _ in 0..count.max(0) {
                let pile = self.raw_state().players[who as usize].pile.clone();
                let mut candidates: Vec<EntityState> =
                    pile.into_iter().filter(|c| check(c)).collect();
                if candidates.is_empty() {
                    break;
                }
                let idx = self.random_index(candidates.len());
                let chosen = candidates.remove(idx);
                drawn_cards.push(chosen.clone());
                let moved = self.ops.insert_hand_card(
                    InsertHandPayload::Move {
                        who,
                        from: EntityArea::Pile {
                            who,
                            card_id: chosen.id as u32,
                        },
                        value: chosen,
                        reason: MoveReason::Draw,
                    },
                    InsertHandCardOption::default(),
                )?;
                if let Some(last) = drawn_cards.last_mut() {
                    *last = moved;
                }
            }
        }
        Ok(drawn_cards)
    }

    pub fn draw_cards_simple(&self, count: i32) -> Result<Vec<EntityState>, EngineError> {
        self.draw_cards(count, DrawCardsOpt::default())
    }

    pub fn draw_specific_cards(
        &self,
        cards: &[EntityState],
    ) -> Result<Vec<EntityState>, EngineError> {
        for card in cards {
            let area = self.get_entity_area(card.id)?;
            if !matches!(area, EntityArea::Pile { .. }) {
                return Err(EngineError::data(format!(
                    "Cannot draw card {} from {}",
                    AnyState::Entity(card.clone()).stringify(),
                    area.stringify()
                )));
            }
            self.ops.insert_hand_card(
                InsertHandPayload::Move {
                    who: area_who(&area),
                    from: area,
                    value: card.clone(),
                    reason: MoveReason::Draw,
                },
                InsertHandCardOption::default(),
            )?;
        }
        Ok(cards.to_vec())
    }

    pub fn create_pile_cards(
        &self,
        card_id: u32,
        count: i32,
        strategy: InsertPileStrategy,
        where_: Who,
    ) -> Result<(), EngineError> {
        let who = match where_ {
            Who::My => self.self_who(),
            Who::Opp => flip(self.self_who()),
        };
        let card_def = self
            .runtime()
            .entity_definition(card_id)
            .ok_or_else(|| EngineError::data(format!("Unknown card definition id {card_id}")))?;
        let payloads = (0..count.max(0))
            .map(|_| {
                InsertPilePayload::Create {
                    value: EntityState {
                        id: 0,
                        definition: card_def.clone(),
                        entry_status: EntryStatus::Pending,
                        variables: HashMap::new(),
                        attachments: Vec::new(),
                    },
                }
            })
            .collect();
        self.ops.insert_pile_cards(payloads, strategy, who)
    }

    pub fn undraw_cards(
        &self,
        cards: &[EntityState],
        strategy: InsertPileStrategy,
        where_: Who,
    ) -> Result<(), EngineError> {
        let who = match where_ {
            Who::My => self.self_who(),
            Who::Opp => flip(self.self_who()),
        };
        let payloads = cards
            .iter()
            .map(|card| {
                let value = get_entity_by_id(&self.raw_state(), card.id)
                    .ok()
                    .and_then(|s| match s {
                        AnyState::Entity(e) => Some(e),
                        _ => None,
                    })
                    .unwrap_or_else(|| card.clone());
                InsertPilePayload::Move {
                    from: EntityArea::Hands {
                        who,
                        card_id: card.id as u32,
                    },
                    value,
                    reason: MoveReason::Undraw,
                }
            })
            .collect();
        self.ops.insert_pile_cards(payloads, strategy, who)
    }

    pub fn steal_hand_card(&self, card: &EntityState) -> Result<(), EngineError> {
        let who = flip(self.self_who());
        self.ops.insert_hand_card(
            InsertHandPayload::Move {
                who,
                from: EntityArea::Hands {
                    who,
                    card_id: card.id as u32,
                },
                value: card.clone(),
                reason: MoveReason::Steal,
            },
            InsertHandCardOption::default(),
        )?;
        Ok(())
    }

    pub fn swap_player_hand_cards(&self) -> Result<(), EngineError> {
        let my_hands = self.raw_player_of(Who::My).hands;
        let opp_hands = self.raw_player_of(Who::Opp).hands;
        let my_who = self.self_who();
        let opp_who = flip(my_who);
        for card in opp_hands {
            self.mutate(contracts::Mutation::MoveEntity {
                from: EntityArea::Hands {
                    who: opp_who,
                    card_id: card.id as u32,
                },
                target: EntityArea::Hands {
                    who: my_who,
                    card_id: card.id as u32,
                },
                value: card,
                target_index: None,
                reason: MoveReason::Swap,
            })?;
        }
        for card in my_hands {
            self.mutate(contracts::Mutation::MoveEntity {
                from: EntityArea::Hands {
                    who: my_who,
                    card_id: card.id as u32,
                },
                target: EntityArea::Hands {
                    who: opp_who,
                    card_id: card.id as u32,
                },
                value: card,
                target_index: None,
                reason: MoveReason::Swap,
            })?;
        }
        Ok(())
    }

    pub fn discard(&self, cards: &[EntityState]) -> Result<(), EngineError> {
        for card in cards {
            let area = self.get_entity_area(card.id)?;
            if !matches!(area, EntityArea::Hands { .. } | EntityArea::Pile { .. }) {
                return Err(EngineError::data(format!(
                    "Cannot discard card {} from player {}, not found in either hands or pile",
                    AnyState::Entity(card.clone()).stringify(),
                    area_who(&area)
                )));
            }
            self.ops.dispose(
                AnyState::Entity(card.clone()),
                PrimitiveDisposeOptions {
                    reason: Some(RemoveEntityReason::Discarded),
                    direct: Some(true),
                    via: self.skill_info.clone(),
                },
            )?;
        }
        Ok(())
    }

    pub fn discard_max_cost_hands(
        &self,
        count: usize,
        allow_preview: bool,
    ) -> Result<Vec<EntityState>, EngineError> {
        if self.raw_state().version_behavior.discard_max_cost_hands_abort_preview
            && !allow_preview
        {
            self.abort_preview()?;
        }
        let mut discarded = Vec::new();
        for _ in 0..count {
            let hands = self.raw_player_of(Who::My).hands;
            if hands.is_empty() {
                break;
            }
            let with_cost: Vec<(EntityState, i32)> = hands
                .into_iter()
                .map(|card| {
                    let cost = self.dice_cost_size_of_card(&card);
                    (card, cost)
                })
                .collect();
            let max_cost = with_cost.iter().map(|(_, c)| *c).max().unwrap_or(0);
            let candidates: Vec<EntityState> = with_cost
                .into_iter()
                .filter(|(_, c)| *c == max_cost)
                .map(|(card, _)| card)
                .collect();
            let idx = self.random_index(candidates.len());
            let chosen = candidates[idx].clone();
            self.discard(&[chosen.clone()])?;
            discarded.push(chosen);
        }
        Ok(discarded)
    }

    // --- nightsoul --------------------------------------------------------

    pub fn consume_nightsoul(&self, target: Target, count: i32) -> Result<(), EngineError> {
        for ch in self.resolve_characters(target)? {
            let blessing = ch
                .entities
                .iter()
                .find(|e| {
                    e.definition.entity_type == "status"
                        && e.definition.tags.iter().any(|t| t == "nightsoulsBlessing")
                })
                .cloned();
            if let Some(st) = blessing {
                let old_value = get_int_var(&st.variables, "nightsoul");
                let new_value = (old_value - count).max(0);
                self.set_variable_of(st.id, "nightsoul", new_value)?;
            }
        }
        Ok(())
    }

    pub fn gain_nightsoul(&self, target: Target, count: i32) -> Result<(), EngineError> {
        for ch in self.resolve_characters(target)? {
            let Some(assoc) = ch.definition.associated_nightsouls_blessing.clone() else {
                continue;
            };
            let area = self.get_entity_area(ch.id)?;
            let existing = ch
                .entities
                .iter()
                .find(|e| {
                    e.definition.entity_type == "status"
                        && e.definition.tags.iter().any(|t| t == "nightsoulsBlessing")
                })
                .map(|e| e.id);
            let status_id = match existing {
                Some(id) => id,
                None => {
                    let mut override_vars = Variables::new();
                    override_vars.insert("nightsoul".to_string(), VariableValue::Int(0));
                    match self.create_entity(
                        "status",
                        assoc.id,
                        Some(area),
                        CreateEntityOptions {
                            modify_overridden_variables_only: true,
                            override_variables: Some(override_vars),
                        },
                    )? {
                        Some(id) => id,
                        None => continue,
                    }
                }
            };
            self.add_variable_of(status_id, "nightsoul", count)?;
        }
        Ok(())
    }

    pub fn continue_next_turn(&self, who: Who) -> Result<(), EngineError> {
        let skip_who = match who {
            Who::My => flip(self.self_who()),
            Who::Opp => self.self_who(),
        };
        self.mutate(contracts::Mutation::SetPlayerFlag {
            who: skip_who,
            flag_name: contracts::PlayerFlag::SkipNextTurn,
            value: true,
        })?;
        Ok(())
    }

    // --- requests ---------------------------------------------------------

    pub fn switch_cards(&self) {
        self.ops.enqueue_request(
            RequestName::RequestSwitchHands,
            RequestArg::SwitchHands {
                via: self.skill_info.clone(),
                who: self.self_who(),
            },
        );
    }

    pub fn reroll_dice(&self, times: i32) {
        self.ops.enqueue_request(
            RequestName::RequestReroll,
            RequestArg::Reroll {
                via: self.skill_info.clone(),
                who: self.self_who(),
                times,
            },
        );
    }

    pub fn trigger_end_phase_skill(&self, target: &EntityState) {
        let fresh = get_entity_by_id(&self.raw_state(), target.id)
            .ok()
            .and_then(|s| match s {
                AnyState::Entity(e) => Some(e),
                _ => None,
            })
            .unwrap_or_else(|| target.clone());
        self.ops.enqueue_request(
            RequestName::RequestTriggerEndPhaseSkill,
            RequestArg::TriggerEndPhaseSkill {
                via: self.skill_info.clone(),
                who: self.self_who(),
                requested_entity: fresh,
            },
        );
    }

    pub fn use_skill(&self, skill_id: u32) {
        self.ops.enqueue_request(
            RequestName::RequestUseSkill,
            RequestArg::UseSkill {
                via: self.skill_info.clone(),
                who: self.self_who(),
                requesting_skill_id: skill_id,
            },
        );
    }

    /// `useSkill("normal")`: resolve active character's normal skill id.
    ///
    /// TODO(runtime-glue): `CharacterDefinition` only carries `skill_ids` in the
    /// state draft and `SkillRuntime` has no skill-by-id lookup yet, so this
    /// currently logs and does nothing when no id is provided. Prefer
    /// [`Self::use_skill`] with an explicit id until skill definitions are wired.
    pub fn use_normal_skill(&self, resolved_normal_skill_id: Option<u32>) {
        if let Some(id) = resolved_normal_skill_id {
            self.use_skill(id);
        } else {
            self.mutator().log(DetailLogType::Other, "No normal skill found");
        }
    }

    pub fn play_card(
        &self,
        card: &EntityState,
        target: TargetOrPlayCardTarget,
    ) -> Result<(), EngineError> {
        let card_state = get_entity_by_id(&self.raw_state(), card.id)
            .ok()
            .and_then(|s| match s {
                AnyState::Entity(e) => Some(e),
                _ => None,
            })
            .unwrap_or_else(|| card.clone());
        let target = target.into_play_card_target(self)?;
        self.ops.enqueue_request(
            RequestName::RequestPlayCard,
            RequestArg::PlayCard {
                via: self.skill_info.clone(),
                who: self.self_who(),
                card: card_state,
                request_option: PlayCardRequestOption {
                    target,
                    via_select: false,
                },
            },
        );
        Ok(())
    }

    fn definition_of_card(&self, id: u32) -> Result<EntityDefinition, EngineError> {
        self.runtime()
            .entity_definition(id)
            .ok_or_else(|| EngineError::data(format!("Unknown card definition id {id}")))
    }

    pub fn select_option(
        &self,
        prompt: &str,
        options: &[SelectOptionInput],
        opt: SelectOptionOpt,
    ) -> Result<(), EngineError> {
        if options.is_empty() {
            return Err(EngineError::data("selectOption requires at least one option"));
        }
        let mut keys = HashSet::new();
        for option in options {
            if option.key.is_empty() {
                return Err(EngineError::data(
                    "selectOption requires a non-empty key for every option",
                ));
            }
            if !keys.insert(option.key.clone()) {
                return Err(EngineError::data("selectOption requires unique option keys"));
            }
        }
        let who = match opt.who.unwrap_or(Who::My) {
            Who::Opp => flip(self.self_who()),
            Who::My => self.self_who(),
        };
        let options = options
            .iter()
            .map(|option| ContractSelectOption {
                key: option.key.clone(),
                text: option.text.clone(),
                title: option.title.clone(),
                image: option.image.clone(),
                // TS: CARD_FACE = 1, UNSPECIFIED = 0 in typings.
                ui_type: if option.card_face_ui { 1 } else { 0 },
            })
            .collect();
        self.ops.enqueue_request(
            RequestName::RequestSelectOption,
            RequestArg::SelectOption {
                via: self.skill_info.clone(),
                who,
                prompt: prompt.to_string(),
                options,
            },
        );
        Ok(())
    }

    pub fn select_and_summon(&self, summons: &[u32]) -> Result<(), EngineError> {
        let mut cards = Vec::new();
        for &id in summons {
            cards.push(self.definition_of_card(id)?);
        }
        self.ops.enqueue_request(
            RequestName::RequestSelectCard,
            RequestArg::SelectCard {
                via: self.skill_info.clone(),
                who: self.self_who(),
                info: SelectCardInfo::CreateEntity { cards },
            },
        );
        Ok(())
    }

    pub fn select_and_create_hand_card(&self, cards: &[u32]) -> Result<(), EngineError> {
        let mut definitions = Vec::new();
        for &id in cards {
            definitions.push(self.definition_of_card(id)?);
        }
        self.ops.enqueue_request(
            RequestName::RequestSelectCard,
            RequestArg::SelectCard {
                via: self.skill_info.clone(),
                who: self.self_who(),
                info: SelectCardInfo::CreateHandCard {
                    cards: definitions,
                },
            },
        );
        Ok(())
    }

    pub fn select_and_play(
        &self,
        cards: &[u32],
        target: TargetOrPlayCardTarget,
    ) -> Result<(), EngineError> {
        let mut definitions = Vec::new();
        for &id in cards {
            definitions.push(self.definition_of_card(id)?);
        }
        let target = target.into_play_card_target(self)?;
        self.ops.enqueue_request(
            RequestName::RequestSelectCard,
            RequestArg::SelectCard {
                via: self.skill_info.clone(),
                who: self.self_who(),
                info: SelectCardInfo::RequestPlayCard {
                    cards: definitions,
                    target,
                },
            },
        );
        Ok(())
    }

    pub fn adventure(&self) {
        self.ops.enqueue_request(
            RequestName::RequestAdventure,
            RequestArg::Adventure {
                via: self.skill_info.clone(),
                who: self.self_who(),
            },
        );
    }

    pub fn finish_adventure(&self) -> Result<(), EngineError> {
        let is_adventure_spot = match &self.skill_info.caller {
            AnyState::Entity(e) => {
                e.definition.entity_type == "support"
                    && e.definition.tags.iter().any(|t| t == "adventureSpot")
            }
            _ => false,
        };
        if !is_adventure_spot {
            return Err(EngineError::data(
                "Only support card with adventureSpot tag can call .finishAdventure()",
            ));
        }
        const ADVENTURE_COMPLETE_ID: u32 = 171;
        if self.runtime().entity_definition(ADVENTURE_COMPLETE_ID).is_some() {
            self.combat_status(ADVENTURE_COMPLETE_ID, Who::My, CreateEntityOptions::default())?;
        }
        self.dispose_self()?;
        Ok(())
    }

    // --- randomness -------------------------------------------------------

    pub fn random_index(&self, len: usize) -> usize {
        if len == 0 {
            return 0;
        }
        (self.ops.mutator.step_random().rem_euclid(len as i64)) as usize
    }

    pub fn random<T: Clone>(&self, items: &[T]) -> Option<T> {
        self.ops.mutator.random(items)
    }

    pub fn shuffle<T: Clone>(&self, items: &[T]) -> Vec<T> {
        self.ops.mutator.shuffle(items)
    }

    pub fn random_subset<T: Clone>(&self, items: &[T], count: i32) -> Vec<T> {
        self.ops.mutator.random_subset(items, count)
    }

    /// TS name alias for [`Self::wrap_action_callback`].
    pub fn wrapCallback<F>(
        options: SkillContextOptions,
        ctx_cb: F,
    ) -> Arc<contracts::SkillActionFn>
    where
        F: Fn(&mut SkillContext) -> Result<(), EngineError> + 'static,
    {
        Self::wrap_action_callback(options, ctx_cb)
    }

    /// TS getter alias `isPreview`.
    pub fn isPreview(&self) -> bool {
        self.is_preview()
    }

    /// TS getter alias `rawState`.
    pub fn rawState(&self) -> GameState {
        self.raw_state()
    }

    /// TS name alias for [`Self::query_all`].
    pub fn queryAll(&self, query: &dyn IQuery) -> Vec<RxEntityState> {
        self.query_all(query)
    }

    // --- internal helpers -------------------------------------------------

    fn entity_who(&self, id: i64) -> Option<u8> {
        get_entity_area(&self.raw_state(), id)
            .ok()
            .map(|a| area_who(&a))
    }
}

// ---------------------------------------------------------------------------
// Small enums mirroring TS union parameters
// ---------------------------------------------------------------------------

/// TS `DiceType | "randomElement"` parameter of `generateDice`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenerateDiceType {
    Type(DiceType),
    RandomElement,
}

/// TS `number | "all"` parameter of `convertDice`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConvertDiceCount {
    Count(i32),
    All,
}

impl From<i32> for ConvertDiceCount {
    fn from(value: i32) -> Self {
        ConvertDiceCount::Count(value)
    }
}

/// TS `Aura | "all"` parameter of `cleanAura`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuraOrAll {
    Aura(Aura),
    All,
}

/// Play-card target accepted by `playCard` / `selectAndPlay` / `playCard`.
#[derive(Clone)]
pub enum TargetOrPlayCardTarget {
    Targets(Target),
    SkipIfRequired,
    First,
    Random,
}

impl TargetOrPlayCardTarget {
    pub fn skip_if_required() -> Self {
        TargetOrPlayCardTarget::SkipIfRequired
    }
    pub fn first() -> Self {
        TargetOrPlayCardTarget::First
    }
    pub fn random() -> Self {
        TargetOrPlayCardTarget::Random
    }
    fn into_play_card_target(
        self,
        cx: &SkillContext,
    ) -> Result<PlayCardTarget, EngineError> {
        Ok(match self {
            TargetOrPlayCardTarget::Targets(target) => {
                PlayCardTarget::Targets(cx.resolve_states(target)?)
            }
            TargetOrPlayCardTarget::SkipIfRequired => PlayCardTarget::SkipIfRequired,
            TargetOrPlayCardTarget::First => PlayCardTarget::First,
            TargetOrPlayCardTarget::Random => PlayCardTarget::Random,
        })
    }
}

impl From<Target> for TargetOrPlayCardTarget {
    fn from(value: Target) -> Self {
        TargetOrPlayCardTarget::Targets(value)
    }
}

impl From<&str> for TargetOrPlayCardTarget {
    fn from(value: &str) -> Self {
        match value {
            "skipIfRequired" => TargetOrPlayCardTarget::SkipIfRequired,
            "first" => TargetOrPlayCardTarget::First,
            "random" => TargetOrPlayCardTarget::Random,
            _ => TargetOrPlayCardTarget::SkipIfRequired,
        }
    }
}

// ---------------------------------------------------------------------------
// TS alias `TypedSkillContext<Meta>`: readonly filtering is compile-time only.
// ---------------------------------------------------------------------------
pub type TypedSkillContext = SkillContext;

// ---------------------------------------------------------------------------
// Local helper functions
// ---------------------------------------------------------------------------

fn int_var(variables: &Variables, name: &str) -> Option<i32> {
    match variables.get(name) {
        Some(VariableValue::Int(v)) => Some(*v),
        _ => None,
    }
}

fn clamp_for_state(state: &AnyState, name: &str, value: i32) -> i32 {
    let config: Option<&VariableConfig> = match state {
        AnyState::Character(c) => c.definition.var_configs.get(name),
        AnyState::Entity(e) => e.definition.var_configs.get(name),
        AnyState::Attachment(a) => a.definition.var_configs.get(name),
    };
    match config {
        Some(cfg) => value.clamp(cfg.lower_bound, cfg.upper_bound),
        None => value,
    }
}

fn clean_aura_value(current: Aura, what: Aura) -> Aura {
    if current == Aura::None {
        return current;
    }
    if current == what {
        Aura::None
    } else if current == Aura::CryoDendro {
        if what == Aura::Cryo {
            Aura::Dendro
        } else if what == Aura::Dendro {
            Aura::Cryo
        } else {
            current
        }
    } else {
        current
    }
}

// Re-export useful TS-named helpers for callers of skill_context.rs.
pub use crate::port::draft::engine::contracts::HealKind;
