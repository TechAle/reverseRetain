// Draft Rust port of the GTS VM/runtime plumbing
// (piovium/genius-invokation packages/core/src/gts + shared VM layer).
//
// Sources translated here:
//   - gts/vm.ts + gts/vm_impl/index.ts (re-export/root wiring, see plan)
//   - gts/vm_impl/variables.ts          (GtsVariableOptions / UsageVM)
//   - gts/vm_impl/entity_auxilary.ts    (option simple view models)
//   - gts/vm_impl/sub_id.ts             (SubIdPool)
//   - gts/vm_impl/reserved.ts           (RESERVED marker)
//   - shared `defineViewModel` / `attribute` runtime plumbing (reconstructed
//     from @gi-tcg/gts-runtime call sites; see GTS_PORT_PLAN.md)
//   - shared skill model base pieces from gts/vm_impl/skill.ts
//     (SkillModel, TriggeredSkillModel, InitiativeSkillModel); the full
//     view-model attribute parsers remain in gts_impl_skill.rs TODO.
//
// This file is a draft and is intentionally NOT wired into src/port/mod.rs.

#![allow(dead_code)]

use crate::port::enums::DiceType;
use crate::port::entity::{
    VariableConfig, VariableRecreateBehavior, USAGE_PER_ROUND_VARIABLE_NAMES,
};
use crate::port::state::{AnyState, GameState};
use crate::port::version::VersionInfo;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

// ---------------------------------------------------------------------------
// Errors (core/src/error.ts)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GtsError {
    Data(String),
    CoreInternal(String),
    PreviewAborted,
}

impl GtsError {
    pub fn data(message: impl Into<String>) -> Self {
        GtsError::Data(message.into())
    }
    pub fn internal(message: impl Into<String>) -> Self {
        GtsError::CoreInternal(message.into())
    }
}

impl fmt::Display for GtsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GtsError::Data(m) => write!(f, "GiTcgDataError: {m}"),
            GtsError::CoreInternal(m) => write!(f, "GiTcgCoreInternalError: {m}"),
            GtsError::PreviewAborted => write!(f, "GiTcgPreviewAbortedError"),
        }
    }
}

impl std::error::Error for GtsError {}

// ---------------------------------------------------------------------------
// Reserved marker (gts/vm_impl/reserved.ts)
// ---------------------------------------------------------------------------

/// Rust equivalent of `RESERVED: unique symbol` from reserved.ts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reserved;

/// Result of `getEntry()`: either a reserved marker or a concrete entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryResult<T> {
    Reserved,
    Value(T),
}

impl<T> EntryResult<T> {
    pub fn value(self) -> Option<T> {
        match self {
            EntryResult::Reserved => None,
            EntryResult::Value(v) => Some(v),
        }
    }
}

// ---------------------------------------------------------------------------
// Sub IDs (gts/vm_impl/sub_id.ts)
// ---------------------------------------------------------------------------

/// Global counter pool keyed by main definition id.
/// JS returns `mainId + 0.01 * counter` as a `number`; Rust keeps `f64` so
/// fractional sub-ids survive. Engine state currently stores `i64` ids, so
/// either migrate state ids to `f64`/newtype or map sub-ids separately.
#[derive(Debug, Default)]
pub struct SubIdPool {
    pool: HashMap<i64, u32>,
}

impl SubIdPool {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_sub_id(&mut self, main_id: i64) -> Result<f64, GtsError> {
        let counter = self.pool.get(&main_id).copied().unwrap_or(0) + 1;
        self.pool.insert(main_id, counter);
        if counter >= 100 {
            return Err(GtsError::data(format!(
                "Sub ID counter for {main_id} exceeded 100"
            )));
        }
        Ok(main_id as f64 + 0.01 * counter as f64)
    }

    pub fn reset(&mut self) {
        self.pool.clear();
    }
}

thread_local! {
    /// Mirror of the module-level `subIdPool` global in sub_id.ts.
    static GLOBAL_SUB_ID_POOL: RefCell<SubIdPool> = RefCell::new(SubIdPool::new());
}

pub fn get_sub_id(main_id: i64) -> Result<f64, GtsError> {
    GLOBAL_SUB_ID_POOL.with(|p| p.borrow_mut().get_sub_id(main_id))
}

pub fn reset_sub_id() {
    GLOBAL_SUB_ID_POOL.with(|p| p.borrow_mut().reset());
}

// ---------------------------------------------------------------------------
// Attribute view AST (replacement for @gi-tcg/gts-runtime runtime views)
// ---------------------------------------------------------------------------

/// One attribute call in a compiled GTS view, e.g.
/// `usage 1 { append 2; }` -> name="usage", positionals=[1],
/// block.attrs=[AttrCall{name:"append", positionals=[2]}].
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct AttrCall {
    pub name: String,
    pub positionals: Vec<serde_json::Value>,
    pub block: View,
    /// Compiled `~action` / callback payload attached by the GTS front end
    /// (TS closures). Not serialized; absent in raw declarative views.
    #[serde(skip)]
    pub operation: Option<GtsOp>,
    /// Compiled `replaceDescription` getter payload.
    #[serde(skip)]
    pub description_getter: Option<DescriptionDictionaryGetter>,
    /// Compiled `addTarget` / `target` query getter payload.
    #[serde(skip)]
    pub target_getter: Option<TargetGetter>,
    /// Compiled skill filter callback (`when` / `filter` attributes).
    #[serde(skip)]
    pub filter: Option<GtsFilter>,
}

/// A list of sibling attribute calls (the `subView` passed to `.parse()`).
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct View {
    pub attrs: Vec<AttrCall>,
}

impl View {
    pub fn new(attrs: Vec<AttrCall>) -> Self {
        Self { attrs }
    }
    pub fn iter(&self) -> impl Iterator<Item = &AttrCall> {
        self.attrs.iter()
    }
    pub fn find(&self, name: &str) -> Option<&AttrCall> {
        self.attrs.iter().find(|a| a.name == name)
    }
    pub fn contains(&self, name: &str) -> bool {
        self.find(name).is_some()
    }
    pub fn positionals(&self, name: &str) -> &[serde_json::Value] {
        self.find(name)
            .map(|a| a.positionals.as_slice())
            .unwrap_or(&[])
    }
}

pub fn arg_i64(value: &serde_json::Value) -> Option<i64> {
    value.as_i64().or_else(|| value.as_f64().map(|f| f as i64))
}

pub fn arg_f64(value: &serde_json::Value) -> Option<f64> {
    value.as_f64().or_else(|| value.as_i64().map(|i| i as f64))
}

pub fn arg_bool(value: &serde_json::Value) -> Option<bool> {
    value.as_bool()
}

pub fn arg_str(value: &serde_json::Value) -> Option<&str> {
    value.as_str()
}

/// Extract the compiled callback attached to a statement block (the GTS
/// front end places it on the block's `~action` attribute or the attribute
/// call itself). Falls back to a no-op until closures are lowered.
pub fn block_operation(view: &View) -> GtsOp {
    for attr in view.iter() {
        if attr.name == "~action" || attr.name == "action" || attr.name == "operation" {
            if let Some(op) = &attr.operation {
                return op.clone();
            }
        }
    }
    noop_op()
}

// ---------------------------------------------------------------------------
// Variables VM options (gts/vm_impl/variables.ts)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GtsAppendOptions {
    /// Maximum accumulated value when re-created; defaults to range upper bound.
    pub limit: Option<i32>,
    /// Accumulated value when re-created; defaults to initial value.
    pub value: Option<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GtsAppendSpec {
    Bool(bool),
    Number(i32),
    Object(GtsAppendOptions),
}

impl GtsAppendSpec {
    fn is_enabled(&self) -> bool {
        !matches!(self, GtsAppendSpec::Bool(false))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum GtsVariableRange {
    /// `range N` means `[0, N]`.
    Upper(i32),
    /// `range [min, max]`.
    MinMax(i32, i32),
}

/// `GtsVariableOptions` from variables.ts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GtsVariableOptions {
    pub append: Option<GtsAppendSpec>,
    pub force_overwrite: bool,
    pub range: Option<GtsVariableRange>,
    pub visible: Option<bool>,
}

/// `GtsUsageOptions` / `GtsUsageOrUsagePerRoundOptions`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GtsUsageOptions {
    pub variable: GtsVariableOptions,
    /// Defaults to `true`.
    pub auto_decrease: Option<bool>,
    /// Defaults to `true`.
    pub auto_dispose: Option<bool>,
    /// Positional option on `UsageVM.name`.
    pub name: Option<String>,
    /// `perRound` extension used by `setUsage`.
    pub per_round: bool,
}

impl GtsVariableOptions {
    /// Parse options from a simple view block. Best-effort mirror of
    /// `defineSimpleViewModel(..., { booleanSwitch: true, recursive: true })`.
    pub fn from_view(view: &View) -> Self {
        let mut out = GtsVariableOptions::default();
        for attr in &view.attrs {
            match attr.name.as_str() {
                "append" => {
                    let spec = if let Some(first) = attr.positionals.first() {
                        match first {
                            serde_json::Value::Bool(b) => GtsAppendSpec::Bool(*b),
                            v => match arg_i64(v) {
                                Some(n) => GtsAppendSpec::Number(n as i32),
                                None => GtsAppendSpec::Bool(true),
                            },
                        }
                    } else if !attr.block.attrs.is_empty() {
                        let mut opts = GtsAppendOptions::default();
                        for sub in &attr.block.attrs {
                            match sub.name.as_str() {
                                "limit" => {
                                    opts.limit = sub
                                        .positionals
                                        .first()
                                        .and_then(arg_i64)
                                        .map(|n| n as i32)
                                }
                                "value" => {
                                    opts.value = sub
                                        .positionals
                                        .first()
                                        .and_then(arg_i64)
                                        .map(|n| n as i32)
                                }
                                _ => {}
                            }
                        }
                        GtsAppendSpec::Object(opts)
                    } else {
                        GtsAppendSpec::Bool(true)
                    };
                    out.append = Some(spec);
                }
                "forceOverwrite" => {
                    out.force_overwrite = attr
                        .positionals
                        .first()
                        .and_then(arg_bool)
                        .unwrap_or(true);
                }
                "range" => {
                    if attr.positionals.len() >= 2 {
                        if let (Some(a), Some(b)) = (
                            arg_i64(&attr.positionals[0]),
                            arg_i64(&attr.positionals[1]),
                        ) {
                            out.range = Some(GtsVariableRange::MinMax(a as i32, b as i32));
                        }
                    } else if let Some(first) = attr.positionals.first() {
                        if let Some(arr) = first.as_array() {
                            if arr.len() >= 2 {
                                if let (Some(a), Some(b)) = (arg_i64(&arr[0]), arg_i64(&arr[1])) {
                                    out.range = Some(GtsVariableRange::MinMax(a as i32, b as i32));
                                }
                            }
                        } else if let Some(n) = arg_i64(first) {
                            out.range = Some(GtsVariableRange::Upper(n as i32));
                        }
                    }
                }
                "visible" => {
                    out.visible = Some(
                        attr.positionals
                            .first()
                            .and_then(arg_bool)
                            .unwrap_or(true),
                    );
                }
                _ => {}
            }
        }
        out
    }
}

impl GtsUsageOptions {
    pub fn from_view(view: &View) -> Self {
        let mut out = GtsUsageOptions {
            variable: GtsVariableOptions::from_view(view),
            ..Default::default()
        };
        for attr in &view.attrs {
            match attr.name.as_str() {
                "autoDecrease" => {
                    out.auto_decrease = Some(
                        attr.positionals
                            .first()
                            .and_then(arg_bool)
                            .unwrap_or(true),
                    );
                }
                "autoDispose" => {
                    out.auto_dispose = Some(
                        attr.positionals
                            .first()
                            .and_then(arg_bool)
                            .unwrap_or(true),
                    );
                }
                "name" => {
                    out.name = attr
                        .positionals
                        .first()
                        .and_then(arg_str)
                        .map(|s| s.to_string());
                }
                _ => {}
            }
        }
        out
    }
}

/// `createVariableConfig(initial, options)` from entity.ts.
/// Starts from `createVariable(initial, options.forceOverwrite)` and applies
/// range / append rules exactly as in TS.
pub fn create_variable_config(
    initial: i32,
    options: &GtsVariableOptions,
) -> Result<VariableConfig, GtsError> {
    // createVariable(initial, options.forceOverwrite):
    // lowerBound = -(2 ** 31), upperBound = 2 ** 31 - 1
    let mut lower_bound = DEFAULT_VARIABLE_LOWER_BOUND;
    let mut upper_bound = DEFAULT_VARIABLE_UPPER_BOUND;
    let mut recreate_behavior = if options.force_overwrite {
        VariableRecreateBehavior::Overwrite
    } else {
        VariableRecreateBehavior::Default
    };

    match &options.range {
        Some(GtsVariableRange::Upper(max)) => {
            lower_bound = 0;
            upper_bound = *max;
        }
        Some(GtsVariableRange::MinMax(min, max)) => {
            lower_bound = *min;
            upper_bound = *max;
        }
        None => {}
    }
    if lower_bound > upper_bound {
        return Err(GtsError::data("Variable range must have min <= max"));
    }

    if let Some(spec) = &options.append {
        if spec.is_enabled() {
            let (append_limit, append_value) = match spec {
                GtsAppendSpec::Bool(true) => (upper_bound, initial),
                GtsAppendSpec::Bool(false) => (0, 0),
                GtsAppendSpec::Number(limit) => (*limit, initial),
                GtsAppendSpec::Object(opts) => (
                    opts.limit.unwrap_or(upper_bound),
                    opts.value.unwrap_or(initial),
                ),
            };
            if append_limit > upper_bound {
                return Err(GtsError::data(
                    "Variable range upper bound must be >= append limit",
                ));
            }
            recreate_behavior = VariableRecreateBehavior::Append {
                append_limit,
                append_value,
            };
        }
    }

    Ok(VariableConfig {
        initial_value: initial,
        lower_bound,
        upper_bound,
        recreate_behavior,
    })
}

/// `DEFAULT_VARIABLE_UPPER_BOUND` from base/mutation.ts.
pub const DEFAULT_VARIABLE_UPPER_BOUND: i32 = i32::MAX;
/// `DEFAULT_VARIABLE_LOWER_BOUND` from base/mutation.ts.
pub const DEFAULT_VARIABLE_LOWER_BOUND: i32 = i32::MIN;

// ---------------------------------------------------------------------------
// Auxiliary simple VMs (gts/vm_impl/entity_auxilary.ts)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NightsoulOptions {
    pub variable: GtsVariableOptions,
    /// Whether exiting nightsoul blessing when nightsoul reaches 0.
    /// @default false
    pub auto_dispose: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlobalUsageOptions {
    pub variable: GtsVariableOptions,
    /// Whether `consumeUsage()` reaching 0 auto-disposes the entity.
    /// @default true
    pub auto_dispose: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrepareOptions {
    pub usage: Option<i32>,
    pub hint_count: Option<i32>,
    pub next_status: Option<u32>,
    pub next_status_create_opt: Option<serde_json::Value>,
}

impl PrepareOptions {
    /// The transpiled options object is lowered by the GTS front end; parse
    /// what a (simple, non-recursive) view can express until then.
    pub fn from_view(_view: &View) -> Self {
        Self::default()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FoodOptions {
    /// Only playable on injured characters.
    pub injured_only: Option<bool>,
    /// If set, do not attach Satiated.
    pub no_satiated: Option<bool>,
}

impl FoodOptions {
    pub fn from_view(view: &View) -> Self {
        let mut out = Self::default();
        for attr in &view.attrs {
            match attr.name.as_str() {
                "injuredOnly" => {
                    out.injured_only = Some(
                        attr.positionals
                            .first()
                            .and_then(arg_bool)
                            .unwrap_or(true),
                    )
                }
                "noSatiated" => {
                    out.no_satiated = Some(
                        attr.positionals
                            .first()
                            .and_then(arg_bool)
                            .unwrap_or(true),
                    )
                }
                _ => {}
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SatiatedFilter {
    /// Playable if there is a character without Satiated (default).
    ExistsNot,
    /// Playable only if all characters have no Satiated.
    AllNot,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CombatFoodOptions {
    pub satiated_filter: Option<SatiatedFilter>,
}

impl CombatFoodOptions {
    pub fn from_view(view: &View) -> Self {
        let mut out = Self::default();
        if let Some(arg) = view.find("satiatedFilter") {
            if let Some(s) = arg.positionals.first().and_then(arg_str) {
                out.satiated_filter = Some(match s {
                    "allNot" => SatiatedFilter::AllNot,
                    _ => SatiatedFilter::ExistsNot,
                });
            }
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TechniqueNightsoulOptions {
    /// Dispose associated nightsoulsBlessing when disposing self.
    /// @default true
    pub also_dispose_nightsouls_blessing: bool,
}

impl Default for TechniqueNightsoulOptions {
    fn default() -> Self {
        Self {
            also_dispose_nightsouls_blessing: true,
        }
    }
}

impl TechniqueNightsoulOptions {
    pub fn from_view(view: &View) -> Self {
        let mut out = Self::default();
        if let Some(arg) = view.find("alsoDisposeNightsoulsBlessing") {
            if let Some(b) = arg.positionals.first().and_then(arg_bool) {
                out.also_dispose_nightsouls_blessing = b;
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HintDynamicPreset {
    /// Convert once after an allied character/summon causes Swirl.
    Swirled,
    /// Convert once after an allied character takes Cryo/Hydro/Pyro/Electro damage.
    ChpeDamaged,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HintOptions {
    pub dynamic_preset: Option<HintDynamicPreset>,
}

impl HintOptions {
    pub fn from_view(view: &View) -> Self {
        let mut out = Self::default();
        if let Some(arg) = view.find("dynamicPreset") {
            if let Some(s) = arg.positionals.first().and_then(arg_str) {
                out.dynamic_preset = match s {
                    "swirled" => Some(HintDynamicPreset::Swirled),
                    "chpeDamaged" => Some(HintDynamicPreset::ChpeDamaged),
                    _ => None,
                };
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Skill context options & operation callbacks (base/skill.ts, skill_context.ts)
// ---------------------------------------------------------------------------

pub type GtsOp = Rc<dyn Fn(&mut dyn SkillContextHost)>;
pub type GtsFilter = Rc<dyn Fn(&dyn SkillContextHost) -> bool>;

pub fn noop_op() -> GtsOp {
    Rc::new(|_| {})
}

/// Minimal host interface corresponding to the `SkillContext` methods used by
/// the GTS VM models in this draft. The full runtime port will implement this
/// trait on the real `SkillContext`.
///
/// Event arguments are kept as JSON in the draft so that translated filter
/// closures can read/mutate fields without depending on all runtime event arg
/// classes being ported first.
pub trait SkillContextHost {
    fn raw_state(&self) -> &GameState;
    fn self_state(&self) -> AnyState;
    fn self_id(&self) -> f64;
    fn self_area_type(&self) -> &'static str;
    fn self_who(&self) -> u8;
    fn self_master_alive(&self) -> bool;
    fn self_master_id(&self) -> i64;
    fn event_target_is_active(&self) -> bool;
    fn state_by_id(&self, id: i64) -> Option<AnyState>;
    fn player_elements(&self) -> Vec<crate::port::enums::DamageType>;
    fn event_arg(&self) -> &serde_json::Value;
    fn event_arg_mut(&mut self) -> &mut serde_json::Value;

    fn get_variable(&self, prop: &str) -> i32;
    fn add_variable(&mut self, prop: &str, value: i32);
    fn set_variable(&mut self, prop: &str, value: i32);
    fn consume_usage(&mut self, count: i32);
    fn consume_usage_per_round(&mut self, count: i32);

    fn dispose(&mut self);
    fn dispose_target(&mut self, target_id: i64, direct: bool, reason: Option<&str>);
    fn use_skill(&mut self, skill_id: Option<u32>);
    fn character_status(&mut self, status_id: u32, target_id: i64);
    fn create_entity(
        &mut self,
        entity_type: &str,
        id: u32,
        who: u8,
        area: &str,
    ) -> Option<i64>;
    fn move_entity(
        &mut self,
        entity_id: i64,
        who: u8,
        area: &str,
        reason: &str,
    ) -> Option<i64>;
    fn emit_event(&mut self, name: &str, entity_id: i64);
    fn convert_dice(&mut self, dice_type: DiceType, count: i32);
    fn draw_cards(&mut self, entity_id: i64);
    fn discard(&mut self, entity_id: i64);
    fn equip(&mut self, equipment_id: i64, target_id: i64);
    fn query_by_id(&self, id: i64) -> bool;
    fn query_ids(&self, query: &str) -> Vec<i64>;
    fn abort_preview(&mut self) -> Result<(), GtsError>;

    /// Hook for the remaining `runtime/skill.ts` descriptor check
    /// (`detailedEventDictionary` / `customEventDescriptor`). Returns true
    /// until that module is ported.
    fn check_event_descriptor(
        &self,
        _event_name: &str,
        _caller_type: &str,
        _listen_to: ListenTo,
    ) -> bool {
        true
    }
}

/// `SkillContextOptions` from base/skill.ts.
#[derive(Clone, Default)]
pub struct SkillContextOptions {
    pub associated_extension_id: Option<u32>,
    pub gts_snippets: HashMap<String, GtsOp>,
}

impl SkillContextOptions {
    pub fn new() -> Self {
        Self::default()
    }

    /// `SkillContextOptions.fromExtId(extId)`.
    pub fn from_ext_id(ext_id: Option<u32>) -> Self {
        Self {
            associated_extension_id: ext_id,
            gts_snippets: HashMap::new(),
        }
    }
}

/// Wrapped callback produced by `SkillContext.wrapCallback(options, fn)`.
#[derive(Clone)]
pub struct WrappedSkillOperation {
    pub options: SkillContextOptions,
    pub run: GtsOp,
}

/// Wrapped filter callback produced by `SkillContext.wrapCallback`.
#[derive(Clone)]
pub struct WrappedSkillFilter {
    pub options: SkillContextOptions,
    pub run: GtsFilter,
}

/// `SkillContextOptions.wrapCallback` helper (the options are captured into the
/// closure and installed by the runtime before invoking it).
pub fn wrap_operation(options: &SkillContextOptions, operation: GtsOp) -> WrappedSkillOperation {
    WrappedSkillOperation {
        options: options.clone(),
        run: operation,
    }
}

pub fn wrap_filter(options: &SkillContextOptions, filter: GtsFilter) -> WrappedSkillFilter {
    WrappedSkillFilter {
        options: options.clone(),
        run: filter,
    }
}

// ---------------------------------------------------------------------------
// ListenTo (runtime/skill.ts)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListenTo {
    Myself,
    SameArea,
    SamePlayer,
    All,
}

impl ListenTo {
    pub fn as_str(&self) -> &'static str {
        match self {
            ListenTo::Myself => "myself",
            ListenTo::SameArea => "sameArea",
            ListenTo::SamePlayer => "samePlayer",
            ListenTo::All => "all",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "myself" => Some(ListenTo::Myself),
            "sameArea" => Some(ListenTo::SameArea),
            "samePlayer" => Some(ListenTo::SamePlayer),
            "all" => Some(ListenTo::All),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Skill definitions (base/skill.ts)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
            SkillType::Normal => "normal",
            SkillType::Elemental => "elemental",
            SkillType::Burst => "burst",
            SkillType::Technique => "technique",
            SkillType::PlayCard => "playCard",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum TriggerOn {
    Initiative,
    /// Detailed event name or custom event name string. (CustomEvent identity
    /// comparison is part of the remaining runtime/skill.ts port.)
    Event(String),
}

#[derive(Clone, Debug)]
pub struct InitiativeSkillEventArg {
    pub targets: Vec<AnyState>,
}

pub type TargetGetter = Rc<dyn Fn(&dyn SkillContextHost) -> Vec<AnyState>>;
pub type InitiativeTargetGetter =
    Rc<dyn Fn(&dyn SkillContextHost) -> Vec<InitiativeSkillEventArg>>;

/// `buildTargetGetter` from runtime/skill.ts: compose target queries
/// left-to-right; each getter selects the next target until all getters ran.
pub fn build_target_getter(getters: &[TargetGetter]) -> InitiativeTargetGetter {
    let getters: Rc<Vec<TargetGetter>> = Rc::new(getters.to_vec());
    Rc::new(move |ctx| {
        fn complete(
            getters: &[TargetGetter],
            ctx: &dyn SkillContextHost,
            targets: Vec<AnyState>,
        ) -> Vec<InitiativeSkillEventArg> {
            let index = targets.len();
            if index >= getters.len() {
                return vec![InitiativeSkillEventArg { targets }];
            }
            let mut out = Vec::new();
            for target in (getters[index])(ctx) {
                let mut next = targets.clone();
                next.push(target);
                out.extend(complete(getters, ctx, next));
            }
            out
        }
        complete(&getters, ctx, Vec::new())
    })
}

/// `normalizeCost` from utils.ts (merged requirement map). TODO: confirm
/// aliases when the full utils.ts port lands.
pub fn normalize_cost(cost: &HashMap<DiceType, i32>) -> HashMap<DiceType, i32> {
    cost.clone()
}

/// `costSize` from utils.ts: sum of all dice in a cost map.
pub fn cost_size(cost: &HashMap<DiceType, i32>) -> i32 {
    cost.values().copied().sum()
}

/// `diceCostSize` from utils.ts: sum excluding energy/legend/special energy.
pub fn dice_cost_size(cost: &HashMap<DiceType, i32>) -> i32 {
    cost.iter()
        .filter(|(ty, _)| {
            !matches!(
                ty,
                DiceType::Energy | DiceType::Legend | DiceType::SpecialEnergy
            )
        })
        .map(|(_, v)| *v)
        .sum()
}

#[derive(Clone)]
pub struct InitiativeSkillConfig {
    pub required_cost: HashMap<DiceType, i32>,
    pub computed_cost_size: i32,
    pub computed_dice_cost_size: i32,
    pub gain_energy: bool,
    pub should_fast: bool,
    pub always_charged: bool,
    pub always_plunging: bool,
    pub hidden: bool,
    pub omit_events: bool,
    pub get_target: InitiativeTargetGetter,
}

#[derive(Clone)]
pub struct SkillDefinition {
    pub id: f64,
    pub owner_type: String,
    pub skill_type: Option<SkillType>,
    /// `triggerOn`: "initiative" or detailed/custom event name.
    pub trigger_on: TriggerOn,
    pub initiative_skill_config: Option<InitiativeSkillConfig>,
    pub action: WrappedSkillOperation,
    pub filter: WrappedSkillFilter,
    pub usage_per_round_variable_name: Option<String>,
}

// ---------------------------------------------------------------------------
// SkillModel base (gts/vm_impl/skill.ts)
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct SkillModelBase {
    pub id: f64,
    pub version_info: Option<VersionInfo>,
    pub pre_operations: Vec<GtsOp>,
    pub action: GtsOp,
    pub post_operations: Vec<GtsOp>,
    /// Protected filters added by the model (e.g. TriggeredSkillModel).
    pub filters: Vec<GtsFilter>,
    /// Filters supplied by data (`when`/`filter` attributes).
    pub user_filters: Vec<GtsFilter>,
    pub context_options: SkillContextOptions,
}

impl SkillModelBase {
    pub fn new(context_options: SkillContextOptions) -> Self {
        Self {
            id: 0.0,
            version_info: None,
            pre_operations: Vec::new(),
            action: noop_op(),
            post_operations: Vec::new(),
            filters: Vec::new(),
            user_filters: Vec::new(),
            context_options,
        }
    }

    /// `buildAction`: preOperations, action, postOperations wrapped by
    /// `SkillContext.wrapCallback(contextOptions, ...)`.
    pub fn build_action(&self) -> WrappedSkillOperation {
        let mut operations = Vec::with_capacity(
            self.pre_operations.len() + 1 + self.post_operations.len(),
        );
        operations.extend(self.pre_operations.iter().cloned());
        operations.push(self.action.clone());
        operations.extend(self.post_operations.iter().cloned());
        let operations: Rc<Vec<GtsOp>> = Rc::new(operations);
        wrap_operation(
            &self.context_options,
            Rc::new(move |context| {
                for action in operations.iter() {
                    action(context);
                }
            }),
        )
    }

    /// `buildFilter`: model filters then user filters; all must return truthy.
    pub fn build_filter(&self) -> WrappedSkillFilter {
        let mut filters = Vec::with_capacity(self.filters.len() + self.user_filters.len());
        filters.extend(self.filters.iter().cloned());
        filters.extend(self.user_filters.iter().cloned());
        let filters: Rc<Vec<GtsFilter>> = Rc::new(filters);
        wrap_filter(
            &self.context_options,
            Rc::new(move |context| {
                for filter in filters.iter() {
                    if !filter(context) {
                        return false;
                    }
                }
                true
            }),
        )
    }
}

// ---------------------------------------------------------------------------
// TriggeredSkillModel (gts/vm_impl/skill.ts)
// ---------------------------------------------------------------------------

pub trait ICaller {
    fn caller_type(&self) -> &str;
    fn context_options(&self) -> &SkillContextOptions;
    /// Add a usage-related variable config to the caller.
    /// @returns variable name.
    fn set_usage(&mut self, count: i32, option: &GtsUsageOptions) -> Result<String, GtsError>;
}

#[derive(Clone, Debug)]
pub struct UsageOpt {
    pub name: String,
    pub auto_decrease: bool,
}

#[derive(Clone, Debug)]
pub struct UsagePerRoundOpt {
    pub name: String,
    pub auto_decrease: bool,
}

pub struct TriggeredSkillModel {
    pub bypass_defeated_filter: bool,
    pub as_skill_type: Option<SkillType>,
    pub caller_type: String,
    pub caller_context_options: SkillContextOptions,
    pub detailed_event_name: String,
    pub enable_hand_triggering: bool,
    pub enable_pile_triggering: bool,
    pub usage_opt: Option<UsageOpt>,
    pub usage_per_round_opt: Option<UsagePerRoundOpt>,
    pub listen_to: ListenTo,
    pub base: SkillModelBase,
}

impl TriggeredSkillModel {
    pub fn new(
        caller_type: &str,
        caller_context_options: SkillContextOptions,
        detailed_event_name: &str,
    ) -> Self {
        let mut context_options = caller_context_options.clone();
        context_options.associated_extension_id = caller_context_options.associated_extension_id;
        Self {
            bypass_defeated_filter: false,
            as_skill_type: None,
            caller_type: caller_type.to_string(),
            caller_context_options: caller_context_options.clone(),
            detailed_event_name: detailed_event_name.to_string(),
            // attachment & eventCard default to allowing hand/pile triggering.
            enable_hand_triggering: caller_type == "attachment" || caller_type == "eventCard",
            enable_pile_triggering: caller_type == "attachment",
            usage_opt: None,
            usage_per_round_opt: None,
            listen_to: ListenTo::SameArea,
            base: SkillModelBase::new(caller_context_options),
        }
    }

    pub fn set_usage<C: ICaller + ?Sized>(
        &mut self,
        caller: &mut C,
        count: i32,
        option: &GtsUsageOptions,
    ) -> Result<String, GtsError> {
        let per_round = option.per_round;
        let auto_decrease = option.auto_decrease.unwrap_or(true);
        let name = caller.set_usage(count, option)?;
        if per_round {
            if self.usage_per_round_opt.is_some() {
                return Err(GtsError::data(
                    "Cannot set usage per round multiple times for the same skill.",
                ));
            }
            self.usage_per_round_opt = Some(UsagePerRoundOpt {
                name: name.clone(),
                auto_decrease,
            });
        } else {
            if self.usage_opt.is_some() {
                return Err(GtsError::data(
                    "Cannot set usage multiple times for the same skill.",
                ));
            }
            self.usage_opt = Some(UsageOpt {
                name: name.clone(),
                auto_decrease,
            });
        }
        let filter_name = name.clone();
        self.base
            .user_filters
            .insert(0, Rc::new(move |c| c.get_variable(&filter_name) > 0));
        Ok(name)
    }

    /// `buildSkillDefinition` from skill.ts.
    pub fn build_skill_definition(&self) -> Result<SkillDefinition, GtsError> {
        let mut model = self.base.clone();

        // Usage auto-decrement post-operations.
        if let Some(opt) = &self.usage_per_round_opt {
            if opt.auto_decrease {
                model.post_operations.push(Rc::new(|c| {
                    c.consume_usage_per_round(1);
                }));
            }
        }
        if let Some(opt) = &self.usage_opt {
            if opt.auto_decrease {
                if opt.name == "usage" {
                    // Variable name "usage" may trigger c.dispose().
                    model.post_operations.push(Rc::new(|c| {
                        c.consume_usage(1);
                    }));
                } else {
                    let name = opt.name.clone();
                    model.post_operations.push(Rc::new(move |c| {
                        c.add_variable(&name, -1);
                    }));
                }
            }
        }

        // Default filters.
        let mut filters: Vec<GtsFilter> = Vec::new();
        let event_name = self.detailed_event_name.clone();
        if !matches!(
            self.detailed_event_name.as_str(),
            "selfDiscard" | "selfDispose" | "selfHandCardInserted"
        ) {
            filters.push(Rc::new(|c| c.self_area_type() != "removedEntities"));
        }
        if !self.enable_hand_triggering {
            filters.push(Rc::new(|c| c.self_area_type() != "hands"));
        }
        if !self.enable_pile_triggering {
            filters.push(Rc::new(|c| c.self_area_type() != "pile"));
        }
        if self.caller_type == "character"
            && self.detailed_event_name != "defeated"
            && !self.bypass_defeated_filter
        {
            filters.push(Rc::new(|c| c.get_variable("alive") != 0));
        }
        if (self.caller_type == "status" || self.caller_type == "equipment")
            && !self.bypass_defeated_filter
        {
            filters.push(Rc::new(|c| {
                if c.self_area_type() == "characters" {
                    c.self_master_alive()
                } else {
                    true
                }
            }));
        }

        // ListenTo/event descriptor filter. The actual descriptor body lives in
        // runtime/skill.ts and is a hook on SkillContextHost for now.
        let caller_type = self.caller_type.clone();
        let listen_to = self.listen_to;
        filters.push(Rc::new(move |c| {
            c.check_event_descriptor(&event_name, &caller_type, listen_to)
        }));

        // TriggeredSkillModel's own filters precede user filters.
        let mut combined = filters;
        combined.extend(model.filters.iter().cloned());
        model.filters = combined;

        Ok(SkillDefinition {
            id: model.id,
            owner_type: self.caller_type.clone(),
            skill_type: self.as_skill_type,
            trigger_on: TriggerOn::Event(self.detailed_event_name.clone()),
            initiative_skill_config: None,
            action: model.build_action(),
            filter: model.build_filter(),
            usage_per_round_variable_name: self
                .usage_per_round_opt
                .as_ref()
                .map(|o| o.name.clone()),
        })
    }
}

// ---------------------------------------------------------------------------
// InitiativeSkillModel (gts/vm_impl/skill.ts)
// ---------------------------------------------------------------------------

pub struct InitiativeSkillModel {
    pub base: SkillModelBase,
    pub owner_type: String,
    pub skill_type: Option<SkillType>,
    pub omit_events: bool,
    pub hidden: bool,
    pub gain_energy: bool,
    pub always_charged: bool,
    pub always_plunging: bool,
    pub target_getters: Vec<TargetGetter>,
    pub cost: HashMap<DiceType, i32>,
    pub should_fast_fn: Option<Rc<dyn Fn() -> bool>>,
}

impl InitiativeSkillModel {
    pub fn new(owner_type: &str, context_options: SkillContextOptions) -> Self {
        Self {
            base: SkillModelBase::new(context_options),
            owner_type: owner_type.to_string(),
            skill_type: None,
            omit_events: false,
            hidden: false,
            gain_energy: true,
            always_charged: false,
            always_plunging: false,
            target_getters: Vec::new(),
            cost: HashMap::new(),
            should_fast_fn: None,
        }
    }

    pub fn should_fast(&self) -> bool {
        self.should_fast_fn.as_ref().map(|f| f()).unwrap_or(false)
    }

    pub fn build_initiative_skill_config(&self) -> InitiativeSkillConfig {
        InitiativeSkillConfig {
            required_cost: normalize_cost(&self.cost),
            computed_cost_size: cost_size(&self.cost),
            computed_dice_cost_size: dice_cost_size(&self.cost),
            gain_energy: self.gain_energy,
            should_fast: self.should_fast(),
            always_charged: self.always_charged,
            always_plunging: self.always_plunging,
            hidden: self.hidden,
            omit_events: self.omit_events,
            get_target: build_target_getter(&self.target_getters),
        }
    }

    pub fn build_skill_definition(&self) -> SkillDefinition {
        SkillDefinition {
            id: self.base.id,
            owner_type: self.owner_type.clone(),
            skill_type: self.skill_type,
            trigger_on: TriggerOn::Initiative,
            initiative_skill_config: Some(self.build_initiative_skill_config()),
            action: self.base.build_action(),
            filter: self.base.build_filter(),
            usage_per_round_variable_name: None,
        }
    }

    // --- initiativeSkillAttributes (gts/vm_impl/skill.ts) ---

    /// `prepared`: hidden, omitEvents, no energy gain.
    pub fn attr_prepared(&mut self) {
        self.omit_events = true;
        self.gain_energy = false;
        self.hidden = true;
    }

    pub fn attr_hidden(&mut self) {
        self.hidden = true;
    }

    pub fn attr_no_energy(&mut self) {
        self.gain_energy = false;
    }

    pub fn attr_cost(&mut self, dice_type: DiceType, amount: i32) {
        self.cost.insert(dice_type, amount);
    }

    pub fn attr_force_plunging(&mut self) {
        self.always_plunging = true;
    }

    pub fn attr_add_target(&mut self, getter: TargetGetter) {
        self.target_getters.push(getter);
    }

    pub fn attr_filter(&mut self, filter: GtsFilter) {
        self.base.user_filters.push(filter);
    }

    pub fn attr_action(&mut self, operation: GtsOp) {
        self.base.action = operation;
    }
}

// ---------------------------------------------------------------------------
// Description dictionary (gts/vm_impl/entity.ts)
// ---------------------------------------------------------------------------

pub type DescriptionDictionaryKey = String;

/// `EntityDescriptionDictionaryGetter` from entity.ts. The third argument is
/// the associated extension state (`ext?.state` at runtime).
pub type DescriptionDictionaryGetter = Rc<
    dyn Fn(&GameState, &AnyState, Option<&serde_json::Value>) -> serde_json::Value,
>;

pub type DescriptionDictionary = HashMap<DescriptionDictionaryKey, DescriptionDictionaryGetter>;

/// `DEFAULT_ENTITY_VM_META` companion (compile-time meta in TS; useful runtime
/// defaults for Rust parsing).
pub const DEFAULT_ENTITY_TYPE: &str = "";

/// `USAGE_PER_ROUND_VARIABLE_NAMES` re-export helper used by entity getSkills.
pub fn usage_per_round_variable_name(index: usize) -> Option<&'static str> {
    USAGE_PER_ROUND_VARIABLE_NAMES.get(index).copied()
}
