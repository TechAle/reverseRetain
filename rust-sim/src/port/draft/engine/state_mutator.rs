//! Draft port of `packages/core/src/engine/state_mutator.ts` plus the
//! `applyMutation` subset from `base/mutation.ts` needed by the engine.
#![allow(dead_code)]

use super::contracts::*;
use super::primitive_operations::{PrimitiveOperations, SwitchActiveOption};
use super::super::super::enums::DiceType;
use super::super::super::entity::{EntityArea, EntityDefinition, USAGE_PER_ROUND_VARIABLE_NAMES, VariableRecreateBehavior};
use super::super::super::state::{
    AnyState, CharacterState, EntityState, EntryStatus, GameState, PhaseType, PlayerState,
    PlungingStatus,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone)]
pub struct StateMutatorConfig {
    pub logger: Option<Rc<dyn DetailLogger>>,
    pub on_notify: Rc<dyn Fn(&StateNotification)>,
    pub on_pause: Rc<dyn Fn(StateUpdate) -> BoxFuture<Result<(), EngineError>>>,
    pub io: Option<Rc<dyn MutatorIo>>,
    pub runtime: Rc<dyn SkillRuntime>,
}

impl Default for StateMutatorConfig {
    fn default() -> Self {
        Self {
            logger: None,
            on_notify: Rc::new(|_| {}),
            on_pause: Rc::new(|_| Box::pin(async { Ok(()) })),
            io: None,
            runtime: Rc::new(EmptySkillRuntime),
        }
    }
}

struct StateMutatorInner {
    state: GameState,
    config: StateMutatorConfig,
    area_cache: HashMap<i64, EntityArea>,
    pending_notification_mutations: Vec<Mutation>,
    pending_pause_mutations: Vec<Mutation>,
    iterators: IteratorState,
}

#[derive(Clone)]
pub struct StateMutator {
    inner: Rc<RefCell<StateMutatorInner>>,
}

impl StateMutator {
    pub fn new(initial_state: GameState, config: StateMutatorConfig) -> Self {
        Self::with_iterators(initial_state, config, IteratorState::default())
    }

    pub fn with_iterators(
        initial_state: GameState,
        config: StateMutatorConfig,
        iterators: IteratorState,
    ) -> Self {
        Self {
            inner: Rc::new(RefCell::new(StateMutatorInner {
                state: initial_state,
                config,
                area_cache: HashMap::new(),
                pending_notification_mutations: Vec::new(),
                pending_pause_mutations: Vec::new(),
                iterators,
            })),
        }
    }

    pub fn state(&self) -> GameState {
        self.inner.borrow().state.clone()
    }

    pub fn iterators(&self) -> IteratorState {
        self.inner.borrow().iterators.clone()
    }

    pub fn runtime(&self) -> Rc<dyn SkillRuntime> {
        self.inner.borrow().config.runtime.clone()
    }

    pub fn io(&self) -> Option<Rc<dyn MutatorIo>> {
        self.inner.borrow().config.io.clone()
    }

    pub fn logger(&self) -> Option<Rc<dyn DetailLogger>> {
        self.inner.borrow().config.logger.clone()
    }

    pub fn log(&self, ty: DetailLogType, value: &str) {
        if let Some(logger) = self.logger() {
            logger.log(ty, value);
        }
    }

    pub fn sub_log(&self, ty: DetailLogType, value: &str) {
        if let Some(logger) = self.logger() {
            logger.sub_log(ty, value);
        }
    }

    pub fn get_entity_area(&self, id: i64) -> Result<EntityArea, EngineError> {
        if let Some(area) = self.inner.borrow().area_cache.get(&id).cloned() {
            return Ok(area);
        }
        let state = self.state();
        let area = get_entity_area(&state, id)?;
        self.inner.borrow_mut().area_cache.insert(id, area.clone());
        Ok(area)
    }

    fn invalidate_area_cache_state(&self, state: &AnyState) {
        let mut ids = vec![state.id()];
        match state {
            AnyState::Character(ch) => {
                for e in &ch.entities {
                    ids.push(e.id);
                    for a in &e.attachments {
                        ids.push(a.id);
                    }
                }
            }
            AnyState::Entity(e) => {
                for a in &e.attachments {
                    ids.push(a.id);
                }
            }
            AnyState::Attachment(_) => {}
        }
        let mut inner = self.inner.borrow_mut();
        for id in ids {
            inner.area_cache.remove(&id);
        }
    }

    pub fn mutate(&self, mut mutation: Mutation) -> Result<Mutation, EngineError> {
        let (state, mut iterators, runtime) = {
            let inner = self.inner.borrow();
            (
                inner.state.clone(),
                inner.iterators.clone(),
                inner.config.runtime.clone(),
            )
        };
        let new_state = apply_mutation(state, &mut iterators, &mut mutation, &runtime)?;
        let log_str = stringify_mutation(&mutation);
        if let Some(s) = log_str {
            self.log(DetailLogType::Mutation, &s);
        }
        {
            let mut inner = self.inner.borrow_mut();
            inner.state = new_state;
            inner.iterators = iterators;
            inner.pending_notification_mutations.push(mutation.clone());
            inner.pending_pause_mutations.push(mutation.clone());
        }
        match &mutation {
            Mutation::MoveEntity { value, .. } => {
                self.invalidate_area_cache_state(&AnyState::Entity(value.clone()));
            }
            Mutation::RemoveEntity { old_state, .. } => {
                self.invalidate_area_cache_state(old_state);
            }
            _ => {}
        }
        Ok(mutation)
    }

    fn take_notification(&self, options: &NotifyOptions) -> StateNotification {
        let mut inner = self.inner.borrow_mut();
        let result = StateNotification {
            state: inner.state.clone(),
            can_resume: options.can_resume.unwrap_or(false),
            state_mutations: std::mem::take(&mut inner.pending_notification_mutations),
            exposed_mutations: options.exposed_mutations.clone(),
        };
        result
    }

    fn take_pause_update(&self, options: &NotifyOptions) -> StateUpdate {
        let mut inner = self.inner.borrow_mut();
        StateUpdate {
            state: inner.state.clone(),
            can_resume: options.can_resume.unwrap_or(false),
            state_mutations: std::mem::take(&mut inner.pending_pause_mutations),
        }
    }

    pub fn notify(&self, options: NotifyOptions) {
        let notification = self.take_notification(&options);
        if options.force
            || !notification.state_mutations.is_empty()
            || !notification.exposed_mutations.is_empty()
        {
            let on_notify = self.inner.borrow().config.on_notify.clone();
            on_notify(&notification);
        }
    }

    pub async fn notify_and_pause(&self, options: NotifyOptions) -> Result<(), EngineError> {
        self.notify(options.clone());
        let update = self.take_pause_update(&options);
        let on_pause = self.inner.borrow().config.on_pause.clone();
        on_pause(update).await
    }

    pub fn step_random(&self) -> i64 {
        match self.mutate(Mutation::StepRandom { value: 0 }) {
            Ok(Mutation::StepRandom { value }) => value,
            _ => 0,
        }
    }

    pub fn step_id(&self) -> i64 {
        match self.mutate(Mutation::StepId { value: 0 }) {
            Ok(Mutation::StepId { value }) => value,
            _ => 0,
        }
    }

    pub fn random<T: Clone>(&self, items: &[T]) -> Option<T> {
        if items.is_empty() {
            return None;
        }
        let index = (self.step_random().rem_euclid(items.len() as i64)) as usize;
        Some(items[index].clone())
    }

    fn shuffle_tail<T: Clone>(&self, items: &[T], count: usize) -> Vec<T> {
        let mut items_copy = items.to_vec();
        let stop_index = items_copy.len().saturating_sub(count);
        if items_copy.is_empty() {
            return items_copy;
        }
        for i in (stop_index..items_copy.len()).rev() {
            let j = (self.step_random().rem_euclid((i + 1) as i64)) as usize;
            items_copy.swap(i, j);
        }
        items_copy
    }

    pub fn shuffle<T: Clone>(&self, items: &[T]) -> Vec<T> {
        self.shuffle_tail(items, items.len())
    }

    pub fn random_subset<T: Clone>(&self, items: &[T], count: i32) -> Vec<T> {
        if count <= 0 || items.is_empty() {
            return Vec::new();
        }
        let count = count as usize;
        let partially = self.shuffle_tail(items, count.min(items.len()));
        if count >= partially.len() {
            partially
        } else {
            partially[partially.len() - count..].to_vec()
        }
    }

    pub fn random_dice(&self, count: i32, always_omni: bool) -> Vec<DiceType> {
        if always_omni {
            return vec![DiceType::Omni; count.max(0) as usize];
        }
        let mut result = Vec::new();
        for _ in 0..count.max(0) {
            let n = (self.step_random() % 8) + 1;
            let d = match n {
                1 => DiceType::Cryo,
                2 => DiceType::Hydro,
                3 => DiceType::Pyro,
                4 => DiceType::Electro,
                5 => DiceType::Anemo,
                6 => DiceType::Geo,
                7 => DiceType::Dendro,
                8 => DiceType::Omni,
                _ => DiceType::Cryo,
            };
            result.push(d);
        }
        result
    }

    pub fn fork_for_skill<F>(&self, on_notify: F) -> StateMutator
    where
        F: Fn(&StateNotification) + 'static,
    {
        let (state, iterators, logger, runtime) = {
            let inner = self.inner.borrow();
            (
                inner.state.clone(),
                inner.iterators.clone(),
                inner.config.logger.clone(),
                inner.config.runtime.clone(),
            )
        };
        let config = StateMutatorConfig {
            logger,
            on_notify: Rc::new(on_notify),
            on_pause: Rc::new(|_| {
                Box::pin(async {
                    Err(EngineError::DataError(
                        "Async operation is not permitted in skill".to_string(),
                    ))
                })
            }),
            io: None,
            runtime,
        };
        StateMutator::with_iterators(state, config, iterators)
    }

    fn fork_for_skill_noop(&self) -> StateMutator {
        self.fork_for_skill(|_| {})
    }

    fn reset_state(
        &self,
        new_state: GameState,
        new_iterators: IteratorState,
        mutations: Vec<Mutation>,
    ) {
        let mut inner = self.inner.borrow_mut();
        inner.state = new_state;
        inner.iterators = new_iterators;
        inner.area_cache.clear();
        inner.pending_notification_mutations.extend(mutations.clone());
        inner.pending_pause_mutations.extend(mutations);
    }

    pub fn create_batch_operation(&self, mode: ResolutionMode) -> BatchOperation {
        self.notify(NotifyOptions::default());
        let state_mutations: Rc<RefCell<Vec<Mutation>>> = Rc::new(RefCell::new(Vec::new()));
        let exposed_mutations: Rc<RefCell<Vec<ExposedMutation>>> =
            Rc::new(RefCell::new(Vec::new()));
        let state_mutations_cb = state_mutations.clone();
        let exposed_mutations_cb = exposed_mutations.clone();
        let draft = self.fork_for_skill(move |notification: &StateNotification| {
            state_mutations_cb
                .borrow_mut()
                .extend(notification.state_mutations.clone());
            exposed_mutations_cb
                .borrow_mut()
                .extend(notification.exposed_mutations.clone());
        });
        let ops = PrimitiveOperations::new(draft.clone(), mode);
        BatchOperation {
            ops,
            draft,
            parent: self.clone(),
            state_mutations,
            exposed_mutations,
        }
    }

    pub fn create_query_operations(&self, mode: ResolutionMode) -> PrimitiveOperations {
        PrimitiveOperations::new(self.fork_for_skill_noop(), mode)
    }

    /// Draft adaptation: TS passes the `resolveEvents` callback into the proxy
    /// wrapper. In Rust the callback is supplied per operation through the
    /// `EventResolver` trait parameter on `ImmediateOperations` methods.
    pub fn create_immediate_operations(&self, mode: ResolutionMode) -> ImmediateOperations {
        ImmediateOperations {
            mutator: self.clone(),
            mode,
        }
    }
}

pub struct BatchOperation {
    pub ops: PrimitiveOperations,
    draft: StateMutator,
    parent: StateMutator,
    state_mutations: Rc<RefCell<Vec<Mutation>>>,
    exposed_mutations: Rc<RefCell<Vec<ExposedMutation>>>,
}

impl BatchOperation {
    pub fn commit(self, leading_mutations: Vec<ExposedMutation>) -> Result<(), EngineError> {
        self.draft.notify(NotifyOptions::default());
        let draft_state = self.draft.state();
        let draft_iterators = self.draft.iterators();
        let mutations = self.state_mutations.borrow().clone();
        self.parent
            .reset_state(draft_state, draft_iterators, mutations);
        let mut exposed = leading_mutations;
        exposed.extend(self.exposed_mutations.borrow().clone());
        self.parent.notify(NotifyOptions {
            exposed_mutations: exposed,
            ..Default::default()
        });
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// ImmediateOperations
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct ImmediateOperations {
    mutator: StateMutator,
    mode: ResolutionMode,
}

impl ImmediateOperations {
    pub fn new(mutator: StateMutator, mode: ResolutionMode) -> Self {
        Self { mutator, mode }
    }

    fn fresh_ops(&self) -> PrimitiveOperations {
        PrimitiveOperations::new(self.mutator.clone(), self.mode)
    }

    pub async fn reroll(
        &self,
        who: u8,
        times: i32,
        resolver: &mut dyn EventResolver,
    ) -> Result<(), EngineError> {
        let ops = self.fresh_ops();
        ops.reroll(who, times).await?;
        let result = ops.finish_events()?;
        resolver.resolve_events(result.events_to_resolve).await
    }

    pub async fn switch_hands(
        &self,
        players: &[u8],
        resolver: &mut dyn EventResolver,
    ) -> Result<(), EngineError> {
        let ops = self.fresh_ops();
        ops.switch_hands(players).await?;
        let result = ops.finish_events()?;
        resolver.resolve_events(result.events_to_resolve).await
    }

    pub async fn select_option(
        &self,
        who: u8,
        prompt: String,
        options: Vec<SelectOption>,
        resolver: &mut dyn EventResolver,
    ) -> Result<usize, EngineError> {
        let ops = self.fresh_ops();
        let selected = ops.select_option(who, prompt, options).await?;
        let result = ops.finish_events()?;
        resolver.resolve_events(result.events_to_resolve).await?;
        Ok(selected)
    }

    pub async fn select_card(
        &self,
        who: u8,
        via: &SkillInfoRef,
        info: SelectCardInfo,
        resolver: &mut dyn EventResolver,
    ) -> Result<(), EngineError> {
        let ops = self.fresh_ops();
        ops.select_card(who, via, info).await?;
        let result = ops.finish_events()?;
        resolver.resolve_events(result.events_to_resolve).await
    }

    pub async fn choose_active(
        &self,
        players: &[u8],
        resolver: &mut dyn EventResolver,
    ) -> Result<Vec<CharacterState>, EngineError> {
        let ops = self.fresh_ops();
        let choices = ops.choose_active(players).await?;
        let result = ops.finish_events()?;
        resolver.resolve_events(result.events_to_resolve).await?;
        Ok(choices)
    }

    pub async fn switch_active(
        &self,
        who: u8,
        target: &CharacterState,
        resolver: &mut dyn EventResolver,
    ) -> Result<(), EngineError> {
        let ops = self.fresh_ops();
        ops.switch_active(who, target, SwitchActiveOption::default())?;
        let result = ops.finish_events()?;
        resolver.resolve_events(result.events_to_resolve).await
    }
}

// ---------------------------------------------------------------------------
// applyMutation (base/mutation.ts)
// ---------------------------------------------------------------------------

fn take_entity(state: &mut GameState, id: i64) -> Result<AnyState, EngineError> {
    for player in &mut state.players {
        for ch in &mut player.characters {
            if let Some(idx) = ch.entities.iter().position(|e| e.id == id) {
                return Ok(AnyState::Entity(ch.entities.remove(idx)));
            }
            for e in &mut ch.entities {
                if let Some(idx) = e.attachments.iter().position(|a| a.id == id) {
                    return Ok(AnyState::Attachment(e.attachments.remove(idx)));
                }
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
                if let Some(idx) = area[i].attachments.iter().position(|a| a.id == id) {
                    return Ok(AnyState::Attachment(area[i].attachments.remove(idx)));
                }
            }
        }
        if let Some(idx) = player.removed_entities.iter().position(|s| s.id() == id) {
            return Ok(player.removed_entities.remove(idx));
        }
        for st in &mut player.removed_entities {
            if let AnyState::Entity(e) = st {
                if let Some(idx) = e.attachments.iter().position(|a| a.id == id) {
                    return Ok(AnyState::Attachment(e.attachments.remove(idx)));
                }
            }
        }
    }
    Err(EngineError::InternalEntityNotFound { id })
}

fn insert_entity_at(
    state: &mut GameState,
    area: &EntityArea,
    target_index: Option<usize>,
    value: EntityState,
) -> Result<(), EngineError> {
    match area {
        EntityArea::Characters { who, character_id } => {
            let player = state
                .players
                .get_mut(*who as usize)
                .ok_or_else(|| EngineError::core("Invalid player"))?;
            let ch = player
                .characters
                .iter_mut()
                .find(|c| c.id as u32 == *character_id)
                .ok_or_else(|| EngineError::core(format!("Character {character_id} not found")))?;
            match target_index {
                Some(idx) if idx <= ch.entities.len() => ch.entities.insert(idx, value),
                _ => ch.entities.push(value),
            }
        }
        EntityArea::CombatStatuses { who } => {
            insert_entity_vec(&mut state.players[*who as usize].combat_statuses, target_index, value)
        }
        EntityArea::Supports { who } => {
            insert_entity_vec(&mut state.players[*who as usize].supports, target_index, value)
        }
        EntityArea::Summons { who } => {
            insert_entity_vec(&mut state.players[*who as usize].summons, target_index, value)
        }
        EntityArea::Hands { who, .. } => {
            insert_entity_vec(&mut state.players[*who as usize].hands, target_index, value)
        }
        EntityArea::Pile { who, .. } => {
            insert_entity_vec(&mut state.players[*who as usize].pile, target_index, value)
        }
        EntityArea::RemovedEntities { who } => {
            state.players[*who as usize]
                .removed_entities
                .push(AnyState::Entity(value));
        }
    }
    Ok(())
}

fn insert_entity_vec(vec: &mut Vec<EntityState>, target_index: Option<usize>, value: EntityState) {
    match target_index {
        Some(idx) if idx <= vec.len() => vec.insert(idx, value),
        _ => vec.push(value),
    }
}

fn find_vars_mut<'a>(state: &'a mut GameState, id: i64) -> Option<&'a mut super::super::super::state::Variables> {
    for player in &mut state.players {
        for ch in &mut player.characters {
            if ch.id == id {
                return Some(&mut ch.variables);
            }
            for e in &mut ch.entities {
                if e.id == id {
                    return Some(&mut e.variables);
                }
                for a in &mut e.attachments {
                    if a.id == id {
                        return Some(&mut a.variables);
                    }
                }
            }
        }
        if let Some(v) = find_vars_in_entities(&mut player.combat_statuses, id) {
            return Some(v);
        }
        if let Some(v) = find_vars_in_entities(&mut player.summons, id) {
            return Some(v);
        }
        if let Some(v) = find_vars_in_entities(&mut player.supports, id) {
            return Some(v);
        }
        if let Some(v) = find_vars_in_entities(&mut player.hands, id) {
            return Some(v);
        }
        if let Some(v) = find_vars_in_entities(&mut player.pile, id) {
            return Some(v);
        }
        for st in &mut player.removed_entities {
            match st {
                AnyState::Character(c) if c.id == id => return Some(&mut c.variables),
                AnyState::Entity(e) if e.id == id => return Some(&mut e.variables),
                AnyState::Attachment(a) if a.id == id => return Some(&mut a.variables),
                _ => {}
            }
        }
    }
    None
}

fn find_vars_in_entities<'a>(
    entities: &'a mut Vec<EntityState>,
    id: i64,
) -> Option<&'a mut super::super::super::state::Variables> {
    for e in entities {
        if e.id == id {
            return Some(&mut e.variables);
        }
        for a in &mut e.attachments {
            if a.id == id {
                return Some(&mut a.variables);
            }
        }
    }
    None
}

fn find_entry_status_mut(
    state: &mut GameState,
    id: i64,
) -> Option<&mut EntryStatus> {
    for player in &mut state.players {
        for ch in &mut player.characters {
            if ch.id == id {
                return Some(&mut ch.entry_status);
            }
            for e in &mut ch.entities {
                if e.id == id {
                    return Some(&mut e.entry_status);
                }
            }
        }
        for area in [
            &mut player.combat_statuses,
            &mut player.summons,
            &mut player.supports,
            &mut player.hands,
            &mut player.pile,
        ] {
            for e in area {
                if e.id == id {
                    return Some(&mut e.entry_status);
                }
            }
        }
        for st in &mut player.removed_entities {
            match st {
                AnyState::Character(c) if c.id == id => return Some(&mut c.entry_status),
                AnyState::Entity(e) if e.id == id => return Some(&mut e.entry_status),
                _ => {}
            }
        }
    }
    None
}

fn apply_mutation(
    mut state: GameState,
    iterators: &mut IteratorState,
    m: &mut Mutation,
    _runtime: &Rc<dyn SkillRuntime>,
) -> Result<GameState, EngineError> {
    match m {
        Mutation::StepRandom { value } => {
            *value = iterators.step_random_value();
            Ok(state)
        }
        Mutation::StepId { value } => {
            *value = iterators.step_id_value();
            Ok(state)
        }
        Mutation::ChangePhase { has_change, new_phase } => {
            state.prev_phase = Some(state.phase);
            *has_change = state.phase != *new_phase;
            state.phase = *new_phase;
            Ok(state)
        }
        Mutation::StepRound => {
            state.round_number += 1;
            Ok(state)
        }
        Mutation::SwitchTurn => {
            state.current_turn = flip(state.current_turn);
            Ok(state)
        }
        Mutation::SetWinner { winner } => {
            state.winner = Some(*winner);
            Ok(state)
        }
        Mutation::SwitchActive { who, value } => {
            state.players[*who as usize].active_character_id = value.id;
            Ok(state)
        }
        Mutation::SwapCharacterPosition { who, characters } => {
            let player = &mut state.players[*who as usize];
            let idx1 = player.characters.iter().position(|c| c.id == characters[0].id);
            let idx2 = player.characters.iter().position(|c| c.id == characters[1].id);
            match (idx1, idx2) {
                (Some(i1), Some(i2)) => {
                    player.characters.swap(i1, i2);
                    Ok(state)
                }
                _ => Err(EngineError::core(format!(
                    "Character not found in player {who}"
                ))),
            }
        }
        Mutation::CreateCharacter { who, value } => {
            if value.id == 0 {
                value.id = iterators.step_id_value();
            }
            value.entry_status = EntryStatus::Pending;
            state.players[*who as usize].characters.push(value.clone());
            Ok(state)
        }
        Mutation::CreateEntity { target, target_index, value } => {
            if value.id == 0 {
                value.id = iterators.step_id_value();
            }
            insert_entity_at(&mut state, target, *target_index, value.clone())?;
            Ok(state)
        }
        Mutation::CreateAttachment { target, value } => {
            let card_id = match target {
                EntityArea::Hands { card_id, .. } | EntityArea::Pile { card_id, .. } => {
                    *card_id as i64
                }
                _ => {
                    return Err(EngineError::core(format!(
                        "Attachments can only be created in hands or pile, got: {:?}",
                        target
                    )))
                }
            };
            if card_id == 0 {
                return Err(EngineError::core(
                    "Attachments must be created with specified cardId",
                ));
            }
            let mut latest = value.clone();
            if latest.id == 0 {
                latest.id = iterators.step_id_value();
            }
            let who = area_who(target) as usize;
            let player = &mut state.players[who];
            let host = player
                .hands
                .iter_mut()
                .chain(player.pile.iter_mut())
                .find(|c| c.id == card_id)
                .ok_or_else(|| EngineError::InternalEntityNotFound { id: card_id })?;
            host.attachments.push(latest.clone());
            *value = latest;
            Ok(state)
        }
        Mutation::MoveEntity {
            value,
            target,
            target_index,
            reason,
            ..
        } => {
            let mut latest = match take_entity(&mut state, value.id)? {
                AnyState::Entity(e) => e,
                _ => return Err(EngineError::core("Cannot move non-entity")),
            };
            match target {
                EntityArea::Pile { .. } | EntityArea::Hands { .. } => {
                    latest.entry_status = if matches!(reason, MoveReason::Draw | MoveReason::Switch) {
                        EntryStatus::PendingFromDrawn
                    } else {
                        EntryStatus::Pending
                    };
                }
                _ => latest.entry_status = EntryStatus::Settled,
            }
            insert_entity_at(&mut state, target, *target_index, latest.clone())?;
            *value = latest;
            Ok(state)
        }
        Mutation::MarkEntryStatus { value, status } => {
            if let Some(entry) = find_entry_status_mut(&mut state, value.id()) {
                *entry = *status;
            }
            Ok(state)
        }
        Mutation::RemoveEntity { from, old_state, .. } => {
            let removed = take_entity(&mut state, old_state.id())?;
            let who = area_who(from) as usize;
            state.players[who].removed_entities.push(removed);
            Ok(state)
        }
        Mutation::ModifyEntityVar {
            state: target_state,
            var_name,
            old_value,
            value,
            ..
        } => {
            let id = target_state.id();
            let old = {
                let current = get_entity_by_id(&state, id)?;
                let vars = match current {
                    AnyState::Character(c) => c.variables,
                    AnyState::Entity(e) => e.variables,
                    AnyState::Attachment(a) => a.variables,
                };
                get_int_var(&vars, var_name)
            };
            *old_value = old;
            if *value > i32::MAX || *value < i32::MIN {
                return Ok(state);
            }
            if let Some(vars) = find_vars_mut(&mut state, id) {
                set_int_var(vars, var_name, *value);
            }
            *target_state = get_entity_by_id(&state, id)?;
            Ok(state)
        }
        Mutation::TransformDefinition { state: target_state, new_definition } => {
            let id = target_state.id();
            match new_definition {
                Definition::Character(new_def) => {
                    let who = get_entity_area(&state, id).map(|a| area_who(&a))?;
                    let old_def_id = match get_entity_by_id(&state, id)? {
                        AnyState::Character(c) => Some(c.definition.id),
                        _ => {
                            return Err(EngineError::core(
                                "Cannot transform definition from different types",
                            ))
                        }
                    };
                    let mut found = false;
                    for player in &mut state.players {
                        for ch in &mut player.characters {
                            if ch.id == id {
                                ch.definition = new_def.clone();
                                ch.entry_status = EntryStatus::Pending;
                                found = true;
                            }
                        }
                    }
                    if !found {
                        return Err(EngineError::InternalEntityNotFound { id });
                    }
                    if let Some(old_id) = old_def_id {
                        let player = &mut state.players[who as usize];
                        let logs = player.round_skill_log.remove(&old_id).unwrap_or_default();
                        player.round_skill_log.insert(new_def.id, logs);
                    }
                    *target_state = get_entity_by_id(&state, id)?;
                    Ok(state)
                }
                Definition::Entity(new_def) => {
                    let old_type = match get_entity_by_id(&state, id)? {
                        AnyState::Entity(e) => Some(e.definition.entity_type.clone()),
                        _ => {
                            return Err(EngineError::core(
                                "Cannot transform definition from different types",
                            ))
                        }
                    };
                    if old_type.as_deref() != Some(new_def.entity_type.as_str()) {
                        return Err(EngineError::core(
                            "Cannot transform definition from different types",
                        ));
                    }
                    let mut found = false;
                    for player in &mut state.players {
                        for ch in &mut player.characters {
                            for e in &mut ch.entities {
                                if e.id == id {
                                    e.definition = new_def.clone();
                                    e.entry_status = EntryStatus::Pending;
                                    found = true;
                                }
                            }
                        }
                        for area in [
                            &mut player.combat_statuses,
                            &mut player.summons,
                            &mut player.supports,
                            &mut player.hands,
                            &mut player.pile,
                        ] {
                            for e in area {
                                if e.id == id {
                                    e.definition = new_def.clone();
                                    e.entry_status = EntryStatus::Pending;
                                    found = true;
                                }
                            }
                        }
                    }
                    if !found {
                        return Err(EngineError::InternalEntityNotFound { id });
                    }
                    *target_state = get_entity_by_id(&state, id)?;
                    Ok(state)
                }
            }
        }
        Mutation::ResetVariables { state: target_state, scope } => {
            let id = target_state.id();
            let current = get_entity_by_id(&state, id)?;
            let var_configs = match &current {
                AnyState::Character(c) => c.definition.var_configs.clone(),
                AnyState::Entity(e) => e.definition.var_configs.clone(),
                AnyState::Attachment(a) => a.definition.var_configs.clone(),
            };
            if let Some(vars) = find_vars_mut(&mut state, id) {
                for (key, config) in var_configs {
                    if matches!(scope, ResetVariablesScope::UsagePerRound)
                        && !USAGE_PER_ROUND_VARIABLE_NAMES.contains(&key.as_str())
                    {
                        continue;
                    }
                    set_int_var(vars, &key, config.initial_value);
                }
            }
            *target_state = get_entity_by_id(&state, id)?;
            Ok(state)
        }
        Mutation::ResetDice { who, value, .. } => {
            let player = state.players[*who as usize].clone();
            let sorted = sort_dice(&player, value);
            state.players[*who as usize].dice = sorted.iter().map(|d| dice_to_i32(*d)).collect();
            Ok(state)
        }
        Mutation::SetPlungingStatus { who, value } => {
            state.players[*who as usize].plunging_status = *value;
            Ok(state)
        }
        Mutation::SetPlayerFlag { who, flag_name, value } => {
            let player = &mut state.players[*who as usize];
            match flag_name {
                PlayerFlag::DeclaredEnd => player.declared_end = *value,
                PlayerFlag::HasDefeated => player.has_defeated = *value,
                PlayerFlag::CanCharged => player.can_charged = *value,
                PlayerFlag::LegendUsed => player.legend_used = *value,
                PlayerFlag::SkipNextTurn => player.skip_next_turn = *value,
                PlayerFlag::DefeatedSwitching => player.defeated_switching = *value,
            }
            Ok(state)
        }
        Mutation::MutateExtensionState { .. } => {
            // TODO(runtime-glue): the existing port GameState has no extensions slot.
            Ok(state)
        }
        Mutation::PushRoundSkillLog { caller, skill_id } => {
            let who = get_entity_area(&state, caller.id).map(|a| area_who(&a))?;
            let key = caller.definition.id;
            state.players[who as usize]
                .round_skill_log
                .entry(key)
                .or_default()
                .push(*skill_id);
            Ok(state)
        }
        Mutation::RemoveRoundSkillLog { caller } => {
            let who = get_entity_area(&state, caller.id).map(|a| area_who(&a))?;
            state.players[who as usize]
                .round_skill_log
                .remove(&caller.definition.id);
            Ok(state)
        }
        Mutation::ClearRoundLogs => {
            state.players[0].round_skill_log.clear();
            state.players[1].round_skill_log.clear();
            Ok(state)
        }
        Mutation::PushPhaseDamageLog { .. } | Mutation::PushPhaseReactionLog { .. } => {
            // TODO(runtime-glue): the existing port PlayerState has no phase log fields.
            Ok(state)
        }
        Mutation::ClearPhaseLogs => {
            // TODO(runtime-glue): see above.
            Ok(state)
        }
        Mutation::ClearRemovedEntities => {
            state.players[0].removed_entities.clear();
            state.players[1].removed_entities.clear();
            Ok(state)
        }
    }
}
