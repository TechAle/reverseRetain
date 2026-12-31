// Draft Rust port of:
//   - packages/core/src/gts/vm_impl/skill.ts
//   - packages/core/src/runtime/skill.ts (ListenTo/checkRelative,
//     detailedEventDictionary, customEventDescriptor, buildTargetGetter)
//   - packages/core/src/utils.ts helpers used by skill.ts
//     (normalizeCost, costSize, diceCostSize)
//
// Builds on the draft GTS VM layer in gts_vm.rs and EntityModel in
// gts_impl_entity.rs. This file is a draft and is intentionally NOT wired into
// src/port/mod.rs.

#![allow(dead_code)]

use super::gts_impl_entity::{
    CharacterPassiveSkillEntry, EntityViewModel, GetEntryResult, ParentModel,
};
use super::gts_vm::{
    arg_f64, arg_i64, arg_str, block_operation, build_target_getter, get_sub_id, wrap_filter,
    wrap_operation, AttrCall, EntryResult, GtsError, GtsFilter, GtsOp, GtsUsageOptions, ICaller,
    InitiativeSkillConfig, InitiativeSkillModel, ListenTo, SkillContextHost, SkillContextOptions,
    SkillDefinition, SkillType, TargetGetter, TriggerOn, TriggeredSkillModel, View,
    WrappedSkillFilter, WrappedSkillOperation,
};
use crate::port::custom_event::CustomEvent;
use crate::port::entity::EntityArea;
use crate::port::enums::{DamageType, DiceType};
use crate::port::state::{AnyState, GameState};
use crate::port::version::{VersionInfo, VERSIONS};
use std::collections::HashMap;
use std::rc::Rc;

// ---------------------------------------------------------------------------
// utils.ts: normalizeCost / costSize / diceCostSize
// ---------------------------------------------------------------------------
//
// NOTE: gts_vm.rs contains earlier placeholders for these. The versions here
// match the TS semantics:
//   - normalizeCost removes zero entries and inserts `Aligned: 0` if empty;
//   - costSize counts dice + normal energy (excludes Legend/SpecialEnergy);
//   - diceCostSize counts actual dice (excludes Energy/Legend/SpecialEnergy).

pub fn dice_type_from_str(s: &str) -> Option<DiceType> {
    match s {
        "Void" | "void" | "VOID" => Some(DiceType::Void),
        "Cryo" | "cryo" | "CRYO" => Some(DiceType::Cryo),
        "Hydro" | "hydro" | "HYDRO" => Some(DiceType::Hydro),
        "Pyro" | "pyro" | "PYRO" => Some(DiceType::Pyro),
        "Electro" | "electro" | "ELECTRO" => Some(DiceType::Electro),
        "Anemo" | "anemo" | "ANEMO" => Some(DiceType::Anemo),
        "Geo" | "geo" | "GEO" => Some(DiceType::Geo),
        "Dendro" | "dendro" | "DENDRO" => Some(DiceType::Dendro),
        "Omni" | "omni" | "OMNI" => Some(DiceType::Omni),
        "Aligned" | "aligned" | "ALIGNED" => Some(DiceType::Aligned),
        "Energy" | "energy" | "ENERGY" => Some(DiceType::Energy),
        "Legend" | "legend" | "LEGEND" => Some(DiceType::Legend),
        "SpecialEnergy" | "specialEnergy" | "special_energy" | "SPECIAL_ENERGY" => {
            Some(DiceType::SpecialEnergy)
        }
        _ => None,
    }
}

/// Parse a dice type encoded either as a string or as the numeric value of the
/// draft `DiceType` enum.
pub fn dice_type_from_value(value: &serde_json::Value) -> Option<DiceType> {
    if let Some(s) = value.as_str() {
        return dice_type_from_str(s);
    }
    let n = arg_i64(value)?;
    match n {
        0 => Some(DiceType::Void),
        1 => Some(DiceType::Cryo),
        2 => Some(DiceType::Hydro),
        3 => Some(DiceType::Pyro),
        4 => Some(DiceType::Electro),
        5 => Some(DiceType::Anemo),
        6 => Some(DiceType::Geo),
        7 => Some(DiceType::Dendro),
        8 => Some(DiceType::Omni),
        9 => Some(DiceType::Aligned),
        10 => Some(DiceType::Energy),
        11 => Some(DiceType::Legend),
        12 => Some(DiceType::SpecialEnergy),
        _ => None,
    }
}

fn is_dice_cost(ty: DiceType) -> bool {
    matches!(
        ty,
        DiceType::Void
            | DiceType::Cryo
            | DiceType::Hydro
            | DiceType::Pyro
            | DiceType::Electro
            | DiceType::Anemo
            | DiceType::Geo
            | DiceType::Dendro
            | DiceType::Omni
            | DiceType::Aligned
    )
}

fn is_dice_or_normal_energy_cost(ty: DiceType) -> bool {
    is_dice_cost(ty) || matches!(ty, DiceType::Energy)
}

pub fn normalize_cost_map(cost: &HashMap<DiceType, i32>) -> HashMap<DiceType, i32> {
    let mut out: HashMap<DiceType, i32> = cost
        .iter()
        .filter(|(_, v)| **v != 0)
        .map(|(k, v)| (*k, *v))
        .collect();
    if out.is_empty() {
        out.insert(DiceType::Aligned, 0);
    }
    out
}

pub fn cost_size_requirement(cost: &HashMap<DiceType, i32>) -> i32 {
    cost.iter()
        .filter(|(ty, _)| is_dice_or_normal_energy_cost(**ty))
        .map(|(_, n)| *n)
        .sum()
}

pub fn dice_cost_size_requirement(cost: &HashMap<DiceType, i32>) -> i32 {
    cost.iter()
        .filter(|(ty, _)| is_dice_cost(**ty))
        .map(|(_, n)| *n)
        .sum()
}

// ---------------------------------------------------------------------------
// version helpers (base/version.ts)
// ---------------------------------------------------------------------------

pub fn default_version_info() -> VersionInfo {
    // DEFAULT_VERSION_INFO = { from: "official", value: { predicate: "since", version: VERSIONS[0] } }
    VersionInfo::OfficialSince("v3.3.0")
}

pub fn version_info_from(predicate: &str, version: &str) -> Result<VersionInfo, GtsError> {
    let known = VERSIONS
        .iter()
        .copied()
        .find(|v| *v == version)
        .ok_or_else(|| GtsError::data(format!("Unknown version {version}")))?;
    match predicate {
        "since" => Ok(VersionInfo::OfficialSince(known)),
        "until" => Ok(VersionInfo::OfficialUntil(known)),
        _ => Err(GtsError::data(format!(
            "Unknown version predicate {predicate}"
        ))),
    }
}

// ---------------------------------------------------------------------------
// runtime/skill.ts: ListenTo / checkRelative / event areas
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct RelativeArg {
    pub caller_id: i64,
    pub caller_area: EntityArea,
    pub listen_to: ListenTo,
}

pub enum RelativeEntityRef<'a> {
    Id(i64),
    Who(u8),
    Area(&'a EntityArea),
}

pub fn entity_area_type(area: &EntityArea) -> &'static str {
    match area {
        EntityArea::CombatStatuses { .. } => "combatStatuses",
        EntityArea::Supports { .. } => "supports",
        EntityArea::Summons { .. } => "summons",
        EntityArea::RemovedEntities { .. } => "removedEntities",
        EntityArea::Pile { .. } => "pile",
        EntityArea::Hands { .. } => "hands",
        EntityArea::Characters { .. } => "characters",
    }
}

pub fn entity_area_who(area: &EntityArea) -> u8 {
    match area {
        EntityArea::CombatStatuses { who }
        | EntityArea::Supports { who }
        | EntityArea::Summons { who }
        | EntityArea::RemovedEntities { who }
        | EntityArea::Pile { who, .. }
        | EntityArea::Hands { who, .. }
        | EntityArea::Characters { who, .. } => *who,
    }
}

/// `getEntityArea` from utils.ts (ported here because skill.ts/runtime use it
/// heavily and it is not yet in src/port/utils.rs).
pub fn get_entity_area(state: &GameState, id: i64) -> Option<EntityArea> {
    for who in 0..=1u8 {
        let player = &state.players[who as usize];
        for ch in &player.characters {
            if ch.id == id || ch.entities.iter().any(|e| e.id == id) {
                return Some(EntityArea::Characters {
                    who,
                    character_id: ch.id as u32,
                });
            }
        }
        for entity in &player.combat_statuses {
            if entity.id == id || entity.attachments.iter().any(|a| a.id == id) {
                return Some(EntityArea::CombatStatuses { who });
            }
        }
        for entity in &player.summons {
            if entity.id == id || entity.attachments.iter().any(|a| a.id == id) {
                return Some(EntityArea::Summons { who });
            }
        }
        for entity in &player.supports {
            if entity.id == id || entity.attachments.iter().any(|a| a.id == id) {
                return Some(EntityArea::Supports { who });
            }
        }
        for entity in &player.hands {
            if entity.id == id || entity.attachments.iter().any(|a| a.id == id) {
                return Some(EntityArea::Hands {
                    who,
                    card_id: entity.id as u32,
                });
            }
        }
        for entity in &player.pile {
            if entity.id == id || entity.attachments.iter().any(|a| a.id == id) {
                return Some(EntityArea::Pile {
                    who,
                    card_id: entity.id as u32,
                });
            }
        }
        for entity in &player.removed_entities {
            let entity_id = match entity {
                AnyState::Character(c) => c.id,
                AnyState::Entity(e) => e.id,
                AnyState::Attachment(a) => a.id,
            };
            if entity_id == id {
                return Some(EntityArea::RemovedEntities { who });
            }
        }
    }
    None
}

/// `checkRelative` from runtime/skill.ts.
pub fn check_relative(
    state: &GameState,
    target: RelativeEntityRef<'_>,
    r: &RelativeArg,
) -> bool {
    let entity_area: EntityArea;
    let entity_id: Option<i64>;
    match target {
        RelativeEntityRef::Who(who) => {
            if r.listen_to == ListenTo::All {
                return true;
            }
            return entity_area_who(&r.caller_area) == who;
        }
        RelativeEntityRef::Id(id) => {
            match get_entity_area(state, id) {
                Some(area) => entity_area = area,
                None => return false,
            }
            entity_id = Some(id);
        }
        RelativeEntityRef::Area(area) => {
            entity_area = area.clone();
            entity_id = None;
        }
    }
    match r.listen_to {
        ListenTo::Myself => entity_id == Some(r.caller_id),
        ListenTo::SameArea => {
            if matches!(r.caller_area, EntityArea::Characters { .. }) {
                return matches!(
                    (&r.caller_area, &entity_area),
                    (
                        EntityArea::Characters {
                            character_id: a,
                            ..
                        },
                        EntityArea::Characters {
                            character_id: b,
                            ..
                        }
                    ) if a == b
                );
            }
            // TS: SameArea falls through to SamePlayer for non-character areas.
            entity_area_who(&r.caller_area) == entity_area_who(&entity_area)
        }
        ListenTo::SamePlayer => entity_area_who(&r.caller_area) == entity_area_who(&entity_area),
        ListenTo::All => true,
    }
}

fn caller_area_fallback(c: &dyn SkillContextHost) -> EntityArea {
    let who = c.self_who();
    match c.self_area_type() {
        "combatStatuses" => EntityArea::CombatStatuses { who },
        "supports" => EntityArea::Supports { who },
        "summons" => EntityArea::Summons { who },
        "removedEntities" => EntityArea::RemovedEntities { who },
        "pile" => EntityArea::Pile {
            who,
            card_id: c.self_id() as u32,
        },
        "hands" => EntityArea::Hands {
            who,
            card_id: c.self_id() as u32,
        },
        _ => EntityArea::Characters {
            who,
            character_id: c.self_master_id() as u32,
        },
    }
}

// ---------------------------------------------------------------------------
// Event-arg JSON helpers for descriptor filters
// ---------------------------------------------------------------------------
//
// The draft host carries event args as JSON (`SkillContextHost::event_arg`) so
// all descriptor predicates work against the JSON shape. Where the TS
// descriptor reads typed class getters (e.g. `e.canDeductCost()`), the helpers
// below accept both pre-flattened JSON flags and the nested class-like shape.
// TODO(runtime): once base/skill.ts EventArg classes are ported, replace the
// JSON heuristics with typed accessors.

fn p<'a>(v: &'a serde_json::Value, path: &[&str]) -> Option<&'a serde_json::Value> {
    let mut cur = v;
    for key in path {
        cur = cur.get(*key)?;
    }
    Some(cur)
}

fn first_path<'a>(
    v: &'a serde_json::Value,
    paths: &[&[&str]],
) -> Option<&'a serde_json::Value> {
    for path in paths {
        if let Some(x) = p(v, path) {
            if !x.is_null() {
                return Some(x);
            }
        }
    }
    None
}

fn as_i64_val(v: Option<&serde_json::Value>) -> Option<i64> {
    v.and_then(arg_i64)
}

fn as_str_val<'a>(v: Option<&'a serde_json::Value>) -> Option<&'a str> {
    v.and_then(|x| x.as_str())
}

fn as_bool_val(v: Option<&serde_json::Value>) -> Option<bool> {
    v.and_then(|x| x.as_bool())
}

pub fn parse_damage_type(s: &str) -> Option<DamageType> {
    match s {
        "Physical" | "physical" | "PHYSICAL" => Some(DamageType::Physical),
        "Cryo" | "cryo" | "CRYO" => Some(DamageType::Cryo),
        "Hydro" | "hydro" | "HYDRO" => Some(DamageType::Hydro),
        "Pyro" | "pyro" | "PYRO" => Some(DamageType::Pyro),
        "Electro" | "electro" | "ELECTRO" => Some(DamageType::Electro),
        "Anemo" | "anemo" | "ANEMO" => Some(DamageType::Anemo),
        "Geo" | "geo" | "GEO" => Some(DamageType::Geo),
        "Dendro" | "dendro" | "DENDRO" => Some(DamageType::Dendro),
        "Piercing" | "piercing" | "PIERCING" => Some(DamageType::Piercing),
        "Heal" | "heal" | "HEAL" => Some(DamageType::Heal),
        _ => None,
    }
}

fn event_who(e: &serde_json::Value) -> Option<u8> {
    as_i64_val(first_path(e, &[&["who"], &["action", "who"]]))
        .map(|n| n as u8)
}

fn event_entity_id(e: &serde_json::Value) -> Option<i64> {
    as_i64_val(first_path(
        e,
        &[
            &["entity", "id"],
            &["entityId"],
            &["entity", "entityId"],
        ],
    ))
}

fn event_entity_def_type<'a>(e: &'a serde_json::Value) -> Option<&'a str> {
    as_str_val(first_path(
        e,
        &[
            &["entity", "definition", "type"],
            &["entity", "type"],
            &["entityDefinition", "type"],
        ],
    ))
}

fn parse_area(v: &serde_json::Value) -> Option<EntityArea> {
    let obj = v.as_object()?;
    let ty = obj.get("type")?.as_str()?;
    let who = obj
        .get("who")
        .and_then(arg_i64)
        .unwrap_or(0)
        .clamp(0, 1) as u8;
    let character_id = obj
        .get("characterId")
        .or_else(|| obj.get("character_id"))
        .and_then(arg_i64)
        .unwrap_or(0) as u32;
    let card_id = obj
        .get("cardId")
        .or_else(|| obj.get("card_id"))
        .and_then(arg_i64)
        .unwrap_or(0) as u32;
    match ty {
        "characters" | "Characters" => Some(EntityArea::Characters {
            who,
            character_id,
        }),
        "combatStatuses" | "CombatStatuses" => Some(EntityArea::CombatStatuses { who }),
        "supports" | "Supports" => Some(EntityArea::Supports { who }),
        "summons" | "Summons" => Some(EntityArea::Summons { who }),
        "removedEntities" | "RemovedEntities" => Some(EntityArea::RemovedEntities { who }),
        "pile" | "Pile" => Some(EntityArea::Pile { who, card_id }),
        "hands" | "Hands" => Some(EntityArea::Hands { who, card_id }),
        _ => None,
    }
}

fn event_area(e: &serde_json::Value) -> Option<EntityArea> {
    first_path(e, &[&["area"], &["callerArea"], &["from"]])
        .and_then(parse_area)
}

fn event_action_type<'a>(e: &'a serde_json::Value) -> Option<&'a str> {
    if let Some(t) = as_str_val(p(e, &["action", "type"])) {
        return Some(t);
    }
    if let Some(t) = as_str_val(p(e, &["type"])) {
        if matches!(
            t,
            "useSkill" | "playCard" | "switchActive" | "elementalTuning" | "declareEnd"
        ) {
            return Some(t);
        }
    }
    None
}

fn action_skill_def<'a>(e: &'a serde_json::Value) -> Option<&'a serde_json::Value> {
    first_path(
        e,
        &[
            &["action", "skill", "definition"],
            &["skill", "definition"],
            &["skillInfo", "definition"],
        ],
    )
}

fn action_skill_caller_id(e: &serde_json::Value) -> Option<i64> {
    as_i64_val(first_path(
        e,
        &[
            &["action", "skill", "caller", "id"],
            &["skill", "caller", "id"],
        ],
    ))
}

fn event_damage_type(e: &serde_json::Value) -> Option<DamageType> {
    let candidates = [
        &["damageInfo", "type"][..],
        &["type"][..],
        &["damage", "type"][..],
    ];
    for path in candidates {
        if let Some(s) = as_str_val(p(e, path)) {
            if let Some(dt) = parse_damage_type(s) {
                return Some(dt);
            }
        }
    }
    // First recorded damage type.
    p(e, &["damages"])
        .and_then(|d| d.as_array())
        .and_then(|a| a.first())
        .and_then(|d| d.get("type"))
        .and_then(|v| v.as_str())
        .and_then(parse_damage_type)
}

fn event_value(e: &serde_json::Value) -> Option<i64> {
    as_i64_val(first_path(
        e,
        &[
            &["value"],
            &["damageInfo", "value"],
            &["healInfo", "value"],
            &["damage", "value"],
        ],
    ))
}

fn event_source_id(e: &serde_json::Value) -> Option<i64> {
    if let Some(id) = as_i64_val(first_path(
        e,
        &[
            &["source", "id"],
            &["damageInfo", "source", "id"],
            &["damage", "source", "id"],
            &["healInfo", "source", "id"],
            &["firstSource", "id"],
        ],
    )) {
        return Some(id);
    }
    p(e, &["damages"])
        .and_then(|d| d.as_array())
        .and_then(|a| a.first())
        .and_then(|d| d.get("source"))
        .and_then(|s| s.get("id"))
        .and_then(arg_i64)
}

fn event_target_id(e: &serde_json::Value) -> Option<i64> {
    as_i64_val(first_path(
        e,
        &[
            &["target", "id"],
            &["damageInfo", "target", "id"],
            &["healInfo", "target", "id"],
            &["character", "id"],
            &["damage", "target", "id"],
        ],
    ))
}

fn event_character_id(e: &serde_json::Value) -> Option<i64> {
    as_i64_val(first_path(
        e,
        &[
            &["character", "id"],
            &["target", "id"],
            &["damageInfo", "target", "id"],
            &["healInfo", "target", "id"],
        ],
    ))
}

fn event_source_def_type<'a>(e: &'a serde_json::Value) -> Option<&'a str> {
    if let Some(s) = as_str_val(first_path(
        e,
        &[
            &["source", "definition", "type"],
            &["damageInfo", "source", "definition", "type"],
            &["damage", "source", "definition", "type"],
            &["healInfo", "source", "definition", "type"],
        ],
    )) {
        return Some(s);
    }
    p(e, &["damages"])
        .and_then(|d| d.as_array())
        .and_then(|a| a.first())
        .and_then(|d| d.get("source"))
        .and_then(|s| s.get("definition"))
        .and_then(|d| d.get("type"))
        .and_then(|v| v.as_str())
}

fn event_via_skill_type<'a>(e: &'a serde_json::Value) -> Option<&'a str> {
    as_str_val(first_path(
        e,
        &[
            &["via", "definition", "skillType"],
            &["via", "skillType"],
            &["damageInfo", "via", "definition", "skillType"],
            &["healInfo", "via", "definition", "skillType"],
        ],
    ))
}

fn event_from_reaction(e: &serde_json::Value) -> Option<&serde_json::Value> {
    first_path(
        e,
        &[
            &["damageInfo", "fromReaction"],
            &["fromReaction"],
            &["damage", "fromReaction"],
        ],
    )
}

fn event_from_reaction_is_null(e: &serde_json::Value) -> bool {
    // Missing field is treated as null in the draft JSON shape.
    match p(e, &["damageInfo"]).and_then(|d| d.get("fromReaction")) {
        Some(v) => v.is_null(),
        None => match p(e, &["fromReaction"]) {
            Some(v) => v.is_null(),
            None => true,
        },
    }
}

fn event_has_path(e: &serde_json::Value, path: &[&str]) -> bool {
    p(e, path).map(|v| !v.is_null()).unwrap_or(false)
}

fn event_internal_kind<'a>(e: &'a serde_json::Value) -> Option<&'a str> {
    as_str_val(first_path(e, &[&["kind"], &["eventKind"], &["internalEvent"]]))
}

fn event_is_damage(e: &serde_json::Value) -> bool {
    // `damage` may be an object; only actual booleans are treated as flags.
    if let Some(b) = as_bool_val(first_path(e, &[&["isDamage"], &["damage"]])) {
        return b;
    }
    if let Some(k) = event_internal_kind(e) {
        if k == "damage" {
            return true;
        }
        if k == "heal" {
            return false;
        }
    }
    if event_has_path(e, &["healInfo"]) || event_has_path(e, &["healKind"]) {
        return false;
    }
    if event_has_path(e, &["damages"])
        || event_has_path(e, &["damageSet"])
        || event_has_path(e, &["damageInfo"])
        || event_has_path(e, &["causeDefeated"])
        || event_has_path(e, &["firstSwirlableType"])
    {
        return true;
    }
    if let Some(s) = as_str_val(p(e, &["type"])) {
        if s == "Heal" {
            return false;
        }
        if parse_damage_type(s).is_some() {
            return true;
        }
    }
    false
}

fn event_is_heal(e: &serde_json::Value) -> bool {
    if let Some(b) = as_bool_val(first_path(e, &[&["isHeal"]])) {
        return b;
    }
    if let Some(k) = event_internal_kind(e) {
        if k == "heal" {
            return true;
        }
        if k == "damage" {
            return false;
        }
    }
    if event_has_path(e, &["healInfo"])
        || event_has_path(e, &["healKind"])
        || event_has_path(e, &["expectedValue"])
    {
        return true;
    }
    as_str_val(p(e, &["type"])) == Some("Heal")
}

fn event_cause_defeated(e: &serde_json::Value) -> bool {
    as_bool_val(first_path(
        e,
        &[&["causeDefeated"], &["damageSet", "causeDefeated"]],
    ))
    .unwrap_or(false)
}

fn event_has_damages_no_reaction(e: &serde_json::Value) -> bool {
    let damages = p(e, &["damages"]).and_then(|v| v.as_array());
    match damages {
        Some(arr) => arr.iter().all(|dmg| {
            dmg.get("fromReaction")
                .map(|v| v.is_null())
                .unwrap_or(true)
        }),
        None => event_from_reaction_is_null(e),
    }
}

fn event_heal_modifiable(e: &serde_json::Value) -> bool {
    let kind = first_path(e, &[&["healKind"], &["healInfo", "healKind"]]);
    match as_str_val(kind) {
        Some(k) => !matches!(k, "immuneDefeated" | "revive"),
        None => true,
    }
}

fn event_heal_cancelled(e: &serde_json::Value) -> bool {
    as_bool_val(first_path(
        e,
        &[
            &["cancelled"],
            &["healInfo", "cancelled"],
            &["_cancelled"],
        ],
    ))
    .unwrap_or(false)
}

fn event_immune_info_null(e: &serde_json::Value) -> bool {
    match first_path(e, &[&["_immuneInfo"], &["immuneInfo"]]) {
        Some(v) => v.is_null(),
        None => true,
    }
}

fn event_reason<'a>(e: &'a serde_json::Value) -> Option<&'a str> {
    as_str_val(first_path(
        e,
        &[&["reason"], &["disposeReason"], &["removeReason"]],
    ))
}

fn event_is_discard(e: &serde_json::Value) -> bool {
    event_reason(e) == Some("discarded")
}

fn event_is_discard_or_tuning(e: &serde_json::Value) -> bool {
    matches!(
        event_reason(e),
        Some("discarded") | Some("elementalTuning")
    )
}

fn event_is_hci(e: &serde_json::Value) -> bool {
    let is_character = event_entity_def_type(e) == Some("character");
    let is_battle_begin =
        as_bool_val(first_path(e, &[&["isBattleBegin"], &["battleBegin"]])).unwrap_or(false);
    !is_character && !is_battle_begin
}

fn event_from_drawn(e: &serde_json::Value) -> bool {
    if let Some(b) = as_bool_val(first_path(e, &[&["fromDrawn"]])) {
        return b;
    }
    let entry_status = as_str_val(first_path(
        e,
        &[
            &["entity", "entryStatus"],
            &["entity", "entry_status"],
        ],
    ));
    matches!(
        entry_status,
        Some("pendingFromDrawn") | Some("PendingFromDrawn")
    )
}

fn event_overflowed(e: &serde_json::Value) -> bool {
    if let Some(b) = as_bool_val(first_path(e, &[&["overflowed"]])) {
        return b;
    }
    event_area(e)
        .map(|a| entity_area_type(&a) == "removedEntities")
        .unwrap_or(false)
}

fn event_switch_info_id(e: &serde_json::Value, key: &str) -> Option<i64> {
    as_i64_val(p(e, &["switchInfo", key, "id"]))
        .or_else(|| as_i64_val(p(e, &[key, "id"])))
}

fn event_skill_def<'a>(e: &'a serde_json::Value) -> Option<&'a serde_json::Value> {
    first_path(
        e,
        &[
            &["skill", "definition"],
            &["skillInfo", "definition"],
        ],
    )
}

fn is_character_initiative_skill_def(def: &serde_json::Value, allow_technique: bool) -> bool {
    let trigger_on = as_str_val(p(def, &["triggerOn"])).or_else(|| as_str_val(p(def, &["trigger_on"])));
    let skill_type =
        as_str_val(p(def, &["skillType"])).or_else(|| as_str_val(p(def, &["skill_type"])));
    if trigger_on != Some("initiative") {
        return false;
    }
    match skill_type {
        Some("normal") | Some("elemental") | Some("burst") => true,
        Some("technique") => allow_technique,
        _ => false,
    }
}

fn skill_def_omit_events(def: &serde_json::Value) -> bool {
    as_bool_val(first_path(
        def,
        &[
            &["initiativeSkillConfig", "omitEvents"],
            &["initiative_skill_config", "omit_events"],
            &["initiativeSkillConfig", "omit_events"],
        ],
    ))
    .unwrap_or(false)
}

fn event_skill_is_character_initiative(e: &serde_json::Value, allow_technique: bool) -> bool {
    event_skill_def(e)
        .map(|def| is_character_initiative_skill_def(def, allow_technique))
        .unwrap_or(false)
}

fn event_is_skill_type(e: &serde_json::Value, want: &str) -> bool {
    event_skill_def(e)
        .and_then(|def| {
            as_str_val(p(def, &["skillType"])).or_else(|| as_str_val(p(def, &["skill_type"])))
        })
        == Some(want)
}

fn event_variable_info<'a>(e: &'a serde_json::Value) -> Option<&'a serde_json::Value> {
    first_path(e, &[&["info"], &["variableInfo"], &["variableInfo"]])
}

fn event_var_name<'a>(e: &'a serde_json::Value) -> Option<&'a str> {
    let info = event_variable_info(e)?;
    as_str_val(first_path(
        info,
        &[&["varName"], &["name"], &["variableName"]],
    ))
}

fn event_var_direction<'a>(e: &'a serde_json::Value) -> Option<&'a str> {
    let info = event_variable_info(e)?;
    as_str_val(first_path(info, &[&["direction"]]))
}

fn event_var_cancelled(e: &serde_json::Value) -> bool {
    event_variable_info(e)
        .and_then(|info| {
            as_bool_val(first_path(
                info,
                &[&["cancelled"], &["canceled"], &["_cancelled"]],
            ))
        })
        .unwrap_or(false)
}

// Cost map helpers for ModifyAction* event args.
fn for_each_cost_entry(cost: &serde_json::Value, mut f: impl FnMut(DiceType, i64)) {
    match cost {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                if let Some(ty) = dice_type_from_str(k) {
                    if let Some(n) = arg_i64(v) {
                        f(ty, n);
                    }
                }
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                if let Some(pair) = item.as_array() {
                    if pair.len() >= 2 {
                        if let (Some(ty), Some(n)) =
                            (dice_type_from_value(&pair[0]), arg_i64(&pair[1]))
                        {
                            f(ty, n);
                        }
                    }
                } else if let Some(obj) = item.as_object() {
                    let ty = obj
                        .get("type")
                        .or_else(|| obj.get("diceType"))
                        .and_then(dice_type_from_value);
                    let n = obj
                        .get("count")
                        .or_else(|| obj.get("value"))
                        .and_then(arg_i64);
                    if let (Some(ty), Some(n)) = (ty, n) {
                        f(ty, n);
                    }
                }
            }
        }
        _ => {}
    }
}

fn event_action_cost<'a>(e: &'a serde_json::Value) -> Option<&'a serde_json::Value> {
    first_path(e, &[&["action", "cost"], &["cost"]])
}

fn event_action_can_deduct_cost(e: &serde_json::Value) -> bool {
    if let Some(b) = as_bool_val(first_path(
        e,
        &[&["canDeductCost"], &["can_deduct_cost"]],
    )) {
        return b;
    }
    match event_action_cost(e) {
        Some(cost) => {
            let mut total = 0i64;
            for_each_cost_entry(cost, |ty, n| {
                if is_dice_cost(ty) {
                    total += n;
                }
            });
            total > 0
        }
        None => true,
    }
}

fn event_action_can_deduct_void_cost(e: &serde_json::Value) -> bool {
    if let Some(b) = as_bool_val(first_path(
        e,
        &[&["canDeductVoidCost"], &["can_deduct_void_cost"]],
    )) {
        return b;
    }
    match event_action_cost(e) {
        Some(cost) => {
            let mut has_void = false;
            for_each_cost_entry(cost, |ty, n| {
                if ty == DiceType::Void && n > 0 {
                    has_void = true;
                }
            });
            has_void
        }
        None => false,
    }
}

fn event_action_check(e: &serde_json::Value, want: &str) -> bool {
    event_action_type(e) == Some(want)
}

fn event_action_is_use_character_skill(e: &serde_json::Value) -> bool {
    event_action_type(e) == Some("useSkill")
        && action_skill_def(e)
            .map(|def| is_character_initiative_skill_def(def, false))
            .unwrap_or(false)
}

fn event_action_is_use_technique(e: &serde_json::Value) -> bool {
    event_action_type(e) == Some("useSkill") && event_is_skill_type(e, "technique")
}

fn event_action_is_fast(e: &serde_json::Value) -> bool {
    if let Some(b) = as_bool_val(first_path(e, &[&["action", "fast"], &["fast"]])) {
        return b;
    }
    as_bool_val(first_path(e, &[&["_fast"]])).unwrap_or(false)
}

fn is_damage_event_debuff(state: &GameState, e: &serde_json::Value) -> bool {
    let source = event_source_id(e);
    let target = event_target_id(e);
    match (source, target) {
        (Some(s), Some(t)) => {
            let sa = get_entity_area(state, s).map(|a| entity_area_who(&a));
            let ta = get_entity_area(state, t).map(|a| entity_area_who(&a));
            match (sa, ta) {
                (Some(a), Some(b)) => a == b,
                _ => false,
            }
        }
        _ => false,
    }
}

fn active_character_of(state: &GameState, who: u8) -> Option<&crate::port::state::CharacterState> {
    let player = state.players.get(who as usize)?;
    player
        .characters
        .iter()
        .find(|c| c.id == player.active_character_id)
        .or_else(|| player.characters.first())
}

fn character_is_skill_disabled(ch: &crate::port::state::CharacterState) -> bool {
    ch.entities
        .iter()
        .any(|st| st.definition.tags.iter().any(|t| t == "disableSkill"))
}

// ---------------------------------------------------------------------------
// Descriptor predicates (runtime/skill.ts detailedEventDictionary)
// ---------------------------------------------------------------------------

fn rel_who(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    match event_who(e) {
        Some(who) => check_relative(s, RelativeEntityRef::Who(who), r),
        None => false,
    }
}

fn rel_id(id: Option<i64>, r: &RelativeArg, s: &GameState) -> bool {
    match id {
        Some(id) => check_relative(s, RelativeEntityRef::Id(id), r),
        None => false,
    }
}

fn rel_area(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    match event_area(e) {
        Some(area) => check_relative(s, RelativeEntityRef::Area(&area), r),
        None => false,
    }
}

fn d_roll(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s)
}

fn d_add_dice(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s)
}

fn d_deduct_element_dice(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s)
}

fn d_deduct_omni_dice(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s) && event_action_can_deduct_cost(e)
}

fn d_deduct_omni_dice_switch(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s)
        && event_action_check(e, "switchActive")
        && event_action_can_deduct_cost(e)
}

fn d_deduct_omni_dice_card(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s)
        && event_action_check(e, "playCard")
        && event_action_can_deduct_cost(e)
}

fn d_deduct_all_dice_card(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s)
        && event_action_check(e, "playCard")
        && event_action_can_deduct_cost(e)
}

fn d_deduct_void_dice_skill(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_action_is_use_character_skill(e)
        && rel_id(action_skill_caller_id(e), r, s)
        && event_action_can_deduct_void_cost(e)
}

fn d_deduct_element_dice_skill(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_action_is_use_character_skill(e) && rel_id(action_skill_caller_id(e), r, s)
}

fn d_deduct_omni_dice_skill(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_action_is_use_character_skill(e)
        && rel_id(action_skill_caller_id(e), r, s)
        && event_action_can_deduct_cost(e)
}

fn d_deduct_omni_dice_technique(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_action_is_use_technique(e)
        && rel_id(action_skill_caller_id(e), r, s)
        && event_action_can_deduct_cost(e)
}

fn d_before_fast_switch(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s)
        && event_action_check(e, "switchActive")
        && !event_action_is_fast(e)
}

fn d_modify_skill_damage_type(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_damage_type(e) != Some(DamageType::Piercing)
        && rel_id(event_source_id(e), r, s)
        && event_source_def_type(e) == Some("character")
        && event_from_reaction_is_null(e)
}

fn d_increase_damage(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_damage_type(e) != Some(DamageType::Piercing)
        && rel_id(event_source_id(e), r, s)
        && !is_damage_event_debuff(s, e)
}

fn d_increase_skill_damage(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_damage_type(e) != Some(DamageType::Piercing)
        && rel_id(event_source_id(e), r, s)
        && event_source_def_type(e) == Some("character")
        && event_from_reaction_is_null(e)
}

fn d_increase_technique_damage(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_damage_type(e) != Some(DamageType::Piercing)
        && rel_id(event_source_id(e), r, s)
        && event_via_skill_type(e) == Some("technique")
        && event_from_reaction_is_null(e)
}

fn d_multiply_skill_damage(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_damage_type(e) != Some(DamageType::Piercing)
        && rel_id(event_source_id(e), r, s)
        && event_source_def_type(e) == Some("character")
        && event_from_reaction_is_null(e)
}

fn d_increase_damaged(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_damage_type(e) != Some(DamageType::Piercing) && rel_id(event_target_id(e), r, s)
}

fn d_multiply_damaged(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_damage_type(e) != Some(DamageType::Piercing) && rel_id(event_target_id(e), r, s)
}

fn d_decrease_damaged(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_damage_type(e) != Some(DamageType::Piercing)
        && event_value(e).unwrap_or(0) > 0
        && rel_id(event_target_id(e), r, s)
}

fn d_cancel_healed(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_id(event_target_id(e), r, s)
        && event_heal_modifiable(e)
        && !event_heal_cancelled(e)
}

fn d_decrease_healed(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_id(event_target_id(e), r, s)
        && event_heal_modifiable(e)
        && !event_heal_cancelled(e)
}

fn d_before_defeated(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_id(event_character_id(e), r, s) && event_immune_info_null(e)
}

fn d_always_true(_e: &serde_json::Value, _r: &RelativeArg, _s: &GameState) -> bool {
    true
}

fn d_before_action(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s)
}

fn d_replace_action_by_skill(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    let Some(who) = event_who(e) else {
        return false;
    };
    let Some(ch) = active_character_of(s, who) else {
        return false;
    };
    check_relative(s, RelativeEntityRef::Id(ch.id), r) && !character_is_skill_disabled(ch)
}

fn d_action(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s)
}

fn d_play_card(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s)
}

fn d_before_skill(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_area(e, r, s)
        && event_skill_is_character_initiative(e, false)
        && event_skill_def(e)
            .map(|d| !skill_def_omit_events(d))
            .unwrap_or(false)
}

fn d_before_technique(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_area(e, r, s)
        && event_is_skill_type(e, "technique")
        && event_skill_def(e)
            .map(|d| !skill_def_omit_events(d))
            .unwrap_or(false)
}

fn d_use_skill(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_area(e, r, s)
        && event_skill_is_character_initiative(e, false)
        && event_skill_def(e)
            .map(|d| !skill_def_omit_events(d))
            .unwrap_or(false)
}

fn d_use_technique(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_area(e, r, s)
        && event_is_skill_type(e, "technique")
        && event_skill_def(e)
            .map(|d| !skill_def_omit_events(d))
            .unwrap_or(false)
}

fn d_use_skill_or_technique(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_area(e, r, s)
        && event_skill_is_character_initiative(e, true)
        && event_skill_def(e)
            .map(|d| !skill_def_omit_events(d))
            .unwrap_or(false)
}

fn d_declare_end(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s)
}

fn d_switch_active(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    let from = event_switch_info_id(e, "from");
    let to = event_switch_info_id(e, "to");
    from.map(|id| check_relative(s, RelativeEntityRef::Id(id), r))
        .unwrap_or(false)
        || to.map(|id| check_relative(s, RelativeEntityRef::Id(id), r))
            .unwrap_or(false)
}

fn d_discard(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_is_discard(e) && rel_who(e, r, s)
}

fn d_discard_or_tune_card(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_is_discard_or_tuning(e) && rel_who(e, r, s)
}

fn d_self_discard(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    let _ = s;
    event_entity_id(e) == Some(r.caller_id) && event_is_discard(e)
}

fn d_deal_damage(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_is_damage(e) && rel_id(event_source_id(e), r, s)
}

fn d_skill_damage(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_is_damage(e)
        && rel_id(event_source_id(e), r, s)
        && event_source_def_type(e) == Some("character")
        && event_has_damages_no_reaction(e)
}

fn d_damaged(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_is_damage(e) && rel_id(event_target_id(e), r, s)
}

fn d_healed(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_is_heal(e) && rel_id(event_target_id(e), r, s)
}

fn d_damaged_or_healed(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_id(event_character_id(e), r, s)
}

fn d_modify_reaction(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    let id = as_i64_val(first_path(
        e,
        &[
            &["reactionInfo", "target", "id"],
            &["reaction", "target", "id"],
            &["target", "id"],
        ],
    ));
    rel_id(id, r, s)
}

fn d_reaction(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    d_modify_reaction(e, r, s)
}

fn d_deal_reaction(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    let id = as_i64_val(first_path(
        e,
        &[
            &["caller", "id"],
            &["reactionInfo", "via", "caller", "id"],
        ],
    ));
    rel_id(id, r, s)
}

fn d_self_enter(e: &serde_json::Value, r: &RelativeArg, _s: &GameState) -> bool {
    event_entity_id(e) == Some(r.caller_id)
}

fn d_entity_enter(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_id(event_entity_id(e), r, s)
}

fn d_self_dispose(e: &serde_json::Value, r: &RelativeArg, _s: &GameState) -> bool {
    event_entity_id(e) == Some(r.caller_id)
}

fn d_entity_dispose(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    !event_is_discard_or_tuning(e) && rel_id(event_entity_id(e), r, s)
}

fn d_defeated(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    event_is_damage(e) && event_cause_defeated(e) && rel_id(event_target_id(e), r, s)
}

fn d_generate_dice(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s)
}

fn variable_change_descriptor(
    e: &serde_json::Value,
    r: &RelativeArg,
    s: &GameState,
    var_name: &str,
    direction: &str,
    require_not_cancelled: bool,
) -> bool {
    event_var_name(e) == Some(var_name)
        && rel_area(e, r, s)
        && event_var_direction(e) == Some(direction)
        && (!require_not_cancelled || !event_var_cancelled(e))
}

fn d_cancel_consume_nightsoul(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    variable_change_descriptor(e, r, s, "nightsoul", "decrease", true)
}

fn d_consume_nightsoul(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    variable_change_descriptor(e, r, s, "nightsoul", "decrease", false)
}

fn d_gain_nightsoul(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    variable_change_descriptor(e, r, s, "nightsoul", "increase", false)
}

fn d_consume_usage(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    variable_change_descriptor(e, r, s, "usage", "decrease", false)
}

fn d_gain_usage(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    variable_change_descriptor(e, r, s, "usage", "increase", false)
}

fn d_consume_effect(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    variable_change_descriptor(e, r, s, "effect", "decrease", false)
}

fn d_gain_effect(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    variable_change_descriptor(e, r, s, "effect", "increase", false)
}

fn d_select_card(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s)
}

fn d_select_option(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    let id = as_i64_val(first_path(e, &[&["via", "caller", "id"]]));
    rel_id(id, r, s)
}

fn d_adventure(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    rel_who(e, r, s)
}

fn d_self_activated(e: &serde_json::Value, r: &RelativeArg, _s: &GameState) -> bool {
    event_entity_id(e) == Some(r.caller_id)
}

fn d_self_hand_card_inserted(e: &serde_json::Value, r: &RelativeArg, _s: &GameState) -> bool {
    event_is_hci(e)
        && event_entity_id(e) == Some(r.caller_id)
        && entity_area_type(&r.caller_area) != "pile"
}

fn d_hand_card_inserted(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    let Some(entity_id) = event_entity_id(e) else {
        return false;
    };
    let Some(area) = get_entity_area(s, entity_id) else {
        return false;
    };
    let Some(who) = event_who(e) else {
        return false;
    };
    event_is_hci(e)
        && check_relative(s, RelativeEntityRef::Who(who), r)
        && entity_area_who(&area) == who
        && !event_overflowed(e)
}

fn d_draw_card(e: &serde_json::Value, r: &RelativeArg, s: &GameState) -> bool {
    let Some(entity_id) = event_entity_id(e) else {
        return false;
    };
    let area = get_entity_area(s, entity_id);
    let area_type = area.as_ref().map(entity_area_type);
    event_is_hci(e)
        && rel_who(e, r, s)
        && event_from_drawn(e)
        && (area_type == Some("hands") || event_overflowed(e))
}

// ---------------------------------------------------------------------------
// runtime/skill.ts: detailedEventDictionary + customEventDescriptor
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub enum DescriptorPredicate {
    Builtin(fn(&serde_json::Value, &RelativeArg, &GameState) -> bool),
    Custom(CustomEvent),
}

#[derive(Clone)]
pub struct EventDescriptor {
    pub internal_event: &'static str,
    pub predicate: DescriptorPredicate,
}

fn custom_event_matches(event_arg: &serde_json::Value, event: &CustomEvent) -> bool {
    let candidate = first_path(
        event_arg,
        &[&["customEvent"], &["event", "customEvent"]],
    );
    match candidate {
        Some(serde_json::Value::String(name)) => *name == event.name,
        Some(serde_json::Value::Object(obj)) => {
            let name_match = obj
                .get("name")
                .and_then(|v| v.as_str())
                .map(|n| n == event.name)
                .unwrap_or(false);
            let inline_match = obj
                .get("inline")
                .and_then(|v| v.as_bool())
                .map(|b| b == event.inline)
                .unwrap_or(true);
            name_match && inline_match
        }
        _ => false,
    }
}

impl EventDescriptor {
    pub fn check(
        &self,
        event_arg: &serde_json::Value,
        r: &RelativeArg,
        state: &GameState,
    ) -> bool {
        match &self.predicate {
            DescriptorPredicate::Builtin(f) => f(event_arg, r, state),
            DescriptorPredicate::Custom(event) => {
                custom_event_matches(event_arg, event)
                    && rel_id(event_entity_id(event_arg), r, state)
            }
        }
    }
}

fn descriptor(
    internal_event: &'static str,
    f: fn(&serde_json::Value, &RelativeArg, &GameState) -> bool,
) -> EventDescriptor {
    EventDescriptor {
        internal_event,
        predicate: DescriptorPredicate::Builtin(f),
    }
}

/// `customEventDescriptor` from runtime/skill.ts.
pub fn custom_event_descriptor(event: &CustomEvent) -> EventDescriptor {
    EventDescriptor {
        internal_event: if event.inline {
            "onCustomEventInline"
        } else {
            "onCustomEvent"
        },
        predicate: DescriptorPredicate::Custom(event.clone()),
    }
}

/// `detailedEventDictionary` from runtime/skill.ts.
pub fn detailed_event_descriptor(name: &str) -> Option<EventDescriptor> {
    let d = match name {
        "roll" => descriptor("modifyRoll", d_roll),
        "addDice" => descriptor("modifyAction0", d_add_dice),
        "deductElementDice" => descriptor("modifyAction1", d_deduct_element_dice),
        "deductOmniDice" => descriptor("modifyAction2", d_deduct_omni_dice),
        "deductOmniDiceSwitch" => descriptor("modifyAction2", d_deduct_omni_dice_switch),
        "deductOmniDiceCard" => descriptor("modifyAction2", d_deduct_omni_dice_card),
        "deductAllDiceCard" => descriptor("modifyAction3", d_deduct_all_dice_card),
        "deductVoidDiceSkill" => descriptor("modifyAction0", d_deduct_void_dice_skill),
        "deductElementDiceSkill" => descriptor("modifyAction1", d_deduct_element_dice_skill),
        "deductOmniDiceSkill" => descriptor("modifyAction2", d_deduct_omni_dice_skill),
        "deductOmniDiceTechnique" => descriptor("modifyAction2", d_deduct_omni_dice_technique),
        "beforeFastSwitch" => descriptor("modifyAction4", d_before_fast_switch),
        "modifySkillDamageType" => descriptor("modifyDamage0", d_modify_skill_damage_type),
        "increaseDamage" => descriptor("modifyDamage1", d_increase_damage),
        "increaseSkillDamage" => descriptor("modifyDamage1", d_increase_skill_damage),
        "increaseTechniqueDamage" => descriptor("modifyDamage1", d_increase_technique_damage),
        "multiplySkillDamage" => descriptor("modifyDamage2", d_multiply_skill_damage),
        "increaseDamaged" => descriptor("modifyDamage1", d_increase_damaged),
        "multiplyDamaged" => descriptor("modifyDamage2", d_multiply_damaged),
        "decreaseDamaged" => descriptor("modifyDamage3", d_decrease_damaged),
        "cancelHealed" => descriptor("modifyHeal0", d_cancel_healed),
        "decreaseHealed" => descriptor("modifyHeal1", d_decrease_healed),
        "beforeDefeated" => descriptor("modifyZeroHealth", d_before_defeated),
        "roundBegin" => descriptor("onRoundBegin", d_always_true),
        "roundEnd" => descriptor("onRoundEnd", d_always_true),
        "actionPhase" => descriptor("onActionPhase", d_always_true),
        "endPhase" => descriptor("onEndPhase", d_always_true),
        "beforeAction" => descriptor("onBeforeAction", d_before_action),
        "replaceActionBySkill" => descriptor("replaceAction", d_replace_action_by_skill),
        "action" => descriptor("onAction", d_action),
        "playCard" => descriptor("onPlayCard", d_play_card),
        "beforeSkill" => descriptor("onBeforeUseSkill", d_before_skill),
        "beforeTechnique" => descriptor("onBeforeUseSkill", d_before_technique),
        "useSkill" => descriptor("onUseSkill", d_use_skill),
        "useTechnique" => descriptor("onUseSkill", d_use_technique),
        "useSkillOrTechnique" => descriptor("onUseSkill", d_use_skill_or_technique),
        "declareEnd" => descriptor("onDeclareEnd", d_declare_end),
        "switchActive" => descriptor("onSwitchActive", d_switch_active),
        "discard" => descriptor("onDispose", d_discard),
        "discardOrTuneCard" => descriptor("onDispose", d_discard_or_tune_card),
        "selfDiscard" => descriptor("onDispose", d_self_discard),
        "dealDamage" => descriptor("onDamageOrHeal", d_deal_damage),
        "skillDamage" => descriptor("onDamageOrHeal", d_skill_damage),
        "damaged" => descriptor("onDamageOrHeal", d_damaged),
        "healed" => descriptor("onDamageOrHeal", d_healed),
        "damagedOrHealed" => descriptor("onDamageOrHeal", d_damaged_or_healed),
        "modifyReaction" => descriptor("modifyReaction", d_modify_reaction),
        "reaction" => descriptor("onReaction", d_reaction),
        "dealReaction" => descriptor("onReaction", d_deal_reaction),
        "selfEnter" => descriptor("onEnter", d_self_enter),
        "entityEnter" => descriptor("onEnter", d_entity_enter),
        "selfDispose" => descriptor("onDispose", d_self_dispose),
        "entityDispose" => descriptor("onDispose", d_entity_dispose),
        "defeated" => descriptor("onDamageOrHeal", d_defeated),
        "generateDice" => descriptor("onGenerateDice", d_generate_dice),
        "cancelConsumeNightsoul" => {
            descriptor("modifyChangeVariable", d_cancel_consume_nightsoul)
        }
        "consumeNightsoul" => descriptor("onChangeVariable", d_consume_nightsoul),
        "gainNightsoul" => descriptor("onChangeVariable", d_gain_nightsoul),
        "consumeUsage" => descriptor("onChangeVariable", d_consume_usage),
        "gainUsage" => descriptor("onChangeVariable", d_gain_usage),
        "consumeEffect" => descriptor("onChangeVariable", d_consume_effect),
        "gainEffect" => descriptor("onChangeVariable", d_gain_effect),
        "selectCard" => descriptor("onSelectCard", d_select_card),
        "selectOption" => descriptor("onSelectOption", d_select_option),
        "adventure" => descriptor("onAdventure", d_adventure),
        "selfActivated" => descriptor("onEntrySettled", d_self_activated),
        "selfHandCardInserted" => descriptor("onEntrySettled", d_self_hand_card_inserted),
        "handCardInserted" => descriptor("onEntrySettled", d_hand_card_inserted),
        "drawCard" => descriptor("onEntrySettled", d_draw_card),
        _ => return None,
    };
    Some(d)
}

/// Names accepted by `detailedEventDictionary` (useful for diagnostics/tests).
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

// ---------------------------------------------------------------------------
// Event trigger representation
// ---------------------------------------------------------------------------

/// A skill's trigger event: either a key of `detailedEventDictionary` or a
/// `CustomEvent` object. (gts_vm's `TriggeredSkillModel` stores only the event
/// name as a `String`; this enum retains the custom-event inline flag.)
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GtsEventTrigger {
    Detailed(String),
    Custom(CustomEvent),
}

impl GtsEventTrigger {
    pub fn name(&self) -> &str {
        match self {
            GtsEventTrigger::Detailed(name) => name,
            GtsEventTrigger::Custom(event) => &event.name,
        }
    }

    pub fn is_custom(&self) -> bool {
        matches!(self, GtsEventTrigger::Custom(_))
    }

    pub fn descriptor(&self) -> Option<EventDescriptor> {
        match self {
            GtsEventTrigger::Detailed(name) => detailed_event_descriptor(name),
            GtsEventTrigger::Custom(event) => Some(custom_event_descriptor(event)),
        }
    }
}

/// Parse the event positional of an `on` / `once` attribute. A string is a
/// detailed event name; a JSON object `{ name, inline? }` or
/// `{ customEvent, inline? }` is a custom event.
pub fn parse_event_trigger(value: &serde_json::Value) -> Result<GtsEventTrigger, GtsError> {
    if let Some(s) = value.as_str() {
        return Ok(GtsEventTrigger::Detailed(s.to_string()));
    }
    if let Some(obj) = value.as_object() {
        let name = obj
            .get("name")
            .or_else(|| obj.get("customEvent"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| GtsError::data("CustomEvent requires a string name"))?;
        let inline = obj
            .get("inline")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        return Ok(GtsEventTrigger::Custom(CustomEvent::new(name, inline)));
    }
    Err(GtsError::data(
        "Event trigger must be a detailed event name or CustomEvent",
    ))
}

fn event_trigger_from_model(
    model: &TriggeredSkillModel,
    custom_event: Option<&CustomEvent>,
) -> GtsEventTrigger {
    if let Some(event) = custom_event {
        GtsEventTrigger::Custom(event.clone())
    } else {
        GtsEventTrigger::Detailed(model.detailed_event_name.clone())
    }
}

// ---------------------------------------------------------------------------
// SkillModel / TriggeredSkillModel build helpers
// ---------------------------------------------------------------------------

/// `SkillModel.buildAction`: preOperations, action, postOperations wrapped by
/// `SkillContext.wrapCallback(contextOptions, ...)`. Mirrors the helper already
/// in gts_vm (`SkillModelBase::build_action`).
pub fn wrap_skill_action(
    options: &SkillContextOptions,
    operations: &[GtsOp],
) -> WrappedSkillOperation {
    let operations = operations.to_vec();
    wrap_operation(
        options,
        Rc::new(move |context| {
            for operation in &operations {
                operation(context);
            }
        }),
    )
}

pub fn wrap_skill_filter(options: &SkillContextOptions, filters: &[GtsFilter]) -> WrappedSkillFilter {
    let filters = filters.to_vec();
    wrap_filter(
        options,
        Rc::new(move |context| {
            for filter in &filters {
                if !filter(context) {
                    return false;
                }
            }
            true
        }),
    )
}

/// `TriggeredSkillModel.buildSkillDefinition` with the real descriptor filter
/// from `runtime/skill.ts`. `gts_vm::TriggeredSkillModel::build_skill_definition`
/// leaves the descriptor body to `SkillContextHost::check_event_descriptor`;
/// this version implements it directly using `GtsEventTrigger`.
pub fn build_triggered_skill_definition_for_event(
    model: &TriggeredSkillModel,
    event: &GtsEventTrigger,
) -> Result<SkillDefinition, GtsError> {
    let mut base = model.base.clone();

    // 【可用次数自动扣除】
    if let Some(opt) = &model.usage_per_round_opt {
        if opt.auto_decrease {
            base.post_operations.push(Rc::new(|c| {
                c.consume_usage_per_round(1);
            }));
        }
    }
    if let Some(opt) = &model.usage_opt {
        if opt.auto_decrease {
            if opt.name == "usage" {
                base.post_operations.push(Rc::new(|c| {
                    c.consume_usage(1);
                }));
            } else {
                let name = opt.name.clone();
                base.post_operations.push(Rc::new(move |c| {
                    c.add_variable(&name, -1);
                }));
            }
        }
    }

    // 【添加各种 filter】TS resets model.filters before pushing defaults.
    let mut filters: Vec<GtsFilter> = Vec::new();
    let event_name = event.name().to_string();

    // 0. 非自身弃置事件：实体弃置后不再响应。
    if !matches!(
        event,
        GtsEventTrigger::Detailed(name)
            if matches!(
                name.as_str(),
                "selfDiscard" | "selfDispose" | "selfHandCardInserted"
            )
    ) {
        // TS checks `this.detailedEventName` against string literals; for a
        // CustomEvent object the includes() check is false, so the filter is
        // always added for custom events.
        if !matches!(
            event_name.as_str(),
            "selfDiscard" | "selfDispose" | "selfHandCardInserted"
        ) || event.is_custom()
        {
            filters.push(Rc::new(|c| c.self_area_type() != "removedEntities"));
        }
    }
    // 1. 默认禁止手牌 & 牌库区实体响应事件，除非显式启用。
    if !model.enable_hand_triggering {
        filters.push(Rc::new(|c| c.self_area_type() != "hands"));
    }
    if !model.enable_pile_triggering {
        filters.push(Rc::new(|c| c.self_area_type() != "pile"));
    }
    // 2. 被动技能要求角色存活。
    // (TS compares `detailedEventName !== "defeated"`; a CustomEvent object is
    // never equal to that string, so custom events still get the alive filter.)
    if model.caller_type == "character"
        && event_name != "defeated"
        && !model.bypass_defeated_filter
    {
        filters.push(Rc::new(|c| c.get_variable("alive") != 0));
    }
    // 3. 状态和装备的技能默认要求角色存活。
    if (model.caller_type == "status" || model.caller_type == "equipment")
        && !model.bypass_defeated_filter
    {
        filters.push(Rc::new(|c| {
            if c.self_area_type() == "characters" {
                c.self_master_alive()
            } else {
                true
            }
        }));
    }
    // 4. 基于 listenTo 的 descriptor filter。
    let descriptor = event.descriptor().ok_or_else(|| {
        GtsError::data(format!("Unknown detailed event name: {event_name}"))
    })?;
    let listen_to = model.listen_to;
    filters.push(Rc::new(move |c| {
        let state = c.raw_state();
        let caller_id = c.self_id() as i64;
        let caller_area =
            get_entity_area(state, caller_id).unwrap_or_else(|| caller_area_fallback(c));
        let relative = RelativeArg {
            caller_id,
            caller_area,
            listen_to,
        };
        descriptor.check(c.event_arg(), &relative, state)
    }));

    base.filters = filters;

    Ok(SkillDefinition {
        id: base.id,
        owner_type: model.caller_type.clone(),
        skill_type: model.as_skill_type,
        trigger_on: TriggerOn::Event(event_name),
        initiative_skill_config: None,
        action: base.build_action(),
        filter: base.build_filter(),
        usage_per_round_variable_name: model
            .usage_per_round_opt
            .as_ref()
            .map(|o| o.name.clone()),
    })
}

/// Convenience wrapper using `model.detailed_event_name` as a detailed event,
/// falling back to a non-inline custom event if the name is not in the
/// dictionary (mirrors data-defined custom events whose name is stored on the
/// model).
pub fn build_triggered_skill_definition(
    model: &TriggeredSkillModel,
) -> Result<SkillDefinition, GtsError> {
    let event = if detailed_event_descriptor(&model.detailed_event_name).is_some() {
        GtsEventTrigger::Detailed(model.detailed_event_name.clone())
    } else {
        GtsEventTrigger::Custom(CustomEvent::new(&model.detailed_event_name, false))
    };
    build_triggered_skill_definition_for_event(model, &event)
}

// ---------------------------------------------------------------------------
// SkillModel base helpers (gts/vm_impl/skill.ts)
// ---------------------------------------------------------------------------

pub fn common_skill_type_to_skill_type(s: &str) -> Option<SkillType> {
    match s {
        "normal" => Some(SkillType::Normal),
        "elemental" => Some(SkillType::Elemental),
        "burst" => Some(SkillType::Burst),
        "technique" => Some(SkillType::Technique),
        "playCard" => Some(SkillType::PlayCard),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// TriggeredSkillViewModel (gts/vm_impl/skill.ts)
// ---------------------------------------------------------------------------

/// Apply one attribute of `TriggeredSkillViewModel` to a model.
/// `caller` is the owning model (EntityModel / CardModel entity) whose
/// `setUsage` is invoked by the `usage` attribute.
pub fn apply_triggered_skill_attribute<C: ICaller + ?Sized>(
    model: &mut TriggeredSkillModel,
    caller: &mut C,
    attr: &AttrCall,
) -> Result<bool, GtsError> {
    match attr.name.as_str() {
        "enableHandTriggering" => {
            model.enable_hand_triggering = true;
            Ok(true)
        }
        "enablePileTriggering" => {
            model.enable_pile_triggering = true;
            Ok(true)
        }
        "listenTo" => {
            let s = attr
                .positionals
                .first()
                .and_then(arg_str)
                .ok_or_else(|| GtsError::data("listenTo attribute requires a value"))?;
            model.listen_to = ListenTo::from_str(s)
                .ok_or_else(|| GtsError::data(format!("Unknown listenTo: {s}")))?;
            Ok(true)
        }
        "when" => {
            if let Some(filter) = &attr.filter {
                model.base.user_filters.push(filter.clone());
            } else {
                // TODO(gts-frontend): `when` has a required filter callback.
                // Until callbacks are lowered into AttrCall.filter this is a
                // no-op, matching card.rs's DisposeSame placeholder.
            }
            Ok(true)
        }
        "usage" => {
            let mut options = GtsUsageOptions::from_view(&attr.block);
            let first = attr.positionals.first().and_then(arg_str);
            let (count, per_round) = if first == Some("perRound") {
                (
                    attr.positionals
                        .get(1)
                        .and_then(arg_i64)
                        .unwrap_or(0) as i32,
                    true,
                )
            } else {
                (
                    attr.positionals
                        .first()
                        .and_then(arg_i64)
                        .unwrap_or(0) as i32,
                    false,
                )
            };
            options.per_round = per_round;
            if per_round && options.variable.visible.is_none() {
                // TS: { visible: false, ...options, perRound: true }
                options.variable.visible = Some(false);
            }
            model.set_usage(caller, count, &options)?;
            Ok(true)
        }
        "asSkillType" => {
            let s = attr
                .positionals
                .first()
                .and_then(arg_str)
                .ok_or_else(|| GtsError::data("asSkillType attribute requires a skill type"))?;
            model.as_skill_type = Some(
                common_skill_type_to_skill_type(s)
                    .ok_or_else(|| GtsError::data(format!("Unknown skill type: {s}")))?,
            );
            Ok(true)
        }
        "bypassDefeatedFilter" => {
            model.bypass_defeated_filter = true;
            Ok(true)
        }
        "~action" => {
            model.base.action = attr
                .operation
                .clone()
                .unwrap_or_else(|| block_operation(&attr.block));
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Parse a `TriggeredSkillViewModel` sub-view into an existing model.
pub fn parse_triggered_skill<C: ICaller + ?Sized>(
    view: &View,
    model: &mut TriggeredSkillModel,
    caller: &mut C,
) -> Result<(), GtsError> {
    for attr in view.iter() {
        apply_triggered_skill_attribute(model, caller, attr)?;
    }
    Ok(())
}

/// Construct + parse a `TriggeredSkillModel` with a known event trigger.
pub fn parse_triggered_skill_model<C: ICaller + ?Sized>(
    view: &View,
    caller_type: &str,
    caller_options: SkillContextOptions,
    event: &GtsEventTrigger,
    caller: &mut C,
) -> Result<TriggeredSkillModel, GtsError> {
    let mut model = TriggeredSkillModel::new(caller_type, caller_options, event.name());
    parse_triggered_skill(view, &mut model, caller)?;
    Ok(model)
}

/// `TriggeredSkillModel` kept together with its original trigger so custom
/// event inline flags survive.
pub struct TriggeredSkillEntry {
    pub model: TriggeredSkillModel,
    pub event: GtsEventTrigger,
}

impl TriggeredSkillEntry {
    pub fn build_skill_definition(&self) -> Result<SkillDefinition, GtsError> {
        build_triggered_skill_definition_for_event(&self.model, &self.event)
    }
}

pub fn parse_triggered_skill_entry<C: ICaller + ?Sized>(
    view: &View,
    caller_type: &str,
    caller_options: SkillContextOptions,
    event: &GtsEventTrigger,
    caller: &mut C,
) -> Result<TriggeredSkillEntry, GtsError> {
    let model = parse_triggered_skill_model(view, caller_type, caller_options, event, caller)?;
    Ok(TriggeredSkillEntry {
        model,
        event: event.clone(),
    })
}

// ---------------------------------------------------------------------------
// DisposeSameModel / DisposeSameVM (gts/vm_impl/skill.ts)
// ---------------------------------------------------------------------------

/// `DisposeSameModel` = TriggeredSkillModel with event `"selfDiscard"`.
pub struct DisposeSameModel {
    pub model: TriggeredSkillModel,
}

impl DisposeSameModel {
    pub fn new(caller_type: &str, caller_options: SkillContextOptions) -> Self {
        Self {
            model: TriggeredSkillModel::new(caller_type, caller_options, "selfDiscard"),
        }
    }

    pub fn apply_attribute<C: ICaller + ?Sized>(
        &mut self,
        _caller: &mut C,
        attr: &AttrCall,
    ) -> Result<bool, GtsError> {
        match attr.name.as_str() {
            "when" => {
                if let Some(filter) = &attr.filter {
                    self.model.base.user_filters.push(filter.clone());
                }
                Ok(true)
            }
            "abortPreview" => {
                self.model.base.pre_operations.push(Rc::new(|c| {
                    let _ = c.abort_preview();
                }));
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    pub fn build_skill_definition(&self) -> Result<SkillDefinition, GtsError> {
        build_triggered_skill_definition_for_event(
            &self.model,
            &GtsEventTrigger::Detailed("selfDiscard".to_string()),
        )
    }
}

pub struct DisposeSameViewModel;

impl DisposeSameViewModel {
    pub fn parse<C: ICaller + ?Sized>(
        view: &View,
        caller_type: &str,
        caller_options: SkillContextOptions,
        caller: &mut C,
    ) -> Result<DisposeSameModel, GtsError> {
        let mut model = DisposeSameModel::new(caller_type, caller_options);
        for attr in view.iter() {
            if !model.apply_attribute(caller, attr)? {
                // DisposeSameVM only declares `when`/`abortPreview`; ignore
                // unknown attributes like the TS view-model meta merging.
            }
        }
        Ok(model)
    }
}

// ---------------------------------------------------------------------------
// InitiativeSkillModel / initiativeSkillAttributes
// ---------------------------------------------------------------------------

/// Faithful `buildInitiativeSkillConfig` (correct normalizeCost/costSize).
pub fn build_initiative_skill_config_faithful(model: &InitiativeSkillModel) -> InitiativeSkillConfig {
    InitiativeSkillConfig {
        required_cost: normalize_cost_map(&model.cost),
        computed_cost_size: cost_size_requirement(&model.cost),
        computed_dice_cost_size: dice_cost_size_requirement(&model.cost),
        gain_energy: model.gain_energy,
        should_fast: model.should_fast(),
        always_charged: model.always_charged,
        always_plunging: model.always_plunging,
        hidden: model.hidden,
        omit_events: model.omit_events,
        get_target: build_target_getter(&model.target_getters),
    }
}

/// `InitiativeSkillModel.buildSkillDefinition(override)` with corrected cost
/// size helpers and an optional `usagePerRoundVariableName` override.
pub fn build_initiative_skill_definition_for(
    model: &InitiativeSkillModel,
    usage_per_round_variable_name: Option<String>,
) -> SkillDefinition {
    SkillDefinition {
        id: model.base.id,
        owner_type: model.owner_type.clone(),
        skill_type: model.skill_type,
        trigger_on: TriggerOn::Initiative,
        initiative_skill_config: Some(build_initiative_skill_config_faithful(model)),
        action: model.base.build_action(),
        filter: model.base.build_filter(),
        usage_per_round_variable_name,
    }
}

pub fn build_initiative_skill_definition(model: &InitiativeSkillModel) -> SkillDefinition {
    build_initiative_skill_definition_for(model, None)
}

fn query_target_getter_from_string(query: String) -> TargetGetter {
    Rc::new(move |c| {
        c.query_ids(&query)
            .into_iter()
            .filter_map(|id| c.state_by_id(id))
            .collect()
    })
}

/// `initiativeSkillAttributes` from skill.ts. Shared by InitiativeSkillViewModel,
/// CharacterSkillViewModel and CardViewModel.
pub fn apply_initiative_skill_attribute(
    model: &mut InitiativeSkillModel,
    attr: &AttrCall,
) -> Result<bool, GtsError> {
    match attr.name.as_str() {
        "prepared" => {
            model.attr_prepared();
            Ok(true)
        }
        "hidden" => {
            model.attr_hidden();
            Ok(true)
        }
        "noEnergy" => {
            model.attr_no_energy();
            Ok(true)
        }
        "cost" => {
            let dice_type = attr
                .positionals
                .first()
                .and_then(dice_type_from_value)
                .ok_or_else(|| GtsError::data("cost attribute requires a DiceType"))?;
            let amount = attr
                .positionals
                .get(1)
                .and_then(arg_i64)
                .ok_or_else(|| GtsError::data("cost attribute requires an amount"))?
                as i32;
            model.attr_cost(dice_type, amount);
            Ok(true)
        }
        "forcePlunging" => {
            model.attr_force_plunging();
            Ok(true)
        }
        "addTarget" => {
            if let Some(getter) = &attr.target_getter {
                model.attr_add_target(getter.clone());
            } else if let Some(query) = attr.positionals.first().and_then(arg_str) {
                // Declarative query form (`addTarget $.my.character;`).
                model.attr_add_target(query_target_getter_from_string(query.to_string()));
            } else {
                // TODO(gts-frontend): callback queryFn payload is lowered to
                // AttrCall.target_getter once closures are compiled.
            }
            Ok(true)
        }
        "filter" => {
            if let Some(filter) = &attr.filter {
                model.attr_filter(filter.clone());
            }
            Ok(true)
        }
        "~action" => {
            let operation = attr
                .operation
                .clone()
                .or_else(|| attr.block.find("~action").and_then(|a| a.operation.clone()))
                .unwrap_or_else(|| block_operation(&attr.block));
            model.attr_action(operation);
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Attributes of `InitiativeSkillViewModel` (since/until/associateExtension +
/// initiativeSkillAttributes).
pub fn apply_initiative_skill_view_attribute(
    model: &mut InitiativeSkillModel,
    attr: &AttrCall,
) -> Result<bool, GtsError> {
    if apply_initiative_skill_attribute(model, attr)? {
        return Ok(true);
    }
    match attr.name.as_str() {
        "since" => {
            let v = attr
                .positionals
                .first()
                .and_then(arg_str)
                .ok_or_else(|| GtsError::data("since requires a version"))?;
            model.base.version_info = Some(version_info_from("since", v)?);
            Ok(true)
        }
        "until" => {
            let v = attr
                .positionals
                .first()
                .and_then(arg_str)
                .ok_or_else(|| GtsError::data("until requires a version"))?;
            model.base.version_info = Some(version_info_from("until", v)?);
            Ok(true)
        }
        "associateExtension" => {
            let id = attr
                .positionals
                .first()
                .and_then(arg_i64)
                .ok_or_else(|| GtsError::data("associateExtension requires an ExtensionHandle"))?;
            model.base.context_options.associated_extension_id = Some(id as u32);
            Ok(true)
        }
        _ => Ok(false),
    }
}

pub struct InitiativeSkillViewModel;

impl InitiativeSkillViewModel {
    /// Parse an `InitiativeSkillViewModel` view. `owner_type` is supplied by
    /// subclasses (`"character"` / `"equipment"`).
    pub fn parse(view: &View, owner_type: &str) -> Result<InitiativeSkillModel, GtsError> {
        let mut model = InitiativeSkillModel::new(owner_type, SkillContextOptions::new());
        for attr in view.iter() {
            apply_initiative_skill_view_attribute(&mut model, attr)?;
        }
        Ok(model)
    }
}

// ---------------------------------------------------------------------------
// CharacterSkillModel / CharacterSkillViewModel
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct CharacterInitiativeSkillEntry {
    pub id: f64,
    pub version: VersionInfo,
    pub skill: SkillDefinition,
}

#[derive(Clone)]
pub enum CharacterSkillEntry {
    Initiative(CharacterInitiativeSkillEntry),
    Passive(CharacterPassiveSkillEntry),
}

pub struct CharacterSkillModel {
    pub initiative: InitiativeSkillModel,
    pub reserved: bool,
    /// `CharacterPassiveSkillEntry | Reserved | null`
    pub passive_skill_entry: Option<EntryResult<CharacterPassiveSkillEntry>>,
}

impl CharacterSkillModel {
    pub fn new() -> Self {
        Self {
            initiative: InitiativeSkillModel::new("character", SkillContextOptions::new()),
            reserved: false,
            passive_skill_entry: None,
        }
    }

    pub fn owner_type(&self) -> &'static str {
        "character"
    }

    pub fn get_sub_id(&self) -> Result<f64, GtsError> {
        get_sub_id(self.initiative.base.id as i64)
    }

    pub fn get_entry(&self) -> Result<EntryResult<CharacterSkillEntry>, GtsError> {
        if self.reserved
            || matches!(
                self.passive_skill_entry.as_ref(),
                Some(EntryResult::Reserved)
            )
        {
            return Ok(EntryResult::Reserved);
        }
        if let Some(EntryResult::Value(passive)) = &self.passive_skill_entry {
            let mut passive = passive.clone();
            passive.version = self
                .initiative
                .base
                .version_info
                .clone()
                .unwrap_or_else(|| passive.version.clone());
            return Ok(EntryResult::Value(CharacterSkillEntry::Passive(passive)));
        }
        let version = self
            .initiative
            .base
            .version_info
            .clone()
            .unwrap_or_else(default_version_info);
        Ok(EntryResult::Value(CharacterSkillEntry::Initiative(
            CharacterInitiativeSkillEntry {
                id: self.initiative.base.id,
                version,
                skill: build_initiative_skill_definition_for(&self.initiative, None),
            },
        )))
    }
}

impl Default for CharacterSkillModel {
    fn default() -> Self {
        Self::new()
    }
}

pub struct CharacterSkillViewModel;

impl CharacterSkillViewModel {
    pub fn parse(view: &View) -> Result<CharacterSkillModel, GtsError> {
        let mut model = CharacterSkillModel::new();
        for attr in view.iter() {
            match attr.name.as_str() {
                "id" => {
                    let id = attr
                        .positionals
                        .first()
                        .and_then(arg_f64)
                        .ok_or_else(|| GtsError::data("id attribute requires number"))?;
                    model.initiative.base.id = id;
                }
                "reserved" => {
                    model.reserved = true;
                }
                "skillType" => {
                    let ty = attr
                        .positionals
                        .first()
                        .and_then(arg_str)
                        .ok_or_else(|| GtsError::data("skillType requires a value"))?;
                    if ty == "passive" {
                        let parent = ParentModel {
                            id: model.initiative.base.id,
                            context_options: model.initiative.base.context_options.clone(),
                        };
                        let mut passive_model =
                            EntityViewModel::parse(&attr.block, "character", Some(&parent))?;
                        let entry = passive_model.get_entry()?;
                        model.passive_skill_entry = Some(match entry {
                            EntryResult::Reserved => EntryResult::Reserved,
                            EntryResult::Value(GetEntryResult::CharacterPassiveSkill(entry)) => {
                                EntryResult::Value(entry)
                            }
                            EntryResult::Value(_) => {
                                return Err(GtsError::internal(
                                    "Passive skill nested EntityViewModel did not emit a character passive entry",
                                ))
                            }
                        });
                    } else {
                        let skill_type = common_skill_type_to_skill_type(ty).ok_or_else(|| {
                            GtsError::data(format!("Unknown skill type: {ty}"))
                        })?;
                        model.initiative.skill_type = Some(skill_type);
                        if skill_type == SkillType::Burst {
                            model.initiative.gain_energy = false;
                        }
                    }
                }
                _ => {
                    apply_initiative_skill_view_attribute(&mut model.initiative, attr)?;
                }
            }
        }
        Ok(model)
    }
}
