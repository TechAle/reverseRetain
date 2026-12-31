//! Draft port of `packages/core/src/io.ts` (piovium/genius-invokation).
//!
//! The TS file exposes protobuf-shaped states/mutations/actions and transport
//! interfaces (`PlayerIO`). The protobuf-generated `@gi-tcg/typings` types are
//! not ported to Rust yet, so this draft keeps the control-flow traits and
//! response validation, and exposes protobuf payloads as `serde_json::Value`
//! with the same `$case` / camelCase field names. Replace the JSON values with
//! typed structs once `typings` is ported.
#![allow(dead_code)]

use std::rc::Rc;

use serde_json::{json, Value};

use super::engine::contracts::{
    self, BoxFuture, ExposedMutation as EngineExposedMutation, HealKind,
};
use super::error::GiTcgError;
use crate::port::character::CharacterDefinition;
use crate::port::entity::{
    EntityArea, EntityDefinition, USAGE_PER_ROUND_VARIABLE_NAMES,
};
use crate::port::enums::{
    DiceType, CHARACTER_TAG_BARRIER, CHARACTER_TAG_BOND_OF_LIFE, CHARACTER_TAG_DISABLE_SKILL,
    CHARACTER_TAG_NIGHTSOULS_BLESSING, CHARACTER_TAG_SHIELD, CARD_TAG_ABYSS,
    CARD_TAG_CONDUCTIVE,
};
use crate::port::state::{
    AnyState, AttachmentState, CharacterState, EntityState, GameState, PhaseType, PlayerState,
};

// ---------------------------------------------------------------------------
// Transport traits (core structs/traits only; no transport implementation)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RpcMethod {
    Action,
    ChooseActive,
    RerollDice,
    SelectOption,
    SelectCard,
    SwitchHands,
}

impl RpcMethod {
    pub fn as_str(&self) -> &'static str {
        match self {
            RpcMethod::Action => "action",
            RpcMethod::ChooseActive => "chooseActive",
            RpcMethod::RerollDice => "rerollDice",
            RpcMethod::SelectOption => "selectOption",
            RpcMethod::SelectCard => "selectCard",
            RpcMethod::SwitchHands => "switchHands",
        }
    }
}

/// Port of `PbPlayerStatus` values used by `player.ts` / `game.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlayerStatus {
    Unspecified,
    Acting,
    ChoosingActive,
    SelectingCards,
    SelectingOptions,
    Rerolling,
    SwitchingHands,
}

impl PlayerStatus {
    pub fn as_i32(&self) -> i32 {
        match self {
            PlayerStatus::Unspecified => 0,
            PlayerStatus::Acting => 1,
            PlayerStatus::ChoosingActive => 2,
            PlayerStatus::SelectingCards => 4,
            PlayerStatus::SelectingOptions => 5,
            PlayerStatus::Rerolling => 6,
            PlayerStatus::SwitchingHands => 7,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            PlayerStatus::Unspecified => "UNSPECIFIED",
            PlayerStatus::Acting => "ACTING",
            PlayerStatus::ChoosingActive => "CHOOSING_ACTIVE",
            PlayerStatus::SelectingCards => "SELECTING_CARDS",
            PlayerStatus::SelectingOptions => "SELECTING_OPTIONS",
            PlayerStatus::Rerolling => "REROLLING",
            PlayerStatus::SwitchingHands => "SWITCHING_HANDS",
        }
    }
}

/// JSON-shaped notification replacing the protobuf `Notification` until
/// `@gi-tcg/typings` is ported.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Notification {
    pub mutation: Vec<Value>,
    pub state: Value,
}

/// `PlayerIO` from `io.ts`. `rpc` mirrors the async request/response pair;
/// implementations may reject with `GiTcgError::io`.
pub trait PlayerIO {
    fn notify(&self, notification: &Notification);
    fn rpc(
        &self,
        method: RpcMethod,
        request: Value,
    ) -> BoxFuture<Result<Value, GiTcgError>>;
}

/// `CancellablePlayerIO` from `io.ts`.
pub trait CancellablePlayerIO: PlayerIO {
    fn cancel_rpc(&self) {}
}

/// `PauseHandler` from `io.ts`.
pub trait PauseHandler {
    fn on_pause(
        &self,
        state: GameState,
        mutations: Vec<contracts::Mutation>,
        can_resume: bool,
    ) -> BoxFuture<Result<(), GiTcgError>>;
}

/// `IoErrorHandler` from `io.ts`.
pub trait IoErrorHandler {
    fn handle(&self, error: &GiTcgError);
}

/// Callback-based pause handler wrapper.
pub struct FnPauseHandler<F>(pub F);

impl<F> PauseHandler for FnPauseHandler<F>
where
    F: Fn(
            GameState,
            Vec<contracts::Mutation>,
            bool,
        ) -> BoxFuture<Result<(), GiTcgError>>
        + 'static,
{
    fn on_pause(
        &self,
        state: GameState,
        mutations: Vec<contracts::Mutation>,
        can_resume: bool,
    ) -> BoxFuture<Result<(), GiTcgError>> {
        (self.0)(state, mutations, can_resume)
    }
}

/// Default `PlayerIO` used by `player.ts` (`DEFAULT_PLAYER_IO`): no-op notify
/// and an rpc that fails with "Not implemented".
pub struct DefaultPlayerIO;

impl PlayerIO for DefaultPlayerIO {
    fn notify(&self, _notification: &Notification) {}
    fn rpc(&self, _method: RpcMethod, _request: Value) -> BoxFuture<Result<Value, GiTcgError>> {
        Box::pin(async {
            Err(GiTcgError::core_internal("Not implemented"))
        })
    }
}

/// `mergeIo` from `io.ts`: notifications and cancellations are forwarded to
/// all IOs, but only `main_io`'s rpc response is accepted.
pub struct MergedIo {
    pub main_io: Rc<dyn PlayerIO>,
    pub rest_ios: Vec<Rc<dyn CancellablePlayerIO>>,
}

impl PlayerIO for MergedIo {
    fn notify(&self, notification: &Notification) {
        self.main_io.notify(notification);
        for io in &self.rest_ios {
            io.notify(notification);
        }
    }

    fn rpc(
        &self,
        method: RpcMethod,
        request: Value,
    ) -> BoxFuture<Result<Value, GiTcgError>> {
        for io in &self.rest_ios {
            // Fire-and-forget request mirror; response is ignored.
            let _ = io.rpc(method, request.clone());
        }
        let main = self.main_io.clone();
        let rest = self.rest_ios.clone();
        Box::pin(async move {
            let result = main.rpc(method, request).await;
            for io in &rest {
                io.cancel_rpc();
            }
            result
        })
    }
}

pub fn merge_io(
    main_io: Rc<dyn PlayerIO>,
    rest_ios: Vec<Rc<dyn CancellablePlayerIO>>,
) -> MergedIo {
    MergedIo { main_io, rest_ios }
}

// ---------------------------------------------------------------------------
// RPC response validation
// ---------------------------------------------------------------------------

/// `verifyRpcResponse` from `io.ts`. Returns `Err(message)` to mirror the TS
/// thrown `Error` that is caught and converted into `GiTcgIoError` by `rpc`.
pub fn verify_rpc_response(method: RpcMethod, response: &Value) -> Result<(), String> {
    let Some(obj) = response.as_object() else {
        return Err(format!("Invalid response of {}: {response}", method.as_str()));
    };
    match method {
        RpcMethod::Action => {
            let Some(idx) = obj.get("chosenActionIndex") else {
                return Err("Invalid response of action: no chosenActionIndex".to_string());
            };
            let Some(n) = idx.as_f64() else {
                return Err("Invalid response of action: no chosenActionIndex".to_string());
            };
            if n.fract() != 0.0 || idx.as_i64().is_none() {
                return Err(
                    "Invalid response of action: chosenActionIndex is not an integer".to_string(),
                );
            }
            let Some(used) = obj.get("usedDice") else {
                return Err("Invalid response of action: no usedDice".to_string());
            };
            let Some(arr) = used.as_array() else {
                return Err("Invalid response of action: no usedDice".to_string());
            };
            if arr.iter().any(|d| d.as_f64().is_none()) {
                return Err("Invalid response of action: no usedDice".to_string());
            }
        }
        RpcMethod::ChooseActive => {
            if obj.get("activeCharacterId").and_then(Value::as_f64).is_none() {
                return Err("Invalid response of chooseActive: no activeCharacterId".to_string());
            }
        }
        RpcMethod::RerollDice => {
            let Some(arr) = obj.get("diceToReroll").and_then(Value::as_array) else {
                return Err("Invalid response of rerollDice: no diceToReroll".to_string());
            };
            if arr.iter().any(|d| d.as_f64().is_none()) {
                return Err("Invalid response of rerollDice: no diceToReroll".to_string());
            }
        }
        RpcMethod::SelectOption => {
            let Some(idx) = obj.get("selectedIndex") else {
                return Err(
                    "Invalid response of selectOption: selectedIndex is not an integer".to_string(),
                );
            };
            if idx.as_i64().is_none() {
                return Err(
                    "Invalid response of selectOption: selectedIndex is not an integer".to_string(),
                );
            }
        }
        RpcMethod::SelectCard => {
            if obj
                .get("selectedDefinitionId")
                .and_then(Value::as_f64)
                .is_none()
            {
                return Err(
                    "Invalid response of selectCard: no selectedDefinitionId".to_string(),
                );
            }
        }
        RpcMethod::SwitchHands => {
            let Some(arr) = obj.get("removedHandIds").and_then(Value::as_array) else {
                return Err("Invalid response of switchHands: no removedHandIds".to_string());
            };
            if arr.iter().any(|d| d.as_f64().is_none()) {
                return Err("Invalid response of switchHands: no removedHandIds".to_string());
            }
            let mut seen = std::collections::HashSet::new();
            for id in arr {
                let n = id.as_i64().unwrap_or_default();
                if !seen.insert(n) {
                    return Err("Invalid response of switchHands: duplicate card ids".to_string());
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Exposure helpers (mirror io.ts; JSON-shaped until typings is ported)
// ---------------------------------------------------------------------------

pub fn expose_phase_type(phase: PhaseType) -> &'static str {
    match phase {
        PhaseType::InitActives => "INIT_ACTIVES",
        PhaseType::InitHands => "INIT_HANDS",
        PhaseType::Roll => "ROLL",
        PhaseType::Action => "ACTION",
        PhaseType::End => "END",
        PhaseType::GameEnd => "GAME_END",
    }
}

pub fn expose_entity_where(where_: &str) -> &'static str {
    match where_ {
        "characters" => "CHARACTER",
        "combatStatuses" => "COMBAT_STATUS",
        "summons" => "SUMMON",
        "supports" => "SUPPORT",
        "hands" => "HAND",
        "pile" => "PILE",
        _ => "UNSPECIFIED",
    }
}

pub fn expose_entity_type(type_: &str) -> &'static str {
    match type_ {
        "eventCard" => "EVENT_CARD",
        "status" => "STATUS",
        "combatStatus" => "COMBAT_STATUS",
        "summon" => "SUMMON",
        "support" => "SUPPORT",
        "equipment" => "EQUIPMENT",
        _ => "UNSPECIFIED",
    }
}

fn area_type_str(area: &EntityArea) -> &'static str {
    match area {
        EntityArea::Characters { .. } => "characters",
        EntityArea::CombatStatuses { .. } => "combatStatuses",
        EntityArea::Summons { .. } => "summons",
        EntityArea::Supports { .. } => "supports",
        EntityArea::Hands { .. } => "hands",
        EntityArea::Pile { .. } => "pile",
        EntityArea::RemovedEntities { .. } => "removedEntities",
    }
}

fn area_who(area: &EntityArea) -> u8 {
    contracts::area_who(area)
}

fn dice_to_proto(d: DiceType) -> &'static str {
    match d {
        DiceType::Void => "VOID",
        DiceType::Cryo => "CRYO",
        DiceType::Hydro => "HYDRO",
        DiceType::Pyro => "PYRO",
        DiceType::Electro => "ELECTRO",
        DiceType::Anemo => "ANEMO",
        DiceType::Geo => "GEO",
        DiceType::Dendro => "DENDRO",
        DiceType::Omni => "OMNI",
        DiceType::Aligned => "ALIGNED",
        DiceType::Energy => "ENERGY",
        DiceType::Legend => "LEGEND",
        DiceType::SpecialEnergy => "SPECIAL_ENERGY",
    }
}

pub fn expose_dice_requirement(
    req: &contracts::DiceRequirement,
) -> Vec<Value> {
    let mut entries: Vec<(&str, i32)> = req
        .iter()
        .map(|(k, v)| (dice_to_proto(*k), *v))
        .collect();
    entries.sort_by_key(|(k, _)| *k);
    entries
        .into_iter()
        .map(|(ty, count)| json!({ "type": ty, "count": count }))
        .collect()
}

/// `exposeMutation` from `io.ts`. Returns JSON with `$case` discriminant, or
/// `None` for mutations not exposed to clients.
pub fn expose_mutation(
    config: &crate::port::state::GameConfig,
    m: &contracts::Mutation,
    who: u8,
) -> Option<Value> {
    let public_dice = config.public_dice;
    match m {
        contracts::Mutation::StepRandom { .. }
        | contracts::Mutation::StepId { .. }
        | contracts::Mutation::MutateExtensionState { .. }
        | contracts::Mutation::ClearRemovedEntities
        | contracts::Mutation::MarkEntryStatus { .. }
        | contracts::Mutation::PushRoundSkillLog { .. }
        | contracts::Mutation::RemoveRoundSkillLog { .. }
        | contracts::Mutation::ClearRoundLogs
        | contracts::Mutation::PushPhaseDamageLog { .. }
        | contracts::Mutation::PushPhaseReactionLog { .. }
        | contracts::Mutation::ClearPhaseLogs
        | contracts::Mutation::SetPlungingStatus { .. }
        | contracts::Mutation::SwitchActive { .. } => None,
        contracts::Mutation::SetPlayerFlag {
            who: w,
            flag_name,
            value,
        } => match flag_name {
            contracts::PlayerFlag::DeclaredEnd => Some(json!({
                "$case": "setPlayerFlag",
                "who": w,
                "flagName": "DECLARED_END",
                "flagValue": value,
            })),
            contracts::PlayerFlag::LegendUsed => Some(json!({
                "$case": "setPlayerFlag",
                "who": w,
                "flagName": "LEGEND_USED",
                "flagValue": value,
            })),
            _ => None,
        },
        contracts::Mutation::SwapCharacterPosition { who: w, characters } => Some(json!({
            "$case": "swapCharacterPosition",
            "who": w,
            "character0Id": characters[0].id,
            "character0DefinitionId": characters[0].definition.id,
            "character1Id": characters[1].id,
            "character1DefinitionId": characters[1].definition.id,
        })),
        contracts::Mutation::ChangePhase { has_change, new_phase } => Some(json!({
            "$case": "changePhase",
            "hasChange": has_change,
            "newPhase": expose_phase_type(*new_phase),
        })),
        contracts::Mutation::StepRound => Some(json!({ "$case": "stepRound" })),
        contracts::Mutation::SwitchTurn => Some(json!({ "$case": "switchTurn" })),
        contracts::Mutation::SetWinner { winner } => {
            Some(json!({ "$case": "setWinner", "winner": winner }))
        }
        contracts::Mutation::CreateCharacter { who: w, value } => Some(json!({
            "$case": "createCharacter",
            "who": w,
            "character": expose_character(None, None, value),
        })),
        contracts::Mutation::CreateEntity {
            target,
            value,
            target_index: _,
        } => {
            let target_type = area_type_str(target);
            let hidden = area_who(target) != who && target_type == "hands";
            Some(json!({
                "$case": "createEntity",
                "who": area_who(target),
                "where": expose_entity_where(target_type),
                "entity": expose_entity(None, value, hidden),
                "masterCharacterId": match target {
                    EntityArea::Characters { character_id, .. } => Some(*character_id),
                    _ => None,
                },
            }))
        }
        contracts::Mutation::CreateAttachment { target, value } => Some(json!({
            "$case": "createAttachment",
            "who": area_who(target),
            "where": expose_entity_where(area_type_str(target)),
            "attachment": expose_attachment(None, value),
            "masterCardId": match target {
                EntityArea::Hands { card_id, .. } | EntityArea::Pile { card_id, .. } => *card_id,
                _ => 0,
            },
        })),
        contracts::Mutation::MoveEntity {
            value,
            from,
            target,
            target_index,
            reason,
        } => {
            let hidden = area_who(from) != who
                && matches!(target, EntityArea::Hands { .. } | EntityArea::Pile { .. });
            let reason_proto = match reason {
                contracts::MoveReason::Draw => "DRAW",
                contracts::MoveReason::Undraw => "UNDRAW",
                contracts::MoveReason::Steal => "STEAL",
                contracts::MoveReason::Switch => "SWITCH",
                contracts::MoveReason::Swap => "SWAP",
                contracts::MoveReason::CreateSupport => "CREATE_SUPPORT",
                contracts::MoveReason::Equip => "EQUIP",
                contracts::MoveReason::Unequip => "UNEQUIP",
                contracts::MoveReason::Unsupport => "UNSUPPORT",
                contracts::MoveReason::Unspecified => "UNSPECIFIED",
            };
            Some(json!({
                "$case": "moveEntity",
                "fromWho": area_who(from),
                "fromWhere": expose_entity_where(area_type_str(from)),
                "toWho": area_who(target),
                "toWhere": expose_entity_where(area_type_str(target)),
                "toMasterCharacterId": match target {
                    EntityArea::Characters { character_id, .. } => Some(*character_id),
                    _ => None,
                },
                "targetIndex": target_index,
                "entity": expose_entity(None, value, hidden),
                "reason": reason_proto,
            }))
        }
        contracts::Mutation::RemoveEntity {
            from,
            old_state,
            reason,
        } => {
            let type_str = contracts::definition_type_of_any(old_state);
            if type_str == "character" || type_str == "attachment" {
                return None;
            }
            let hidden = area_who(from) != who
                && matches!(from, EntityArea::Hands { .. } | EntityArea::Pile { .. })
                && matches!(
                    reason,
                    contracts::RemoveEntityReason::Overflow
                        | contracts::RemoveEntityReason::ElementalTuning
                );
            let reason_proto = match reason {
                contracts::RemoveEntityReason::Discarded => "DISCARDED",
                contracts::RemoveEntityReason::TargetOfSupportPlayed => "TARGET_OF_SUPPORT_PLAYED",
                contracts::RemoveEntityReason::ElementalTuning => "ELEMENTAL_TUNING",
                contracts::RemoveEntityReason::EventCardDrawn => "EVENT_CARD_DRAWN",
                contracts::RemoveEntityReason::EventCardPlayed => "EVENT_CARD_PLAYED",
                contracts::RemoveEntityReason::EventCardPlayNoEffect => "EVENT_CARD_PLAY_NO_EFFECT",
                contracts::RemoveEntityReason::EquipOverridden => "EQUIP_OVERRIDDEN",
                contracts::RemoveEntityReason::EquipmentReplaced => "EQUIPMENT_REPLACED",
                contracts::RemoveEntityReason::Overflow => "OVERFLOW",
                contracts::RemoveEntityReason::ParentMoved => "PARENT_MOVED",
                contracts::RemoveEntityReason::CostAttachmentNeutralized => {
                    "COST_ATTACHMENT_NEUTRALIZED"
                }
                contracts::RemoveEntityReason::SelectedCardNotPlayed => "SELECTED_CARD_NOT_PLAYED",
                contracts::RemoveEntityReason::Unspecified => "UNSPECIFIED",
            };
            let entity = match old_state {
                AnyState::Entity(e) => expose_entity(None, e, hidden),
                AnyState::Character(c) => expose_character(None, None, c),
                AnyState::Attachment(a) => expose_attachment(None, a),
            };
            Some(json!({
                "$case": "removeEntity",
                "who": area_who(from),
                "where": expose_entity_where(area_type_str(from)),
                "entity": entity,
                "reason": reason_proto,
            }))
        }
        contracts::Mutation::ModifyEntityVar {
            state,
            var_name,
            old_value,
            value,
            direction,
        } => {
            let type_str = contracts::definition_type_of_any(state);
            let visible = match state {
                AnyState::Character(_) => None,
                AnyState::Entity(e) => e.definition.visible_var_name.clone(),
                AnyState::Attachment(_) => None,
            };
            if type_str != "character" && visible.as_deref() != Some(var_name.as_str()) {
                return None;
            }
            let dir = match direction {
                None => "UNSPECIFIED",
                Some(contracts::ChangeDirection::Increase) => "INCREASE",
                Some(contracts::ChangeDirection::Decrease) => "DECREASE",
            };
            Some(json!({
                "$case": "modifyEntityVar",
                "entityId": state.id(),
                "entityDefinitionId": contracts::definition_id_of_any(state),
                "variableName": var_name,
                "variableValue": value,
                "oldValue": old_value,
                "direction": dir,
            }))
        }
        contracts::Mutation::ResetVariables { state, scope } => match scope {
            contracts::ResetVariablesScope::UsagePerRound => Some(json!({
                "$case": "resetVariables",
                "entityId": state.id(),
                "entityDefinitionId": contracts::definition_id_of_any(state),
            })),
            contracts::ResetVariablesScope::All => None,
        },
        contracts::Mutation::TransformDefinition {
            state,
            new_definition,
        } => Some(json!({
            "$case": "transformDefinition",
            "entityId": state.id(),
            "newEntityDefinitionId": match new_definition {
                contracts::Definition::Character(d) => d.id,
                contracts::Definition::Entity(d) => d.id,
            },
        })),
        contracts::Mutation::ResetDice {
            who: w,
            value,
            reason,
            conversion_target_hint,
        } => {
            let dice: Vec<&str> = if public_dice || *w == who {
                value.iter().map(|d| dice_to_proto(*d)).collect()
            } else {
                value.iter().map(|_| "UNSPECIFIED").collect()
            };
            let reason_proto = match reason {
                contracts::ResetDiceReason::Roll => "ROLL",
                contracts::ResetDiceReason::Consume => "CONSUME",
                contracts::ResetDiceReason::ElementalTuning => "ELEMENTAL_TUNING",
                contracts::ResetDiceReason::Generate => "GENERATE",
                contracts::ResetDiceReason::Convert => "CONVERT",
                contracts::ResetDiceReason::Absorb => "ABSORB",
                contracts::ResetDiceReason::Unspecified => "UNSPECIFIED",
            };
            Some(json!({
                "$case": "resetDice",
                "who": w,
                "dice": dice,
                "reason": reason_proto,
                "conversionTargetHint": conversion_target_hint.map(dice_to_proto),
            }))
        }
    }
}

const EXPOSED_TAGS: [(&str, u32); 5] = [
    ("shield", CHARACTER_TAG_SHIELD),
    ("barrier", CHARACTER_TAG_BARRIER),
    ("disableSkill", CHARACTER_TAG_DISABLE_SKILL),
    ("nightsoulsBlessing", CHARACTER_TAG_NIGHTSOULS_BLESSING),
    ("bondOfLife", CHARACTER_TAG_BOND_OF_LIFE),
];

fn expose_tags(entities: &[EntityState]) -> u32 {
    let mut result = 0;
    for et in entities {
        for (name, bit) in EXPOSED_TAGS {
            if et.definition.tags.iter().any(|t| t == name) {
                if name == "barrier" {
                    let barrier_usage = et
                        .variables
                        .get("barrierUsage")
                        .and_then(|v| match v {
                            crate::port::state::VariableValue::Int(n) => Some(*n),
                            _ => None,
                        })
                        .unwrap_or(0);
                    let usage = et
                        .variables
                        .get("usage")
                        .and_then(|v| match v {
                            crate::port::state::VariableValue::Int(n) => Some(*n),
                            _ => None,
                        })
                        .unwrap_or(0);
                    if barrier_usage == 0 && usage == 0 {
                        continue;
                    }
                }
                result |= bit;
            }
        }
    }
    result
}

fn var_int(state: &crate::port::state::Variables, name: &str) -> Option<i32> {
    match state.get(name) {
        Some(crate::port::state::VariableValue::Int(v)) => Some(*v),
        _ => None,
    }
}

fn description_dictionary(_description_dictionary: &(), _state: Option<&GameState>, _id: i64) -> Value {
    // TODO(data-definitions): `descriptionDictionary` is not part of the
    // ported EntityDefinition / AttachmentDefinition yet.
    json!({})
}

pub fn expose_attachment(state: Option<&GameState>, att: &AttachmentState) -> Value {
    let var_name = att.definition.visible_var_name.as_deref();
    let variable_value = var_name.and_then(|n| var_int(&att.variables, n));
    json!({
        "id": att.id,
        "definitionId": att.definition.id,
        "descriptionDictionary": description_dictionary(&(), state, att.id),
        "variableName": var_name,
        "variableValue": variable_value,
    })
}

/// `exposeEntity` from `io.ts`. JSON-shaped because `PbEntityState` is not
/// ported yet.
pub fn expose_entity(state: Option<&GameState>, e: &EntityState, hide: bool) -> Value {
    let hide = hide || e.definition.id == 0;
    let equipment = if e.definition.entity_type == "equipment" {
        if e.definition.tags.iter().any(|t| t == "artifact") {
            Some("ARTIFACT")
        } else if e.definition.tags.iter().any(|t| t == "weapon") {
            Some("WEAPON")
        } else if e.definition.tags.iter().any(|t| t == "technique") {
            Some("TECHNIQUE")
        } else {
            Some("OTHER")
        }
    } else {
        None
    };
    let has_usage_per_round = USAGE_PER_ROUND_VARIABLE_NAMES
        .iter()
        .any(|name| matches!(e.variables.get(*name), Some(crate::port::state::VariableValue::Int(v)) if *v != 0));
    let definition_cost: Vec<Value> = if hide {
        Vec::new()
    } else {
        let mut cost = Vec::new();
        // TODO(runtime): definition cost requires the resolved play skill.
        // The ported EntityDefinition carries only `skill_ids`.
        let _ = &mut cost;
        cost
    };
    let mut tags: Vec<String> = e.definition.tags.clone();
    for att in &e.attachments {
        tags.extend(att.definition.tags.iter().cloned());
    }
    let mut pb_tags = 0u32;
    for tag in &tags {
        match tag.as_str() {
            "abyss" => pb_tags |= CARD_TAG_ABYSS,
            "conductive" => pb_tags |= CARD_TAG_CONDUCTIVE,
            _ => {}
        }
    }
    let visible_var_name = e.definition.visible_var_name.as_deref();
    let variable_value = visible_var_name.and_then(|n| var_int(&e.variables, n));
    json!({
        "id": e.id,
        "type": if hide { "UNSPECIFIED" } else { expose_entity_type(&e.definition.entity_type) },
        "definitionId": if hide { 0 } else { e.definition.id },
        "variableValue": variable_value,
        "variableName": visible_var_name,
        "hasUsagePerRound": has_usage_per_round,
        "hintIcon": var_int(&e.variables, "hintIcon"),
        "hintText": e.definition.hint_text,
        "equipment": equipment,
        "descriptionDictionary": description_dictionary(&(), state, e.id),
        "definitionCost": definition_cost,
        "tags": pb_tags,
        "attachment": if hide {
            Vec::new()
        } else {
            e.attachments.iter().map(|a| expose_attachment(state, a)).collect()
        },
    })
}

pub fn expose_character(
    state: Option<&GameState>,
    player: Option<&PlayerState>,
    ch: &CharacterState,
) -> Value {
    let mut entities_for_tags: Vec<EntityState> = Vec::new();
    if let Some(p) = player {
        if p.active_character_id == ch.id {
            entities_for_tags.extend(p.combat_statuses.iter().cloned());
            entities_for_tags.extend(p.summons.iter().cloned());
        }
    }
    entities_for_tags.extend(ch.entities.iter().cloned());
    let tags = expose_tags(&entities_for_tags);
    let mut energy = var_int(&ch.variables, "energy").unwrap_or(0);
    let mut max_energy = var_int(&ch.variables, "maxEnergy").unwrap_or(0);
    let mut special_energy_name: Option<String> = None;
    if let Some(special) = &ch.definition.special_energy {
        special_energy_name = Some(special.variable_name.clone());
        energy = var_int(&ch.variables, &special.variable_name).unwrap_or(0);
        max_energy = special.slot_size;
    }
    let alive = var_int(&ch.variables, "alive").unwrap_or(0) != 0;
    json!({
        "id": ch.id,
        "definitionId": ch.definition.id,
        "defeated": !alive,
        "entity": ch.entities.iter().map(|e| expose_entity(state, e, false)).collect::<Vec<_>>(),
        "health": var_int(&ch.variables, "health").unwrap_or(0),
        "energy": energy,
        "maxHealth": var_int(&ch.variables, "maxHealth").unwrap_or(0),
        "maxEnergy": max_energy,
        "aura": var_int(&ch.variables, "aura").unwrap_or(0),
        "tags": tags,
        "specialEnergyName": special_energy_name,
    })
}

pub fn expose_initiative_skill(skill: &contracts::SkillDefinition) -> Option<Value> {
    let cfg = skill.initiative_skill_config.as_ref()?;
    Some(json!({
        "definitionId": skill.id,
        "definitionCost": expose_dice_requirement(&cfg.required_cost),
    }))
}

/// `exposeState` from `io.ts`. `runtime` supplies player initiative skills;
/// without it the skill lists are left empty (TODO once definitions live on
/// state/GameData).
pub fn expose_state(who: u8, state: &GameState) -> Value {
    expose_state_with_runtime(who, state, None)
}

pub fn expose_state_with_runtime(
    who: u8,
    state: &GameState,
    runtime: Option<&dyn contracts::SkillRuntime>,
) -> Value {
    let players: Vec<Value> = state
        .players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let skills: Vec<Value> = runtime
                .map(|rt| {
                    rt.initiative_skills_of_player(p, false)
                        .into_iter()
                        .filter_map(|s| expose_initiative_skill(&s.skill))
                        .collect()
                })
                .unwrap_or_default();
            let dice: Vec<&str> = if state.config.public_dice || i == who as usize {
                p.dice.iter().map(|d| match d {
                    0 => "VOID",
                    1 => "CRYO",
                    2 => "HYDRO",
                    3 => "PYRO",
                    4 => "ELECTRO",
                    5 => "ANEMO",
                    6 => "GEO",
                    7 => "DENDRO",
                    8 => "OMNI",
                    _ => "UNSPECIFIED",
                }).collect()
            } else {
                p.dice.iter().map(|_| "UNSPECIFIED").collect()
            };
            json!({
                "activeCharacterId": p.active_character_id,
                "pileCard": p.pile.iter().map(|c| expose_entity(Some(state), c, true)).collect::<Vec<_>>(),
                "handCard": p.hands.iter().map(|c| expose_entity(Some(state), c, i != who as usize)).collect::<Vec<_>>(),
                "character": p.characters.iter().map(|ch| expose_character(Some(state), Some(p), ch)).collect::<Vec<_>>(),
                "dice": dice,
                "combatStatus": p.combat_statuses.iter().map(|e| expose_entity(Some(state), e, false)).collect::<Vec<_>>(),
                "support": p.supports.iter().map(|e| expose_entity(Some(state), e, false)).collect::<Vec<_>>(),
                "summon": p.summons.iter().map(|e| expose_entity(Some(state), e, false)).collect::<Vec<_>>(),
                "initiativeSkill": if i == who as usize { skills } else { Vec::new() },
                "declaredEnd": p.declared_end,
                "legendUsed": p.legend_used,
                "status": "UNSPECIFIED",
            })
        })
        .collect();
    json!({
        "phase": expose_phase_type(state.phase),
        "currentTurn": state.current_turn,
        "roundNumber": state.round_number,
        "winner": state.winner,
        "player": players,
    })
}

/// Convert an engine `ExposedMutation` to the JSON `$case` shape used by
/// notifications.
pub fn expose_engine_mutation(m: &EngineExposedMutation) -> Value {
    match m {
        EngineExposedMutation::Damage {
            damage_type,
            source_id,
            target_id,
            value,
            is_skill_main_damage,
            reaction_type,
            ..
        } => json!({
            "$case": "damage",
            "damageType": format!("{damage_type:?}").to_uppercase(),
            "sourceId": source_id,
            "targetId": target_id,
            "value": value,
            "isSkillMainDamage": is_skill_main_damage,
            "reactionType": reaction_type.map(|r| format!("{r:?}").to_uppercase()),
        }),
        EngineExposedMutation::ApplyAura {
            element_type,
            target_id,
            reaction_type,
            ..
        } => json!({
            "$case": "applyAura",
            "elementType": format!("{element_type:?}").to_uppercase(),
            "targetId": target_id,
            "reactionType": reaction_type.map(|r| format!("{r:?}").to_uppercase()),
        }),
        EngineExposedMutation::PreviewHint { who, hint_type } => json!({
            "$case": "previewHint",
            "who": who,
            "hintType": format!("{hint_type:?}").to_uppercase(),
        }),
        EngineExposedMutation::SwitchActive {
            who,
            character_id,
            character_definition_id,
            ..
        } => json!({
            "$case": "switchActive",
            "who": who,
            "characterId": character_id,
            "characterDefinitionId": character_definition_id,
        }),
        EngineExposedMutation::SkillUsed {
            who,
            caller_id,
            caller_definition_id,
            skill_definition_id,
            triggered_on,
            ..
        } => json!({
            "$case": "skillUsed",
            "who": who,
            "callerId": caller_id,
            "callerDefinitionId": caller_definition_id,
            "skillDefinitionId": skill_definition_id,
            "triggeredOn": triggered_on,
        }),
        EngineExposedMutation::HandleEvent { is_close, event_name } => json!({
            "$case": "handleEvent",
            "isClose": is_close,
            "eventName": event_name,
        }),
        EngineExposedMutation::ChooseActiveDone {
            who,
            character_id,
            character_definition_id,
        } => json!({
            "$case": "chooseActiveDone",
            "who": who,
            "characterId": character_id,
            "characterDefinitionId": character_definition_id,
        }),
    }
}

/// `exposeAction` from `io.ts`, for the engine action shape.
///
/// TODO(action-detail): `contracts::ActionInfo` does not carry cost/validity
/// for `SwitchActive`/`ElementalTuning`/`DeclareEnd`; those default here.
pub fn expose_action(action: &contracts::ActionInfo) -> Value {
    let cost = match action {
        contracts::ActionInfo::UseSkill(a) => &a.cost,
        contracts::ActionInfo::PlayCard(a) => &a.cost,
        _ => &contracts::DiceRequirement::new(),
    };
    let auto_selected: Vec<&str> = match action {
        contracts::ActionInfo::UseSkill(a) => a.auto_selected_dice.iter().map(|d| dice_to_proto(*d)).collect(),
        contracts::ActionInfo::PlayCard(a) => a.auto_selected_dice.iter().map(|d| dice_to_proto(*d)).collect(),
        _ => Vec::new(),
    };
    let validity = match action {
        contracts::ActionInfo::UseSkill(a) => match a.validity {
            contracts::ActionValidity::Valid => "VALID",
            contracts::ActionValidity::Invalid => "INVALID",
        },
        contracts::ActionInfo::PlayCard(a) => match a.validity {
            contracts::ActionValidity::Valid => "VALID",
            contracts::ActionValidity::Invalid => "INVALID",
        },
        _ => "VALID",
    };
    let fast = match action {
        contracts::ActionInfo::UseSkill(a) => a.fast,
        contracts::ActionInfo::PlayCard(a) => a.fast,
        _ => false,
    };
    let base = json!({
        "requiredCost": expose_dice_requirement(cost),
        "autoSelectedDice": auto_selected,
        "validity": validity,
        "preview": [],
        "isFast": fast,
    });
    let mut obj = base.as_object().cloned().unwrap_or_default();
    match action {
        contracts::ActionInfo::UseSkill(a) => {
            obj.insert(
                "action".to_string(),
                json!({
                    "$case": "useSkill",
                    "value": {
                        "skillDefinitionId": a.skill.definition.id,
                        "targetIds": a.targets.iter().map(|t| t.id()).collect::<Vec<_>>(),
                        "mainDamageTargetId": a.main_damage_target_id,
                    },
                }),
            );
        }
        contracts::ActionInfo::PlayCard(a) => {
            let card_id = a.skill.caller.id();
            let card_def = contracts::definition_id_of_any(&a.skill.caller);
            obj.insert(
                "action".to_string(),
                json!({
                    "$case": "playCard",
                    "value": {
                        "cardId": card_id,
                        "cardDefinitionId": card_def,
                        "targetIds": a.targets.iter().map(|t| t.id()).collect::<Vec<_>>(),
                        "willBeEffectless": a.will_be_effectless,
                    },
                }),
            );
        }
        contracts::ActionInfo::SwitchActive(a) => {
            obj.insert(
                "action".to_string(),
                json!({
                    "$case": "switchActive",
                    "value": {
                        "characterId": a.to.id,
                        "characterDefinitionId": a.to.definition.id,
                    },
                }),
            );
        }
        contracts::ActionInfo::ElementalTuning(a) => {
            obj.insert(
                "action".to_string(),
                json!({
                    "$case": "elementalTuning",
                    "value": {
                        "removedCardId": a.card.id,
                        "targetDice": dice_to_proto(a.result),
                        "allowTuningAnyDice": a.allow_tuning_any_dice,
                    },
                }),
            );
        }
        contracts::ActionInfo::DeclareEnd(_) => {
            obj.insert(
                "action".to_string(),
                json!({ "$case": "declareEnd", "value": {} }),
            );
        }
    }
    Value::Object(obj)
}

/// `exposeHealKind` from `io.ts`.
pub fn expose_heal_kind(heal_kind: Option<HealKind>) -> &'static str {
    match heal_kind {
        None => "NOT_A_HEAL",
        Some(HealKind::Common) => "COMMON",
        Some(HealKind::ImmuneDefeated) => "IMMUNE_DEFEATED",
        Some(HealKind::Revive) => "REVIVE",
        Some(HealKind::IncreaseMaxHealth) => "INCREASE_MAX_HEALTH",
        Some(HealKind::Distribution) => "DISTRIBUTION",
    }
}

/// Helper for `player.ts` / tests: wrap a character definition id lookup.
pub fn character_definition_id(def: &CharacterDefinition) -> u32 {
    def.id
}
