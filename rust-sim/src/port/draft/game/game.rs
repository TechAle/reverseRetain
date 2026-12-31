//! Draft port of `packages/core/src/game/game.ts`
//! (piovium/genius-invokation).
//!
//! Covers:
//! - initial state construction (`initPlayerState`, legend ordering, ids)
//! - phase loop (`initHands` / `initActives` / `roll` / `action` / `end`)
//! - available action generation and action validation
//! - dice roll, energy/legend consumption, card/skill playing, elemental
//!   tuning, switching, declaring end
//! - error level handling (`strict` / `toleratePreview` / `skipPhase`),
//!   `GameEndInterrupt`, IO error winner flip and `terminate` / `giveUp`
//!
//! Integration gaps carried by the existing `state.rs` shape are called out
//! with `TODO(state-shape)`:
//! - `GameState` has no `data`, `extensions`, `iterators` fields yet.
//! - `PlayerState` has no `initialPile`, `phaseDamageLog`, `phaseReactionLog`.
//! - Engine `resolve_events` consumes event args, so `modifyRoll` /
//!   `modifyActionN` mutations are not propagated back to the caller yet.
#![allow(dead_code)]
#![allow(clippy::too_many_arguments)]

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use serde_json::{json, Value};

use crate::port::attachment::AttachmentDefinition;
use crate::port::character::CharacterDefinition;
use crate::port::entity::{EntityArea, EntityDefinition};
use crate::port::enums::DiceType;
use crate::port::state::{
    AnyState, CharacterState, EntityState, EntryStatus, GameConfig, GameState,
    InsufficientDiceBehavior, PhaseType, PlayerState, PlungingStatus, VariableValue,
};
use crate::port::version::version_lt;

use crate::port::draft::data::registry::{CharacterEntry, GameData};
use crate::port::draft::engine::contracts::{
    self, ActionInfo as EngineActionInfo, BoxFuture, CallerAndInitiativeSkill, ChangeDirection,
    DetailLogType as EngineDetailLogType, EngineError, EventArg, EventArgKind, EventName,
    EventOrRequest, ExposedMutation, LocalBoxFuture, ModifyRollEventArgData, MutatorIo,
    NotifyOptions, PlayerFlag, RemoveEntityReason, ResetDiceReason, SkillArg, SkillInfo, SkillRuntime,
    SkillRuntime as _SkillRuntimeMarker,
};
use crate::port::draft::engine::primitive_operations::{PrimitiveOperations, SwitchActiveOption};
use crate::port::draft::engine::skill_resolver::SkillResolver;
use crate::port::draft::engine::state_mutator::{ImmediateOperations, StateMutator, StateMutatorConfig};
use crate::port::draft::error::GiTcgError;
use crate::port::draft::io::{
    self, Notification, PauseHandler, IoErrorHandler, PlayerIO as _, PlayerStatus, RpcMethod,
};
use crate::port::draft::log::DetailLogger;
use crate::port::draft::skill::ActionValidity;
use crate::port::draft::utils::{self, get_var_int, is_skill_disabled};

use super::action::{ActionInfo, ActionInfoBase};
use super::player::{default_player_config, Player, PlayerConfig};
use super::preview::{generic_modify_action_event_arg, modify_and_preview_with_runtime, ModifiedActionInfo, PreviewOptions};

// ---------------------------------------------------------------------------
// Config / initial state
// ---------------------------------------------------------------------------

/// `DeckConfig extends Deck` from `game.ts`: definition ids for cards and
/// characters, plus `noShuffle`.
#[derive(Clone, Debug, Default)]
pub struct DeckConfig {
    pub cards: Vec<u32>,
    pub characters: Vec<u32>,
    pub no_shuffle: bool,
}

/// Partial `GameConfig` used by `CreateInitialStateConfig` and
/// `mergeGameConfigWithDefault`.
#[derive(Clone, Debug, Default)]
pub struct PartialGameConfig {
    pub initial_dice_count: Option<usize>,
    pub initial_hands_count: Option<usize>,
    pub max_dice_count: Option<usize>,
    pub max_hands_count: Option<usize>,
    pub max_pile_count: Option<usize>,
    pub max_rounds_count: Option<u32>,
    pub max_supports_count: Option<usize>,
    pub max_summons_count: Option<usize>,
    pub adventure_spot_candidates_count: Option<usize>,
    pub public_dice: Option<bool>,
    pub host_who: Option<u8>,
    pub random_element_includes_omni: Option<bool>,
    pub unexpected_insufficient_dice: Option<InsufficientDiceBehavior>,
}

impl PartialGameConfig {
    pub fn from_config(config: &GameConfig) -> Self {
        Self {
            initial_dice_count: Some(config.initial_dice_count),
            initial_hands_count: Some(config.initial_hands_count),
            max_dice_count: Some(config.max_dice_count),
            max_hands_count: Some(config.max_hands_count),
            max_pile_count: Some(config.max_pile_count),
            max_rounds_count: Some(config.max_rounds_count),
            max_supports_count: Some(config.max_supports_count),
            max_summons_count: Some(config.max_summons_count),
            adventure_spot_candidates_count: Some(config.adventure_spot_candidates_count),
            public_dice: Some(config.public_dice),
            host_who: Some(config.host_who),
            random_element_includes_omni: Some(config.random_element_includes_omni),
            unexpected_insufficient_dice: Some(config.unexpected_insufficient_dice),
        }
    }
}

/// `mergeGameConfigWithDefault` from `game.ts`.
pub fn merge_game_config_with_default(config: Option<PartialGameConfig>) -> GameConfig {
    let mut base = GameConfig::default();
    if let Some(c) = config {
        if let Some(v) = c.initial_dice_count { base.initial_dice_count = v; }
        if let Some(v) = c.initial_hands_count { base.initial_hands_count = v; }
        if let Some(v) = c.max_dice_count { base.max_dice_count = v; }
        if let Some(v) = c.max_hands_count { base.max_hands_count = v; }
        if let Some(v) = c.max_pile_count { base.max_pile_count = v; }
        if let Some(v) = c.max_rounds_count { base.max_rounds_count = v; }
        if let Some(v) = c.max_supports_count { base.max_supports_count = v; }
        if let Some(v) = c.max_summons_count { base.max_summons_count = v; }
        if let Some(v) = c.adventure_spot_candidates_count { base.adventure_spot_candidates_count = v; }
        if let Some(v) = c.public_dice { base.public_dice = v; }
        if let Some(v) = c.host_who { base.host_who = v; }
        if let Some(v) = c.random_element_includes_omni { base.random_element_includes_omni = v; }
        if let Some(v) = c.unexpected_insufficient_dice { base.unexpected_insufficient_dice = v; }
    }
    base
}

#[derive(Clone, Debug)]
pub enum VersionBehaviorOrVersion {
    Behavior(crate::port::state::VersionBehavior),
    Version(String),
}

/// `CreateInitialStateConfig` from `game.ts`.
pub struct CreateInitialStateConfig {
    pub version_behavior: Option<VersionBehaviorOrVersion>,
    pub decks: [DeckConfig; 2],
    pub data: GameData,
    pub config: Option<PartialGameConfig>,
}

/// Helper class `IdIter` from `game.ts` (initial id `-500000`, decrements).
struct IdIter {
    id: i64,
}

impl IdIter {
    const INITIAL_ID: i64 = -500000;
    fn new() -> Self {
        Self { id: Self::INITIAL_ID }
    }
    fn next_id(&mut self) -> i64 {
        let value = self.id;
        self.id -= 1;
        value
    }
    fn peek(&self) -> i64 {
        self.id
    }
}

fn initial_variables(
    var_configs: &std::collections::HashMap<String, crate::port::entity::VariableConfig>,
) -> crate::port::state::Variables {
    var_configs
        .iter()
        .map(|(name, cfg)| {
            (
                name.clone(),
                VariableValue::Int(cfg.initial_value),
            )
        })
        .collect()
}

/// `initPlayerState` from `game.ts`.
fn init_player_state(
    who: u8,
    data: &GameData,
    deck: &DeckConfig,
    id_iter: &mut IdIter,
    _game_config: &GameConfig,
) -> Result<PlayerState, GiTcgError> {
    let mut initial_pile: Vec<EntityDefinition> = Vec::new();
    for id in &deck.cards {
        let def = data
            .entities
            .get(id)
            .ok_or_else(|| GiTcgError::data(format!("Unknown card id {id}")))?;
        initial_pile.push(def.clone());
    }
    let mut character_defs: Vec<CharacterDefinition> = Vec::new();
    for id in &deck.characters {
        let def = data
            .characters
            .get(id)
            .ok_or_else(|| GiTcgError::data(format!("Unknown character id {id}")))?;
        character_defs.push(def.clone());
    }
    if !deck.no_shuffle {
        initial_pile = utils::shuffle(&initial_pile);
    }
    // Put legend cards at the front (only scan within initial hand count).
    let initial_hands_count = _game_config.initial_hands_count;
    let mut j = 0usize;
    let mut i = 0usize;
    while i < initial_pile.len() && j < initial_hands_count {
        if initial_pile[i].tags.iter().any(|t| t == "legend") {
            initial_pile.swap(i, j);
            j += 1;
        }
        i += 1;
    }

    let mut characters: Vec<CharacterState> = Vec::new();
    for definition in character_defs {
        let id = id_iter.next_id();
        let variables = initial_variables(&definition.var_configs);
        characters.push(CharacterState {
            id,
            definition,
            entry_status: EntryStatus::Pending,
            entities: Vec::new(),
            variables,
        });
    }
    let mut pile: Vec<EntityState> = Vec::new();
    for definition in initial_pile {
        let id = id_iter.next_id();
        let variables = initial_variables(&definition.var_configs);
        pile.push(EntityState {
            id,
            definition,
            entry_status: EntryStatus::Pending,
            variables,
            attachments: Vec::new(),
        });
    }
    let mut player = PlayerState::new(who, characters, pile);
    // TS sets activeCharacterId = 0 initially (real active is chosen in
    // initActives).
    player.active_character_id = 0;
    // TODO(state-shape): TS also stores `initialPile` on PlayerState (used for
    // IN_INITIAL_PILE query key) and phase logs.
    Ok(player)
}

/// Free-function form of `Game.createInitialState` from `game.ts`.
pub fn create_initial_state(opt: CreateInitialStateConfig) -> Result<GameState, GiTcgError> {
    let config = merge_game_config_with_default(opt.config);
    let behavior = match opt.version_behavior {
        Some(VersionBehaviorOrVersion::Behavior(b)) => b,
        Some(VersionBehaviorOrVersion::Version(v)) => {
            crate::port::state::VersionBehavior::for_version(|a, b| version_lt(a, b), &v)
        }
        None => crate::port::state::VersionBehavior::for_version(
            |a, b| version_lt(a, b),
            crate::port::version::CURRENT_VERSION,
        ),
    };
    // TODO(state-shape): extension initial states (`data.extensions`) have no
    // slot on GameState yet.
    let _ = &opt.data;
    let mut id_iter = IdIter::new();
    let p0 = init_player_state(0, &opt.data, &opt.decks[0], &mut id_iter, &config)?;
    let p1 = init_player_state(1, &opt.data, &opt.decks[1], &mut id_iter, &config)?;
    let _state_id = id_iter.peek();
    Ok(GameState {
        config,
        version_behavior: behavior,
        phase: PhaseType::InitHands,
        prev_phase: None,
        round_number: 0,
        current_turn: 0,
        winner: None,
        players: [p0, p1],
    })
}

// ---------------------------------------------------------------------------
// Game options / shared state
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorLevel {
    Strict,
    ToleratePreview,
    SkipPhase,
}

/// `GameOption` from `game.ts`.
#[derive(Clone, Copy, Debug)]
pub struct GameOption {
    pub error_level: ErrorLevel,
}

impl Default for GameOption {
    fn default() -> Self {
        Self {
            error_level: ErrorLevel::Strict,
        }
    }
}

struct GameShared {
    logger: DetailLogger,
    option: GameOption,
    terminated: bool,
    started: bool,
    players: [Player; 2],
    on_pause: Option<Rc<dyn PauseHandler>>,
    on_io_error: Option<Rc<dyn IoErrorHandler>>,
    termination_error: Option<GiTcgError>,
}

enum FlowError {
    EndInterrupt,
    GiTcg(GiTcgError),
}

impl From<GiTcgError> for FlowError {
    fn from(e: GiTcgError) -> Self {
        FlowError::GiTcg(e)
    }
}

impl From<EngineError> for FlowError {
    fn from(e: EngineError) -> Self {
        FlowError::GiTcg(e.into())
    }
}

// ---------------------------------------------------------------------------
// Mutator IO adapter (Game's rpc* methods)
// ---------------------------------------------------------------------------

struct GameMutatorIo {
    shared: Rc<RefCell<GameShared>>,
}

fn status_for_method(method: Option<RpcMethod>) -> PlayerStatus {
    match method {
        Some(RpcMethod::Action) => PlayerStatus::Acting,
        Some(RpcMethod::ChooseActive) => PlayerStatus::ChoosingActive,
        Some(RpcMethod::SelectCard) => PlayerStatus::SelectingCards,
        Some(RpcMethod::SelectOption) => PlayerStatus::SelectingOptions,
        Some(RpcMethod::RerollDice) => PlayerStatus::Rerolling,
        Some(RpcMethod::SwitchHands) => PlayerStatus::SwitchingHands,
        None => PlayerStatus::Unspecified,
    }
}

fn set_player_status(shared: &Rc<RefCell<GameShared>>, who: u8, method: Option<RpcMethod>) {
    let status = status_for_method(method);
    let ios: Vec<Rc<dyn io::PlayerIO>> = {
        let mut s = shared.borrow_mut();
        if let Some(player) = s.players.get_mut(who as usize) {
            player.set_status(status);
        }
        s.players.iter().map(|p| p.io.clone()).collect()
    };
    let notification = Notification {
        mutation: vec![json!({
            "$case": "playerStatusChange",
            "who": who,
            "status": status.as_str(),
        })],
        state: Value::Null,
    };
    for player_io in ios {
        player_io.notify(&notification);
    }
}

async fn rpc_shared(
    shared: Rc<RefCell<GameShared>>,
    who: u8,
    method: RpcMethod,
    request: Value,
) -> Result<Value, EngineError> {
    let io = {
        let s = shared.borrow();
        if s.terminated {
            return Err(EngineError::core("Game has been terminated"));
        }
        s.players
            .get(who as usize)
            .ok_or_else(|| EngineError::io(who, "Invalid player"))?
            .io
            .clone()
    };
    set_player_status(&shared, who, Some(method));
    let response = io.rpc(method, request).await;
    set_player_status(&shared, who, None);
    match response {
        Ok(value) => {
            if let Err(msg) = io::verify_rpc_response(method, &value) {
                return Err(EngineError::IoError { who, message: msg });
            }
            Ok(value)
        }
        Err(e) => Err(EngineError::IoError {
            who,
            message: e.to_string(),
        }),
    }
}

impl MutatorIo for GameMutatorIo {
    fn how_to_switch_hands(&self, who: u8) -> BoxFuture<Result<Vec<i64>, EngineError>> {
        let shared = self.shared.clone();
        Box::pin(async move {
            let value = rpc_shared(shared, who, RpcMethod::SwitchHands, json!({})).await?;
            let ids: Vec<i64> = value
                .get("removedHandIds")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(Value::as_i64).collect())
                .unwrap_or_default();
            Ok(ids)
        })
    }

    fn how_to_reroll(&self, who: u8) -> BoxFuture<Result<Vec<i32>, EngineError>> {
        let shared = self.shared.clone();
        Box::pin(async move {
            let value = rpc_shared(shared, who, RpcMethod::RerollDice, json!({})).await?;
            let dice: Vec<i32> = value
                .get("diceToReroll")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_i64().map(|n| n as i32))
                        .collect()
                })
                .unwrap_or_default();
            Ok(dice)
        })
    }

    fn how_to_select_card(
        &self,
        who: u8,
        cards: Vec<u32>,
    ) -> BoxFuture<Result<u32, EngineError>> {
        let shared = self.shared.clone();
        Box::pin(async move {
            let value = rpc_shared(
                shared,
                who,
                RpcMethod::SelectCard,
                json!({ "candidateDefinitionIds": cards }),
            )
            .await?;
            let selected = value
                .get("selectedDefinitionId")
                .and_then(Value::as_u64)
                .ok_or_else(|| EngineError::io(who, "Selected card not in candidates"))?
                as u32;
            if !cards.contains(&selected) {
                return Err(EngineError::IoError {
                    who,
                    message: "Selected card not in candidates".to_string(),
                });
            }
            Ok(selected)
        })
    }

    fn how_to_select_option(
        &self,
        who: u8,
        prompt: String,
        options: Vec<contracts::SelectOption>,
    ) -> BoxFuture<Result<usize, EngineError>> {
        let shared = self.shared.clone();
        Box::pin(async move {
            let options_json: Vec<Value> = options
                .iter()
                .map(|o| {
                    json!({
                        "key": o.key,
                        "text": o.text,
                        "image": o.image,
                        "title": o.title,
                        "uiType": o.ui_type,
                    })
                })
                .collect();
            let value = rpc_shared(
                shared,
                who,
                RpcMethod::SelectOption,
                json!({ "prompt": prompt, "options": options_json }),
            )
            .await?;
            let index = value
                .get("selectedIndex")
                .and_then(Value::as_u64)
                .ok_or_else(|| EngineError::io(who, "Selected option not in candidates"))?
                as usize;
            if index >= options.len() {
                return Err(EngineError::IoError {
                    who,
                    message: "Selected option not in candidates".to_string(),
                });
            }
            Ok(index)
        })
    }

    fn how_to_choose_active(
        &self,
        who: u8,
        candidates: Vec<i64>,
    ) -> BoxFuture<Result<i64, EngineError>> {
        let shared = self.shared.clone();
        Box::pin(async move {
            let value = rpc_shared(
                shared,
                who,
                RpcMethod::ChooseActive,
                json!({ "candidateIds": candidates }),
            )
            .await?;
            let active_id = value
                .get("activeCharacterId")
                .and_then(Value::as_i64)
                .ok_or_else(|| EngineError::io(who, "Invalid active character id"))?;
            if !candidates.contains(&active_id) {
                return Err(EngineError::IoError {
                    who,
                    message: format!("Invalid active character id {active_id}"),
                });
            }
            Ok(active_id)
        })
    }
}

// ---------------------------------------------------------------------------
// Game
// ---------------------------------------------------------------------------

pub struct Game {
    shared: Rc<RefCell<GameShared>>,
    mutator: StateMutator,
}

impl Game {
    /// `constructor(initialState, option)` from `game.ts`.
    pub fn new(initial_state: GameState, option: Option<GameOption>) -> Self {
        Self::with_runtime(initial_state, option, Rc::new(contracts::EmptySkillRuntime))
    }

    /// Runtime-aware constructor (the TS constructor reads definitions off
    /// `initialState.data`; the ported state does not carry data yet).
    pub fn with_runtime(
        initial_state: GameState,
        option: Option<GameOption>,
        runtime: Rc<dyn SkillRuntime>,
    ) -> Self {
        let option = option.unwrap_or_default();
        let logger = DetailLogger::new();
        let shared = Rc::new(RefCell::new(GameShared {
            logger: logger.clone(),
            option,
            terminated: false,
            started: false,
            players: [Player::new(), Player::new()],
            on_pause: None,
            on_io_error: None,
            termination_error: None,
        }));
        let logger_trait: Rc<dyn contracts::DetailLogger> = Rc::new(logger);
        let shared_notify = shared.clone();
        let shared_pause = shared.clone();
        let io_adapter = Rc::new(GameMutatorIo {
            shared: shared.clone(),
        });
        let config = StateMutatorConfig {
            logger: Some(logger_trait),
            on_notify: Rc::new(move |notification| {
                handle_state_notification(&shared_notify, notification);
            }),
            on_pause: Rc::new(move |update| {
                let shared = shared_pause.clone();
                Box::pin(async move {
                    let handler = { shared.borrow().on_pause.clone() };
                    if let Some(handler) = handler {
                        let state = update.state;
                        let mutations = update.state_mutations;
                        let can_resume = update.can_resume;
                        if let Err(e) = handler.on_pause(state, mutations, can_resume).await {
                            {
                                let mut s = shared.borrow_mut();
                                s.termination_error = Some(e.clone());
                                s.terminated = true;
                            }
                            return Err(e.into());
                        }
                    }
                    Ok(())
                })
            }),
            io: Some(io_adapter),
            runtime,
        };
        let mutator = StateMutator::new(initial_state, config);
        Self { shared, mutator }
    }

    /// `Game.createInitialState(opt)`.
    pub fn create_initial_state(opt: CreateInitialStateConfig) -> Result<GameState, GiTcgError> {
        create_initial_state(opt)
    }

    pub fn config(&self) -> GameConfig {
        self.mutator.state().config
    }

    pub fn detail_log(&self) -> Vec<crate::port::draft::log::DetailLogEntry> {
        self.shared.borrow().logger.get_logs()
    }

    pub fn logger(&self) -> DetailLogger {
        self.shared.borrow().logger.clone()
    }

    pub fn state(&self) -> GameState {
        self.mutator.state()
    }

    pub fn runtime(&self) -> Rc<dyn SkillRuntime> {
        self.mutator.runtime()
    }

    pub fn option(&self) -> GameOption {
        self.shared.borrow().option
    }

    pub fn is_terminated(&self) -> bool {
        self.shared.borrow().terminated
    }

    /// Access a player's config. Use `set_player_io` / `player_config_mut` to
    /// configure IO and flags.
    pub fn player_config(&self, who: u8) -> PlayerConfig {
        self.shared.borrow().players[who as usize].config
    }

    pub fn set_player_config(&self, who: u8, config: PlayerConfig) {
        self.shared.borrow_mut().players[who as usize].config = config;
    }

    pub fn set_player_io(&self, who: u8, io: Rc<dyn io::PlayerIO>) {
        self.shared.borrow_mut().players[who as usize].io = io;
    }

    pub fn set_on_pause(&mut self, handler: Option<Rc<dyn PauseHandler>>) {
        self.shared.borrow_mut().on_pause = handler;
    }

    pub fn set_on_io_error(&mut self, handler: Option<Rc<dyn IoErrorHandler>>) {
        self.shared.borrow_mut().on_io_error = handler;
    }

    /// `mutate(mutation)` from `game.ts`.
    pub fn mutate(&mut self, mutation: contracts::Mutation) -> Result<(), GiTcgError> {
        if !self.shared.borrow().terminated {
            self.mutator.mutate(mutation).map_err(GiTcgError::from)?;
        }
        Ok(())
    }

    /// `query(who, query)` from `game.ts`.
    pub fn query(
        &self,
        who: u8,
        query: &dyn crate::port::draft::query::IQuery,
    ) -> Result<Vec<AnyState>, GiTcgError> {
        crate::port::draft::query::runtime::runQuery(&self.state(), who, query)
            .map_err(|e| GiTcgError::core_internal(e.to_string()))
    }

    fn log(&self, ty: crate::port::draft::log::DetailLogType, msg: impl Into<String>) {
        self.shared.borrow().logger.log(ty, msg);
    }

    fn sub_log(
        &self,
        ty: crate::port::draft::log::DetailLogType,
        msg: impl Into<String>,
    ) -> crate::port::draft::log::DetailSubLogger {
        self.shared.borrow().logger.sub_log(ty, msg)
    }

    fn logger_guard(&self, ty: EngineDetailLogType, msg: &str) {
        self.mutator
            .log(ty, msg);
    }

    fn interrupt_if_game_ended(&self) -> Result<(), FlowError> {
        if self.state().phase == PhaseType::GameEnd {
            Err(FlowError::EndInterrupt)
        } else {
            Ok(())
        }
    }

    async fn notify_and_pause(&self, options: NotifyOptions) -> Result<(), GiTcgError> {
        self.mutator
            .notify_and_pause(options)
            .await
            .map_err(GiTcgError::from)?;
        Ok(())
    }

    /// `start()` from `game.ts`.
    pub async fn start(&mut self) -> Result<Option<u8>, GiTcgError> {
        if self.shared.borrow().started {
            return Err(GiTcgError::core_internal(
                "Game already started. Please use a new Game instance instead of start multiple time.",
            ));
        }
        {
            let mut s = self.shared.borrow_mut();
            s.started = true;
            s.logger.clear_logs();
        }
        self.notify_and_pause(NotifyOptions {
            force: true,
            can_resume: Some(true),
            exposed_mutations: Vec::new(),
        })
        .await?;

        while !self.shared.borrow().terminated {
            let current_phase = self.state().phase;
            let phase_result = match current_phase {
                PhaseType::InitHands => self.init_hands().await,
                PhaseType::InitActives => self.init_actives().await,
                PhaseType::Roll => self.roll_phase().await,
                PhaseType::Action => self.action_phase().await,
                PhaseType::End => self.end_phase().await,
                PhaseType::GameEnd => Ok(PhaseType::GameEnd),
            };
            let new_phase = match phase_result {
                Ok(p) => p,
                Err(FlowError::EndInterrupt) => {
                    let winner = self.state().winner;
                    return self.got_winner(winner).await;
                }
                Err(FlowError::GiTcg(e)) => {
                    if e.is_io_error() {
                        let who = e.who.unwrap_or(0);
                        let handler = self.shared.borrow().on_io_error.clone();
                        if let Some(h) = handler {
                            h.handle(&e);
                        }
                        return self.got_winner(Some(utils::flip(who))).await;
                    }
                    let error_level = self.shared.borrow().option.error_level;
                    if error_level == ErrorLevel::SkipPhase {
                        self.state().phase
                    } else {
                        return Err(e);
                    }
                }
            };
            if self.state().phase == PhaseType::GameEnd {
                let winner = self.state().winner;
                return self.got_winner(winner).await;
            }
            let has_change = self.state().phase != new_phase;
            self.mutate(contracts::Mutation::ChangePhase {
                has_change,
                new_phase,
            })?;
            self.mutate(contracts::Mutation::ClearRemovedEntities)?;
            self.mutate(contracts::Mutation::ClearPhaseLogs)?;
            self.notify_and_pause(NotifyOptions {
                can_resume: Some(true),
                ..Default::default()
            })
            .await?;
        }
        let err = self.shared.borrow().termination_error.clone();
        Err(err.unwrap_or_else(|| GiTcgError::core_internal("Game has been terminated")))
    }

    /// `giveUp(who)` from `game.ts`.
    pub async fn give_up(&mut self, who: u8) -> Result<Option<u8>, GiTcgError> {
        self.got_winner(Some(utils::flip(who))).await
    }

    /// `gotWinner(winner)` from `game.ts`.
    async fn got_winner(&mut self, winner: Option<u8>) -> Result<Option<u8>, GiTcgError> {
        if self.state().phase != PhaseType::GameEnd {
            self.mutate(contracts::Mutation::ChangePhase {
                has_change: true,
                new_phase: PhaseType::GameEnd,
            })?;
            if let Some(w) = winner {
                if Some(w) != self.state().winner {
                    self.mutate(contracts::Mutation::SetWinner { winner: w })?;
                }
            }
            self.notify_and_pause(NotifyOptions::default()).await?;
        }
        {
            let mut s = self.shared.borrow_mut();
            if !s.terminated {
                s.terminated = true;
            }
        }
        Ok(winner)
    }

    /// `terminate()` from `game.ts`.
    pub fn terminate(&mut self) {
        let mut s = self.shared.borrow_mut();
        s.termination_error = Some(GiTcgError::core_internal("User call terminate."));
        s.terminated = true;
    }

    // -----------------------------------------------------------------------
    // Phase handlers
    // -----------------------------------------------------------------------

    /// Draw cards via a fresh PrimitiveOperations batch and resolve events.
    async fn im_draw_cards(&mut self, who: u8, count: i32) -> Result<(), FlowError> {
        let ops = PrimitiveOperations::new(self.mutator.clone(), contracts::ResolutionMode::Normal);
        ops.draw_cards(who, count).map_err(EngineError::from)?;
        let result = ops.finish_events().map_err(EngineError::from)?;
        let mut resolver = SkillResolver::new(self.mutator.clone(), contracts::ResolutionMode::Normal);
        resolver
            .resolve_events(result.events_to_resolve)
            .await
            .map_err(EngineError::from)?;
        self.interrupt_if_game_ended()
    }

    async fn im_switch_active(
        &mut self,
        who: u8,
        target: &CharacterState,
        fast: Option<bool>,
    ) -> Result<(), FlowError> {
        let ops = PrimitiveOperations::new(self.mutator.clone(), contracts::ResolutionMode::Normal);
        ops.switch_active(
            who,
            target,
            SwitchActiveOption {
                fast,
                ..Default::default()
            },
        )
        .map_err(EngineError::from)?;
        let result = ops.finish_events().map_err(EngineError::from)?;
        let mut resolver = SkillResolver::new(self.mutator.clone(), contracts::ResolutionMode::Normal);
        resolver
            .resolve_events(result.events_to_resolve)
            .await
            .map_err(EngineError::from)?;
        self.interrupt_if_game_ended()
    }

    /// `initHands` phase.
    async fn init_hands(&mut self) -> Result<PhaseType, FlowError> {
        let _guard = self.sub_log(
            crate::port::draft::log::DetailLogType::Phase,
            "In initHands phase:",
        );
        let count = self.config().initial_hands_count as i32;
        for who in [0u8, 1u8] {
            self.im_draw_cards(who, count).await?;
        }
        self.notify_and_pause(NotifyOptions::default()).await?;
        let im_ops = self.mutator.create_immediate_operations(contracts::ResolutionMode::Normal);
        let mut resolver = SkillResolver::new(self.mutator.clone(), contracts::ResolutionMode::Normal);
        im_ops
            .switch_hands(&[0, 1], &mut resolver)
            .await
            .map_err(EngineError::from)?;
        Ok(PhaseType::InitActives)
    }

    /// `initActives` phase.
    async fn init_actives(&mut self) -> Result<PhaseType, FlowError> {
        let _guard = self.sub_log(
            crate::port::draft::log::DetailLogType::Phase,
            "In initActive phase:",
        );
        let im_ops = self.mutator.create_immediate_operations(contracts::ResolutionMode::Normal);
        let mut resolver = SkillResolver::new(self.mutator.clone(), contracts::ResolutionMode::Normal);
        let choices = im_ops
            .choose_active(&[0, 1], &mut resolver)
            .await
            .map_err(EngineError::from)?;
        if choices.len() < 2 {
            return Err(GiTcgError::core_internal("chooseActive returned not enough choices").into());
        }
        self.im_switch_active(0, &choices[0], None).await?;
        self.im_switch_active(1, &choices[1], None).await?;
        self.mutate(contracts::Mutation::StepRound)?;
        Ok(PhaseType::Roll)
    }

    /// `rollPhase`.
    async fn roll_phase(&mut self) -> Result<PhaseType, FlowError> {
        let round = self.state().round_number;
        let _guard = self.sub_log(
            crate::port::draft::log::DetailLogType::Phase,
            format!("In roll phase (round {round}):"),
        );
        self.resolve_event(
            EventName::OnRoundBegin,
            EventArg::plain(&self.state()),
        )
        .await?;
        // modifyRoll events
        let mut roll_params: Vec<(Vec<DiceType>, i32)> = Vec::new();
        for who in [0u8, 1u8] {
            let data = ModifyRollEventArgData {
                who,
                fixed_dice: Vec::new(),
                extra_reroll_count: 0,
                log: String::new(),
            };
            let arg = EventArg::new(&self.state(), EventArgKind::ModifyRoll(data));
            // TODO(event-mutation): engine EventArg mutations are not returned.
            self.resolve_event(EventName::ModifyRoll, arg).await?;
            let data = ModifyRollEventArgData {
                who,
                fixed_dice: Vec::new(),
                extra_reroll_count: 0,
                log: String::new(),
            };
            roll_params.push((data.fixed_dice, 1 + data.extra_reroll_count));
        }

        let config = self.config();
        for who in [0u8, 1u8] {
            let (fixed, count) = roll_params[who as usize].clone();
            let (always_omni, _) = {
                let s = self.shared.borrow();
                (s.players[who as usize].config.always_omni, ())
            };
            let state = self.state();
            let random_count = (config.initial_dice_count as i32 - fixed.len() as i32).max(0);
            let mut dice = fixed;
            dice.extend(self.mutator.random_dice(random_count, always_omni));
            let sorted = utils::sort_dice(&state.players[who as usize], &dice);
            self.mutate(contracts::Mutation::ResetDice {
                who,
                value: sorted,
                reason: ResetDiceReason::Roll,
                conversion_target_hint: None,
            })?;
            self.notify_one(who, None);
            let im_ops = self.mutator.create_immediate_operations(contracts::ResolutionMode::Normal);
            let mut resolver =
                SkillResolver::new(self.mutator.clone(), contracts::ResolutionMode::Normal);
            im_ops
                .reroll(who, count, &mut resolver)
                .await
                .map_err(EngineError::from)?;
            self.interrupt_if_game_ended()?;
        }
        Ok(PhaseType::Action)
    }

    /// `actionPhase`.
    async fn action_phase(&mut self) -> Result<PhaseType, FlowError> {
        let snapshot = self.state();
        if snapshot.prev_phase == Some(PhaseType::Roll) {
            if snapshot.round_number == 1 {
                let ops = PrimitiveOperations::new(
                    self.mutator.clone(),
                    contracts::ResolutionMode::Normal,
                );
                ops.settle_entry(true).map_err(EngineError::from)?;
                let result = ops.finish_events().map_err(EngineError::from)?;
                let mut resolver =
                    SkillResolver::new(self.mutator.clone(), contracts::ResolutionMode::Normal);
                resolver
                    .resolve_events(result.events_to_resolve)
                    .await
                    .map_err(EngineError::from)?;
                self.interrupt_if_game_ended()?;
            }
            self.resolve_event(
                EventName::OnActionPhase,
                EventArg::plain(&self.state()),
            )
            .await?;
        }
        let who = self.state().current_turn;
        let player = {
            let s = self.state();
            s.players[who as usize].clone()
        };
        let active_idx = utils::get_active_character_index(&player)?;
        let active_ch = player.characters[active_idx].clone();
        if player.declared_end {
            self.mutate(contracts::Mutation::SwitchTurn)?;
        } else if player.skip_next_turn {
            self.mutate(contracts::Mutation::SetPlayerFlag {
                who,
                flag_name: PlayerFlag::SkipNextTurn,
                value: false,
            })?;
            self.mutate(contracts::Mutation::SwitchTurn)?;
        } else {
            let round = self.state().round_number;
            let turn = self.state().current_turn;
            let _guard = self.sub_log(
                crate::port::draft::log::DetailLogType::Phase,
                format!("In action phase (round {round}, turn {turn}):"),
            );
            self.resolve_event(
                EventName::OnBeforeAction,
                EventArg::player(&self.state(), who),
            )
            .await?;
            let can_charged = self.state().players[who as usize].dice.len() % 2 == 0;
            self.mutate(contracts::Mutation::SetPlayerFlag {
                who,
                flag_name: PlayerFlag::CanCharged,
                value: can_charged,
            })?;
            self.mutate(contracts::Mutation::ClearPhaseLogs)?;

            let replacement_arg = EventArg::player(&self.state(), who);
            let mut resolver =
                SkillResolver::new(self.mutator.clone(), contracts::ResolutionMode::Normal);
            let replacement_skill = resolver
                .find_replacement_skill(&replacement_arg)
                .map_err(EngineError::from)?;
            if let Some(skill_info) = replacement_skill {
                self.logger_guard(
                    EngineDetailLogType::Other,
                    &format!(
                        "Found replaced action from {}",
                        skill_info.caller.stringify()
                    ),
                );
                self.resolve_skill(skill_info, &mut SkillArg::Event(replacement_arg))
                    .await?;
                self.mutate(contracts::Mutation::SwitchTurn)?;
            } else {
                let actions = self.available_actions().await?;
                let actions_json: Vec<Value> = actions
                    .iter()
                    .map(|a| io::expose_action(&a.action.to_engine_action()))
                    .collect();
                let response = rpc_shared(
                    self.shared.clone(),
                    who,
                    RpcMethod::Action,
                    json!({ "action": actions_json }),
                )
                .await
                .map_err(EngineError::from)?;
                let chosen_index = response
                    .get("chosenActionIndex")
                    .and_then(Value::as_i64)
                    .ok_or_else(|| GiTcgError::io(who, "Invalid response of action: no chosenActionIndex"))?;
                if chosen_index < 0 || chosen_index as usize >= actions.len() {
                    return Err(GiTcgError::io(who, "User chosen index out of range").into());
                }
                let action_info = actions[chosen_index as usize].clone();
                if action_info.action.validity != ActionValidity::Valid {
                    return Err(GiTcgError::io(
                        who,
                        format!(
                            "User-selected action is invalid: {:?}",
                            action_info.action.validity
                        ),
                    )
                    .into());
                }
                let used_dice: Vec<DiceType> = response
                    .get("usedDice")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_i64)
                            .map(|n| contracts::dice_from_i32(n as i32))
                            .collect()
                    })
                    .unwrap_or_default();
                // First pass check dice existence (errors are player IO errors).
                let mut selected_dice: Vec<i32> =
                    self.state().players[who as usize].dice.clone();
                for ty in &used_dice {
                    let raw = contracts::dice_to_i32(*ty);
                    if let Some(idx) = selected_dice.iter().position(|d| *d == raw) {
                        selected_dice.remove(idx);
                    } else {
                        return Err(GiTcgError::io(
                            who,
                            format!("Selected dice {raw} doesn't found in player"),
                        )
                        .into());
                    }
                }

                for event_name in [
                    EventName::ModifyAction0,
                    EventName::ModifyAction1,
                    EventName::ModifyAction2,
                    EventName::ModifyAction3,
                    EventName::ModifyAction4,
                ] {
                    self.resolve_event(event_name, action_info.event_arg.clone())
                        .await?;
                }

                // Validate dice requirement after action modifications.
                if !utils::check_dice(&action_info.action.cost, &used_dice) {
                    return Err(GiTcgError::io(
                        who,
                        format!(
                            "Selected dice doesn't meet requirement:\nRequired: {:?}, selected: {:?}",
                            action_info.action.cost, used_dice
                        ),
                    )
                    .into());
                }
                let allow_tuning_any_dice = self.player_config(who).allow_tuning_any_dice;
                if !allow_tuning_any_dice {
                    if let ActionInfoBase::ElementalTuning { result, .. } = &action_info.action.base {
                        if let Some(first) = used_dice.first() {
                            if *first == DiceType::Omni || first == result {
                                return Err(GiTcgError::io(
                                    who,
                                    "Elemental tuning cannot use omni dice or active character's element",
                                )
                                .into());
                            }
                        }
                    }
                }

                // Second pass: consume dice with configured fallback behavior.
                let mut operating_dice: Vec<i32> =
                    self.state().players[who as usize].dice.clone();
                let mut should_consume_dice = true;
                let mut skip_action = false;
                for ty in &used_dice {
                    let raw = contracts::dice_to_i32(*ty);
                    if let Some(idx) = operating_dice.iter().position(|d| *d == raw) {
                        operating_dice.remove(idx);
                    } else {
                        match self.config().unexpected_insufficient_dice {
                            InsufficientDiceBehavior::Throw => {
                                return Err(GiTcgError::core_conflict(format!(
                                    "Due to action modification, selected dice {raw} doesn't found in player {who}. Current dice: {:?}",
                                    self.state().players[who as usize].dice
                                ))
                                .into());
                            }
                            behavior => {
                                self.logger_guard(
                                    EngineDetailLogType::Other,
                                    &format!(
                                        "Selected dice {:?} were consumed during action modification; applying unexpectedInsufficientDice: {:?}",
                                        used_dice, behavior
                                    ),
                                );
                                should_consume_dice = false;
                                skip_action = behavior == InsufficientDiceBehavior::SkipAction;
                                break;
                            }
                        }
                    }
                }
                if should_consume_dice {
                    self.mutate(contracts::Mutation::ResetDice {
                        who,
                        value: operating_dice
                            .iter()
                            .map(|d| contracts::dice_from_i32(*d))
                            .collect(),
                        reason: ResetDiceReason::Consume,
                        conversion_target_hint: None,
                    })?;
                    let active_ch_now = {
                        let state = self.state();
                        let player = &state.players[who as usize];
                        let idx = utils::get_active_character_index(player)?;
                        player.characters[idx].clone()
                    };
                    let energy = utils::get_energy_status(&action_info.action.cost, &active_ch_now);
                    if energy.required_energy > 0 {
                        if energy.current_energy < energy.required_energy {
                            return Err(GiTcgError::io(
                                who,
                                "Active character does not have enough energy",
                            )
                            .into());
                        }
                        self.mutate(contracts::Mutation::ModifyEntityVar {
                            state: AnyState::Character(active_ch_now),
                            var_name: energy.energy_name.clone(),
                            old_value: 0,
                            value: energy.current_energy - energy.required_energy,
                            direction: Some(ChangeDirection::Decrease),
                        })?;
                    }
                    let required_legend = action_info
                        .action
                        .cost
                        .get(&DiceType::Legend)
                        .copied()
                        .unwrap_or(0);
                    if required_legend > 0 {
                        if self.state().players[who as usize].legend_used {
                            return Err(GiTcgError::io(
                                who,
                                "Player has already used legend",
                            )
                            .into());
                        }
                        self.mutate(contracts::Mutation::SetPlayerFlag {
                            who,
                            flag_name: PlayerFlag::LegendUsed,
                            value: true,
                        })?;
                    }
                }

                if !skip_action {
                    match &action_info.action.base {
                        ActionInfoBase::UseSkill { skill, targets, .. } => {
                            let caller_area =
                                utils::get_entity_area(&self.state(), active_ch.id)?;
                            self.resolve_event(
                                EventName::OnBeforeUseSkill,
                                EventArg::use_skill(
                                    &self.state(),
                                    caller_area.clone(),
                                    skill.clone(),
                                ),
                            )
                            .await?;
                            self.resolve_skill(
                                skill.clone(),
                                &mut SkillArg::Initiative(contracts::InitiativeSkillEventArg {
                                    targets: targets.clone(),
                                }),
                            )
                            .await?;
                            self.resolve_event(
                                EventName::OnUseSkill,
                                EventArg::use_skill(&self.state(), caller_area, skill.clone()),
                            )
                            .await?;
                        }
                        ActionInfoBase::PlayCard {
                            skill,
                            targets,
                            will_be_effectless,
                            ..
                        } => {
                            let card = match &skill.caller {
                                AnyState::Entity(e) => e.clone(),
                                _ => {
                                    return Err(GiTcgError::core_internal(
                                        "PlayCard skill caller is not an entity",
                                    )
                                    .into())
                                }
                            };
                            let play_info = match action_info.action.to_engine_action() {
                                EngineActionInfo::PlayCard(info) => info,
                                _ => unreachable!(),
                            };
                            self.resolve_event(
                                EventName::OnBeforePlayCard,
                                EventArg::play_card(&self.state(), play_info.clone()),
                            )
                            .await?;
                            if *will_be_effectless {
                                self.mutate(contracts::Mutation::RemoveEntity {
                                    from: EntityArea::Hands {
                                        who,
                                        card_id: card.id as u32,
                                    },
                                    old_state: AnyState::Entity(card.clone()),
                                    reason: RemoveEntityReason::EventCardPlayNoEffect,
                                })?;
                            } else {
                                self.resolve_skill(
                                    skill.clone(),
                                    &mut SkillArg::Initiative(
                                        contracts::InitiativeSkillEventArg {
                                            targets: targets.clone(),
                                        },
                                    ),
                                )
                                .await?;
                            }
                            self.resolve_event(
                                EventName::OnPlayCard,
                                EventArg::play_card(&self.state(), play_info),
                            )
                            .await?;
                        }
                        ActionInfoBase::SwitchActive { to, .. } => {
                            self.im_switch_active(who, to, Some(action_info.action.fast))
                                .await?;
                        }
                        ActionInfoBase::ElementalTuning { card, result, .. } => {
                            let dispose_arg = EventArg::dispose(
                                &self.state(),
                                AnyState::Entity(card.clone()),
                                RemoveEntityReason::ElementalTuning,
                                EntityArea::Hands {
                                    who,
                                    card_id: card.id as u32,
                                },
                                None,
                            );
                            self.mutate(contracts::Mutation::RemoveEntity {
                                from: EntityArea::Hands {
                                    who,
                                    card_id: card.id as u32,
                                },
                                old_state: AnyState::Entity(card.clone()),
                                reason: RemoveEntityReason::ElementalTuning,
                            })?;
                            let player_now = self.state().players[who as usize].clone();
                            let mut current_dice: Vec<DiceType> = player_now
                                .dice
                                .iter()
                                .map(|d| contracts::dice_from_i32(*d))
                                .collect();
                            current_dice.push(*result);
                            let sorted = utils::sort_dice(&player_now, &current_dice);
                            self.mutate(contracts::Mutation::ResetDice {
                                who,
                                value: sorted,
                                reason: ResetDiceReason::ElementalTuning,
                                conversion_target_hint: Some(*result),
                            })?;
                            self.resolve_event(EventName::OnDispose, dispose_arg).await?;
                        }
                        ActionInfoBase::DeclareEnd { .. } => {
                            self.mutate(contracts::Mutation::SetPlayerFlag {
                                who,
                                flag_name: PlayerFlag::DeclaredEnd,
                                value: true,
                            })?;
                            self.resolve_event(
                                EventName::OnDeclareEnd,
                                EventArg::player(&self.state(), who),
                            )
                            .await?;
                        }
                    }
                    self.resolve_event(
                        EventName::OnAction,
                        EventArg::new(
                            &self.state(),
                            EventArgKind::Action {
                                who,
                                action: action_info.action.to_engine_action(),
                            },
                        ),
                    )
                    .await?;
                }
                if !action_info.action.fast {
                    self.mutate(contracts::Mutation::SwitchTurn)?;
                }
            }
        }
        let state = self.state();
        if state.players[0].declared_end && state.players[1].declared_end {
            for w in [0u8, 1u8] {
                self.mutate(contracts::Mutation::SetPlayerFlag {
                    who: w,
                    flag_name: PlayerFlag::DeclaredEnd,
                    value: false,
                })?;
            }
            Ok(PhaseType::End)
        } else {
            Ok(PhaseType::Action)
        }
    }

    /// `endPhase`.
    async fn end_phase(&mut self) -> Result<PhaseType, FlowError> {
        let round = self.state().round_number;
        let turn = self.state().current_turn;
        let _guard = self.sub_log(
            crate::port::draft::log::DetailLogType::Phase,
            format!("In end phase (round {round}, turn {turn}):"),
        );
        self.resolve_event(EventName::OnEndPhase, EventArg::plain(&self.state()))
            .await?;
        let current_turn = self.state().current_turn;
        for who in [current_turn, utils::flip(current_turn)] {
            self.im_draw_cards(who, 2).await?;
        }
        self.resolve_event(EventName::OnRoundEnd, EventArg::plain(&self.state()))
            .await?;
        for who in [0u8, 1u8] {
            self.mutate(contracts::Mutation::SetPlungingStatus {
                who,
                value: PlungingStatus::None,
            })?;
            self.mutate(contracts::Mutation::SetPlayerFlag {
                who,
                flag_name: PlayerFlag::HasDefeated,
                value: false,
            })?;
        }
        self.mutate(contracts::Mutation::ClearRoundLogs)?;
        self.mutate(contracts::Mutation::StepRound)?;
        if self.state().round_number >= self.config().max_rounds_count {
            Ok(PhaseType::GameEnd)
        } else {
            Ok(PhaseType::Roll)
        }
    }

    // -----------------------------------------------------------------------
    // Actions
    // -----------------------------------------------------------------------

    /// `availableActions()` from `game.ts`.
    pub async fn available_actions(&mut self) -> Result<Vec<ModifiedActionInfo>, GiTcgError> {
        let state = self.state();
        let who = state.current_turn;
        let player = state.players[who as usize].clone();
        let active_idx = utils::get_active_character_index(&player)?;
        let active_ch = player.characters[active_idx].clone();
        let runtime = self.mutator.runtime();
        let mut result: Vec<ActionInfo> = Vec::new();

        // Skills
        let skill_disabled = is_skill_disabled(&active_ch);
        let mut skill_sources: Vec<CallerAndInitiativeSkill> =
            runtime.initiative_skills_of_player(&player, false);
        // Also include initiative skills attached to entities? The runtime
        // implementation is responsible for the active character's entities.
        for CallerAndInitiativeSkill { caller, skill } in skill_sources.drain(..) {
            let Some(cfg) = skill.initiative_skill_config.clone() else {
                continue;
            };
            let skill_info = std::sync::Arc::new(SkillInfo {
                caller,
                definition: skill.clone(),
                request_by: None,
            });
            let make_base = || ActionInfo {
                base: ActionInfoBase::UseSkill {
                    who,
                    skill: skill_info.clone(),
                    targets: Vec::new(),
                },
                original_cost: cfg.required_cost.clone(),
                cost: cfg.required_cost.clone(),
                original_fast: cfg.should_fast,
                fast: cfg.should_fast,
                validity: ActionValidity::Valid,
                auto_selected_dice: Vec::new(),
                main_damage_target_id: None,
                preview: Vec::new(),
                log: None,
            };
            if skill_disabled {
                let mut a = make_base();
                a.validity = ActionValidity::Disabled;
                result.push(a);
                continue;
            }
            let ops = self
                .mutator
                .create_query_operations(contracts::ResolutionMode::Normal);
            let all_targets = (cfg.get_target)(&ops, &skill_info).map_err(GiTcgError::from)?;
            if all_targets.is_empty() {
                let mut a = make_base();
                a.validity = ActionValidity::NoTarget;
                result.push(a);
                continue;
            }
            for arg in all_targets {
                let mut filter_arg = SkillArg::Initiative(arg.clone());
                let passes = (skill_info.definition.filter)(
                    &self
                        .mutator
                        .create_query_operations(contracts::ResolutionMode::Normal),
                    &skill_info,
                    &mut filter_arg,
                )
                .map_err(GiTcgError::from)?;
                if !passes {
                    let mut a = make_base();
                    a.validity = ActionValidity::ConditionNotMet;
                    result.push(a);
                    continue;
                }
                let mut a = make_base();
                if let ActionInfoBase::UseSkill { targets, .. } = &mut a.base {
                    *targets = arg.targets;
                }
                a.validity = ActionValidity::Valid;
                result.push(a);
            }
        }

        // Cards & elemental tuning
        let default_tuned_to_type = utils::element_of_character(&active_ch.definition);
        for card in &player.hands {
            let info = utils::apply_attachment_modifications(&state, runtime.as_ref(), card);
            let skill_def = utils::play_skill_of_card(runtime.as_ref(), &card.definition);
            if let Some(skill_def) = skill_def {
                let skill_info = std::sync::Arc::new(SkillInfo {
                    caller: AnyState::Entity(card.clone()),
                    definition: skill_def.clone(),
                    request_by: None,
                });
                let mut base = ActionInfo {
                    base: ActionInfoBase::PlayCard {
                        who,
                        skill: skill_info.clone(),
                        targets: Vec::new(),
                        will_be_effectless: info.will_be_effectless,
                    },
                    original_cost: info.required_cost.clone(),
                    cost: info.required_cost.clone(),
                    original_fast: info.should_fast,
                    fast: info.should_fast,
                    validity: ActionValidity::Valid,
                    auto_selected_dice: Vec::new(),
                    main_damage_target_id: None,
                    preview: Vec::new(),
                    log: None,
                };
                let ops = self
                    .mutator
                    .create_query_operations(contracts::ResolutionMode::Normal);
                let all_targets = utils::get_play_card_target_candidates(&ops, who, &skill_info)?;
                if all_targets.is_empty() {
                    base.validity = ActionValidity::NoTarget;
                    result.push(base);
                } else {
                    for arg in all_targets {
                        let mut filter_arg = SkillArg::Initiative(arg.clone());
                        let passes = (skill_info.definition.filter)(
                            &self
                                .mutator
                                .create_query_operations(contracts::ResolutionMode::Normal),
                            &skill_info,
                            &mut filter_arg,
                        )
                        .map_err(GiTcgError::from)?;
                        if !passes {
                            let mut a = base.clone();
                            a.validity = ActionValidity::ConditionNotMet;
                            result.push(a);
                            continue;
                        }
                        let mut a = base.clone();
                        if let ActionInfoBase::PlayCard { targets, .. } = &mut a.base {
                            *targets = arg.targets;
                        }
                        a.validity = ActionValidity::Valid;
                        result.push(a);
                    }
                }
            } else {
                self.logger_guard(
                    EngineDetailLogType::Other,
                    &format!("Card {} has no play skill defined.", card.definition.id),
                );
            }
            let mut void_cost = std::collections::HashMap::new();
            void_cost.insert(DiceType::Void, 1);
            let tuning_fast = true;
            let mut tuning = ActionInfo {
                base: ActionInfoBase::ElementalTuning {
                    who,
                    card: card.clone(),
                    result: info.tuned_to_type.unwrap_or(default_tuned_to_type),
                    allow_tuning_any_dice: self.player_config(who).allow_tuning_any_dice,
                },
                original_cost: void_cost.clone(),
                cost: void_cost,
                original_fast: tuning_fast,
                fast: tuning_fast,
                validity: if info.disable_tuning {
                    ActionValidity::Disabled
                } else {
                    ActionValidity::Valid
                },
                auto_selected_dice: Vec::new(),
                main_damage_target_id: None,
                preview: Vec::new(),
                log: None,
            };
            let _ = &mut tuning;
            result.push(tuning);
        }

        // Switch active
        let mut void_cost = std::collections::HashMap::new();
        void_cost.insert(DiceType::Void, 1);
        for ch in &player.characters {
            if get_var_int(&ch.variables, "alive") == 1 && ch.id != active_ch.id {
                result.push(ActionInfo {
                    base: ActionInfoBase::SwitchActive {
                        who,
                        from: Some(active_ch.clone()),
                        to: ch.clone(),
                        from_reaction: false,
                    },
                    original_cost: void_cost.clone(),
                    cost: void_cost.clone(),
                    original_fast: false,
                    fast: false,
                    validity: ActionValidity::Valid,
                    auto_selected_dice: Vec::new(),
                    main_damage_target_id: None,
                    preview: Vec::new(),
                    log: None,
                });
            }
        }

        // Declare end
        result.push(ActionInfo {
            base: ActionInfoBase::DeclareEnd { who },
            original_cost: utils::empty_map(),
            cost: utils::empty_map(),
            original_fast: false,
            fast: false,
            validity: ActionValidity::Valid,
            auto_selected_dice: Vec::new(),
            main_damage_target_id: None,
            preview: Vec::new(),
            log: None,
        });

        // Preview + modifyAction
        let error_level = self.option().error_level;
        let skip_error = matches!(error_level, ErrorLevel::ToleratePreview | ErrorLevel::SkipPhase);
        let player_config = self.player_config(who);
        let mut modified = Vec::with_capacity(result.len());
        for action in result {
            let m = modify_and_preview_with_runtime(
                &self.state(),
                &action,
                PreviewOptions {
                    skip_error,
                    player_config,
                },
                runtime.clone(),
            )
            .await?;
            modified.push(m);
        }
        Ok(modified)
    }

    // -----------------------------------------------------------------------
    // Resolution / RPC helpers
    // -----------------------------------------------------------------------

    async fn resolve_event(
        &mut self,
        name: EventName,
        arg: EventArg,
    ) -> Result<(), FlowError> {
        let mut resolver = SkillResolver::new(self.mutator.clone(), contracts::ResolutionMode::Normal);
        resolver
            .resolve_events(vec![EventOrRequest::event(name, arg)])
            .await
            .map_err(EngineError::from)?;
        self.interrupt_if_game_ended()
    }

    async fn resolve_skill(
        &mut self,
        skill_info: std::sync::Arc<SkillInfo>,
        arg: &mut SkillArg,
    ) -> Result<(), FlowError> {
        let mut resolver = SkillResolver::new(self.mutator.clone(), contracts::ResolutionMode::Normal);
        resolver
            .resolve_skill(skill_info, arg)
            .await
            .map_err(EngineError::from)?;
        self.interrupt_if_game_ended()
    }

    /// Notify one player with an optional exposed mutation (`notifyOne` in TS).
    fn notify_one(&self, who: u8, mutation: Option<Value>) {
        let (io, state, statuses) = {
            let s = self.shared.borrow();
            let state = io::expose_state(who, &self.state());
            (
                s.players[who as usize].io.clone(),
                state,
                [
                    s.players[0].status(),
                    s.players[1].status(),
                ],
            )
        };
        let _ = statuses;
        let notification = Notification {
            mutation: mutation.into_iter().collect(),
            state,
        };
        io.notify(&notification);
    }

    // RPC wrappers exposed for callers/tests (TS private rpc* methods).
    pub async fn rpc_choose_active(
        &self,
        who: u8,
        candidate_ids: Vec<i64>,
    ) -> Result<i64, GiTcgError> {
        let value = rpc_shared(
            self.shared.clone(),
            who,
            RpcMethod::ChooseActive,
            json!({ "candidateIds": candidate_ids }),
        )
        .await?;
        let id = value
            .get("activeCharacterId")
            .and_then(Value::as_i64)
            .ok_or_else(|| GiTcgError::io(who, "Invalid active character id"))?;
        if !candidate_ids.contains(&id) {
            return Err(GiTcgError::io(who, format!("Invalid active character id {id}")));
        }
        self.notify_one(who, None);
        Ok(id)
    }

    pub async fn rpc_switch_hands(&self, who: u8) -> Result<Vec<i64>, GiTcgError> {
        let value = rpc_shared(self.shared.clone(), who, RpcMethod::SwitchHands, json!({})).await?;
        let ids: Vec<i64> = value
            .get("removedHandIds")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_i64).collect())
            .unwrap_or_default();
        let count = ids.len();
        self.notify_one(
            who,
            Some(json!({"$case":"switchHandsDone","who":who,"count":count})),
        );
        self.notify_one(
            utils::flip(who),
            Some(json!({"$case":"switchHandsDone","who":who,"count":count})),
        );
        Ok(ids)
    }

    pub async fn rpc_reroll(&self, who: u8) -> Result<Vec<i32>, GiTcgError> {
        let value = rpc_shared(self.shared.clone(), who, RpcMethod::RerollDice, json!({})).await?;
        let dice: Vec<i32> = value
            .get("diceToReroll")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(|v| v.as_i64().map(|n| n as i32)).collect())
            .unwrap_or_default();
        let count = dice.len();
        self.notify_one(
            who,
            Some(json!({"$case":"rerollDone","who":who,"count":count})),
        );
        self.notify_one(
            utils::flip(who),
            Some(json!({"$case":"rerollDone","who":who,"count":0})),
        );
        Ok(dice)
    }

    pub async fn rpc_select_option(
        &self,
        who: u8,
        prompt: String,
        options: Vec<crate::port::draft::skill::SelectOption>,
    ) -> Result<usize, GiTcgError> {
        let options_json: Vec<Value> = options
            .iter()
            .map(|o| {
                json!({
                    "key": o.key,
                    "text": o.text,
                    "image": o.image,
                    "title": o.title,
                    "uiType": o.ui_type,
                })
            })
            .collect();
        let value = rpc_shared(
            self.shared.clone(),
            who,
            RpcMethod::SelectOption,
            json!({ "prompt": prompt, "options": options_json }),
        )
        .await?;
        let index = value
            .get("selectedIndex")
            .and_then(Value::as_u64)
            .ok_or_else(|| GiTcgError::io(who, "Selected option not in candidates"))?
            as usize;
        if index >= options.len() {
            return Err(GiTcgError::io(who, "Selected option not in candidates"));
        }
        let option = &options[index];
        let selected_title = option.title.clone().unwrap_or_else(|| option.text.clone());
        let notification = json!({
            "$case": "selectOptionDone",
            "who": who,
            "selectedTitle": selected_title,
            "selectedImage": option.image,
        });
        self.notify_one(
            who,
            Some(json!({
                "$case": "selectOptionDone",
                "who": who,
                "prompt": prompt,
                "selectedIndex": index,
                "selectedTitle": selected_title,
                "selectedImage": option.image,
                "selectedKey": option.key,
            })),
        );
        self.notify_one(utils::flip(who), Some(notification));
        Ok(index)
    }

    pub async fn rpc_select_card(
        &self,
        who: u8,
        candidate_definition_ids: Vec<u32>,
    ) -> Result<u32, GiTcgError> {
        let value = rpc_shared(
            self.shared.clone(),
            who,
            RpcMethod::SelectCard,
            json!({ "candidateDefinitionIds": candidate_definition_ids }),
        )
        .await?;
        let selected = value
            .get("selectedDefinitionId")
            .and_then(Value::as_u64)
            .ok_or_else(|| GiTcgError::io(who, "Selected card not in candidates"))?
            as u32;
        if !candidate_definition_ids.contains(&selected) {
            return Err(GiTcgError::io(who, "Selected card not in candidates"));
        }
        self.notify_one(
            who,
            Some(json!({"$case":"selectCardDone","who":who,"selectedDefinitionId":selected})),
        );
        self.notify_one(
            utils::flip(who),
            Some(json!({"$case":"selectCardDone","who":who,"selectedDefinitionId":0})),
        );
        Ok(selected)
    }
}

fn handle_state_notification(
    shared: &Rc<RefCell<GameShared>>,
    notification: &contracts::StateNotification,
) {
    let (terminated, ios, statuses) = {
        let s = shared.borrow();
        (
            s.terminated,
            [s.players[0].io.clone(), s.players[1].io.clone()],
            [s.players[0].status(), s.players[1].status()],
        )
    };
    if terminated {
        return;
    }
    for who in [0u8, 1u8] {
        let mut state = io::expose_state(who, &notification.state);
        if let Some(players) = state.get_mut("player").and_then(Value::as_array_mut) {
            if let Some(p0) = players.get_mut(0) {
                p0["status"] = json!(statuses[0].as_str());
            }
            if let Some(p1) = players.get_mut(1) {
                p1["status"] = json!(statuses[1].as_str());
            }
        }
        let mut mutations: Vec<Value> = notification
            .state_mutations
            .iter()
            .filter_map(|m| {
                io::expose_mutation(&notification.state.config, m, who)
            })
            .collect();
        mutations.extend(
            notification
                .exposed_mutations
                .iter()
                .map(io::expose_engine_mutation),
        );
        let payload = Notification {
            mutation: mutations
                .into_iter()
                .map(|m| json!({ "mutation": m }))
                .collect(),
            state,
        };
        // Best-effort: notifications must never interrupt the game.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            ios[who as usize].notify(&payload);
        }));
    }
}
