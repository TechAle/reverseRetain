//! Draft port of `packages/core/src/base/skill.ts` (piovium/genius-invokation).
//!
//! This is a data-schema-focused draft. Closures are represented by trait objects,
//! and the few engine/runtime concepts that are not yet ported are represented by
//! small placeholder traits. Comments cite the original TS names/comments.
#![allow(dead_code)]
#![allow(clippy::too_many_arguments)]

use std::collections::HashMap;
use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::port::custom_event::{CustomEvent, InlineCustomEvent, StandaloneCustomEvent};
use crate::port::entity::{EntityArea, EntityDefinition};
use crate::port::enums::{Aura, DamageType, DiceType, LunarReaction, Reaction};
use crate::port::reaction::{
    get_reaction, get_swirled_element, is_reaction_related_to, reaction_relatives,
};
use crate::port::state::{
    AnyState, AttachmentState, CharacterState, EntityState, EntryStatus, GameState, VariableValue,
    Variables,
};

use super::mutation::RemoveEntityReason;

// ---------------------------------------------------------------------------
// Placeholders for not-yet-ported runtime/engine types and typings helpers
// ---------------------------------------------------------------------------

/// Placeholder for `PrimitiveOperations` from `engine/primitive_operations.ts`.
pub trait PrimitiveOperations {}

/// Placeholder for `SkillContext` from `runtime/skill_context.ts`.
pub trait SkillContext {}

/// Placeholder for `ActionValidity` from `typings/src/gen/rpc` (`proto/rpc.proto`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ActionValidity {
    Valid,
    ConditionNotMet,
    NoTarget,
    NoDice,
    NoEnergy,
    Disabled,
    NoLegend,
}

/// Placeholder for protobuf `SelectOption` from `proto/rpc.proto`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectOption {
    pub key: String,
    pub text: String,
    pub image: Option<String>,
    pub title: Option<String>,
    /// `optional SelectOptionUiType ui_type = 5;`
    pub ui_type: Option<i32>,
}

/// Placeholder for protobuf `PreviewData` from `proto/preview.proto`.
///
/// The generated protobuf definitions are not present in the source snapshot;
/// this keeps the oneof payload as JSON until `preview.proto` is ported.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PreviewData {
    pub mutation: Option<serde_json::Value>,
}

// ---------------------------------------------------------------------------
// DiceRequirement helpers (ported from `utils.ts` as needed by EventArg)
// ---------------------------------------------------------------------------

/// `DiceRequirement = Map<DiceType, number>` (`packages/typings/src/common_enums.ts`).
pub type DiceRequirement = HashMap<DiceType, i32>;
/// `ReadonlyDiceRequirement = ReadonlyMap<DiceType, number>`.
pub type ReadonlyDiceRequirement = HashMap<DiceType, i32>;

/// `isDiceCost = (ty: DiceType) => ty <= DiceType.Aligned` (`utils.ts`).
pub fn is_dice_cost(ty: DiceType) -> bool {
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

/// `isDiceOrNormalEnergyCost = (ty: DiceType) => ty <= DiceType.Energy` (`utils.ts`).
fn is_dice_or_normal_energy_cost(ty: DiceType) -> bool {
    is_dice_cost(ty) || ty == DiceType::Energy
}

/// `normalizeCost` (`utils.ts`): removes zero entries; an empty cost becomes `{ Aligned: 0 }`.
pub fn normalize_cost(req: &mut DiceRequirement) -> &mut DiceRequirement {
    req.retain(|_, v| *v != 0);
    if req.is_empty() {
        req.insert(DiceType::Aligned, 0);
    }
    req
}

/// `costSize` (`utils.ts`).
pub fn cost_size(req: &ReadonlyDiceRequirement) -> i32 {
    req.iter()
        .filter(|(ty, _)| is_dice_or_normal_energy_cost(**ty))
        .map(|(_, count)| *count)
        .sum()
}

/// `diceCostSize` (`utils.ts`).
pub fn dice_cost_size(req: &ReadonlyDiceRequirement) -> i32 {
    req.iter()
        .filter(|(ty, _)| is_dice_cost(**ty))
        .map(|(_, count)| *count)
        .sum()
}

/// `deductCost` (`utils.ts`).
pub fn deduct_cost<'a>(
    cost: &'a mut DiceRequirement,
    available_type: &[DiceType],
    mut count: i32,
) -> &'a mut DiceRequirement {
    for ty in available_type {
        let current_count = cost.get(ty).copied().unwrap_or(0);
        cost.insert(*ty, 0.max(current_count - count));
        count -= current_count;
        if count <= 0 {
            return cost;
        }
    }
    cost
}

/// `appendCost` (`utils.ts`).
pub fn append_cost<'a>(
    cost: &'a mut DiceRequirement,
    available_type: &[DiceType],
    count: i32,
) -> &'a mut DiceRequirement {
    for ty in available_type {
        if let Some(current_entry) = cost.get(ty).copied() {
            cost.insert(*ty, current_entry + count);
            return cost;
        }
    }
    cost.insert(DiceType::Aligned, count);
    cost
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

/// Port of `getEntityArea` assistant from `utils.ts` for the currently ported state shape.
pub fn get_entity_area(state: &GameState, id: i64) -> Option<EntityArea> {
    for who in 0u8..=1 {
        let player = &state.players[who as usize];
        for ch in &player.characters {
            if ch.id == id || ch.entities.iter().any(|e| e.id == id) {
                return Some(EntityArea::Characters {
                    who,
                    character_id: ch.id as u32,
                });
            }
            for e in &ch.entities {
                if e.attachments.iter().any(|a| a.id == id) {
                    return Some(EntityArea::Characters {
                        who,
                        character_id: ch.id as u32,
                    });
                }
            }
        }
        for e in &player.combat_statuses {
            if e.id == id || e.attachments.iter().any(|a| a.id == id) {
                return Some(EntityArea::CombatStatuses { who });
            }
        }
        for e in &player.supports {
            if e.id == id || e.attachments.iter().any(|a| a.id == id) {
                return Some(EntityArea::Supports { who });
            }
        }
        for e in &player.summons {
            if e.id == id || e.attachments.iter().any(|a| a.id == id) {
                return Some(EntityArea::Summons { who });
            }
        }
        for e in &player.hands {
            if e.id == id || e.attachments.iter().any(|a| a.id == id) {
                return Some(EntityArea::Hands {
                    who,
                    card_id: e.id as u32,
                });
            }
        }
        for e in &player.pile {
            if e.id == id || e.attachments.iter().any(|a| a.id == id) {
                return Some(EntityArea::Pile {
                    who,
                    card_id: e.id as u32,
                });
            }
        }
        if player.removed_entities.iter().any(|s| s.id() == id) {
            return Some(EntityArea::RemovedEntities { who });
        }
    }
    None
}

/// Port of `getEntityById` from `utils.ts` (clone-based draft for the current state shape).
pub fn get_entity_by_id(state: &GameState, id: i64) -> Option<AnyState> {
    for player in &state.players {
        for ch in &player.characters {
            if ch.id == id {
                return Some(AnyState::Character(ch.clone()));
            }
            for e in &ch.entities {
                if e.id == id {
                    return Some(AnyState::Entity(e.clone()));
                }
                for a in &e.attachments {
                    if a.id == id {
                        return Some(AnyState::Attachment(a.clone()));
                    }
                }
            }
        }
        for list in [
            &player.combat_statuses,
            &player.supports,
            &player.summons,
            &player.hands,
            &player.pile,
        ] {
            for e in list {
                if e.id == id {
                    return Some(AnyState::Entity(e.clone()));
                }
                for a in &e.attachments {
                    if a.id == id {
                        return Some(AnyState::Attachment(a.clone()));
                    }
                }
            }
        }
        for s in &player.removed_entities {
            if s.id() == id {
                return Some(s.clone());
            }
        }
    }
    None
}

pub fn stringify_character_state(c: &CharacterState) -> String {
    format!("[character:{}]({})", c.definition.id, c.id)
}
pub fn stringify_entity_state(e: &EntityState) -> String {
    format!("[{}:{}]({})", e.definition.entity_type, e.definition.id, e.id)
}
pub fn stringify_attachment_state(a: &AttachmentState) -> String {
    format!("[attachment:{}]({})", a.definition.id, a.id)
}
pub fn stringify_any_state(s: &AnyState) -> String {
    match s {
        AnyState::Character(c) => stringify_character_state(c),
        AnyState::Entity(e) => stringify_entity_state(e),
        AnyState::Attachment(a) => stringify_attachment_state(a),
    }
}

fn get_var_i32(vars: &Variables, name: &str) -> i32 {
    match vars.get(name) {
        Some(VariableValue::Int(v)) => *v,
        _ => 0,
    }
}

fn dice_type_name(ty: DiceType) -> &'static str {
    // Mirrors the numeric `DiceRequirementType` / `DiceType` values used in TS template logs.
    match ty {
        DiceType::Void => "0",
        DiceType::Cryo => "1",
        DiceType::Hydro => "2",
        DiceType::Pyro => "3",
        DiceType::Electro => "4",
        DiceType::Anemo => "5",
        DiceType::Geo => "6",
        DiceType::Dendro => "7",
        DiceType::Omni => "8",
        DiceType::Aligned => "8",
        DiceType::Energy => "9",
        DiceType::Legend => "10",
        DiceType::SpecialEnergy => "11",
    }
}

fn damage_type_name(ty: DamageType) -> &'static str {
    match ty {
        DamageType::Physical => "0",
        DamageType::Cryo => "1",
        DamageType::Hydro => "2",
        DamageType::Pyro => "3",
        DamageType::Electro => "4",
        DamageType::Anemo => "5",
        DamageType::Geo => "6",
        DamageType::Dendro => "7",
        DamageType::Piercing => "8",
        DamageType::Heal => "9",
    }
}

// ---------------------------------------------------------------------------
// Skill definitions
// ---------------------------------------------------------------------------

/// Placeholder for `ops: PrimitiveOperations` callback argument; `SkillCallback` in TS.
pub type SkillCallback<Arg, Result> =
    Arc<dyn Fn(&mut dyn PrimitiveOperations, &SkillInfo, &Arg) -> Result>;

pub type SkillDescription<Arg> = SkillCallback<Arg, ()>;
pub type SkillFilter<Arg> = SkillCallback<Arg, bool>;

/// `CommonSkillType = "normal" | "elemental" | "burst" | "technique"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CommonSkillType {
    Normal,
    Elemental,
    Burst,
    Technique,
}

impl CommonSkillType {
    pub fn as_str(&self) -> &'static str {
        match self {
            CommonSkillType::Normal => "normal",
            CommonSkillType::Elemental => "elemental",
            CommonSkillType::Burst => "burst",
            CommonSkillType::Technique => "technique",
        }
    }
}

/// `SkillType = CommonSkillType | "playCard"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SkillType {
    Normal,
    Elemental,
    Burst,
    Technique,
    PlayCard,
}

impl SkillType {
    pub fn as_str(&self) -> &'static str {
        match self {
            SkillType::PlayCard => "playCard",
            SkillType::Normal => "normal",
            SkillType::Elemental => "elemental",
            SkillType::Burst => "burst",
            SkillType::Technique => "technique",
        }
    }

    pub fn as_common(&self) -> Option<CommonSkillType> {
        match self {
            SkillType::Normal => Some(CommonSkillType::Normal),
            SkillType::Elemental => Some(CommonSkillType::Elemental),
            SkillType::Burst => Some(CommonSkillType::Burst),
            SkillType::Technique => Some(CommonSkillType::Technique),
            SkillType::PlayCard => None,
        }
    }
}

impl From<CommonSkillType> for SkillType {
    fn from(value: CommonSkillType) -> Self {
        match value {
            CommonSkillType::Normal => SkillType::Normal,
            CommonSkillType::Elemental => SkillType::Elemental,
            CommonSkillType::Burst => SkillType::Burst,
            CommonSkillType::Technique => SkillType::Technique,
        }
    }
}

/// `EntityType | "character" | "attachment" | "extension"`.
pub type OwnerType = String;
pub const OWNER_CHARACTER: &str = "character";
pub const OWNER_ATTACHMENT: &str = "attachment";
pub const OWNER_EXTENSION: &str = "extension";

/// `SkillDefinitionBase<Arg>`.
#[derive(Clone)]
pub struct SkillDefinitionBase<Arg> {
    pub owner_type: OwnerType,
    pub skill_type: Option<SkillType>,
    pub id: u32,
    pub action: SkillDescription<Arg>,
    pub filter: SkillFilter<Arg>,
    /// TS: `UsagePerRoundVariableNames | null`.
    pub usage_per_round_variable_name: Option<String>,
}

/// `InitiativeSkillEventArg`.
#[derive(Clone, Debug)]
pub struct InitiativeSkillEventArg {
    pub targets: Vec<AnyState>,
}

pub type InitiativeSkillFilter = SkillFilter<InitiativeSkillEventArg>;
pub type InitiativeSkillTargetGetter = SkillCallback<(), Vec<InitiativeSkillEventArg>>;

/// `InitiativeSkillConfig`.
#[derive(Clone)]
pub struct InitiativeSkillConfig {
    pub required_cost: ReadonlyDiceRequirement,
    /// TS: `computed$costSize`.
    pub computed_cost_size: i32,
    /// TS: `computed$diceCostSize`.
    pub computed_dice_cost_size: i32,
    pub get_target: InitiativeSkillTargetGetter,
    /// 使用后是否使 caller 获得充能
    pub gain_energy: bool,
    /// 以 useSkill/playCard action 使用时，是否默认为快速行动
    pub should_fast: bool,
    /// 总是视为重击
    pub always_charged: bool,
    /// 总是视为下落攻击
    pub always_plunging: bool,
    /// 隐藏：不可作为用户选择的 action 之一
    pub hidden: bool,
    /// 不触发使用技能前&后：通常只能通过准备使用
    pub omit_events: bool,
}

/// `InitiativeSkillDefinition extends SkillDefinitionBase<InitiativeSkillEventArg>`.
#[derive(Clone)]
pub struct InitiativeSkillDefinition {
    pub base: SkillDefinitionBase<InitiativeSkillEventArg>,
    /// Literal `"initiative"`.
    pub trigger_on: &'static str,
    pub initiative_skill_config: InitiativeSkillConfig,
}

pub const TRIGGER_ON_INITIATIVE: &str = "initiative";

impl InitiativeSkillDefinition {
    pub fn new(
        base: SkillDefinitionBase<InitiativeSkillEventArg>,
        initiative_skill_config: InitiativeSkillConfig,
    ) -> Self {
        Self {
            base,
            trigger_on: TRIGGER_ON_INITIATIVE,
            initiative_skill_config,
        }
    }
}

/// `TriggeredSkillDefinition<E extends EventNames = EventNames>`.
///
/// TS ties the callback argument type to the event name (`EventArgOf<E>`). Rust keeps the
/// callback arg generic and defaults it to the base `EventArg`.
#[derive(Clone)]
pub struct TriggeredSkillDefinition<Arg = EventArg> {
    pub base: SkillDefinitionBase<Arg>,
    pub trigger_on: EventName,
    /// TS: `null`.
    pub initiative_skill_config: Option<InitiativeSkillConfig>,
}

/// `SkillDefinition = InitiativeSkillDefinition | TriggeredSkillDefinition`.
#[derive(Clone)]
pub enum SkillDefinition {
    Initiative(InitiativeSkillDefinition),
    Triggered(TriggeredSkillDefinition<EventArg>),
}

impl SkillDefinition {
    pub fn id(&self) -> u32 {
        match self {
            SkillDefinition::Initiative(d) => d.base.id,
            SkillDefinition::Triggered(d) => d.base.id,
        }
    }

    pub fn skill_type(&self) -> Option<SkillType> {
        match self {
            SkillDefinition::Initiative(d) => d.base.skill_type,
            SkillDefinition::Triggered(d) => d.base.skill_type,
        }
    }

    pub fn trigger_on_str(&self) -> &'static str {
        match self {
            SkillDefinition::Initiative(_) => TRIGGER_ON_INITIATIVE,
            SkillDefinition::Triggered(d) => d.trigger_on.as_str(),
        }
    }
}

/// 结算环境：可能为 `normal` / `precalculate` / `preview`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResolutionMode {
    /// 常规结算
    Normal,
    /// 预计算（骰子消耗和快速行动与否）
    Precalculate,
    /// 渲染预览数据
    Preview,
}

/// `SkillInfo`.
#[derive(Clone)]
pub struct SkillInfo {
    pub caller: AnyState,
    pub definition: Arc<SkillDefinition>,
    /// 若此技能通过 `requestSkill` 如准备技能或天赋牌触发，
    /// 则此字段指定上述技能的 `SkillInfo`
    pub request_by: Option<Box<SkillInfo>>,
}

/// `InitiativeSkillInfo extends SkillInfo`.
#[derive(Clone)]
pub struct InitiativeSkillInfo {
    pub caller: AnyState,
    pub definition: Arc<InitiativeSkillDefinition>,
    pub request_by: Option<Box<SkillInfo>>,
}

/// `PlayCardSkillInfo extends InitiativeSkillInfo`.
#[derive(Clone)]
pub struct PlayCardSkillInfo {
    pub caller: EntityState,
    pub definition: Arc<InitiativeSkillDefinition>,
    pub request_by: Option<Box<SkillInfo>>,
}

impl SkillInfo {
    pub fn definition_id(&self) -> u32 {
        self.definition.id()
    }
}
impl InitiativeSkillInfo {
    pub fn definition_id(&self) -> u32 {
        self.definition.base.id
    }
}
impl PlayCardSkillInfo {
    pub fn definition_id(&self) -> u32 {
        self.definition.base.id
    }
}

/// `isCharacterInitiativeSkill(skill, allowTechnique = false)` from `utils.ts`.
pub fn is_character_initiative_skill_definition(
    definition: &SkillDefinition,
    allow_technique: bool,
) -> bool {
    if !matches!(definition, SkillDefinition::Initiative(_)) {
        return false;
    }
    match definition.skill_type() {
        Some(SkillType::Normal) | Some(SkillType::Elemental) | Some(SkillType::Burst) => true,
        Some(SkillType::Technique) => allow_technique,
        _ => false,
    }
}

pub fn is_character_initiative_skill(skill: &SkillInfo, allow_technique: bool) -> bool {
    is_character_initiative_skill_definition(&skill.definition, allow_technique)
}

pub fn initiative_skill_is_character_skill(
    skill: &InitiativeSkillInfo,
    allow_technique: bool,
) -> bool {
    match skill.definition.base.skill_type {
        Some(SkillType::Normal) | Some(SkillType::Elemental) | Some(SkillType::Burst) => true,
        Some(SkillType::Technique) => allow_technique,
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// SkillContextOptions / LooseSkillOperation
// ---------------------------------------------------------------------------

pub type LooseSkillOperation<Ret> = Arc<dyn Fn(&mut dyn SkillContext) -> Ret>;

/// `SkillContextOptions`.
#[derive(Clone)]
pub struct SkillContextOptions {
    /// 当访问 setExtensionState 时操作的扩展点 id。在传入 SkillContext 时，由 GTS 运行时指定好。
    pub associated_extension_id: Option<u32>,
    /// 当访问 callSnippet 时查找的 snippet 表。
    pub gts_snippets: HashMap<String, LooseSkillOperation<()>>,
}

impl Default for SkillContextOptions {
    fn default() -> Self {
        Self {
            associated_extension_id: None,
            gts_snippets: HashMap::new(),
        }
    }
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

// ---------------------------------------------------------------------------
// Damage / Heal / Reaction info types
// ---------------------------------------------------------------------------

/// `DamageInfo`.
#[derive(Clone)]
pub struct DamageInfo {
    /// TS: `Exclude<DamageType, typeof DamageType.Heal>`.
    pub r#type: DamageType,
    pub value: i32,
    pub source: AnyState,
    pub via: SkillInfo,
    pub target: CharacterState,
    pub target_aura: Aura,
    pub from_reaction: Option<Reaction>,
    pub enabled_lunar_reactions: Vec<LunarReaction>,
}

/// `RecordedDamage extends DamageInfo`.
#[derive(Clone)]
pub struct RecordedDamage {
    pub base: DamageInfo,
    pub reaction: Option<Reaction>,
    pub new_health: i32,
    pub new_aura: Aura,
    pub is_skill_main_damage: bool,
    pub log: String,
}

impl Deref for RecordedDamage {
    type Target = DamageInfo;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `RecordedDamageSet`.
#[derive(Clone)]
pub struct RecordedDamageSet {
    pub damages: Vec<RecordedDamage>,
    pub total_value: i32,
    pub cause_defeated: bool,
}

/// `HealKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HealKind {
    /// 常规治疗
    Common,
    /// 免于被击倒
    ImmuneDefeated,
    /// 复苏
    Revive,
    /// 平衡生命值（水与正义）
    Distribution,
    /// 增加最大生命值（吞星之鲸）
    IncreaseMaxHealth,
}

impl HealKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            HealKind::Common => "common",
            HealKind::ImmuneDefeated => "immuneDefeated",
            HealKind::Revive => "revive",
            HealKind::Distribution => "distribution",
            HealKind::IncreaseMaxHealth => "increaseMaxHealth",
        }
    }
}

/// `HealInfo`.
#[derive(Clone)]
pub struct HealInfo {
    pub id: i64,
    /// TS: `typeof DamageType.Heal`.
    pub r#type: DamageType,
    pub cancelled: bool,
    pub expected_value: i32,
    pub value: i32,
    pub heal_kind: HealKind,
    pub source: AnyState,
    pub via: SkillInfo,
    pub target: CharacterState,
    pub log: Option<String>,
}

/// `ReactionInfo`.
#[derive(Clone)]
pub struct ReactionInfo {
    pub r#type: Reaction,
    pub via: SkillInfo,
    pub target: CharacterState,
    pub from_damage: Option<DamageInfo>,
}

// ---------------------------------------------------------------------------
// Action info types
// ---------------------------------------------------------------------------

/// `UseSkillInfo`.
#[derive(Clone)]
pub struct UseSkillInfo {
    pub r#type: ActionType,
    pub who: u8,
    pub skill: InitiativeSkillInfo,
    pub targets: Vec<AnyState>,
    pub main_damage_target_id: Option<i64>,
}

/// `PlayCardInfo`.
#[derive(Clone)]
pub struct PlayCardInfo {
    pub r#type: ActionType,
    pub who: u8,
    pub skill: PlayCardSkillInfo,
    pub targets: Vec<AnyState>,
    pub will_be_effectless: bool,
}

/// `SwitchActiveInfo`.
#[derive(Clone)]
pub struct SwitchActiveInfo {
    pub r#type: ActionType,
    pub who: u8,
    pub from: Option<CharacterState>,
    pub via: Option<SkillInfo>,
    pub to: CharacterState,
    pub from_reaction: bool,
    pub fast: Option<bool>,
}

/// `ElementalTuningInfo`.
#[derive(Clone)]
pub struct ElementalTuningInfo {
    pub r#type: ActionType,
    pub who: u8,
    pub card: EntityState,
    pub result: DiceType,
    pub allow_tuning_any_dice: bool,
}

/// `DeclareEndInfo`.
#[derive(Clone)]
pub struct DeclareEndInfo {
    pub r#type: ActionType,
    pub who: u8,
}

/// Discriminator for `ActionInfoBase` variants (`useSkill`, `playCard`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionType {
    UseSkill,
    PlayCard,
    SwitchActive,
    ElementalTuning,
    DeclareEnd,
}

/// `ActionInfoBase = UseSkillInfo | PlayCardInfo | SwitchActiveInfo | ElementalTuningInfo | DeclareEndInfo`.
#[derive(Clone)]
pub enum ActionInfoBase {
    UseSkill(UseSkillInfo),
    PlayCard(PlayCardInfo),
    SwitchActive(SwitchActiveInfo),
    ElementalTuning(ElementalTuningInfo),
    DeclareEnd(DeclareEndInfo),
}

impl From<UseSkillInfo> for ActionInfoBase {
    fn from(v: UseSkillInfo) -> Self {
        ActionInfoBase::UseSkill(v)
    }
}
impl From<PlayCardInfo> for ActionInfoBase {
    fn from(v: PlayCardInfo) -> Self {
        ActionInfoBase::PlayCard(v)
    }
}
impl From<SwitchActiveInfo> for ActionInfoBase {
    fn from(v: SwitchActiveInfo) -> Self {
        ActionInfoBase::SwitchActive(v)
    }
}
impl From<ElementalTuningInfo> for ActionInfoBase {
    fn from(v: ElementalTuningInfo) -> Self {
        ActionInfoBase::ElementalTuning(v)
    }
}
impl From<DeclareEndInfo> for ActionInfoBase {
    fn from(v: DeclareEndInfo) -> Self {
        ActionInfoBase::DeclareEnd(v)
    }
}

impl ActionInfoBase {
    pub fn who(&self) -> u8 {
        match self {
            ActionInfoBase::UseSkill(v) => v.who,
            ActionInfoBase::PlayCard(v) => v.who,
            ActionInfoBase::SwitchActive(v) => v.who,
            ActionInfoBase::ElementalTuning(v) => v.who,
            ActionInfoBase::DeclareEnd(v) => v.who,
        }
    }

    pub fn action_type(&self) -> ActionType {
        match self {
            ActionInfoBase::UseSkill(_) => ActionType::UseSkill,
            ActionInfoBase::PlayCard(_) => ActionType::PlayCard,
            ActionInfoBase::SwitchActive(_) => ActionType::SwitchActive,
            ActionInfoBase::ElementalTuning(_) => ActionType::ElementalTuning,
            ActionInfoBase::DeclareEnd(_) => ActionType::DeclareEnd,
        }
    }
}

/// Helper trait allowing `ActionEventArg<InfoT>` to inspect the action discriminant/who.
pub trait ActionInfoMeta: Clone + Into<ActionInfoBase> {
    fn who(&self) -> u8;
}

impl ActionInfoMeta for ActionInfoBase {
    fn who(&self) -> u8 {
        ActionInfoBase::who(self)
    }
}
macro_rules! impl_action_info_meta {
    ($ty:ty, $variant:ident) => {
        impl ActionInfoMeta for $ty {
            fn who(&self) -> u8 {
                self.who
            }
        }
    };
}
impl_action_info_meta!(UseSkillInfo, UseSkill);
impl_action_info_meta!(PlayCardInfo, PlayCard);
impl_action_info_meta!(SwitchActiveInfo, SwitchActive);
impl_action_info_meta!(ElementalTuningInfo, ElementalTuning);
impl_action_info_meta!(DeclareEndInfo, DeclareEnd);

/// `WithActionDetail<T extends ActionInfoBase>`.
#[derive(Clone)]
pub struct WithActionDetail<T> {
    pub base: T,
    pub original_cost: ReadonlyDiceRequirement,
    pub cost: ReadonlyDiceRequirement,
    pub original_fast: bool,
    pub fast: bool,
    pub validity: ActionValidity,
    pub auto_selected_dice: Vec<DiceType>,
    pub log: Option<String>,
    pub preview: Option<Vec<PreviewData>>,
}

/// `ActionInfo = WithActionDetail<ActionInfoBase>`.
pub type ActionInfo = WithActionDetail<ActionInfoBase>;
pub type UseSkillActionInfo = WithActionDetail<UseSkillInfo>;
pub type PlayCardActionInfo = WithActionDetail<PlayCardInfo>;
pub type SwitchActiveActionInfo = WithActionDetail<SwitchActiveInfo>;
pub type ElementalTuningActionInfo = WithActionDetail<ElementalTuningInfo>;
pub type DeclareEndActionInfo = WithActionDetail<DeclareEndInfo>;

/// `EnterEventInfo`.
#[derive(Clone)]
pub struct EnterEventInfo {
    pub new_state: AnyState,
    /// TS: `EntityState | AttachmentState | null`.
    pub overridden: Option<EntityOrAttachment>,
}

#[derive(Clone)]
pub enum EntityOrAttachment {
    Entity(EntityState),
    Attachment(AttachmentState),
}

// ---------------------------------------------------------------------------
// State helpers for EventArg classes
// ---------------------------------------------------------------------------

/// Minimal alternative to TS `stringifyState` for the ported state types.
pub trait StateLike: Clone {
    fn state_id(&self) -> i64;
    fn state_stringify(&self) -> String;
    fn to_any_state(&self) -> AnyState;
}

impl StateLike for AnyState {
    fn state_id(&self) -> i64 {
        self.id()
    }
    fn state_stringify(&self) -> String {
        self.stringify()
    }
    fn to_any_state(&self) -> AnyState {
        self.clone()
    }
}
impl StateLike for CharacterState {
    fn state_id(&self) -> i64 {
        self.id
    }
    fn state_stringify(&self) -> String {
        stringify_character_state(self)
    }
    fn to_any_state(&self) -> AnyState {
        AnyState::Character(self.clone())
    }
}
impl StateLike for EntityState {
    fn state_id(&self) -> i64 {
        self.id
    }
    fn state_stringify(&self) -> String {
        stringify_entity_state(self)
    }
    fn to_any_state(&self) -> AnyState {
        AnyState::Entity(self.clone())
    }
}
impl StateLike for AttachmentState {
    fn state_id(&self) -> i64 {
        self.id
    }
    fn state_stringify(&self) -> String {
        stringify_attachment_state(self)
    }
    fn to_any_state(&self) -> AnyState {
        AnyState::Attachment(self.clone())
    }
}

// ---------------------------------------------------------------------------
// EventArg class hierarchy
// ---------------------------------------------------------------------------

/// `EventArg` base class.
#[derive(Clone)]
pub struct EventArg {
    pub _current_skill_info: Option<SkillInfo>,
    /// TS: `GameState & { [NoReactiveSymbol]: true }`.
    pub on_time_state: GameState,
}

impl EventArg {
    pub fn new(state: GameState) -> Self {
        Self {
            _current_skill_info: None,
            on_time_state: state,
        }
    }

    /// TS: `protected get caller()` (throws if not set).
    pub fn caller(&self) -> Result<&AnyState, &'static str> {
        if let Some(info) = &self._current_skill_info {
            Ok(&info.caller)
        } else {
            Err("EventArg caller not set")
        }
    }

    pub fn to_string(&self) -> String {
        String::new()
    }
}

impl fmt::Display for EventArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

fn event_caller_string(event: &EventArg) -> String {
    match event.caller() {
        Ok(caller) => stringify_any_state(caller),
        Err(err) => format!("<caller not set: {err}>"),
    }
}

/// `PlayerEventArg`.
#[derive(Clone)]
pub struct PlayerEventArg {
    pub base: EventArg,
    pub who: u8,
}

impl PlayerEventArg {
    pub fn new(state: GameState, who: u8) -> Self {
        Self {
            base: EventArg::new(state),
            who,
        }
    }
    pub fn to_string(&self) -> String {
        format!("player {}", self.who)
    }
}
impl Deref for PlayerEventArg {
    type Target = EventArg;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl fmt::Display for PlayerEventArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// `ModifyRollEventArg`.
#[derive(Clone)]
pub struct ModifyRollEventArg {
    pub player: PlayerEventArg,
    pub _fixed_dice: Vec<DiceType>,
    pub _extra_reroll_count: i32,
    pub _log: String,
}

impl ModifyRollEventArg {
    pub fn new(state: GameState, who: u8) -> Self {
        Self {
            player: PlayerEventArg::new(state, who),
            _fixed_dice: Vec::new(),
            _extra_reroll_count: 0,
            _log: String::new(),
        }
    }

    pub fn fix_dice(&mut self, dice_type: DiceType, mut count: i32) {
        let max_allowed = self.player.base.on_time_state.config.initial_dice_count as i32
            - self._fixed_dice.len() as i32;
        count = count.min(max_allowed.max(0));
        let caller = event_caller_string(&self.player.base);
        self._log.push_str(&format!(
            "{caller} fix {count} [dice:{}].\n",
            dice_type_name(dice_type)
        ));
        for _ in 0..count.max(0) {
            self._fixed_dice.push(dice_type);
        }
    }

    pub fn add_reroll_count(&mut self, count: i32) {
        let caller = event_caller_string(&self.player.base);
        self._log
            .push_str(&format!("{caller} add reroll count {count}.\n"));
        self._extra_reroll_count += count;
    }

    pub fn to_string(&self) -> String {
        // TS does not override toString for ModifyRollEventArg; EventArg returns "".
        String::new()
    }
}
impl Deref for ModifyRollEventArg {
    type Target = PlayerEventArg;
    fn deref(&self) -> &Self::Target {
        &self.player
    }
}

/// `ActionEventArg<InfoT extends ActionInfoBase>`.
#[derive(Clone)]
pub struct ActionEventArg<InfoT = ActionInfoBase>
where
    InfoT: ActionInfoMeta,
{
    pub player: PlayerEventArg,
    _action: WithActionDetail<InfoT>,
}

impl<InfoT: ActionInfoMeta> ActionEventArg<InfoT> {
    pub fn new(state: GameState, action: WithActionDetail<InfoT>) -> Self {
        let who = action.base.who();
        Self {
            player: PlayerEventArg::new(state, who),
            _action: action,
        }
    }

    pub fn action(&self) -> &WithActionDetail<InfoT> {
        &self._action
    }

    fn base_action(&self) -> ActionInfoBase {
        self._action.base.clone().into()
    }

    pub fn to_string(&self) -> String {
        let base = self.base_action();
        let text = match &base {
            ActionInfoBase::UseSkill(info) => {
                format!("use skill [skill:{}]", info.skill.definition_id())
            }
            ActionInfoBase::PlayCard(info) => {
                format!("play card {}", stringify_entity_state(&info.skill.caller))
            }
            ActionInfoBase::SwitchActive(info) => {
                format!("switch active character to {}", stringify_character_state(&info.to))
            }
            ActionInfoBase::ElementalTuning(info) => {
                format!("elemental tuning [dice:{}]", dice_type_name(info.result))
            }
            ActionInfoBase::DeclareEnd(_) => "declare end".to_string(),
        };
        format!(
            "{} {text}, cost: {:?}, fast: {}",
            self.player.who, self._action.cost, self._action.fast
        )
    }

    /// `*当前* 元素骰费用`（不含已经处理的打出时费用增减，含附属状态增减费）。
    pub fn current_dice_cost_size(&self) -> i32 {
        let base = self.base_action();
        match base {
            ActionInfoBase::UseSkill(info) => info
                .skill
                .definition
                .initiative_skill_config
                .computed_dice_cost_size,
            ActionInfoBase::PlayCard(_) => {
                // TS: `diceCostSizeOfCard(this.onTimeState, this.action.skill.caller)`.
                // TODO: requires ported card skill lookup / attachment modifications
                // (`diceCostSizeOfCard` in `utils.ts`). The current EntityDefinition port only
                // carries `skill_ids`.
                0
            }
            _ => 0,
        }
    }

    pub fn is_switch_active(&self) -> bool {
        matches!(self.base_action(), ActionInfoBase::SwitchActive(_))
    }
    pub fn is_play_card(&self) -> bool {
        matches!(self.base_action(), ActionInfoBase::PlayCard(_))
    }
    /// 是 `useSkill` 类型的行动，即使用主动技能或特技
    pub fn is_use_skill(&self) -> bool {
        matches!(self.base_action(), ActionInfoBase::UseSkill(_))
    }
    pub fn is_declare_end(&self) -> bool {
        matches!(self.base_action(), ActionInfoBase::DeclareEnd(_))
    }
    /// 是角色主动技能（而非特技）
    pub fn is_use_character_skill(&self) -> bool {
        match self.base_action() {
            ActionInfoBase::UseSkill(info) => {
                initiative_skill_is_character_skill(&info.skill, false)
            }
            _ => false,
        }
    }
    pub fn is_use_technique(&self) -> bool {
        self.is_skill_type(CommonSkillType::Technique)
    }

    pub fn is_skill_or_talent_of(
        &self,
        character: &CharacterState,
        skill_type: Option<CommonSkillType>,
    ) -> bool {
        match self.base_action() {
            ActionInfoBase::UseSkill(info) => {
                let skill_def = &info.skill.definition.base;
                character.definition.skill_ids.contains(&skill_def.id)
                    && skill_type.map_or(true, |st| {
                        skill_def.skill_type.and_then(|s| s.as_common()) == Some(st)
                    })
            }
            ActionInfoBase::PlayCard(info) => {
                info.skill
                    .caller
                    .definition
                    .tags
                    .iter()
                    .any(|tag| tag == "talent")
                    && info.targets.iter().any(|t| t.id() == character.id)
            }
            _ => false,
        }
    }

    pub fn is_skill_type(&self, skill_type: CommonSkillType) -> bool {
        match self.base_action() {
            ActionInfoBase::UseSkill(info) => {
                info.skill.definition.base.skill_type.and_then(|s| s.as_common())
                    == Some(skill_type)
            }
            _ => false,
        }
    }

    pub fn has_card_tag(&self, tag: &str) -> bool {
        match self.base_action() {
            ActionInfoBase::PlayCard(info) => info
                .skill
                .caller
                .definition
                .tags
                .iter()
                .any(|t| t == tag),
            _ => false,
        }
    }

    pub fn has_one_of_card_tag(&self, tags: &[&str]) -> bool {
        match self.base_action() {
            ActionInfoBase::PlayCard(info) => tags.iter().any(|tag| {
                info.skill
                    .caller
                    .definition
                    .tags
                    .iter()
                    .any(|t| t == tag)
            }),
            _ => false,
        }
    }
}

impl<InfoT: ActionInfoMeta> Deref for ActionEventArg<InfoT> {
    type Target = PlayerEventArg;
    fn deref(&self) -> &Self::Target {
        &self.player
    }
}
impl<InfoT: ActionInfoMeta> fmt::Display for ActionEventArg<InfoT> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// `ModifyActionEventArgBase<InfoT extends ActionInfoBase>`.
#[derive(Clone)]
pub struct ModifyActionEventArgBase<InfoT = ActionInfoBase>
where
    InfoT: ActionInfoMeta,
{
    pub action_event: ActionEventArg<InfoT>,
    pub _cost: DiceRequirement,
    pub _fast: bool,
    pub _log: String,
}

impl<InfoT: ActionInfoMeta> ModifyActionEventArgBase<InfoT> {
    pub fn new(state: GameState, action: WithActionDetail<InfoT>) -> Self {
        let _cost = action.cost.clone();
        let _fast = action.fast;
        Self {
            action_event: ActionEventArg::new(state, action),
            _cost,
            _fast,
            _log: String::new(),
        }
    }

    pub fn action(&mut self) -> WithActionDetail<InfoT> {
        let mut copy = self.action_event._action.clone();
        copy.cost = self.cost().clone();
        copy.fast = self.is_fast();
        copy.log = Some(self._log.clone());
        copy
    }

    pub fn cost(&mut self) -> &DiceRequirement {
        normalize_cost(&mut self._cost)
    }

    pub fn cost_size(&mut self) -> i32 {
        cost_size(self.cost())
    }

    pub fn dice_cost_size(&mut self) -> i32 {
        dice_cost_size(self.cost())
    }

    pub fn do_deduct_cost(&mut self, available_type: &[DiceType], count: i32) {
        deduct_cost(&mut self._cost, available_type, count);
    }

    pub fn is_fast(&self) -> bool {
        self._fast
    }

    pub fn can_deduct_void_cost(&mut self) -> bool {
        self.cost().contains_key(&DiceType::Void)
    }

    pub fn can_deduct_cost_of_type(&mut self, ty: DiceType) -> bool {
        let cost = self.cost();
        cost.contains_key(&ty) || cost.contains_key(&DiceType::Void)
    }

    pub fn can_deduct_cost(&mut self) -> bool {
        self.dice_cost_size() > 0
    }
}

impl<InfoT: ActionInfoMeta> Deref for ModifyActionEventArgBase<InfoT> {
    type Target = ActionEventArg<InfoT>;
    fn deref(&self) -> &Self::Target {
        &self.action_event
    }
}

// Shared implementations used by the individual mixin classes and the generic mixin.

fn modify_action0_deduct_void_cost<InfoT: ActionInfoMeta>(
    base: &mut ModifyActionEventArgBase<InfoT>,
    count: i32,
) {
    let caller = event_caller_string(&base.action_event.player.base);
    base._log
        .push_str(&format!("{caller} deduct {count} [dice:0] from cost.\n"));
    base.do_deduct_cost(&[DiceType::Void], count);
}

fn modify_action0_add_cost<InfoT: ActionInfoMeta>(
    base: &mut ModifyActionEventArgBase<InfoT>,
    dice_type: DiceType,
    count: i32,
) {
    let caller = event_caller_string(&base.action_event.player.base);
    base._log.push_str(&format!(
        "{caller} add {count} [dice:{}] to cost.\n",
        dice_type_name(dice_type)
    ));
    if dice_type == DiceType::Omni {
        // 找到第一种可用颜色，将 count 添加至其中
        append_cost(
            &mut base._cost,
            &[
                DiceType::Aligned,
                DiceType::Cryo,
                DiceType::Hydro,
                DiceType::Pyro,
                DiceType::Electro,
                DiceType::Anemo,
                DiceType::Geo,
                DiceType::Dendro,
                DiceType::Void,
            ],
            count,
        );
    } else {
        let current_count = base._cost.get(&dice_type).copied().unwrap_or(0);
        base._cost.insert(dice_type, current_count + count);
    }
}

fn modify_action1_deduct_cost<InfoT: ActionInfoMeta>(
    base: &mut ModifyActionEventArgBase<InfoT>,
    dice_type: DiceType,
    count: i32,
) {
    let caller = event_caller_string(&base.action_event.player.base);
    base._log.push_str(&format!(
        "{caller} deduct {count} [dice:{}] from cost.\n",
        dice_type_name(dice_type)
    ));
    // 减有色骰子时：先检查此颜色，再检查无色
    base.do_deduct_cost(&[dice_type, DiceType::Void], count);
}

fn modify_action2_deduct_omni_cost<InfoT: ActionInfoMeta>(
    base: &mut ModifyActionEventArgBase<InfoT>,
    count: i32,
) {
    let caller = event_caller_string(&base.action_event.player.base);
    base._log
        .push_str(&format!("{caller} deduct {count} [dice:8] from cost.\n"));
    base.do_deduct_cost(
        &[
            DiceType::Aligned,
            DiceType::Cryo,
            DiceType::Hydro,
            DiceType::Pyro,
            DiceType::Electro,
            DiceType::Anemo,
            DiceType::Geo,
            DiceType::Dendro,
            DiceType::Void,
        ],
        count,
    );
}

fn modify_action3_deduct_all_cost<InfoT: ActionInfoMeta>(
    base: &mut ModifyActionEventArgBase<InfoT>,
) {
    let caller = event_caller_string(&base.action_event.player.base);
    base._log.push_str(&format!("{caller} deduct all cost.\n"));
    base._cost.retain(|ty, _| !is_dice_cost(*ty));
}

fn modify_action4_set_fast_action<InfoT: ActionInfoMeta>(
    base: &mut ModifyActionEventArgBase<InfoT>,
) {
    // TS warns if `_fast` is already true; omitted here.
    let caller = event_caller_string(&base.action_event.player.base);
    base._log.push_str(&format!("{caller} set fast action.\n"));
    base._fast = true;
}

/// `ModifyAction0EventArg<InfoT>` (增骰、减无色).
#[derive(Clone)]
pub struct ModifyAction0EventArg<InfoT = ActionInfoBase>
where
    InfoT: ActionInfoMeta,
{
    pub base: ModifyActionEventArgBase<InfoT>,
}
impl<InfoT: ActionInfoMeta> ModifyAction0EventArg<InfoT> {
    pub fn new(state: GameState, action: WithActionDetail<InfoT>) -> Self {
        Self {
            base: ModifyActionEventArgBase::new(state, action),
        }
    }
    pub fn deduct_void_cost(&mut self, count: i32) {
        modify_action0_deduct_void_cost(&mut self.base, count);
    }
    pub fn add_cost(&mut self, dice_type: DiceType, count: i32) {
        modify_action0_add_cost(&mut self.base, dice_type, count);
    }
}
impl<InfoT: ActionInfoMeta> Deref for ModifyAction0EventArg<InfoT> {
    type Target = ModifyActionEventArgBase<InfoT>;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `ModifyAction1EventArg<InfoT>` (减有色).
#[derive(Clone)]
pub struct ModifyAction1EventArg<InfoT = ActionInfoBase>
where
    InfoT: ActionInfoMeta,
{
    pub base: ModifyActionEventArgBase<InfoT>,
}
impl<InfoT: ActionInfoMeta> ModifyAction1EventArg<InfoT> {
    pub fn new(state: GameState, action: WithActionDetail<InfoT>) -> Self {
        Self {
            base: ModifyActionEventArgBase::new(state, action),
        }
    }
    /// TS restricts `type` to `Exclude<DiceType, typeof DiceType.Omni>`.
    pub fn deduct_cost(&mut self, dice_type: DiceType, count: i32) {
        modify_action1_deduct_cost(&mut self.base, dice_type, count);
    }
}
impl<InfoT: ActionInfoMeta> Deref for ModifyAction1EventArg<InfoT> {
    type Target = ModifyActionEventArgBase<InfoT>;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `ModifyAction2EventArg<InfoT>` (减任意).
#[derive(Clone)]
pub struct ModifyAction2EventArg<InfoT = ActionInfoBase>
where
    InfoT: ActionInfoMeta,
{
    pub base: ModifyActionEventArgBase<InfoT>,
}
impl<InfoT: ActionInfoMeta> ModifyAction2EventArg<InfoT> {
    pub fn new(state: GameState, action: WithActionDetail<InfoT>) -> Self {
        Self {
            base: ModifyActionEventArgBase::new(state, action),
        }
    }
    pub fn deduct_omni_cost(&mut self, count: i32) {
        modify_action2_deduct_omni_cost(&mut self.base, count);
    }
}
impl<InfoT: ActionInfoMeta> Deref for ModifyAction2EventArg<InfoT> {
    type Target = ModifyActionEventArgBase<InfoT>;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `ModifyAction3EventArg<InfoT>` (蒂玛乌斯 & 瓦格纳).
#[derive(Clone)]
pub struct ModifyAction3EventArg<InfoT = ActionInfoBase>
where
    InfoT: ActionInfoMeta,
{
    pub base: ModifyActionEventArgBase<InfoT>,
}
impl<InfoT: ActionInfoMeta> ModifyAction3EventArg<InfoT> {
    pub fn new(state: GameState, action: WithActionDetail<InfoT>) -> Self {
        Self {
            base: ModifyActionEventArgBase::new(state, action),
        }
    }
    pub fn deduct_all_cost(&mut self) {
        modify_action3_deduct_all_cost(&mut self.base);
    }
}
impl<InfoT: ActionInfoMeta> Deref for ModifyAction3EventArg<InfoT> {
    type Target = ModifyActionEventArgBase<InfoT>;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `ModifyAction4EventArg<InfoT>` (快速行动).
#[derive(Clone)]
pub struct ModifyAction4EventArg<InfoT = ActionInfoBase>
where
    InfoT: ActionInfoMeta,
{
    pub base: ModifyActionEventArgBase<InfoT>,
}
impl<InfoT: ActionInfoMeta> ModifyAction4EventArg<InfoT> {
    pub fn new(state: GameState, action: WithActionDetail<InfoT>) -> Self {
        Self {
            base: ModifyActionEventArgBase::new(state, action),
        }
    }
    pub fn set_fast_action(&mut self) {
        modify_action4_set_fast_action(&mut self.base);
    }
}
impl<InfoT: ActionInfoMeta> Deref for ModifyAction4EventArg<InfoT> {
    type Target = ModifyActionEventArgBase<InfoT>;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `GenericModifyActionEventArg` (result of `mixins(ModifyActionEventArgBase, [...] )`).
#[derive(Clone)]
pub struct GenericModifyActionEventArg<InfoT = ActionInfoBase>
where
    InfoT: ActionInfoMeta,
{
    pub base: ModifyActionEventArgBase<InfoT>,
}
impl<InfoT: ActionInfoMeta> GenericModifyActionEventArg<InfoT> {
    pub fn new(state: GameState, action: WithActionDetail<InfoT>) -> Self {
        Self {
            base: ModifyActionEventArgBase::new(state, action),
        }
    }
    pub fn deduct_void_cost(&mut self, count: i32) {
        modify_action0_deduct_void_cost(&mut self.base, count);
    }
    pub fn add_cost(&mut self, dice_type: DiceType, count: i32) {
        modify_action0_add_cost(&mut self.base, dice_type, count);
    }
    pub fn deduct_cost(&mut self, dice_type: DiceType, count: i32) {
        modify_action1_deduct_cost(&mut self.base, dice_type, count);
    }
    pub fn deduct_omni_cost(&mut self, count: i32) {
        modify_action2_deduct_omni_cost(&mut self.base, count);
    }
    pub fn deduct_all_cost(&mut self) {
        modify_action3_deduct_all_cost(&mut self.base);
    }
    pub fn set_fast_action(&mut self) {
        modify_action4_set_fast_action(&mut self.base);
    }
}
impl<InfoT: ActionInfoMeta> Deref for GenericModifyActionEventArg<InfoT> {
    type Target = ModifyActionEventArgBase<InfoT>;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `SwitchActiveEventArg`.
#[derive(Clone)]
pub struct SwitchActiveEventArg {
    pub base: EventArg,
    pub switch_info: SwitchActiveInfo,
}

impl SwitchActiveEventArg {
    pub fn new(state: GameState, switch_info: SwitchActiveInfo) -> Self {
        Self {
            base: EventArg::new(state),
            switch_info,
        }
    }
    pub fn to_string(&self) -> String {
        let from = self
            .switch_info
            .from
            .as_ref()
            .map(stringify_character_state)
            .unwrap_or_else(|| "(null)".to_string());
        let mut result = format!(
            "player {}, switch from {} to {}",
            self.switch_info.who,
            from,
            stringify_character_state(&self.switch_info.to)
        );
        if let Some(via) = &self.switch_info.via {
            result += &format!(", via skill [skill:{}]", via.definition_id());
        }
        result
    }
}
impl Deref for SwitchActiveEventArg {
    type Target = EventArg;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl fmt::Display for SwitchActiveEventArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// `UseSkillEventArg`.
#[derive(Clone)]
pub struct UseSkillEventArg {
    pub player: PlayerEventArg,
    pub caller_area: EntityArea,
    _skill_info: InitiativeSkillInfo,
}

impl UseSkillEventArg {
    pub fn new(state: GameState, caller_area: EntityArea, skill_info: InitiativeSkillInfo) -> Self {
        let who = entity_area_who(&caller_area);
        Self {
            player: PlayerEventArg::new(state, who),
            caller_area,
            _skill_info: skill_info,
        }
    }
    pub fn skill(&self) -> &InitiativeSkillInfo {
        &self._skill_info
    }
    pub fn skill_caller(&self) -> &AnyState {
        &self._skill_info.caller
    }
    /// TS throws `GiTcgDataError` / `GiTcgCoreInternalError`; represented as `Err(String)`.
    pub fn technique_caller(&self) -> Result<CharacterState, String> {
        if !matches!(
            self._skill_info.definition.base.skill_type,
            Some(SkillType::Technique)
        ) {
            return Err("techniqueCaller only available on technique".to_string());
        }
        match &self.caller_area {
            EntityArea::Characters {
                who,
                character_id,
            } => {
                let player = &self.player.base.on_time_state.players[*who as usize];
                player
                    .characters
                    .iter()
                    .find(|c| c.id == *character_id as i64)
                    .cloned()
                    .ok_or_else(|| "Character not found".to_string())
            }
            _ => Err("Technique callerArea not in character zone".to_string()),
        }
    }
    pub fn to_string(&self) -> String {
        format!("use skill [skill:{}]", self.skill().definition_id())
    }
    pub fn is_skill_type(&self, skill_type: CommonSkillType) -> bool {
        self.skill().definition.base.skill_type.and_then(|s| s.as_common()) == Some(skill_type)
    }
}
impl Deref for UseSkillEventArg {
    type Target = PlayerEventArg;
    fn deref(&self) -> &Self::Target {
        &self.player
    }
}
impl fmt::Display for UseSkillEventArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// `PlayCardEventArg`.
#[derive(Clone)]
pub struct PlayCardEventArg {
    pub player: PlayerEventArg,
    pub play_card_info: WithActionDetail<PlayCardInfo>,
}

impl PlayCardEventArg {
    pub fn new(state: GameState, play_card_info: WithActionDetail<PlayCardInfo>) -> Self {
        let who = play_card_info.base.who;
        Self {
            player: PlayerEventArg::new(state, who),
            play_card_info,
        }
    }
    pub fn play_cost(&self) -> i32 {
        dice_cost_size(&self.play_card_info.cost)
    }
    pub fn original_play_cost(&self) -> i32 {
        dice_cost_size(&self.play_card_info.original_cost)
    }
    pub fn card(&self) -> &EntityState {
        &self.play_card_info.base.skill.caller
    }
    pub fn to_string(&self) -> String {
        format!("play card {}", stringify_entity_state(self.card()))
    }
    pub fn has_card_tag(&self, tag: &str) -> bool {
        self.card().definition.tags.iter().any(|t| t == tag)
    }
    pub fn has_one_of_card_tag(&self, tags: &[&str]) -> bool {
        tags.iter()
            .any(|tag| self.card().definition.tags.iter().any(|t| t == tag))
    }
}
impl Deref for PlayCardEventArg {
    type Target = PlayerEventArg;
    fn deref(&self) -> &Self::Target {
        &self.player
    }
}
impl fmt::Display for PlayCardEventArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// `CharacterEventArg`.
#[derive(Clone)]
pub struct CharacterEventArg {
    pub base: EventArg,
    pub character: CharacterState,
    pub who: u8,
}

impl CharacterEventArg {
    pub fn new(state: GameState, character: CharacterState) -> Self {
        let who = get_entity_area(&state, character.id)
            .map(|a| entity_area_who(&a))
            .unwrap_or(0);
        Self {
            base: EventArg::new(state),
            character,
            who,
        }
    }
    pub fn to_string(&self) -> String {
        stringify_character_state(&self.character)
    }
}
impl Deref for CharacterEventArg {
    type Target = EventArg;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl fmt::Display for CharacterEventArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// `DamageOrHealEventArg` (TS base + polymorphic constructor).
#[derive(Clone)]
pub enum DamageOrHealEventArg {
    Damage(DamageEventArg),
    Heal(HealEventArg),
}
impl DamageOrHealEventArg {
    pub fn is_damage(&self) -> bool {
        matches!(self, DamageOrHealEventArg::Damage(_))
    }
    pub fn is_heal(&self) -> bool {
        matches!(self, DamageOrHealEventArg::Heal(_))
    }
}

/// `DamageEventArg`.
#[derive(Clone)]
pub struct DamageEventArg {
    pub character_event: CharacterEventArg,
    pub damage_set: RecordedDamageSet,
}

impl DamageEventArg {
    pub fn new(state: GameState, target: CharacterState, damage_set: RecordedDamageSet) -> Self {
        Self {
            character_event: CharacterEventArg::new(state, target),
            damage_set,
        }
    }
    pub fn target_who(&self) -> u8 {
        self.character_event.who
    }
    pub fn damages(&self) -> &[RecordedDamage] {
        &self.damage_set.damages
    }
    pub fn to_string(&self) -> String {
        self.damages()
            .iter()
            .map(|d| stringify_damage_info(d))
            .collect::<Vec<_>>()
            .join(", ")
    }
    pub fn first_source(&self) -> Option<&AnyState> {
        self.damages().first().map(|d| &d.source)
    }
    pub fn target(&self) -> &CharacterState {
        &self.character_event.character
    }
    pub fn types(&self) -> Vec<DamageType> {
        self.damages().iter().map(|d| d.r#type).collect()
    }
    pub fn has_elemental_type(&self) -> bool {
        self.types()
            .iter()
            .any(|ty| *ty != DamageType::Physical && *ty != DamageType::Piercing)
    }
    pub fn first_swirlable_type(&self) -> Option<DamageType> {
        self.types().into_iter().find(|ty| {
            matches!(
                ty,
                DamageType::Cryo
                    | DamageType::Hydro
                    | DamageType::Pyro
                    | DamageType::Electro
            )
        })
    }
    pub fn is_swirl(&self) -> Option<DamageType> {
        self.reactions()
            .into_iter()
            .find_map(|r| get_swirled_element(Some(r)))
    }
    pub fn total_value(&self) -> i32 {
        self.damage_set.total_value
    }
    pub fn cause_defeated(&self) -> bool {
        self.damage_set.cause_defeated
    }
    pub fn reactions(&self) -> Vec<Reaction> {
        self.damages()
            .iter()
            .filter_map(|d| d.reaction)
            .collect()
    }
    pub fn has_reaction(&self, reaction: Reaction) -> bool {
        self.reactions().contains(&reaction)
    }
    pub fn has_reaction_related_to(&self, ty: DamageType) -> bool {
        self.reactions().iter().any(|reaction| {
            let (a, b) = reaction_relatives(*reaction);
            a == ty || b == ty
        })
    }
    pub fn log(&self) -> String {
        self.damages()
            .iter()
            .map(|d| d.log.as_str())
            .collect::<Vec<_>>()
            .join("")
    }
}
impl Deref for DamageEventArg {
    type Target = CharacterEventArg;
    fn deref(&self) -> &Self::Target {
        &self.character_event
    }
}
impl fmt::Display for DamageEventArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// `HealEventArg`.
#[derive(Clone)]
pub struct HealEventArg {
    pub character_event: CharacterEventArg,
    pub _heal_info: HealInfo,
    pub source_who: u8,
}

impl HealEventArg {
    pub fn new(state: GameState, heal_info: HealInfo) -> Self {
        let source_who = get_entity_area(&state, heal_info.source.id())
            .map(|a| entity_area_who(&a))
            .unwrap_or(0);
        let target = heal_info.target.clone();
        Self {
            character_event: CharacterEventArg::new(state, target),
            _heal_info: heal_info,
            source_who,
        }
    }
    pub fn heal_info(&self) -> &HealInfo {
        &self._heal_info
    }
    pub fn expected_value(&self) -> i32 {
        self.heal_info().expected_value
    }
    pub fn target_who(&self) -> u8 {
        self.character_event.who
    }
    pub fn to_string(&self) -> String {
        stringify_damage_info(self.heal_info())
            .split('\n')
            .next()
            .unwrap_or("")
            .to_string()
    }
    pub fn source(&self) -> &AnyState {
        &self.heal_info().source
    }
    pub fn target(&self) -> &CharacterState {
        &self.heal_info().target
    }
    pub fn damage_type(&self) -> DamageType {
        self.heal_info().r#type
    }
    pub fn value(&self) -> i32 {
        self.heal_info().value
    }
    pub fn via(&self) -> &SkillInfo {
        &self.heal_info().via
    }
    pub fn via_skill_type(&self, skill_type: CommonSkillType) -> bool {
        self.via()
            .definition
            .skill_type()
            .and_then(|s| s.as_common())
            == Some(skill_type)
    }
    pub fn log(&self) -> String {
        self.heal_info().log.clone().unwrap_or_default()
    }
}
impl Deref for HealEventArg {
    type Target = CharacterEventArg;
    fn deref(&self) -> &Self::Target {
        &self.character_event
    }
}
impl fmt::Display for HealEventArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// `ModifyHealEventArgBase`.
#[derive(Clone)]
pub struct ModifyHealEventArgBase {
    pub heal_event: HealEventArg,
    pub _increased: i32,
    pub _decreased: i32,
    pub _cancelled: bool,
    pub _log: String,
}

impl ModifyHealEventArgBase {
    pub fn new(heal_event: HealEventArg) -> Self {
        let log = heal_event.heal_info().log.clone().unwrap_or_default();
        Self {
            heal_event,
            _increased: 0,
            _decreased: 0,
            _cancelled: false,
            _log: log,
        }
    }
    pub fn cancelled(&self) -> bool {
        self._cancelled
    }
    /// `immuneDefeated` & `revive` cannot be modified nor cancelled.
    pub fn modifiable(&self) -> bool {
        !matches!(
            self.heal_event.heal_info().heal_kind,
            HealKind::ImmuneDefeated | HealKind::Revive
        )
    }
    pub fn heal_info(&self) -> HealInfo {
        let heal_info = self.heal_event.heal_info();
        let expected_value = 0.max(heal_info.expected_value + self._increased - self._decreased);
        let target_loss = get_var_i32(&heal_info.target.variables, "maxHealth")
            - get_var_i32(&heal_info.target.variables, "health");
        let value = expected_value.min(target_loss);
        let mut result = heal_info.clone();
        result.expected_value = expected_value;
        result.value = value;
        result.cancelled = self._cancelled;
        result.log = Some(self._log.clone());
        result
    }
}
impl Deref for ModifyHealEventArgBase {
    type Target = HealEventArg;
    fn deref(&self) -> &Self::Target {
        &self.heal_event
    }
}

fn modify_heal0_cancel(base: &mut ModifyHealEventArgBase) {
    let caller = event_caller_string(&base.heal_event.player_base());
    base._log
        .push_str(&format!("{caller} cancel the heal.\n"));
    base._cancelled = true;
}

fn modify_heal1_decrease(base: &mut ModifyHealEventArgBase, value: i32) {
    if base._cancelled {
        return;
    }
    let caller = event_caller_string(&base.heal_event.player_base());
    base._log
        .push_str(&format!("{caller} decrease heal by {value}.\n"));
    base._decreased += value;
}

impl HealEventArg {
    // Helper for ModifyHeal logs: caller lives on the EventArg base of the character event.
    fn player_base(&self) -> &EventArg {
        &self.character_event.base
    }
}

/// `ModifyHeal0EventArg` (取消，克洛琳德).
#[derive(Clone)]
pub struct ModifyHeal0EventArg {
    pub base: ModifyHealEventArgBase,
}
impl ModifyHeal0EventArg {
    pub fn new(heal_event: HealEventArg) -> Self {
        Self {
            base: ModifyHealEventArgBase::new(heal_event),
        }
    }
    pub fn cancel(&mut self) {
        modify_heal0_cancel(&mut self.base);
    }
}
impl Deref for ModifyHeal0EventArg {
    type Target = ModifyHealEventArgBase;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `ModifyHeal1EventArg` (减，生命之契).
#[derive(Clone)]
pub struct ModifyHeal1EventArg {
    pub base: ModifyHealEventArgBase,
}
impl ModifyHeal1EventArg {
    pub fn new(heal_event: HealEventArg) -> Self {
        Self {
            base: ModifyHealEventArgBase::new(heal_event),
        }
    }
    pub fn decrease_heal(&mut self, value: i32) {
        modify_heal1_decrease(&mut self.base, value);
    }
}
impl Deref for ModifyHeal1EventArg {
    type Target = ModifyHealEventArgBase;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `GenericModifyHealEventArg`.
#[derive(Clone)]
pub struct GenericModifyHealEventArg {
    pub base: ModifyHealEventArgBase,
}
impl GenericModifyHealEventArg {
    pub fn new(heal_event: HealEventArg) -> Self {
        Self {
            base: ModifyHealEventArgBase::new(heal_event),
        }
    }
    pub fn cancel(&mut self) {
        modify_heal0_cancel(&mut self.base);
    }
    pub fn decrease_heal(&mut self, value: i32) {
        modify_heal1_decrease(&mut self.base, value);
    }
}
impl Deref for GenericModifyHealEventArg {
    type Target = ModifyHealEventArgBase;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `ModifyDamageEventArgBase`.
#[derive(Clone)]
pub struct ModifyDamageEventArgBase {
    pub character_event: CharacterEventArg,
    pub source_who: u8,
    pub _new_damage_type: Option<DamageType>,
    pub _increased: i32,
    pub _multiplied: Option<f64>,
    pub _divider: f64,
    pub _decreased: i32,
    pub _log: String,
    _damage_info: DamageInfo,
}

impl ModifyDamageEventArgBase {
    pub fn new(state: GameState, damage_info: DamageInfo) -> Self {
        let source_who = get_entity_area(&state, damage_info.source.id())
            .map(|a| entity_area_who(&a))
            .unwrap_or(0);
        let target = damage_info.target.clone();
        Self {
            character_event: CharacterEventArg::new(state, target),
            source_who,
            _new_damage_type: None,
            _increased: 0,
            _multiplied: None,
            _divider: 1.0,
            _decreased: 0,
            _log: String::new(),
            _damage_info: damage_info,
        }
    }
    pub fn target_who(&self) -> u8 {
        self.character_event.who
    }
    pub fn enabled_lunar_reactions(&self) -> &[LunarReaction] {
        &self._damage_info.enabled_lunar_reactions
    }
    pub fn to_string(&self) -> String {
        stringify_damage_info(&self.damage_info())
            .split('\n')
            .next()
            .unwrap_or("")
            .to_string()
    }
    pub fn source(&self) -> &AnyState {
        &self._damage_info.source
    }
    pub fn target(&self) -> &CharacterState {
        &self._damage_info.target
    }
    pub fn damage_type(&self) -> DamageType {
        self._damage_info.r#type
    }
    pub fn value(&self) -> i32 {
        self._damage_info.value
    }
    pub fn via(&self) -> &SkillInfo {
        &self._damage_info.via
    }
    pub fn get_reaction(&self) -> Option<Reaction> {
        let (_, reaction) = get_reaction(
            self._damage_info.target_aura,
            self._damage_info.r#type,
            &self._damage_info.enabled_lunar_reactions,
        );
        reaction
    }
    pub fn is_reaction_related_to(&self, target: DamageType) -> bool {
        is_reaction_related_to(
            self._damage_info.target_aura,
            self._damage_info.r#type,
            target,
        )
    }
    pub fn is_swirl(&self) -> Option<DamageType> {
        get_swirled_element(self.get_reaction())
    }
    pub fn via_skill_type(&self, skill_type: CommonSkillType) -> bool {
        self.via()
            .definition
            .skill_type()
            .and_then(|s| s.as_common())
            == Some(skill_type)
    }
    pub fn log(&self) -> &str {
        &self._log
    }
    pub fn damage_info(&self) -> DamageInfo {
        let ty = self._new_damage_type.unwrap_or(self._damage_info.r#type);
        let mut value = self._damage_info.value;
        value += self._increased; // 加
        let multiplier = self._multiplied.unwrap_or(1.0) / self._divider;
        value = ((value as f64) * multiplier).ceil() as i32; // 乘除
        value = 0.max(value - self._decreased); // 减
        let mut result = self._damage_info.clone();
        result.r#type = ty;
        result.value = value;
        result
    }
}
impl Deref for ModifyDamageEventArgBase {
    type Target = CharacterEventArg;
    fn deref(&self) -> &Self::Target {
        &self.character_event
    }
}

fn modify_damage0_change_damage_type(base: &mut ModifyDamageEventArgBase, damage_type: DamageType) {
    let caller = event_caller_string(&base.character_event.base);
    let old_type = base.damage_info().r#type;
    base._log.push_str(&format!(
        "{caller} change damage type from [damage:{}] to [damage:{}].\n",
        damage_type_name(old_type),
        damage_type_name(damage_type)
    ));
    // TS warns if `_newDamageType` is already set; omitted here.
    base._new_damage_type = Some(damage_type);
}

fn modify_damage_by_reaction_increase(base: &mut ModifyDamageEventArgBase) -> Option<Reaction> {
    let reaction = base.get_reaction();
    match reaction {
        Some(
            Reaction::Melt
            | Reaction::Vaporize
            | Reaction::Overloaded,
        ) => {
            base._increased += 2;
            base._log.push_str(&format!(
                "Reaction ({}) increase damage by 2\n",
                reaction.map(|r| r.as_str()).unwrap_or("")
            ));
        }
        Some(
            Reaction::Superconduct
            | Reaction::ElectroCharged
            | Reaction::Frozen
            | Reaction::CrystallizeCryo
            | Reaction::CrystallizeHydro
            | Reaction::CrystallizePyro
            | Reaction::CrystallizeElectro
            | Reaction::Burning
            | Reaction::Bloom
            | Reaction::Quicken
            | Reaction::LunarBloom
            | Reaction::LunarCrystallizeHydro,
        ) => {
            base._increased += 1;
            base._log.push_str(&format!(
                "Reaction ({}) increase damage by 1",
                reaction.map(|r| r.as_str()).unwrap_or("")
            ));
        }
        _ => {
            // do nothing
        }
    }
    reaction
}

fn modify_damage1_increase(base: &mut ModifyDamageEventArgBase, value: i32) {
    let caller = event_caller_string(&base.character_event.base);
    base._log
        .push_str(&format!("{caller} increase damage by {value}.\n"));
    base._increased += value;
}

fn modify_damage2_multiply(base: &mut ModifyDamageEventArgBase, multiplier: f64) {
    let caller = event_caller_string(&base.character_event.base);
    base._log
        .push_str(&format!("{caller} multiply damage by {multiplier}.\n"));
    // WTF are u kidding me, mhy?
    base._multiplied = Some(base._multiplied.unwrap_or(0.0) + multiplier);
}

fn modify_damage2_divide(base: &mut ModifyDamageEventArgBase, divider: f64) {
    let caller = event_caller_string(&base.character_event.base);
    base._log
        .push_str(&format!("{caller} divide damage by {divider}.\n"));
    base._divider *= divider;
}

fn modify_damage3_decrease(base: &mut ModifyDamageEventArgBase, value: i32) {
    let caller = event_caller_string(&base.character_event.base);
    base._log
        .push_str(&format!("{caller} decrease damage by {value}.\n"));
    base._decreased += value;
}

/// `ModifyDamage0EventArg` (类型).
#[derive(Clone)]
pub struct ModifyDamage0EventArg {
    pub base: ModifyDamageEventArgBase,
}
impl ModifyDamage0EventArg {
    pub fn new(state: GameState, damage_info: DamageInfo) -> Self {
        Self {
            base: ModifyDamageEventArgBase::new(state, damage_info),
        }
    }
    pub fn change_damage_type(&mut self, damage_type: DamageType) {
        modify_damage0_change_damage_type(&mut self.base, damage_type);
    }
}
impl Deref for ModifyDamage0EventArg {
    type Target = ModifyDamageEventArgBase;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `ModifyDamageByReactionEventArg`.
#[derive(Clone)]
pub struct ModifyDamageByReactionEventArg {
    pub base: ModifyDamageEventArgBase,
}
impl ModifyDamageByReactionEventArg {
    pub fn new(state: GameState, damage_info: DamageInfo) -> Self {
        Self {
            base: ModifyDamageEventArgBase::new(state, damage_info),
        }
    }
    pub fn increase_damage_by_reaction(&mut self) -> Option<Reaction> {
        modify_damage_by_reaction_increase(&mut self.base)
    }
}
impl Deref for ModifyDamageByReactionEventArg {
    type Target = ModifyDamageEventArgBase;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `ModifyDamage1EventArg` (加).
#[derive(Clone)]
pub struct ModifyDamage1EventArg {
    pub base: ModifyDamageEventArgBase,
}
impl ModifyDamage1EventArg {
    pub fn new(state: GameState, damage_info: DamageInfo) -> Self {
        Self {
            base: ModifyDamageEventArgBase::new(state, damage_info),
        }
    }
    pub fn increase_damage(&mut self, value: i32) {
        modify_damage1_increase(&mut self.base, value);
    }
}
impl Deref for ModifyDamage1EventArg {
    type Target = ModifyDamageEventArgBase;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `ModifyDamage2EventArg` (乘除).
#[derive(Clone)]
pub struct ModifyDamage2EventArg {
    pub base: ModifyDamageEventArgBase,
}
impl ModifyDamage2EventArg {
    pub fn new(state: GameState, damage_info: DamageInfo) -> Self {
        Self {
            base: ModifyDamageEventArgBase::new(state, damage_info),
        }
    }
    pub fn multiply_damage(&mut self, multiplier: f64) {
        modify_damage2_multiply(&mut self.base, multiplier);
    }
    pub fn divide_damage(&mut self, divider: f64) {
        modify_damage2_divide(&mut self.base, divider);
    }
}
impl Deref for ModifyDamage2EventArg {
    type Target = ModifyDamageEventArgBase;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `ModifyDamage3EventArg` (减).
#[derive(Clone)]
pub struct ModifyDamage3EventArg {
    pub base: ModifyDamageEventArgBase,
}
impl ModifyDamage3EventArg {
    pub fn new(state: GameState, damage_info: DamageInfo) -> Self {
        Self {
            base: ModifyDamageEventArgBase::new(state, damage_info),
        }
    }
    pub fn decrease_damage(&mut self, value: i32) {
        modify_damage3_decrease(&mut self.base, value);
    }
}
impl Deref for ModifyDamage3EventArg {
    type Target = ModifyDamageEventArgBase;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `GenericModifyDamageEventArg`.
#[derive(Clone)]
pub struct GenericModifyDamageEventArg {
    pub base: ModifyDamageEventArgBase,
}
impl GenericModifyDamageEventArg {
    pub fn new(state: GameState, damage_info: DamageInfo) -> Self {
        Self {
            base: ModifyDamageEventArgBase::new(state, damage_info),
        }
    }
    pub fn change_damage_type(&mut self, damage_type: DamageType) {
        modify_damage0_change_damage_type(&mut self.base, damage_type);
    }
    pub fn increase_damage_by_reaction(&mut self) -> Option<Reaction> {
        modify_damage_by_reaction_increase(&mut self.base)
    }
    pub fn increase_damage(&mut self, value: i32) {
        modify_damage1_increase(&mut self.base, value);
    }
    pub fn multiply_damage(&mut self, multiplier: f64) {
        modify_damage2_multiply(&mut self.base, multiplier);
    }
    pub fn divide_damage(&mut self, divider: f64) {
        modify_damage2_divide(&mut self.base, divider);
    }
    pub fn decrease_damage(&mut self, value: i32) {
        modify_damage3_decrease(&mut self.base, value);
    }
}
impl Deref for GenericModifyDamageEventArg {
    type Target = ModifyDamageEventArgBase;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// `EntityEventArg<T extends AnyState = AnyState>`.
#[derive(Clone)]
pub struct EntityEventArg<T = AnyState>
where
    T: StateLike,
{
    pub base: EventArg,
    pub entity: T,
    pub area: EntityArea,
    pub who: u8,
}

impl<T: StateLike> EntityEventArg<T> {
    pub fn new(state: GameState, entity: T) -> Self {
        let area = get_entity_area(&state, entity.state_id())
            .expect("EntityEventArg: entity area not found");
        let who = entity_area_who(&area);
        Self {
            base: EventArg::new(state),
            entity,
            area,
            who,
        }
    }
    pub fn to_string(&self) -> String {
        self.entity.state_stringify()
    }
}
impl<T: StateLike> Deref for EntityEventArg<T> {
    type Target = EventArg;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl<T: StateLike> fmt::Display for EntityEventArg<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// `EnterEventArg`.
#[derive(Clone)]
pub struct EnterEventArg {
    pub entity_event: EntityEventArg<AnyState>,
    pub enter_info: EnterEventInfo,
}

impl EnterEventArg {
    pub fn new(state: GameState, enter_info: EnterEventInfo) -> Self {
        let entity = enter_info.new_state.clone();
        Self {
            entity_event: EntityEventArg::new(state, entity),
            enter_info,
        }
    }
    pub fn new_state(&self) -> &AnyState {
        &self.entity_event.entity
    }
    pub fn overridden(&self) -> Option<EntityOrAttachment> {
        self.enter_info.overridden.clone()
    }
    pub fn to_string(&self) -> String {
        format!(
            "{}, overridden: {}",
            self.entity_event.to_string(),
            self.enter_info.overridden.is_some()
        )
    }
}
impl Deref for EnterEventArg {
    type Target = EntityEventArg<AnyState>;
    fn deref(&self) -> &Self::Target {
        &self.entity_event
    }
}

/// `DisposeEventArg`.
#[derive(Clone)]
pub struct DisposeEventArg {
    pub entity_event: EntityEventArg<EntityState>,
    pub reason: RemoveEntityReason,
    pub from: EntityArea,
    pub via: Option<SkillInfo>,
}

impl DisposeEventArg {
    pub fn new(
        state: GameState,
        entity: EntityState,
        reason: RemoveEntityReason,
        from: EntityArea,
        via: Option<SkillInfo>,
    ) -> Self {
        Self {
            entity_event: EntityEventArg::new(state, entity),
            reason,
            from,
            via,
        }
    }
    /// 是否是舍弃手牌
    pub fn is_discard(&self) -> bool {
        self.reason == RemoveEntityReason::Discarded
    }
    /// 是否是元素调和
    pub fn is_tuning(&self) -> bool {
        self.reason == RemoveEntityReason::ElementalTuning
    }
    pub fn is_discard_or_tuning(&self) -> bool {
        self.is_discard() || self.is_tuning()
    }
    pub fn dice_cost(&self) -> i32 {
        // TS: `diceCostSizeOfCard(this.onTimeState, this.entity)`.
        // TODO: requires card skill registry + attachment modifications (`utils.ts`).
        0
    }
    pub fn to_string(&self) -> String {
        format!(
            "player {} {} card {}",
            self.entity_event.who,
            self.reason.as_str(),
            self.entity_event.entity.state_stringify()
        )
    }
}
impl Deref for DisposeEventArg {
    type Target = EntityEventArg<EntityState>;
    fn deref(&self) -> &Self::Target {
        &self.entity_event
    }
}

/// `ReactionEventArg`.
#[derive(Clone)]
pub struct ReactionEventArg {
    pub character_event: CharacterEventArg,
    pub _reaction_info: ReactionInfo,
    pub _caller_area: EntityArea,
}

impl ReactionEventArg {
    pub fn new(state: GameState, reaction_info: ReactionInfo) -> Self {
        let caller_area = get_entity_area(&state, reaction_info.via.caller.id())
            .expect("ReactionEventArg: caller area not found");
        let target = reaction_info.target.clone();
        Self {
            character_event: CharacterEventArg::new(state, target),
            _reaction_info: reaction_info,
            _caller_area: caller_area,
        }
    }
    pub fn from_damage(&self) -> Option<&DamageInfo> {
        self._reaction_info.from_damage.as_ref()
    }
    pub fn reaction_info(&self) -> &ReactionInfo {
        &self._reaction_info
    }
    pub fn via_who(&self) -> u8 {
        entity_area_who(&self._caller_area)
    }
    pub fn caller(&self) -> &AnyState {
        &self.reaction_info().via.caller
    }
    pub fn target(&self) -> &CharacterState {
        &self.reaction_info().target
    }
    pub fn reaction_type(&self) -> Reaction {
        self.reaction_info().r#type
    }
    /// 是否为“角色引发的”
    pub fn via_character_skill(&self) -> bool {
        is_character_initiative_skill(&self.reaction_info().via, false)
    }
    pub fn related_to(&self, target: DamageType) -> bool {
        let (a, b) = reaction_relatives(self.reaction_type());
        a == target || b == target
    }
    pub fn to_string(&self) -> String {
        format!(
            "[reaction:{}] occurred on {} via skill [skill:{}]",
            self.reaction_info().r#type.as_str(),
            stringify_character_state(&self.reaction_info().target),
            self.reaction_info().via.definition_id()
        )
    }
}
impl Deref for ReactionEventArg {
    type Target = CharacterEventArg;
    fn deref(&self) -> &Self::Target {
        &self.character_event
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelativeSide {
    My,
    Opp,
}
impl RelativeSide {
    pub fn as_str(&self) -> &'static str {
        match self {
            RelativeSide::My => "my",
            RelativeSide::Opp => "opp",
        }
    }
}

/// `ModifyReactionEventArg`.
#[derive(Clone)]
pub struct ModifyReactionEventArg {
    pub reaction_event: ReactionEventArg,
    pub where_: RelativeSide,
    pub here: RelativeSide,
    pub _cancel_apply_aura: bool,
    pub _cancel_core_effects: bool,
}

impl ModifyReactionEventArg {
    pub fn new(state: GameState, reaction_info: ReactionInfo) -> Self {
        let reaction_event = ReactionEventArg::new(state, reaction_info);
        let (where_, here) = if reaction_event.via_who() == reaction_event.character_event.who {
            (RelativeSide::My, RelativeSide::Opp)
        } else {
            (RelativeSide::Opp, RelativeSide::My)
        };
        Self {
            reaction_event,
            where_,
            here,
            _cancel_apply_aura: false,
            _cancel_core_effects: false,
        }
    }
    pub fn cancel_apply_aura(&mut self) {
        self._cancel_apply_aura = true;
    }
    pub fn cancel_core_effects(&mut self) {
        self._cancel_core_effects = true;
    }
    pub fn reaction_info(&self) -> &ReactionInfo {
        self.reaction_event.reaction_info()
    }
}
impl Deref for ModifyReactionEventArg {
    type Target = ReactionEventArg;
    fn deref(&self) -> &Self::Target {
        &self.reaction_event
    }
}

/// `ImmuneInfo`.
#[derive(Clone)]
pub struct ImmuneInfo {
    pub skill: SkillInfo,
}

/// `ZeroHealthEventArg`.
#[derive(Clone)]
pub struct ZeroHealthEventArg {
    pub character_event: CharacterEventArg,
    pub _immune_info: Option<ImmuneInfo>,
    pub _log: String,
}

impl ZeroHealthEventArg {
    pub fn new(state: GameState, character: CharacterState) -> Self {
        Self {
            character_event: CharacterEventArg::new(state, character),
            _immune_info: None,
            _log: String::new(),
        }
    }
    /// return 0 makes TS do not provide this as shortcut.
    pub fn mark_immune(&mut self) -> i32 {
        let caller = event_caller_string(&self.character_event.base);
        self._log
            .push_str(&format!("{caller} makes the character immune to defeated.\n"));
        self._immune_info = self
            .character_event
            .base
            ._current_skill_info
            .clone()
            .map(|skill| ImmuneInfo { skill });
        0
    }
}
impl Deref for ZeroHealthEventArg {
    type Target = CharacterEventArg;
    fn deref(&self) -> &Self::Target {
        &self.character_event
    }
}

/// Both members of `CharacterState | EntityState` accepted by `EntrySettledEventArg`.
pub trait EntrySettledEntity: StateLike {
    fn entry_status(&self) -> EntryStatus;
    fn definition_type(&self) -> &str;
}
impl EntrySettledEntity for CharacterState {
    fn entry_status(&self) -> EntryStatus {
        self.entry_status
    }
    fn definition_type(&self) -> &str {
        "character"
    }
}
impl EntrySettledEntity for EntityState {
    fn entry_status(&self) -> EntryStatus {
        self.entry_status
    }
    fn definition_type(&self) -> &str {
        self.definition.entity_type.as_str()
    }
}

/// Runtime-erased `CharacterState | EntityState` for `EntrySettledEventArg`.
#[derive(Clone)]
pub enum CharacterOrEntityState {
    Character(CharacterState),
    Entity(EntityState),
}
impl StateLike for CharacterOrEntityState {
    fn state_id(&self) -> i64 {
        match self {
            CharacterOrEntityState::Character(c) => c.id,
            CharacterOrEntityState::Entity(e) => e.id,
        }
    }
    fn state_stringify(&self) -> String {
        match self {
            CharacterOrEntityState::Character(c) => stringify_character_state(c),
            CharacterOrEntityState::Entity(e) => stringify_entity_state(e),
        }
    }
    fn to_any_state(&self) -> AnyState {
        match self {
            CharacterOrEntityState::Character(c) => AnyState::Character(c.clone()),
            CharacterOrEntityState::Entity(e) => AnyState::Entity(e.clone()),
        }
    }
}
impl EntrySettledEntity for CharacterOrEntityState {
    fn entry_status(&self) -> EntryStatus {
        match self {
            CharacterOrEntityState::Character(c) => c.entry_status,
            CharacterOrEntityState::Entity(e) => e.entry_status,
        }
    }
    fn definition_type(&self) -> &str {
        match self {
            CharacterOrEntityState::Character(_) => "character",
            CharacterOrEntityState::Entity(e) => e.definition.entity_type.as_str(),
        }
    }
}

/// `EntrySettledEventArg<T extends CharacterState | EntityState>`.
#[derive(Clone)]
pub struct EntrySettledEventArg<T: EntrySettledEntity = EntityState> {
    pub entity_event: EntityEventArg<T>,
    pub from_drawn: bool,
    pub overflowed: bool,
    pub is_battle_begin: bool,
}

impl<T: EntrySettledEntity> EntrySettledEventArg<T> {
    pub fn new(state: GameState, entity: T, is_battle_begin: bool) -> Self {
        let from_drawn = matches!(entity.entry_status(), EntryStatus::PendingFromDrawn);
        let overflowed = matches!(
            get_entity_area(&state, entity.state_id()),
            Some(EntityArea::RemovedEntities { .. })
        );
        Self {
            entity_event: EntityEventArg::new(state, entity),
            from_drawn,
            overflowed,
            is_battle_begin,
        }
    }
    pub fn is_hci(&self) -> bool {
        self.entity_event.entity.definition_type() != "character" && !self.is_battle_begin
    }
    pub fn to_string(&self) -> String {
        format!(
            "settling entry state of player {}‘s entity {} {}{}{}",
            self.entity_event.who,
            self.entity_event.entity.state_stringify(),
            if self.is_battle_begin { "(battle begin)" } else { "" },
            if self.from_drawn { "(from drawn)" } else { "" },
            if self.overflowed { "(overflowed)" } else { "" }
        )
    }
}
impl<T: EntrySettledEntity> Deref for EntrySettledEventArg<T> {
    type Target = EntityEventArg<T>;
    fn deref(&self) -> &Self::Target {
        &self.entity_event
    }
}

/// `DisposeOrTuneMethod`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DisposeOrTuneMethod {
    DisposeFromHands,
    DisposeFromPiles,
    ElementalTuning,
    OnDrawTriggered,
}

/// `GenerateDiceEventArg`.
#[derive(Clone)]
pub struct GenerateDiceEventArg {
    pub player: PlayerEventArg,
    pub via: SkillInfo,
    pub dice: DiceType,
}

impl GenerateDiceEventArg {
    pub fn new(state: GameState, who: u8, via: SkillInfo, dice: DiceType) -> Self {
        Self {
            player: PlayerEventArg::new(state, who),
            via,
            dice,
        }
    }
    pub fn to_string(&self) -> String {
        format!(
            "player {} generate dice [dice:{}]",
            self.player.who,
            dice_type_name(self.dice)
        )
    }
}
impl Deref for GenerateDiceEventArg {
    type Target = PlayerEventArg;
    fn deref(&self) -> &Self::Target {
        &self.player
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VariableDirection {
    Increase,
    Decrease,
}

/// `VariableValueChangeInfo`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariableValueChangeInfo {
    pub var_name: String,
    pub old_value: i32,
    pub diff_value: i32,
    pub new_value: i32,
    pub direction: VariableDirection,
    pub cancelled: bool,
}

/// `VariableEventArg`.
#[derive(Clone)]
pub struct VariableEventArg {
    pub entity_event: EntityEventArg<AnyState>,
    pub _info: VariableValueChangeInfo,
    pub _cancelled: bool,
}

impl VariableEventArg {
    pub fn new(state: GameState, entity: AnyState, info: VariableValueChangeInfo) -> Self {
        Self {
            entity_event: EntityEventArg::new(state, entity),
            _info: info,
            _cancelled: false,
        }
    }
    pub fn info(&self) -> &VariableValueChangeInfo {
        &self._info
    }
}
impl Deref for VariableEventArg {
    type Target = EntityEventArg<AnyState>;
    fn deref(&self) -> &Self::Target {
        &self.entity_event
    }
}

/// `BeforeVariableEventArg`.
#[derive(Clone)]
pub struct BeforeVariableEventArg {
    pub variable_event: VariableEventArg,
}

impl BeforeVariableEventArg {
    pub fn new(state: GameState, entity: AnyState, info: VariableValueChangeInfo) -> Self {
        Self {
            variable_event: VariableEventArg::new(state, entity, info),
        }
    }
    /// TODO 似乎玛薇卡不会取消夜魂值消耗
    pub fn cancel(&mut self) {
        self.variable_event._cancelled = true;
    }
    pub fn info(&self) -> VariableValueChangeInfo {
        let mut result = self.variable_event._info.clone();
        result.cancelled = self.variable_event._cancelled;
        result
    }
}
impl Deref for BeforeVariableEventArg {
    type Target = VariableEventArg;
    fn deref(&self) -> &Self::Target {
        &self.variable_event
    }
}

/// `SelectCardEventArg`.
#[derive(Clone)]
pub struct SelectCardEventArg {
    pub player: PlayerEventArg,
    pub select_info: SelectCardInfo,
}

impl SelectCardEventArg {
    pub fn new(state: GameState, who: u8, select_info: SelectCardInfo) -> Self {
        Self {
            player: PlayerEventArg::new(state, who),
            select_info,
        }
    }
}
impl Deref for SelectCardEventArg {
    type Target = PlayerEventArg;
    fn deref(&self) -> &Self::Target {
        &self.player
    }
}

/// `SelectOptionEventArg`.
#[derive(Clone)]
pub struct SelectOptionEventArg {
    pub player: PlayerEventArg,
    pub via: SkillInfo,
    pub prompt: String,
    pub options: Vec<SelectOption>,
    pub selected_index: usize,
}

impl SelectOptionEventArg {
    pub fn new(
        state: GameState,
        who: u8,
        via: SkillInfo,
        prompt: String,
        options: Vec<SelectOption>,
        selected_index: usize,
    ) -> Self {
        Self {
            player: PlayerEventArg::new(state, who),
            via,
            prompt,
            options,
            selected_index,
        }
    }
    pub fn selected_key(&self) -> Option<&str> {
        self.options.get(self.selected_index).map(|o| o.key.as_str())
    }
    pub fn selected_option(&self) -> Option<&str> {
        self.options.get(self.selected_index).map(|o| o.text.as_str())
    }
}
impl Deref for SelectOptionEventArg {
    type Target = PlayerEventArg;
    fn deref(&self) -> &Self::Target {
        &self.player
    }
}

/// `CustomEventEventArg<T = unknown, E extends CustomEvent<T> = CustomEvent<T>>`.
#[derive(Clone)]
pub struct CustomEventEventArg<T = serde_json::Value, E = CustomEvent> {
    pub entity_event: EntityEventArg<AnyState>,
    pub custom_event: E,
    pub arg: T,
}

impl<T, E> CustomEventEventArg<T, E> {
    pub fn new(state: GameState, entity: AnyState, custom_event: E, arg: T) -> Self {
        Self {
            entity_event: EntityEventArg::new(state, entity),
            custom_event,
            arg,
        }
    }
}
impl<T, E> Deref for CustomEventEventArg<T, E> {
    type Target = EntityEventArg<AnyState>;
    fn deref(&self) -> &Self::Target {
        &self.entity_event
    }
}
impl<T: fmt::Display> CustomEventEventArg<T, CustomEvent> {
    pub fn to_string(&self) -> String {
        format!("{}, {}", self.custom_event.name, self.arg)
    }
}

// ---------------------------------------------------------------------------
// Event names / EVENT_MAP / INLINE_EVENT_NAMES / requests
// ---------------------------------------------------------------------------

/// Keys of `EVENT_MAP` (`base/skill.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EventName {
    OnRoundBegin,
    OnRoundEnd,
    ModifyRoll,
    OnActionPhase,
    OnEndPhase,
    ReplaceAction,
    OnBeforeAction,
    ModifyAction0,
    ModifyAction1,
    ModifyAction2,
    ModifyAction3,
    ModifyAction4,
    OnAction,
    OnBeforeUseSkill,
    OnUseSkill,
    OnBeforePlayCard,
    OnPlayCard,
    OnDeclareEnd,
    OnSwitchActive,
    OnReaction,
    OnGenerateDice,
    ModifyChangeVariable,
    OnChangeVariable,
    OnSelectCard,
    OnSelectOption,
    OnAdventure,
    ModifyDamage0,
    ModifyDamage1,
    ModifyDamage2,
    ModifyDamage3,
    ModifyHeal0,
    ModifyHeal1,
    ModifyReaction,
    OnDamageOrHeal,
    OnEnter,
    OnDispose,
    ModifyZeroHealth,
    OnEntrySettled,
    OnCustomEvent,
    OnCustomEventInline,
}

impl EventName {
    pub fn as_str(&self) -> &'static str {
        match self {
            EventName::OnRoundBegin => "onRoundBegin",
            EventName::OnRoundEnd => "onRoundEnd",
            EventName::ModifyRoll => "modifyRoll",
            EventName::OnActionPhase => "onActionPhase",
            EventName::OnEndPhase => "onEndPhase",
            EventName::ReplaceAction => "replaceAction",
            EventName::OnBeforeAction => "onBeforeAction",
            EventName::ModifyAction0 => "modifyAction0",
            EventName::ModifyAction1 => "modifyAction1",
            EventName::ModifyAction2 => "modifyAction2",
            EventName::ModifyAction3 => "modifyAction3",
            EventName::ModifyAction4 => "modifyAction4",
            EventName::OnAction => "onAction",
            EventName::OnBeforeUseSkill => "onBeforeUseSkill",
            EventName::OnUseSkill => "onUseSkill",
            EventName::OnBeforePlayCard => "onBeforePlayCard",
            EventName::OnPlayCard => "onPlayCard",
            EventName::OnDeclareEnd => "onDeclareEnd",
            EventName::OnSwitchActive => "onSwitchActive",
            EventName::OnReaction => "onReaction",
            EventName::OnGenerateDice => "onGenerateDice",
            EventName::ModifyChangeVariable => "modifyChangeVariable",
            EventName::OnChangeVariable => "onChangeVariable",
            EventName::OnSelectCard => "onSelectCard",
            EventName::OnSelectOption => "onSelectOption",
            EventName::OnAdventure => "onAdventure",
            EventName::ModifyDamage0 => "modifyDamage0",
            EventName::ModifyDamage1 => "modifyDamage1",
            EventName::ModifyDamage2 => "modifyDamage2",
            EventName::ModifyDamage3 => "modifyDamage3",
            EventName::ModifyHeal0 => "modifyHeal0",
            EventName::ModifyHeal1 => "modifyHeal1",
            EventName::ModifyReaction => "modifyReaction",
            EventName::OnDamageOrHeal => "onDamageOrHeal",
            EventName::OnEnter => "onEnter",
            EventName::OnDispose => "onDispose",
            EventName::ModifyZeroHealth => "modifyZeroHealth",
            EventName::OnEntrySettled => "onEntrySettled",
            EventName::OnCustomEvent => "onCustomEvent",
            EventName::OnCustomEventInline => "onCustomEventInline",
        }
    }

    pub fn from_str(name: &str) -> Option<Self> {
        match name {
            "onRoundBegin" => Some(EventName::OnRoundBegin),
            "onRoundEnd" => Some(EventName::OnRoundEnd),
            "modifyRoll" => Some(EventName::ModifyRoll),
            "onActionPhase" => Some(EventName::OnActionPhase),
            "onEndPhase" => Some(EventName::OnEndPhase),
            "replaceAction" => Some(EventName::ReplaceAction),
            "onBeforeAction" => Some(EventName::OnBeforeAction),
            "modifyAction0" => Some(EventName::ModifyAction0),
            "modifyAction1" => Some(EventName::ModifyAction1),
            "modifyAction2" => Some(EventName::ModifyAction2),
            "modifyAction3" => Some(EventName::ModifyAction3),
            "modifyAction4" => Some(EventName::ModifyAction4),
            "onAction" => Some(EventName::OnAction),
            "onBeforeUseSkill" => Some(EventName::OnBeforeUseSkill),
            "onUseSkill" => Some(EventName::OnUseSkill),
            "onBeforePlayCard" => Some(EventName::OnBeforePlayCard),
            "onPlayCard" => Some(EventName::OnPlayCard),
            "onDeclareEnd" => Some(EventName::OnDeclareEnd),
            "onSwitchActive" => Some(EventName::OnSwitchActive),
            "onReaction" => Some(EventName::OnReaction),
            "onGenerateDice" => Some(EventName::OnGenerateDice),
            "modifyChangeVariable" => Some(EventName::ModifyChangeVariable),
            "onChangeVariable" => Some(EventName::OnChangeVariable),
            "onSelectCard" => Some(EventName::OnSelectCard),
            "onSelectOption" => Some(EventName::OnSelectOption),
            "onAdventure" => Some(EventName::OnAdventure),
            "modifyDamage0" => Some(EventName::ModifyDamage0),
            "modifyDamage1" => Some(EventName::ModifyDamage1),
            "modifyDamage2" => Some(EventName::ModifyDamage2),
            "modifyDamage3" => Some(EventName::ModifyDamage3),
            "modifyHeal0" => Some(EventName::ModifyHeal0),
            "modifyHeal1" => Some(EventName::ModifyHeal1),
            "modifyReaction" => Some(EventName::ModifyReaction),
            "onDamageOrHeal" => Some(EventName::OnDamageOrHeal),
            "onEnter" => Some(EventName::OnEnter),
            "onDispose" => Some(EventName::OnDispose),
            "modifyZeroHealth" => Some(EventName::ModifyZeroHealth),
            "onEntrySettled" => Some(EventName::OnEntrySettled),
            "onCustomEvent" => Some(EventName::OnCustomEvent),
            "onCustomEventInline" => Some(EventName::OnCustomEventInline),
            _ => None,
        }
    }

    pub fn is_inline(&self) -> bool {
        matches!(
            self,
            EventName::OnCustomEventInline
                | EventName::ModifyDamage0
                | EventName::ModifyDamage1
                | EventName::ModifyDamage2
                | EventName::ModifyDamage3
                | EventName::ModifyHeal0
                | EventName::ModifyHeal1
                | EventName::ModifyChangeVariable
                | EventName::ModifyReaction
                | EventName::ModifyZeroHealth
        )
    }

    pub fn is_queued(&self) -> bool {
        !self.is_inline()
    }
}

/// Mirrors `EVENT_MAP` names/keys (`base/skill.ts`).
pub const EVENT_MAP: [(&str, EventName); 40] = [
    ("onRoundBegin", EventName::OnRoundBegin),
    ("onRoundEnd", EventName::OnRoundEnd),
    ("modifyRoll", EventName::ModifyRoll),
    ("onActionPhase", EventName::OnActionPhase),
    ("onEndPhase", EventName::OnEndPhase),
    ("replaceAction", EventName::ReplaceAction),
    ("onBeforeAction", EventName::OnBeforeAction),
    ("modifyAction0", EventName::ModifyAction0),
    ("modifyAction1", EventName::ModifyAction1),
    ("modifyAction2", EventName::ModifyAction2),
    ("modifyAction3", EventName::ModifyAction3),
    ("modifyAction4", EventName::ModifyAction4),
    ("onAction", EventName::OnAction),
    ("onBeforeUseSkill", EventName::OnBeforeUseSkill),
    ("onUseSkill", EventName::OnUseSkill),
    ("onBeforePlayCard", EventName::OnBeforePlayCard),
    ("onPlayCard", EventName::OnPlayCard),
    ("onDeclareEnd", EventName::OnDeclareEnd),
    ("onSwitchActive", EventName::OnSwitchActive),
    ("onReaction", EventName::OnReaction),
    ("onGenerateDice", EventName::OnGenerateDice),
    ("modifyChangeVariable", EventName::ModifyChangeVariable),
    ("onChangeVariable", EventName::OnChangeVariable),
    ("onSelectCard", EventName::OnSelectCard),
    ("onSelectOption", EventName::OnSelectOption),
    ("onAdventure", EventName::OnAdventure),
    ("modifyDamage0", EventName::ModifyDamage0),
    ("modifyDamage1", EventName::ModifyDamage1),
    ("modifyDamage2", EventName::ModifyDamage2),
    ("modifyDamage3", EventName::ModifyDamage3),
    ("modifyHeal0", EventName::ModifyHeal0),
    ("modifyHeal1", EventName::ModifyHeal1),
    ("modifyReaction", EventName::ModifyReaction),
    ("onDamageOrHeal", EventName::OnDamageOrHeal),
    ("onEnter", EventName::OnEnter),
    ("onDispose", EventName::OnDispose),
    ("modifyZeroHealth", EventName::ModifyZeroHealth),
    ("onEntrySettled", EventName::OnEntrySettled),
    ("onCustomEvent", EventName::OnCustomEvent),
    ("onCustomEventInline", EventName::OnCustomEventInline),
];

/// `INLINE_EVENT_NAMES` (`base/skill.ts`).
pub const INLINE_EVENT_NAMES: [&str; 10] = [
    "onCustomEventInline",
    "modifyDamage0",
    "modifyDamage1",
    "modifyDamage2",
    "modifyDamage3",
    "modifyHeal0",
    "modifyHeal1",
    "modifyChangeVariable",
    "modifyReaction",
    "modifyZeroHealth",
];

/// `RequestNames` (keys of `REQUEST_MAP`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RequestName {
    RequestSwitchHands,
    RequestSelectCard,
    RequestSelectOption,
    RequestAdventure,
    RequestReroll,
    RequestUseSkill,
    RequestPlayCard,
    RequestTriggerEndPhaseSkill,
}

impl RequestName {
    pub fn as_str(&self) -> &'static str {
        match self {
            RequestName::RequestSwitchHands => "requestSwitchHands",
            RequestName::RequestSelectCard => "requestSelectCard",
            RequestName::RequestSelectOption => "requestSelectOption",
            RequestName::RequestAdventure => "requestAdventure",
            RequestName::RequestReroll => "requestReroll",
            RequestName::RequestUseSkill => "requestUseSkill",
            RequestName::RequestPlayCard => "requestPlayCard",
            RequestName::RequestTriggerEndPhaseSkill => "requestTriggerEndPhaseSkill",
        }
    }
    pub fn from_str(name: &str) -> Option<Self> {
        match name {
            "requestSwitchHands" => Some(RequestName::RequestSwitchHands),
            "requestSelectCard" => Some(RequestName::RequestSelectCard),
            "requestSelectOption" => Some(RequestName::RequestSelectOption),
            "requestAdventure" => Some(RequestName::RequestAdventure),
            "requestReroll" => Some(RequestName::RequestReroll),
            "requestUseSkill" => Some(RequestName::RequestUseSkill),
            "requestPlayCard" => Some(RequestName::RequestPlayCard),
            "requestTriggerEndPhaseSkill" => Some(RequestName::RequestTriggerEndPhaseSkill),
            _ => None,
        }
    }
}

/// Mirrors `REQUEST_MAP` names (`base/skill.ts`).
pub const REQUEST_MAP: [(&str, RequestName); 8] = [
    ("requestSwitchHands", RequestName::RequestSwitchHands),
    ("requestSelectCard", RequestName::RequestSelectCard),
    ("requestSelectOption", RequestName::RequestSelectOption),
    ("requestAdventure", RequestName::RequestAdventure),
    ("requestReroll", RequestName::RequestReroll),
    ("requestUseSkill", RequestName::RequestUseSkill),
    ("requestPlayCard", RequestName::RequestPlayCard),
    (
        "requestTriggerEndPhaseSkill",
        RequestName::RequestTriggerEndPhaseSkill,
    ),
];

// ---------------------------------------------------------------------------
// RequestArg classes
// ---------------------------------------------------------------------------

/// `RequestArg`.
#[derive(Clone)]
pub struct RequestArg {
    pub via: SkillInfo,
}
impl RequestArg {
    pub fn new(via: SkillInfo) -> Self {
        Self { via }
    }
}

/// `SwitchHandsRequestArg` (not exported by TS, used through `REQUEST_MAP`).
#[derive(Clone)]
pub struct SwitchHandsRequestArg {
    pub via: SkillInfo,
    pub who: u8,
}
impl SwitchHandsRequestArg {
    pub fn new(via: SkillInfo, who: u8) -> Self {
        Self { via, who }
    }
}

/// `SelectCardInfo` discriminated union.
#[derive(Clone)]
pub enum SelectCardInfo {
    /// `type: "createHandCard"`
    CreateHandCard { cards: Vec<EntityDefinition> },
    /// `type: "createEntity"`
    CreateEntity { cards: Vec<EntityDefinition> },
    /// `type: "requestPlayCard"`
    RequestPlayCard {
        cards: Vec<EntityDefinition>,
        /// 使用手牌的目标
        target: PlayCardTarget,
    },
}

impl SelectCardInfo {
    pub fn type_str(&self) -> &'static str {
        match self {
            SelectCardInfo::CreateHandCard { .. } => "createHandCard",
            SelectCardInfo::CreateEntity { .. } => "createEntity",
            SelectCardInfo::RequestPlayCard { .. } => "requestPlayCard",
        }
    }
}

/// `SelectCardRequestArg`.
#[derive(Clone)]
pub struct SelectCardRequestArg {
    pub via: SkillInfo,
    pub who: u8,
    pub info: SelectCardInfo,
}
impl SelectCardRequestArg {
    pub fn new(via: SkillInfo, who: u8, info: SelectCardInfo) -> Self {
        Self { via, who, info }
    }
}

/// `SelectOptionRequestArg`.
#[derive(Clone)]
pub struct SelectOptionRequestArg {
    pub via: SkillInfo,
    pub who: u8,
    pub prompt: String,
    pub options: Vec<SelectOption>,
}
impl SelectOptionRequestArg {
    pub fn new(via: SkillInfo, who: u8, prompt: String, options: Vec<SelectOption>) -> Self {
        Self {
            via,
            who,
            prompt,
            options,
        }
    }
}

/// `AdventureRequestArg`.
#[derive(Clone)]
pub struct AdventureRequestArg {
    pub via: SkillInfo,
    pub who: u8,
}
impl AdventureRequestArg {
    pub fn new(via: SkillInfo, who: u8) -> Self {
        Self { via, who }
    }
}

/// `RerollRequestArg`.
#[derive(Clone)]
pub struct RerollRequestArg {
    pub via: SkillInfo,
    pub who: u8,
    pub times: i32,
}
impl RerollRequestArg {
    pub fn new(via: SkillInfo, who: u8, times: i32) -> Self {
        Self { via, who, times }
    }
}

/// `UseSkillRequestArg`.
#[derive(Clone)]
pub struct UseSkillRequestArg {
    pub via: SkillInfo,
    pub who: u8,
    pub requesting_skill_id: u32,
}
impl UseSkillRequestArg {
    pub fn new(via: SkillInfo, who: u8, requesting_skill_id: u32) -> Self {
        Self {
            via,
            who,
            requesting_skill_id,
        }
    }
}

/// `PlayCardTarget<T = AnyState> = readonly T[] | "skipIfRequired" | "first" | "random"`.
#[derive(Clone)]
pub enum PlayCardTarget<T = AnyState> {
    Targets(Vec<T>),
    SkipIfRequired,
    First,
    Random,
}

/// `PlayCardRequestOption`.
#[derive(Clone)]
pub struct PlayCardRequestOption {
    pub target: PlayCardTarget,
    pub via_select: bool,
}

/// `PlayCardRequestArg`.
#[derive(Clone)]
pub struct PlayCardRequestArg {
    pub via: SkillInfo,
    pub who: u8,
    pub card: EntityState,
    pub request_option: PlayCardRequestOption,
}
impl PlayCardRequestArg {
    pub fn new(
        via: SkillInfo,
        who: u8,
        card: EntityState,
        request_option: PlayCardRequestOption,
    ) -> Self {
        Self {
            via,
            who,
            card,
            request_option,
        }
    }
}

/// `TriggerEndPhaseSkillRequestArg` (not exported by TS, used through `REQUEST_MAP`).
#[derive(Clone)]
pub struct TriggerEndPhaseSkillRequestArg {
    pub via: SkillInfo,
    pub who: u8,
    pub requested_entity: EntityState,
}
impl TriggerEndPhaseSkillRequestArg {
    pub fn new(via: SkillInfo, who: u8, requested_entity: EntityState) -> Self {
        Self {
            via,
            who,
            requested_entity,
        }
    }
}

// ---------------------------------------------------------------------------
// EventOrRequest concepts
// ---------------------------------------------------------------------------

/// Runtime payload of any `EVENT_MAP` entry.
#[derive(Clone)]
pub enum EventArgValue {
    /// onRoundBegin, onRoundEnd, onActionPhase, onEndPhase
    Raw(EventArg),
    /// replaceAction, onBeforeAction, onDeclareEnd
    Player(PlayerEventArg),
    ModifyRoll(ModifyRollEventArg),
    Action(ActionEventArg<ActionInfoBase>),
    ModifyAction0(ModifyAction0EventArg<ActionInfoBase>),
    ModifyAction1(ModifyAction1EventArg<ActionInfoBase>),
    ModifyAction2(ModifyAction2EventArg<ActionInfoBase>),
    ModifyAction3(ModifyAction3EventArg<ActionInfoBase>),
    ModifyAction4(ModifyAction4EventArg<ActionInfoBase>),
    UseSkill(UseSkillEventArg),
    PlayCard(PlayCardEventArg),
    SwitchActive(SwitchActiveEventArg),
    Reaction(ReactionEventArg),
    GenerateDice(GenerateDiceEventArg),
    BeforeVariable(BeforeVariableEventArg),
    Variable(VariableEventArg),
    SelectCard(SelectCardEventArg),
    SelectOption(SelectOptionEventArg),
    /// onAdventure
    Entity(EntityEventArg<AnyState>),
    ModifyDamage0(ModifyDamage0EventArg),
    ModifyDamage1(ModifyDamage1EventArg),
    ModifyDamage2(ModifyDamage2EventArg),
    ModifyDamage3(ModifyDamage3EventArg),
    ModifyHeal0(ModifyHeal0EventArg),
    ModifyHeal1(ModifyHeal1EventArg),
    ModifyReaction(ModifyReactionEventArg),
    DamageOrHeal(DamageOrHealEventArg),
    Enter(EnterEventArg),
    Dispose(DisposeEventArg),
    ZeroHealth(ZeroHealthEventArg),
    EntrySettled(EntrySettledEventArg<CharacterOrEntityState>),
    CustomEvent(CustomEventEventArg<serde_json::Value, StandaloneCustomEvent>),
    CustomEventInline(CustomEventEventArg<serde_json::Value, InlineCustomEvent>),
}

/// Runtime payload of any `REQUEST_MAP` entry.
#[derive(Clone)]
pub enum RequestArgValue {
    SwitchHands(SwitchHandsRequestArg),
    SelectCard(SelectCardRequestArg),
    SelectOption(SelectOptionRequestArg),
    Adventure(AdventureRequestArg),
    Reroll(RerollRequestArg),
    UseSkill(UseSkillRequestArg),
    PlayCard(PlayCardRequestArg),
    TriggerEndPhaseSkill(TriggerEndPhaseSkillRequestArg),
}

/// `EventOrRequestNames = QueuedEventNames | RequestNames`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EventOrRequestName {
    Event(EventName),
    Request(RequestName),
}

impl EventOrRequestName {
    pub fn as_str(&self) -> &'static str {
        match self {
            EventOrRequestName::Event(e) => e.as_str(),
            EventOrRequestName::Request(r) => r.as_str(),
        }
    }
    pub fn from_str(name: &str) -> Option<Self> {
        EventName::from_str(name)
            .map(EventOrRequestName::Event)
            .or_else(|| RequestName::from_str(name).map(EventOrRequestName::Request))
    }
}

/// `EventOrRequestArgOf<E>`.
#[derive(Clone)]
pub enum EventOrRequestArg {
    Event(EventArgValue),
    Request(RequestArgValue),
}

/// `EventOrRequest = [E, EventOrRequestArgOf<E>]`.
pub type EventOrRequest = (EventOrRequestName, EventOrRequestArg);

/// `constructEventOrRequestArg` draft: callers supply the already-constructed payload
/// because Rust has no runtime constructor map over heterogeneous classes.
pub fn construct_event_or_request_arg(
    name: EventOrRequestName,
    arg: EventOrRequestArg,
) -> EventOrRequest {
    (name, arg)
}

// ---------------------------------------------------------------------------
// stringifyDamageInfo
// ---------------------------------------------------------------------------

pub trait DamageInfoView {
    fn damage_type(&self) -> DamageType;
    fn value(&self) -> i32;
    fn source(&self) -> &AnyState;
    fn target(&self) -> &CharacterState;
    fn via(&self) -> &SkillInfo;
    fn heal_kind(&self) -> Option<HealKind>;
}

impl DamageInfoView for DamageInfo {
    fn damage_type(&self) -> DamageType {
        self.r#type
    }
    fn value(&self) -> i32 {
        self.value
    }
    fn source(&self) -> &AnyState {
        &self.source
    }
    fn target(&self) -> &CharacterState {
        &self.target
    }
    fn via(&self) -> &SkillInfo {
        &self.via
    }
    fn heal_kind(&self) -> Option<HealKind> {
        None
    }
}
impl DamageInfoView for RecordedDamage {
    fn damage_type(&self) -> DamageType {
        self.base.r#type
    }
    fn value(&self) -> i32 {
        self.base.value
    }
    fn source(&self) -> &AnyState {
        &self.base.source
    }
    fn target(&self) -> &CharacterState {
        &self.base.target
    }
    fn via(&self) -> &SkillInfo {
        &self.base.via
    }
    fn heal_kind(&self) -> Option<HealKind> {
        None
    }
}
impl DamageInfoView for HealInfo {
    fn damage_type(&self) -> DamageType {
        self.r#type
    }
    fn value(&self) -> i32 {
        self.value
    }
    fn source(&self) -> &AnyState {
        &self.source
    }
    fn target(&self) -> &CharacterState {
        &self.target
    }
    fn via(&self) -> &SkillInfo {
        &self.via
    }
    fn heal_kind(&self) -> Option<HealKind> {
        Some(self.heal_kind)
    }
}

/// `stringifyDamageInfo(damage: DamageInfo | HealInfo)` (`base/skill.ts`).
pub fn stringify_damage_info<T: DamageInfoView>(damage: &T) -> String {
    if damage.damage_type() == DamageType::Heal {
        let mut result = format!(
            "{} heal {} to {}, via skill [skill:{}]",
            stringify_any_state(damage.source()),
            damage.value(),
            stringify_character_state(damage.target()),
            damage.via().definition_id()
        );
        if let Some(kind) = damage.heal_kind() {
            result += &format!(" ({})", kind.as_str());
        }
        result
    } else {
        format!(
            "{} deal {} [damage:{}] to {}, via skill [skill:{}]",
            stringify_any_state(damage.source()),
            damage.value(),
            damage_type_name(damage.damage_type()),
            stringify_character_state(damage.target()),
            damage.via().definition_id()
        )
    }
}
