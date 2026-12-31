// Ported from packages/core/src/query/runtime.ts (piovium/genius-invokation).
//!
//! Evaluation runtime over the ported `GameState`. The TS implementation runs
//! JavaScript function snippets for `(fn "...")` specs and compiles expressions
//! to JS functions. In Rust expressions are always interpreted; native Rust
//! functions can be registered on `QueryRunner` by their exact source key.
#![allow(dead_code, non_snake_case)]

use crate::port::character::ELEMENT_TAGS;
use crate::port::entity::{EntityArea, WEAPON_CARD_TAGS};
use crate::port::state::{
    AnyState, CharacterState, GameState, PlayerState, VariableValue, Variables,
};
use super::utils::{
    Expression, IQuery, QueryError, QueryResult, StateVariables, DICE_COST_KEY,
    IN_INITIAL_PILE_KEY,
};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub fn queryToExpression(query: &dyn IQuery) -> Expression {
    query.toExpression()
}

pub fn query_to_expression(query: &dyn IQuery) -> Expression {
    query.toExpression()
}

#[derive(Clone, Debug)]
pub struct EntityWithArea {
    pub state: AnyState,
    pub area: EntityArea,
}

#[derive(Clone, Debug)]
pub struct EntityEntry {
    pub state: AnyState,
    pub area: EntityArea,
    pub index: usize,
}

const OFF_STAGE_AREAS: [&str; 2] = ["hands", "pile"];

fn flip_who(who: u8) -> u8 {
    if who == 0 {
        1
    } else {
        0
    }
}

fn area_type_name(area: &EntityArea) -> &'static str {
    match area {
        EntityArea::Characters { .. } => "characters",
        EntityArea::CombatStatuses { .. } => "combatStatuses",
        EntityArea::Supports { .. } => "supports",
        EntityArea::Summons { .. } => "summons",
        EntityArea::RemovedEntities { .. } => "removedEntities",
        EntityArea::Pile { .. } => "pile",
        EntityArea::Hands { .. } => "hands",
    }
}

fn area_who(area: &EntityArea) -> u8 {
    match area {
        EntityArea::Characters { who, .. }
        | EntityArea::CombatStatuses { who }
        | EntityArea::Supports { who }
        | EntityArea::Summons { who }
        | EntityArea::RemovedEntities { who }
        | EntityArea::Pile { who, .. }
        | EntityArea::Hands { who, .. } => *who,
    }
}

fn area_character_id(area: &EntityArea) -> Option<u32> {
    match area {
        EntityArea::Characters { character_id, .. } => Some(*character_id),
        _ => None,
    }
}

fn area_card_id(area: &EntityArea) -> Option<u32> {
    match area {
        EntityArea::Pile { card_id, .. } | EntityArea::Hands { card_id, .. } => Some(*card_id),
        _ => None,
    }
}

fn state_definition_type(state: &AnyState) -> &str {
    match state {
        AnyState::Character(_) => "character",
        AnyState::Entity(e) => e.definition.entity_type.as_str(),
        AnyState::Attachment(_) => "attachment",
    }
}

fn state_definition_id(state: &AnyState) -> u32 {
    match state {
        AnyState::Character(c) => c.definition.id,
        AnyState::Entity(e) => e.definition.id,
        AnyState::Attachment(a) => a.definition.id,
    }
}

fn state_tags(state: &AnyState) -> Vec<&str> {
    match state {
        AnyState::Character(c) => c.definition.tags.iter().map(String::as_str).collect(),
        AnyState::Entity(e) => e.definition.tags.iter().map(String::as_str).collect(),
        AnyState::Attachment(a) => a.definition.tags.iter().map(String::as_str).collect(),
    }
}

fn state_variables(state: &AnyState) -> &Variables {
    match state {
        AnyState::Character(c) => &c.variables,
        AnyState::Entity(e) => &e.variables,
        AnyState::Attachment(a) => &a.variables,
    }
}

fn variable_number(vars: &Variables, name: &str) -> Option<f64> {
    match vars.get(name) {
        Some(VariableValue::Int(v)) => Some(*v as f64),
        _ => None,
    }
}

fn entry_variable(entry: &EntityEntry, name: &str) -> Option<f64> {
    variable_number(state_variables(&entry.state), name)
}

fn char_alive(ch: &CharacterState) -> Option<f64> {
    variable_number(&ch.variables, "alive")
}

fn is_truthy_number(v: f64) -> bool {
    v != 0.0 && !v.is_nan()
}

fn shifted_characters(player: &PlayerState) -> Vec<&CharacterState> {
    let active_idx = player
        .characters
        .iter()
        .position(|c| c.id == player.active_character_id)
        .unwrap_or(0);
    player
        .characters
        .iter()
        .skip(active_idx)
        .chain(player.characters.iter().take(active_idx))
        .collect()
}

/// Port of `getAllEntitiesWithArea` from packages/core/src/utils.ts.
pub fn getAllEntitiesWithArea(state: &GameState, incl_removed: bool) -> Vec<EntityWithArea> {
    let mut result: Vec<EntityWithArea> = Vec::new();
    let chars_by_who: [Vec<&CharacterState>; 2] = [
        shifted_characters(&state.players[0]),
        shifted_characters(&state.players[1]),
    ];
    let order = [state.current_turn, flip_who(state.current_turn)];

    // Defeated characters and their attached entities first.
    for who in order {
        let who_idx = who as usize;
        if who_idx >= chars_by_who.len() {
            continue;
        }
        for ch in chars_by_who[who_idx].iter().copied() {
            if char_alive(ch) == Some(0.0) {
                let area = EntityArea::Characters {
                    who,
                    character_id: ch.id as u32,
                };
                result.push(EntityWithArea {
                    state: AnyState::Character(ch.clone()),
                    area: area.clone(),
                });
                for entity in &ch.entities {
                    result.push(EntityWithArea {
                        state: AnyState::Entity(entity.clone()),
                        area: area.clone(),
                    });
                }
            }
        }
    }

    for who in order {
        let who_idx = who as usize;
        if who_idx >= 2 {
            continue;
        }
        let player = &state.players[who_idx];
        let chars = &chars_by_who[who_idx];
        if let Some(active) = chars.first().copied() {
            if char_alive(active) == Some(1.0) {
                let area = EntityArea::Characters {
                    who,
                    character_id: active.id as u32,
                };
                result.push(EntityWithArea {
                    state: AnyState::Character(active.clone()),
                    area: area.clone(),
                });
                for entity in &active.entities {
                    result.push(EntityWithArea {
                        state: AnyState::Entity(entity.clone()),
                        area: area.clone(),
                    });
                }
            }
        }
        let combat_status_area = EntityArea::CombatStatuses { who };
        for combat_status in &player.combat_statuses {
            result.push(EntityWithArea {
                state: AnyState::Entity(combat_status.clone()),
                area: combat_status_area.clone(),
            });
        }
        if chars.len() > 1 {
            for ch in chars[1..].iter().copied() {
                if char_alive(ch) == Some(1.0) {
                    let area = EntityArea::Characters {
                        who,
                        character_id: ch.id as u32,
                    };
                    result.push(EntityWithArea {
                        state: AnyState::Character(ch.clone()),
                        area: area.clone(),
                    });
                    for entity in &ch.entities {
                        result.push(EntityWithArea {
                            state: AnyState::Entity(entity.clone()),
                            area: area.clone(),
                        });
                    }
                }
            }
        }
        let summons_area = EntityArea::Summons { who };
        for summon in &player.summons {
            result.push(EntityWithArea {
                state: AnyState::Entity(summon.clone()),
                area: summons_area.clone(),
            });
        }
        let supports_area = EntityArea::Supports { who };
        for support in &player.supports {
            result.push(EntityWithArea {
                state: AnyState::Entity(support.clone()),
                area: supports_area.clone(),
            });
        }
        for card in &player.hands {
            let area = EntityArea::Hands {
                who,
                card_id: card.id as u32,
            };
            result.push(EntityWithArea {
                state: AnyState::Entity(card.clone()),
                area: area.clone(),
            });
            for attachment in &card.attachments {
                result.push(EntityWithArea {
                    state: AnyState::Attachment(attachment.clone()),
                    area: area.clone(),
                });
            }
        }
        for card in player.pile.iter().rev() {
            let area = EntityArea::Pile {
                who,
                card_id: card.id as u32,
            };
            result.push(EntityWithArea {
                state: AnyState::Entity(card.clone()),
                area: area.clone(),
            });
            for attachment in &card.attachments {
                result.push(EntityWithArea {
                    state: AnyState::Attachment(attachment.clone()),
                    area: area.clone(),
                });
            }
        }
        if incl_removed {
            let removed_area = EntityArea::RemovedEntities { who };
            for removed in &player.removed_entities {
                result.push(EntityWithArea {
                    state: removed.clone(),
                    area: removed_area.clone(),
                });
            }
        }
    }
    result
}

pub fn get_all_entities_with_area(state: &GameState, incl_removed: bool) -> Vec<EntityWithArea> {
    getAllEntitiesWithArea(state, incl_removed)
}

fn asserts_arg_count(op: &str, args: &[Expression], expected: usize) -> QueryResult<()> {
    if args.len() != expected {
        return Err(QueryError::message(format!(
            "Invalid number of arguments for '{op}': expected {expected}, got {}",
            args.len()
        )));
    }
    Ok(())
}

/// Interprets a numerical/boolean S-expression against a variable map.
pub fn interpret_expression(expr: &Expression, variables: &StateVariables) -> QueryResult<f64> {
    match expr {
        Expression::Number(n) => Ok(*n),
        Expression::String(name) => Ok(variables
            .get(name)
            .copied()
            .unwrap_or(f64::NAN)),
        Expression::List(items) => {
            let Some(head) = items.first() else {
                return Err(QueryError::message("Unknown expression type: undefined"));
            };
            let Some(op) = head.as_str() else {
                return Err(QueryError::message(format!(
                    "Unknown expression type: {}",
                    head.as_number()
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "undefined".to_string())
                )));
            };
            let args = &items[1..];
            match op {
                "+" => {
                    let mut sum = 0.0;
                    for arg in args {
                        sum += interpret_expression(arg, variables)?;
                    }
                    Ok(sum)
                }
                "-" => {
                    if args.len() == 1 {
                        Ok(-interpret_expression(&args[0], variables)?)
                    } else if args.len() == 2 {
                        let a = interpret_expression(&args[0], variables)?;
                        let b = interpret_expression(&args[1], variables)?;
                        Ok(a - b)
                    } else {
                        Err(QueryError::message(format!(
                            "Invalid number of arguments for '-': {}",
                            args.len()
                        )))
                    }
                }
                "*" => {
                    let mut product = 1.0;
                    for arg in args {
                        product *= interpret_expression(arg, variables)?;
                    }
                    Ok(product)
                }
                "/" => {
                    if args.len() == 1 {
                        Ok(1.0 / interpret_expression(&args[0], variables)?)
                    } else if args.len() == 2 {
                        let a = interpret_expression(&args[0], variables)?;
                        let b = interpret_expression(&args[1], variables)?;
                        Ok(a / b)
                    } else {
                        Err(QueryError::message(format!(
                            "Invalid number of arguments for '/': {}",
                            args.len()
                        )))
                    }
                }
                "%" => {
                    asserts_arg_count("%", args, 2)?;
                    let a = interpret_expression(&args[0], variables)?;
                    let b = interpret_expression(&args[1], variables)?;
                    Ok(a % b)
                }
                "min" => {
                    let mut result = f64::INFINITY;
                    let mut has_nan = false;
                    for arg in args {
                        let v = interpret_expression(arg, variables)?;
                        if v.is_nan() {
                            has_nan = true;
                        } else if v < result {
                            result = v;
                        }
                    }
                    Ok(if has_nan { f64::NAN } else { result })
                }
                "max" => {
                    let mut result = f64::NEG_INFINITY;
                    let mut has_nan = false;
                    for arg in args {
                        let v = interpret_expression(arg, variables)?;
                        if v.is_nan() {
                            has_nan = true;
                        } else if v > result {
                            result = v;
                        }
                    }
                    Ok(if has_nan { f64::NAN } else { result })
                }
                "=" => {
                    asserts_arg_count("=", args, 2)?;
                    let a = interpret_expression(&args[0], variables)?;
                    let b = interpret_expression(&args[1], variables)?;
                    Ok(if a == b { 1.0 } else { 0.0 })
                }
                "!=" => {
                    asserts_arg_count("!=", args, 2)?;
                    let a = interpret_expression(&args[0], variables)?;
                    let b = interpret_expression(&args[1], variables)?;
                    Ok(if a != b { 1.0 } else { 0.0 })
                }
                ">" => {
                    asserts_arg_count(">", args, 2)?;
                    let a = interpret_expression(&args[0], variables)?;
                    let b = interpret_expression(&args[1], variables)?;
                    Ok(if a > b { 1.0 } else { 0.0 })
                }
                ">=" => {
                    asserts_arg_count(">=", args, 2)?;
                    let a = interpret_expression(&args[0], variables)?;
                    let b = interpret_expression(&args[1], variables)?;
                    Ok(if a >= b { 1.0 } else { 0.0 })
                }
                "<" => {
                    asserts_arg_count("<", args, 2)?;
                    let a = interpret_expression(&args[0], variables)?;
                    let b = interpret_expression(&args[1], variables)?;
                    Ok(if a < b { 1.0 } else { 0.0 })
                }
                "<=" => {
                    asserts_arg_count("<=", args, 2)?;
                    let a = interpret_expression(&args[0], variables)?;
                    let b = interpret_expression(&args[1], variables)?;
                    Ok(if a <= b { 1.0 } else { 0.0 })
                }
                "and" => {
                    for arg in args {
                        let v = interpret_expression(arg, variables)?;
                        if !is_truthy_number(v) {
                            return Ok(0.0);
                        }
                    }
                    Ok(1.0)
                }
                "or" => {
                    for arg in args {
                        let v = interpret_expression(arg, variables)?;
                        if is_truthy_number(v) {
                            return Ok(1.0);
                        }
                    }
                    Ok(0.0)
                }
                "not" => {
                    asserts_arg_count("not", args, 1)?;
                    let v = interpret_expression(&args[0], variables)?;
                    Ok(if is_truthy_number(v) { 0.0 } else { 1.0 })
                }
                "special:diceCost" => Ok(variables
                    .get(DICE_COST_KEY)
                    .copied()
                    .unwrap_or(f64::NAN)),
                "special:inInitialPile" => Ok(variables
                    .get(IN_INITIAL_PILE_KEY)
                    .copied()
                    .unwrap_or(f64::NAN)),
                _ => Err(QueryError::message(format!(
                    "Unknown expression type: {}",
                    stringify_head(expr)
                ))),
            }
        }
    }
}

fn stringify_head(expr: &Expression) -> String {
    match expr {
        Expression::String(s) => s.clone(),
        Expression::Number(n) => n.to_string(),
        Expression::List(items) => items
            .first()
            .map(stringify_head)
            .unwrap_or_else(|| "undefined".to_string()),
    }
}

/// Estimated max bracket depth of a serialized expression; kept for parity with
/// the TS compile/interpret heuristic.
pub fn estimate_expression_depth(json_key: &str) -> usize {
    let mut depth: i32 = 0;
    let mut max_depth: i32 = 0;
    for ch in json_key.chars() {
        if ch == '[' {
            depth += 1;
        } else if ch == ']' {
            depth -= 1;
        }
        if depth > max_depth {
            max_depth = depth;
        }
    }
    max_depth.max(0) as usize
}

pub fn should_compile_expression(depth: usize, run_count_hint: usize) -> bool {
    depth > 3 || (depth >= 2 && run_count_hint > 5) || run_count_hint > 15
}

fn compare_projections(a: &[f64], b: &[f64]) -> Ordering {
    let size = a.len().min(b.len());
    for i in 0..size {
        let a_nan = a[i].is_nan();
        let b_nan = b[i].is_nan();
        if a_nan != b_nan {
            return if a_nan {
                Ordering::Greater
            } else {
                Ordering::Less
            };
        }
        if a[i] < b[i] {
            return Ordering::Less;
        }
        if a[i] > b[i] {
            return Ordering::Greater;
        }
    }
    a.len().cmp(&b.len())
}

fn js_slice_limit(len: usize, limit: f64) -> usize {
    if limit.is_nan() {
        return 0;
    }
    if limit == f64::INFINITY {
        return len;
    }
    if limit == f64::NEG_INFINITY {
        return 0;
    }
    // JS `slice(0, limit)` uses ToIntegerOrInfinity (truncate toward zero).
    let int = limit.trunc();
    if int < 0.0 {
        let cut = -int;
        if cut >= len as f64 {
            0
        } else {
            len - cut as usize
        }
    } else if int >= len as f64 {
        len
    } else {
        int as usize
    }
}

#[derive(Clone)]
enum CompiledSpec {
    Expr(Expression),
    Fn(Rc<dyn Fn(&StateVariables) -> f64>),
}

impl CompiledSpec {
    fn eval(&self, variables: &StateVariables) -> QueryResult<f64> {
        match self {
            CompiledSpec::Expr(expr) => interpret_expression(expr, variables),
            CompiledSpec::Fn(f) => Ok(f(variables)),
        }
    }
}

fn position_index(state: &GameState, who: u8, character_id: i64) -> QueryResult<usize> {
    let player = state
        .players
        .get(who as usize)
        .ok_or_else(|| QueryError::message(format!("Invalid who {who}")))?;
    player
        .characters
        .iter()
        .position(|ch| ch.id == character_id)
        .ok_or_else(|| QueryError::message("Invalid character index"))
}

fn satisfy_position(
    state: &GameState,
    who: u8,
    character_id: i64,
    pos: &str,
) -> QueryResult<bool> {
    let player = state
        .players
        .get(who as usize)
        .ok_or_else(|| QueryError::message(format!("Invalid who {who}")))?;
    let active_idx = player
        .characters
        .iter()
        .position(|ch| ch.id == player.active_character_id)
        .ok_or_else(|| {
            QueryError::message(format!(
                "Invalid active character id {}",
                player.active_character_id
            ))
        })?;
    let length = player.characters.len();
    let is_active = player.active_character_id == character_id;
    match pos {
        "active" => Ok(is_active),
        "standby" => Ok(!is_active),
        "next" | "prev" => {
            if is_active {
                return Ok(false);
            }
            if length == 0 {
                return Ok(false);
            }
            let dx: isize = if pos == "next" { 1 } else { -1 };
            let len = length as isize;
            let mut current_idx = active_idx as isize;
            let mut iterations = 0usize;
            loop {
                current_idx = (current_idx + dx + len) % len;
                let alive = char_alive(&player.characters[current_idx as usize]);
                // JS: while (!variables.alive) { ... }
                if matches!(alive, Some(v) if v != 0.0 && !v.is_nan()) {
                    break;
                }
                iterations += 1;
                if iterations > length {
                    return Ok(false);
                }
            }
            Ok(player.characters[current_idx as usize].id == character_id)
        }
        _ => Err(QueryError::message(format!("Invalid position {pos}"))),
    }
}

pub struct QueryRunner<'a> {
    pub state: &'a GameState,
    pub who: u8,
    entities: Vec<EntityEntry>,
    entity_map: HashMap<i64, usize>,
    characters: HashSet<i64>,
    entities_on_characters: HashSet<i64>,
    attachables: HashSet<i64>,
    attachments: HashSet<i64>,
    functions: HashMap<String, Rc<dyn Fn(&StateVariables) -> f64>>,
}

impl<'a> QueryRunner<'a> {
    pub fn new(state: &'a GameState) -> Self {
        let with_area = getAllEntitiesWithArea(state, false);
        let mut entities = Vec::with_capacity(with_area.len());
        let mut entity_map = HashMap::new();
        let mut characters = HashSet::new();
        let mut entities_on_characters = HashSet::new();
        let mut attachables = HashSet::new();
        let mut attachments = HashSet::new();
        for (i, item) in with_area.into_iter().enumerate() {
            let id = item.state.id();
            let ty = state_definition_type(&item.state).to_string();
            let area_type = area_type_name(&item.area);
            let entry = EntityEntry {
                state: item.state,
                area: item.area,
                index: i,
            };
            entity_map.insert(id, i);
            if ty == "character" {
                characters.insert(id);
            } else if area_type == "characters" {
                entities_on_characters.insert(id);
            }
            if area_type == "hands" || area_type == "pile" {
                attachables.insert(id);
            }
            if ty == "attachment" {
                attachments.insert(id);
            }
            entities.push(entry);
        }
        Self {
            state,
            who: 0,
            entities,
            entity_map,
            characters,
            entities_on_characters,
            attachables,
            attachments,
            functions: HashMap::new(),
        }
    }

    pub fn set_who(&mut self, who: u8) {
        self.who = who;
    }

    /// Registers a Rust function that can be referenced by `(fn "<code>")`
    /// specs using the exact same `code` string.
    pub fn register_function<F>(&mut self, code: impl Into<String>, f: F)
    where
        F: Fn(&StateVariables) -> f64 + 'static,
    {
        self.functions.insert(code.into(), Rc::new(f));
    }

    fn all_indices(&self) -> Vec<usize> {
        (0..self.entities.len()).collect()
    }

    fn subset_indices(&self, ids: &HashSet<i64>) -> Vec<usize> {
        self.entities
            .iter()
            .enumerate()
            .filter(|(_, e)| ids.contains(&e.state.id()))
            .map(|(i, _)| i)
            .collect()
    }

    fn create_variable_param(&self, entry: &EntityEntry) -> StateVariables {
        let mut map: StateVariables = HashMap::new();
        for (k, v) in state_variables(&entry.state) {
            if let VariableValue::Int(i) = v {
                map.insert(k.clone(), *i as f64);
            }
        }
        let ty = state_definition_type(&entry.state);
        let is_action_card = matches!(ty, "equipment" | "support" | "eventCard");
        if is_action_card {
            map.insert(
                DICE_COST_KEY.to_string(),
                self.dice_cost_size_of_card(entry),
            );
            map.insert(
                IN_INITIAL_PILE_KEY.to_string(),
                self.in_initial_pile(entry),
            );
        }
        map
    }

    /// Port of `diceCostSizeOfCard`. The ported `EntityDefinition` does not yet
    /// carry skill/dice-cost data, so this returns the TS fallback of `0`
    /// (TODO: evaluate play skill dice costs and attachment modifications).
    fn dice_cost_size_of_card(&self, _entry: &EntityEntry) -> f64 {
        0.0
    }

    /// Port of the `special:inInitialPile` special variable. The ported
    /// `PlayerState` does not yet contain `initialPile`, so this returns `0`
    /// (TODO: expose `PlayerState::initial_pile` on the state port).
    fn in_initial_pile(&self, _entry: &EntityEntry) -> f64 {
        0.0
    }

    fn compile_spec(&self, spec: &Expression, _run_count_hint: usize) -> QueryResult<CompiledSpec> {
        let list = spec
            .as_list()
            .ok_or_else(|| QueryError::message(format!("Unknown orderBy/variable spec: {}", stringify_head(spec))))?;
        let head = list
            .first()
            .and_then(Expression::as_str)
            .ok_or_else(|| QueryError::message("Unknown orderBy/variable spec: undefined"))?;
        match head {
            "expr" => {
                let expr = list
                    .get(1)
                    .cloned()
                    .ok_or_else(|| QueryError::message("Missing expression in spec"))?;
                // The TS implementation chooses between compile/interpret based
                // on depth and run count; in Rust we always interpret.
                Ok(CompiledSpec::Expr(expr))
            }
            "fn" => {
                let code = list
                    .get(1)
                    .and_then(Expression::as_str)
                    .ok_or_else(|| QueryError::message("Missing function code in spec"))?;
                let f = self
                    .functions
                    .get(code)
                    .cloned()
                    .ok_or_else(|| QueryError::unsupported_function(code))?;
                Ok(CompiledSpec::Fn(f))
            }
            other => Err(QueryError::message(format!(
                "Unknown orderBy/variable spec: {other}"
            ))),
        }
    }

    pub fn execute_states(&self, expr: &Expression) -> QueryResult<Vec<AnyState>> {
        let indices = self.execute_indices(expr)?;
        Ok(indices
            .into_iter()
            .map(|i| self.entities[i].state.clone())
            .collect())
    }

    pub fn execute(&self, expr: &Expression) -> QueryResult<Vec<EntityEntry>> {
        let indices = self.execute_indices(expr)?;
        Ok(indices
            .into_iter()
            .map(|i| self.entities[i].clone())
            .collect())
    }

    pub fn execute_indices(&self, expr: &Expression) -> QueryResult<Vec<usize>> {
        if let Expression::List(list) = expr {
            if list.first().and_then(Expression::as_str) == Some("orderBy") {
                let unordered_query = list
                    .get(1)
                    .ok_or_else(|| QueryError::message("Missing targetQuery in orderBy"))?;
                let order_by_list = list
                    .get(2)
                    .and_then(Expression::as_list)
                    .ok_or_else(|| QueryError::message("Missing orderBySpec list in orderBy"))?;
                let limit = list
                    .get(3)
                    .and_then(Expression::as_number)
                    .ok_or_else(|| QueryError::message("Missing limit in orderBy"))?;

                let all = self.all_indices();
                let unordered_raw = self.execute_unordered(unordered_query, &all)?;
                // TS wraps the result in a Set.
                let mut seen = HashSet::new();
                let mut unordered_result = Vec::new();
                for idx in unordered_raw {
                    if seen.insert(idx) {
                        unordered_result.push(idx);
                    }
                }

                let mut specs: Vec<CompiledSpec> = Vec::with_capacity(order_by_list.len());
                for spec in order_by_list {
                    specs.push(self.compile_spec(spec, unordered_result.len())?);
                }

                let mut projected: Vec<(usize, Vec<f64>)> =
                    Vec::with_capacity(unordered_result.len());
                for &idx in &unordered_result {
                    let entry = &self.entities[idx];
                    let variables = self.create_variable_param(entry);
                    let mut projection = Vec::with_capacity(specs.len() + 1);
                    for spec in &specs {
                        projection.push(spec.eval(&variables)?);
                    }
                    projection.push(entry.index as f64);
                    projected.push((idx, projection));
                }
                projected.sort_by(|a, b| compare_projections(&a.1, &b.1));
                let take = js_slice_limit(projected.len(), limit);
                return Ok(projected
                    .into_iter()
                    .take(take)
                    .map(|(idx, _)| idx)
                    .collect());
            }
        }

        let all = self.all_indices();
        let mut result = self.execute_unordered(expr, &all)?;
        result.sort_by_key(|&idx| self.entities[idx].index);
        Ok(result)
    }

    pub fn execute_unordered(
        &self,
        expr: &Expression,
        universe: &[usize],
    ) -> QueryResult<Vec<usize>> {
        let list = expr
            .as_list()
            .ok_or_else(|| QueryError::message(format!("Unknown query operator: {}", stringify_head(expr))))?;
        let op = list
            .first()
            .and_then(Expression::as_str)
            .ok_or_else(|| QueryError::message("Unknown query operator: undefined"))?;

        match op {
            // basic
            "area" => {
                let area_type = list
                    .get(1)
                    .and_then(Expression::as_str)
                    .ok_or_else(|| QueryError::message("Missing areaSpec"))?;
                let by_path = list
                    .get(2)
                    .and_then(Expression::as_str)
                    .ok_or_else(|| QueryError::message("Missing byPath"))?
                    == "true";
                let mut out = Vec::new();
                for &idx in universe {
                    let entry = &self.entities[idx];
                    if area_type_name(&entry.area) != area_type {
                        continue;
                    }
                    let type_ok = if !by_path {
                        true
                    } else {
                        match area_type {
                            "characters" => state_definition_type(&entry.state) == "character",
                            "hands" | "pile" => state_definition_type(&entry.state) != "attachment",
                            _ => true,
                        }
                    };
                    if type_ok {
                        out.push(idx);
                    }
                }
                Ok(out)
            }
            "defeated" => {
                let spec = list
                    .get(1)
                    .and_then(Expression::as_str)
                    .ok_or_else(|| QueryError::message("Missing defeatedSpec"))?;
                let mut out = Vec::new();
                for &idx in universe {
                    let entry = &self.entities[idx];
                    let is_defeated = entry_variable(entry, "alive") == Some(0.0);
                    let keep = if spec == "only" {
                        is_defeated
                    } else {
                        !is_defeated
                    };
                    if keep {
                        out.push(idx);
                    }
                }
                Ok(out)
            }
            "definition" => {
                let def_id = list
                    .get(1)
                    .and_then(Expression::as_number)
                    .ok_or_else(|| QueryError::message("Missing definitionId"))?;
                let mut out = Vec::new();
                for &idx in universe {
                    if state_definition_id(&self.entities[idx].state) as f64 == def_id {
                        out.push(idx);
                    }
                }
                Ok(out)
            }
            "id" => {
                let id = list
                    .get(1)
                    .and_then(Expression::as_number)
                    .ok_or_else(|| QueryError::message("Missing idValue"))?;
                if let Some(idx) = self
                    .entities
                    .iter()
                    .position(|e| e.state.id() as f64 == id)
                {
                    Ok(vec![idx])
                } else {
                    Ok(Vec::new())
                }
            }
            "offStage" => Ok(universe
                .iter()
                .copied()
                .filter(|&idx| {
                    OFF_STAGE_AREAS.contains(&area_type_name(&self.entities[idx].area))
                })
                .collect()),
            "onStage" => Ok(universe
                .iter()
                .copied()
                .filter(|&idx| {
                    !OFF_STAGE_AREAS.contains(&area_type_name(&self.entities[idx].area))
                })
                .collect()),
            "position" => {
                let pos = list
                    .get(1)
                    .and_then(Expression::as_str)
                    .ok_or_else(|| QueryError::message("Missing positionSpec"))?;
                let mut out = Vec::new();
                for &idx in universe {
                    let entry = &self.entities[idx];
                    if !matches!(entry.state, AnyState::Character(_)) {
                        continue;
                    }
                    if satisfy_position(
                        self.state,
                        area_who(&entry.area),
                        entry.state.id(),
                        pos,
                    )? {
                        out.push(idx);
                    }
                }
                Ok(out)
            }
            "tag" => {
                let tag = list
                    .get(1)
                    .and_then(Expression::as_str)
                    .ok_or_else(|| QueryError::message("Missing tagValue"))?;
                Ok(universe
                    .iter()
                    .copied()
                    .filter(|&idx| {
                        state_tags(&self.entities[idx].state)
                            .iter()
                            .any(|t| *t == tag)
                    })
                    .collect())
            }
            "type" => {
                let ty = list
                    .get(1)
                    .and_then(Expression::as_str)
                    .ok_or_else(|| QueryError::message("Missing typeSpec"))?;
                Ok(universe
                    .iter()
                    .copied()
                    .filter(|&idx| state_definition_type(&self.entities[idx].state) == ty)
                    .collect())
            }
            "variables" => {
                let spec = list
                    .get(1)
                    .ok_or_else(|| QueryError::message("Missing variableSpec"))?;
                let compiled = self.compile_spec(spec, self.entities.len())?;
                let mut out = Vec::new();
                for &idx in universe {
                    let entry = &self.entities[idx];
                    let variables = self.create_variable_param(entry);
                    if is_truthy_number(compiled.eval(&variables)?) {
                        out.push(idx);
                    }
                }
                Ok(out)
            }
            "who" => {
                let who_desc = list
                    .get(1)
                    .and_then(Expression::as_str)
                    .ok_or_else(|| QueryError::message("Missing whoSpec"))?;
                let who = match who_desc {
                    "my" => self.who,
                    "opp" => flip_who(self.who),
                    other => {
                        return Err(QueryError::message(format!(
                            "Unknown who spec: {other}"
                        )))
                    }
                };
                Ok(universe
                    .iter()
                    .copied()
                    .filter(|&idx| area_who(&self.entities[idx].area) == who)
                    .collect())
            }

            // complex
            "recentOppFrom" => {
                let base = list
                    .get(1)
                    .ok_or_else(|| QueryError::message("Missing operand"))?;
                let char_indices = self.subset_indices(&self.characters);
                let base_entries = self.execute_unordered(base, &char_indices)?;
                let mut results = Vec::new();
                let mut results_seen = HashSet::new();
                for base_idx_entry in base_entries {
                    let base_entry = &self.entities[base_idx_entry];
                    let base_idx = position_index(
                        self.state,
                        area_who(&base_entry.area),
                        base_entry.state.id(),
                    )?;
                    let target_who = flip_who(area_who(&base_entry.area));
                    let mut target_chs: Vec<(usize, usize)> = Vec::new();
                    for &char_idx in &char_indices {
                        let entry = &self.entities[char_idx];
                        if area_who(&entry.area) != target_who {
                            continue;
                        }
                        let pos =
                            position_index(self.state, area_who(&entry.area), entry.state.id())?;
                        target_chs.push((char_idx, pos));
                    }
                    target_chs.sort_by_key(|&(_, pos)| pos);
                    if target_chs.is_empty()
                        || target_chs
                            .iter()
                            .all(|&(entry_idx, _)| {
                                entry_variable(&self.entities[entry_idx], "alive") == Some(0.0)
                            })
                    {
                        continue;
                    }
                    // The first character also participates as the position
                    // "after the tail" for cyclic distance calculation.
                    let mut ordered: Vec<(usize, usize)> =
                        Vec::with_capacity(target_chs.len() + 1);
                    ordered.push((target_chs[0].0, target_chs.len()));
                    ordered.extend(target_chs.iter().copied());
                    let key = |&(entry_idx, i): &(usize, usize)| -> f64 {
                        if entry_variable(&self.entities[entry_idx], "alive") == Some(0.0) {
                            f64::INFINITY
                        } else {
                            (i as f64 - base_idx as f64).abs()
                        }
                    };
                    ordered.sort_by(|a, b| {
                        key(a)
                            .partial_cmp(&key(b))
                            .unwrap_or(Ordering::Equal)
                    });
                    let chosen = ordered[0].0;
                    if results_seen.insert(chosen) {
                        results.push(chosen);
                    }
                }
                Ok(results)
            }
            "tagOf" => {
                let category = list
                    .get(1)
                    .and_then(Expression::as_str)
                    .ok_or_else(|| QueryError::message("Missing tagType"))?;
                let base = list
                    .get(2)
                    .ok_or_else(|| QueryError::message("Missing referencedQuery"))?;
                let char_indices = self.subset_indices(&self.characters);
                let base_entries = self.execute_unordered(base, &char_indices)?;
                if base_entries.len() != 1 {
                    // TS logs console.warn + console.trace here; omitted in port.
                }
                let base_tags: Vec<&str> = base_entries
                    .iter()
                    .flat_map(|&idx| state_tags(&self.entities[idx].state))
                    .collect();
                let categorized: &[&str] = match category {
                    "weapon" => &WEAPON_CARD_TAGS[..],
                    "element" => &ELEMENT_TAGS[..],
                    _ => &[],
                };
                let filtered_tags: Vec<&str> = base_tags
                    .into_iter()
                    .filter(|tag| categorized.iter().any(|c| c == tag))
                    .collect();
                Ok(universe
                    .iter()
                    .copied()
                    .filter(|&idx| {
                        state_tags(&self.entities[idx].state)
                            .iter()
                            .any(|tag| filtered_tags.iter().any(|f| f == tag))
                    })
                    .collect())
            }

            // relationals
            "has" => {
                let operand = list
                    .get(1)
                    .ok_or_else(|| QueryError::message("Missing operand"))?;
                let on_chars = self.subset_indices(&self.entities_on_characters);
                let operand_entries = self.execute_unordered(operand, &on_chars)?;
                let operand_ids: HashSet<i64> = operand_entries
                    .into_iter()
                    .map(|idx| self.entities[idx].state.id())
                    .collect();
                let mut out = Vec::new();
                for &idx in universe {
                    if let AnyState::Character(ch) = &self.entities[idx].state {
                        if ch
                            .entities
                            .iter()
                            .any(|e| operand_ids.contains(&e.id))
                        {
                            out.push(idx);
                        }
                    }
                }
                Ok(out)
            }
            "at" => {
                let operand = list
                    .get(1)
                    .ok_or_else(|| QueryError::message("Missing operand"))?;
                let char_indices = self.subset_indices(&self.characters);
                let operand_entries = self.execute_unordered(operand, &char_indices)?;
                let operand_entries_set: HashSet<i64> = operand_entries
                    .into_iter()
                    .map(|idx| self.entities[idx].state.id())
                    .collect();
                let mut out = Vec::new();
                for &idx in universe {
                    let entry = &self.entities[idx];
                    if area_type_name(&entry.area) != "characters" {
                        continue;
                    }
                    if state_definition_type(&entry.state) == "character" {
                        continue;
                    }
                    if let Some(char_id) = area_character_id(&entry.area) {
                        if operand_entries_set.contains(&(char_id as i64)) {
                            out.push(idx);
                        }
                    }
                }
                Ok(out)
            }
            "on" => {
                let operand = list
                    .get(1)
                    .ok_or_else(|| QueryError::message("Missing operand"))?;
                let attachable_indices = self.subset_indices(&self.attachables);
                let operand_entries = self.execute_unordered(operand, &attachable_indices)?;
                let operand_entries_set: HashSet<i64> = operand_entries
                    .into_iter()
                    .map(|idx| self.entities[idx].state.id())
                    .collect();
                let mut out = Vec::new();
                for &idx in universe {
                    let entry = &self.entities[idx];
                    let area_type = area_type_name(&entry.area);
                    if area_type != "hands" && area_type != "pile" {
                        continue;
                    }
                    if state_definition_type(&entry.state) != "attachment" {
                        continue;
                    }
                    if let Some(card_id) = area_card_id(&entry.area) {
                        if operand_entries_set.contains(&(card_id as i64)) {
                            out.push(idx);
                        }
                    }
                }
                Ok(out)
            }
            "with" => {
                let operand = list
                    .get(1)
                    .ok_or_else(|| QueryError::message("Missing operand"))?;
                let attachment_indices = self.subset_indices(&self.attachments);
                let operand_entries = self.execute_unordered(operand, &attachment_indices)?;
                let operand_ids: HashSet<i64> = operand_entries
                    .into_iter()
                    .map(|idx| self.entities[idx].state.id())
                    .collect();
                let mut out = Vec::new();
                for &idx in universe {
                    if let AnyState::Entity(entity) = &self.entities[idx].state {
                        if entity
                            .attachments
                            .iter()
                            .any(|a| operand_ids.contains(&a.id))
                        {
                            out.push(idx);
                        }
                    }
                }
                Ok(out)
            }

            // unary
            "not" => {
                let operand = list
                    .get(1)
                    .ok_or_else(|| QueryError::message("Missing operand"))?;
                let all = self.all_indices();
                let operand_entries = self.execute_unordered(operand, &all)?;
                let operand_set: HashSet<usize> = operand_entries.into_iter().collect();
                Ok(universe
                    .iter()
                    .copied()
                    .filter(|idx| !operand_set.contains(idx))
                    .collect())
            }

            // binaries
            "exclude" => {
                let left = list
                    .get(1)
                    .ok_or_else(|| QueryError::message("Missing lhs"))?;
                let right = list
                    .get(2)
                    .ok_or_else(|| QueryError::message("Missing rhs"))?;
                let all = self.all_indices();
                let left_entries = self.execute_unordered(left, &all)?;
                let right_entries = self.execute_unordered(right, &left_entries)?;
                let right_set: HashSet<usize> = right_entries.into_iter().collect();
                Ok(left_entries
                    .into_iter()
                    .filter(|idx| !right_set.contains(idx))
                    .collect())
            }
            "intersection" => {
                let mut curr_universe = universe.to_vec();
                for operand in list.iter().skip(1) {
                    let operand_entries = self.execute_unordered(operand, &curr_universe)?;
                    let operand_set: HashSet<usize> = operand_entries.into_iter().collect();
                    curr_universe.retain(|idx| operand_set.contains(idx));
                }
                Ok(curr_universe)
            }
            "orElse" => {
                let left = list
                    .get(1)
                    .ok_or_else(|| QueryError::message("Missing lhs"))?;
                let right = list
                    .get(2)
                    .ok_or_else(|| QueryError::message("Missing rhs"))?;
                let all = self.all_indices();
                let left_entries = self.execute_unordered(left, &all)?;
                if !left_entries.is_empty() {
                    Ok(left_entries)
                } else {
                    self.execute_unordered(right, &all)
                }
            }
            "union" => {
                let mut result: Vec<usize> = Vec::new();
                let mut seen: HashSet<usize> = HashSet::new();
                for operand in list.iter().skip(1) {
                    let operand_entries = self.execute_unordered(operand, universe)?;
                    for idx in operand_entries {
                        if seen.insert(idx) {
                            result.push(idx);
                        }
                    }
                }
                Ok(result)
            }
            _ => Err(QueryError::message(format!(
                "Unknown query operator: {}",
                stringify_head(expr)
            ))),
        }
    }
}

pub fn runSExprQuery(
    state: &GameState,
    who: u8,
    expr: &Expression,
) -> QueryResult<Vec<AnyState>> {
    if who > 1 {
        return Err(QueryError::message(format!("Invalid who {who}")));
    }
    let mut runner = QueryRunner::new(state);
    runner.who = who;
    runner.execute_states(expr)
}

pub fn run_sexpr_query(
    state: &GameState,
    who: u8,
    expr: &Expression,
) -> QueryResult<Vec<AnyState>> {
    runSExprQuery(state, who, expr)
}

pub fn runQuery(
    state: &GameState,
    who: u8,
    query: &dyn IQuery,
) -> QueryResult<Vec<AnyState>> {
    let expr = query.toExpression();
    runSExprQuery(state, who, &expr)
}

pub fn run_query(
    state: &GameState,
    who: u8,
    query: &dyn IQuery,
) -> QueryResult<Vec<AnyState>> {
    runQuery(state, who, query)
}
