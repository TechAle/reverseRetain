//! VM provider contract for the GTS runtime.
//!
//! The `@gi-tcg/gts-runtime` package is domain-agnostic; the GTS provider
//! (`packages/core/src/gts/vm.ts`, `vm_impl/*`) defines which root classes
//! (`character`, `skill`, `status`, ...) and attributes are accepted, and
//! which options drive variables, usages and snippets.
//!
//! This module ports the runtime-facing parts of that contract:
//! - typed/serde-serializable [`ProviderContract`] / [`ProviderClassContract`] /
//!   [`AttributeContract`] / [`SnippetContract`] descriptions;
//! - [`VariableContract`] / [`UsageContract`] wrappers over the draft option
//!   types in [`crate::port::draft::gts_vm`] (`GtsVariableOptions`,
//!   `GtsUsageOptions`, `create_variable_config`);
//! - snippet helpers on the draft `SkillContextOptions`
//!   (`defineSnippet` / `getSnippet` / `callSnippet`);
//! - [`official_provider_contract`] describing the `genius-invokation` root
//!   provider classes and attributes from `GTS_PORT_PLAN.md`.
//!
//! TODO(glue): the static parsers in `gts_impl_*.rs` currently dispatch on
//! `gts_vm::View` directly. They can consume this contract for validation,
//! documentation or code generation, while `json_view.rs` bridges their
//! `View` trees to the dynamic runtime in `view_model.rs`.

use crate::port::draft::gts_lang_runtime::view::View;
use crate::port::draft::gts_lang_runtime::view_model::RuntimeError;
use crate::port::draft::gts_vm::{
    create_variable_config, GtsError, GtsOp, GtsUsageOptions, GtsVariableOptions,
    SkillContextHost, SkillContextOptions,
};
use crate::port::entity::VariableConfig;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Provider schema contract
// ---------------------------------------------------------------------------

/// High-level kind of a GTS provider class.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProviderClassKind {
    Root,
    Character,
    Skill,
    Entity,
    Card,
    Attachment,
    Extension,
}

/// One attribute accepted by a provider class.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttributeContract {
    pub name: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unique_key: Option<String>,
    #[serde(default)]
    pub positional_min: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub positional_max: Option<usize>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub accepts_block: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub supports_binder: bool,
}

impl AttributeContract {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            required: false,
            unique_key: None,
            positional_min: 0,
            positional_max: Some(0),
            accepts_block: false,
            supports_binder: false,
        }
    }

    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    pub fn unique_key(mut self, key: impl Into<String>) -> Self {
        self.unique_key = Some(key.into());
        self
    }

    pub fn positionals(mut self, min: usize, max: Option<usize>) -> Self {
        self.positional_min = min;
        self.positional_max = max;
        self
    }

    pub fn block(mut self) -> Self {
        self.accepts_block = true;
        self
    }

    pub fn binder(mut self) -> Self {
        self.supports_binder = true;
        self
    }

    pub fn accepts_arity(&self, arity: usize) -> bool {
        arity >= self.positional_min
            && self
                .positional_max
                .map(|max| arity <= max)
                .unwrap_or(true)
    }
}

/// One root define class and its attribute table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderClassContract {
    pub name: String,
    pub kind: ProviderClassKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extends: Vec<String>,
    pub attributes: Vec<AttributeContract>,
}

impl ProviderClassContract {
    pub fn new(
        name: impl Into<String>,
        kind: ProviderClassKind,
        attributes: Vec<AttributeContract>,
    ) -> Self {
        Self {
            name: name.into(),
            kind,
            extends: Vec::new(),
            attributes,
        }
    }

    pub fn extends(mut self, parent: impl Into<String>) -> Self {
        self.extends.push(parent.into());
        self
    }

    pub fn attribute(&self, name: &str) -> Option<&AttributeContract> {
        self.attributes.iter().find(|attr| attr.name == name)
    }

    pub fn attribute_names(&self) -> impl Iterator<Item = &str> {
        self.attributes.iter().map(|attr| attr.name.as_str())
    }
}

/// Snippet registration contract (`defineSnippet <name>, <action>` stored in
/// `SkillContextOptions.gtsSnippets`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetContract {
    pub name: String,
    #[serde(default = "default_snippet_attribute")]
    pub attribute: String,
    #[serde(default = "default_true")]
    pub has_action: bool,
}

fn default_snippet_attribute() -> String {
    "defineSnippet".to_string()
}

fn default_true() -> bool {
    true
}

impl SnippetContract {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attribute: default_snippet_attribute(),
            has_action: true,
        }
    }
}

/// Complete provider contract: root classes, attributes and snippet contract.
///
/// `variables` / `usage` hold the runtime option models (which reference the
/// draft `gts_vm` option types and therefore are skipped in serde output).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderContract {
    pub root_class: String,
    pub classes: Vec<ProviderClassContract>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub snippets: Vec<SnippetContract>,
    #[serde(skip)]
    pub variables: VariablesContract,
    #[serde(skip)]
    pub usage: UsageContract,
}

impl Default for ProviderContract {
    fn default() -> Self {
        Self {
            root_class: "root".to_string(),
            classes: Vec::new(),
            snippets: Vec::new(),
            variables: VariablesContract::default(),
            usage: UsageContract::default(),
        }
    }
}

impl ProviderContract {
    pub fn new(root_class: impl Into<String>) -> Self {
        Self {
            root_class: root_class.into(),
            ..Self::default()
        }
    }

    pub fn with_class(mut self, class: ProviderClassContract) -> Self {
        if let Some(existing) = self
            .classes
            .iter_mut()
            .find(|existing| existing.name == class.name)
        {
            *existing = class;
        } else {
            self.classes.push(class);
        }
        self
    }

    pub fn with_snippet(mut self, snippet: SnippetContract) -> Self {
        self.snippets.push(snippet);
        self
    }

    /// Root define attribute/class lookup (e.g. `"character"`, `"skill"`).
    pub fn class(&self, name: &str) -> Option<&ProviderClassContract> {
        self.classes.iter().find(|class| class.name == name)
    }

    pub fn class_names(&self) -> impl Iterator<Item = &str> {
        self.classes.iter().map(|class| class.name.as_str())
    }

    /// Resolves an attribute through `extends` chains.
    pub fn attribute<'a>(
        &'a self,
        class_name: &str,
        attribute_name: &str,
    ) -> Option<&'a AttributeContract> {
        let mut visited = Vec::new();
        self.find_attribute(class_name, attribute_name, &mut visited)
    }

    fn find_attribute<'a>(
        &'a self,
        class_name: &str,
        attribute_name: &str,
        visited: &mut Vec<String>,
    ) -> Option<&'a AttributeContract> {
        if visited.iter().any(|name| name == class_name) {
            return None;
        }
        visited.push(class_name.to_string());
        let class = self.class(class_name)?;
        if let Some(attribute) = class.attribute(attribute_name) {
            return Some(attribute);
        }
        for parent in &class.extends {
            if let Some(attribute) = self.find_attribute(parent, attribute_name, visited) {
                return Some(attribute);
            }
        }
        None
    }

    /// Validates a root define `View` against the contract and returns the
    /// matched class. The root view must contain exactly one attribute whose
    /// name is a known provider class; every named attribute must be declared
    /// on that class (or an inherited class).
    pub fn validate_define_view<'a>(
        &'a self,
        view: &View,
    ) -> Result<&'a ProviderClassContract, RuntimeError> {
        let attributes = view.attributes();
        if attributes.len() != 1 {
            return Err(RuntimeError::InvalidAttribute(format!(
                "Expected a single root define attribute, found {}",
                attributes.len()
            )));
        }
        let root = &attributes[0];
        let class = self.class(&root.name).ok_or_else(|| {
            RuntimeError::InvalidAttribute(format!(
                "Unknown root define class \"{}\" in provider contract",
                root.name
            ))
        })?;
        if let Some(named) = &root.named {
            for attr in named.iter() {
                if self.attribute(&class.name, &attr.name).is_none() {
                    return Err(RuntimeError::InvalidAttribute(format!(
                        "Unknown attribute \"{}\" on provider class \"{}\"",
                        attr.name, class.name
                    )));
                }
            }
        }
        Ok(class)
    }

    /// Validates a root define `View` and also checks declared positional
    /// arities.
    pub fn validate_define_view_arities<'a>(
        &'a self,
        view: &View,
    ) -> Result<&'a ProviderClassContract, RuntimeError> {
        let class = self.validate_define_view(view)?;
        if let Some(root) = view.attributes().first() {
            if let Some(named) = &root.named {
                for attr in named.iter() {
                    if let Some(contract) = self.attribute(&class.name, &attr.name) {
                        let arity = attr.eval_positionals().len();
                        if !contract.accepts_arity(arity) {
                            return Err(RuntimeError::InvalidAttribute(format!(
                                "Attribute \"{}\" on class \"{}\" received {} positional(s)",
                                attr.name, class.name, arity
                            )));
                        }
                    }
                }
            }
        }
        Ok(class)
    }
}

// ---------------------------------------------------------------------------
// Variables / usage runtime contract
// ---------------------------------------------------------------------------

/// Typed view for `VariablesVM` / `UsageVM` variable options.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VariablesContract {
    pub options: GtsVariableOptions,
}

impl VariablesContract {
    pub fn new(options: GtsVariableOptions) -> Self {
        Self { options }
    }

    pub fn options(&self) -> &GtsVariableOptions {
        &self.options
    }

    /// `createVariableConfig(initial, options)` from `gts_vm.rs`.
    pub fn create_variable_config(&self, initial: i32) -> Result<VariableConfig, GtsError> {
        create_variable_config(initial, &self.options)
    }
}

/// Typed view for the `UsageVM` extension (`name`, `autoDecrease`,
/// `autoDispose`) plus the `perRound` flag.
#[derive(Clone, Debug, PartialEq)]
pub struct UsageContract {
    pub variable: VariablesContract,
    /// @default true
    pub auto_decrease: bool,
    /// @default true
    pub auto_dispose: bool,
    /// `UsageVM.name` positional option.
    pub name: Option<String>,
    /// `usage perRound, N` extension flag.
    pub per_round: bool,
}

impl Default for UsageContract {
    fn default() -> Self {
        Self {
            variable: VariablesContract::default(),
            auto_decrease: true,
            auto_dispose: true,
            name: None,
            per_round: false,
        }
    }
}

impl UsageContract {
    pub fn from_options(options: &GtsUsageOptions) -> Self {
        Self {
            variable: VariablesContract::new(options.variable.clone()),
            auto_decrease: options.auto_decrease.unwrap_or(true),
            auto_dispose: options.auto_dispose.unwrap_or(true),
            name: options.name.clone(),
            per_round: options.per_round,
        }
    }

    pub fn to_options(&self) -> GtsUsageOptions {
        GtsUsageOptions {
            variable: self.variable.options.clone(),
            auto_decrease: Some(self.auto_decrease),
            auto_dispose: Some(self.auto_dispose),
            name: self.name.clone(),
            per_round: self.per_round,
        }
    }

    /// Variable name used by `setUsage` / auto-decrement: explicit `name`
    /// positional or the default `"usage"` variable.
    pub fn effective_name(&self) -> &str {
        self.name.as_deref().unwrap_or("usage")
    }
}

// ---------------------------------------------------------------------------
// Snippet runtime helpers (SkillContextOptions.gtsSnippets)
// ---------------------------------------------------------------------------

/// `defineSnippet` / `contextOptions.gtsSnippets.set(name, operation)`.
pub fn define_snippet(options: &mut SkillContextOptions, name: impl Into<String>, operation: GtsOp) {
    options.gts_snippets.insert(name.into(), operation);
}

/// Looks up a snippet operation.
pub fn get_snippet<'a>(options: &'a SkillContextOptions, name: &str) -> Option<&'a GtsOp> {
    options.gts_snippets.get(name)
}

pub fn has_snippet(options: &SkillContextOptions, name: &str) -> bool {
    options.gts_snippets.contains_key(name)
}

/// `callSnippet(name, arg)` equivalent: invokes the stored snippet against the
/// skill context host. Returns `GiTcgDataError` when the snippet is missing
/// (matching the TS runtime error).
pub fn call_snippet(
    options: &SkillContextOptions,
    host: &mut dyn SkillContextHost,
    name: &str,
) -> Result<(), GtsError> {
    let snippet = options
        .gts_snippets
        .get(name)
        .ok_or_else(|| GtsError::data(format!("Snippet {name} not found")))?;
    snippet(host);
    Ok(())
}

/// `callSnippet` without a name (TS `callSnippet()` default snippet).
pub fn call_snippet_default(
    options: &SkillContextOptions,
    host: &mut dyn SkillContextHost,
) -> Result<(), GtsError> {
    call_snippet(options, host, "default")
}

// ---------------------------------------------------------------------------
// Official genius-invokation provider contract
// ---------------------------------------------------------------------------

fn entity_attributes() -> Vec<AttributeContract> {
    vec![
        AttributeContract::new("id")
            .required()
            .unique_key("id")
            .positionals(1, Some(1))
            .binder(),
        AttributeContract::new("reserved"),
        AttributeContract::new("associateExtension").positionals(1, Some(1)),
        AttributeContract::new("since")
            .unique_key("version")
            .positionals(1, Some(1)),
        AttributeContract::new("until")
            .unique_key("version")
            .positionals(1, Some(1)),
        AttributeContract::new("tags").positionals(0, None),
        AttributeContract::new("defineSnippet").positionals(2, Some(2)),
        AttributeContract::new("prepare").positionals(0, None).block(),
        AttributeContract::new("variable")
            .positionals(2, None)
            .block()
            .binder(),
        AttributeContract::new("usage")
            .positionals(1, Some(2))
            .block()
            .binder(),
        AttributeContract::new("nightsoulsBlessing").positionals(0, None).block(),
        AttributeContract::new("shield").positionals(0, Some(1)),
        AttributeContract::new("duration").positionals(1, Some(1)),
        AttributeContract::new("oneDuration").positionals(0, Some(0)),
        AttributeContract::new("replaceDescription")
            .positionals(1, Some(1))
            .binder(),
        AttributeContract::new("hint").positionals(1, Some(2)).block(),
        AttributeContract::new("conflictWith").positionals(1, None),
        AttributeContract::new("noDefaultDispose"),
        AttributeContract::new("on").positionals(1, Some(1)).block(),
        AttributeContract::new("once").positionals(0, None).block(),
        AttributeContract::new("~action").binder(),
    ]
}

fn card_attributes() -> Vec<AttributeContract> {
    vec![
        AttributeContract::new("undiscoverable"),
        AttributeContract::new("legend"),
        AttributeContract::new("disableTuning"),
        AttributeContract::new("on").positionals(1, Some(1)).block(),
        AttributeContract::new("talent").positionals(1, Some(1)),
        AttributeContract::new("food").positionals(1, Some(1)),
        AttributeContract::new("adventureSpot"),
        AttributeContract::new("elementalBlessing"),
        AttributeContract::new("weapon").positionals(1, Some(1)),
        AttributeContract::new("artifact").positionals(1, Some(1)),
        AttributeContract::new("technique").positionals(0, None).block(),
        AttributeContract::new("target").positionals(1, Some(1)),
        AttributeContract::new("nightsoul").positionals(0, None).block(),
        AttributeContract::new("skill").positionals(0, None).block(),
        AttributeContract::new("addCost").positionals(1, Some(2)),
        AttributeContract::new("deductCost").positionals(1, Some(2)),
        AttributeContract::new("changeCostType").positionals(2, Some(2)),
        AttributeContract::new("changeTuningTarget"),
        AttributeContract::new("makeEffectless"),
    ]
}

fn card_class_attributes() -> Vec<AttributeContract> {
    let mut attributes = entity_attributes();
    attributes.extend(card_attributes());
    attributes
}

fn skill_attributes() -> Vec<AttributeContract> {
    vec![
        AttributeContract::new("id")
            .required()
            .unique_key("id")
            .positionals(1, Some(1))
            .binder(),
        AttributeContract::new("reserved"),
        AttributeContract::new("skillType").positionals(1, Some(1)),
        AttributeContract::new("since")
            .unique_key("version")
            .positionals(1, Some(1)),
        AttributeContract::new("until")
            .unique_key("version")
            .positionals(1, Some(1)),
        AttributeContract::new("prepared"),
        AttributeContract::new("hidden"),
        AttributeContract::new("noEnergy"),
        AttributeContract::new("cost").positionals(2, None),
        AttributeContract::new("forcePlunging"),
        AttributeContract::new("addTarget").positionals(1, Some(1)),
        AttributeContract::new("filter").positionals(1, Some(1)),
        AttributeContract::new("~action").binder(),
        AttributeContract::new("enableHandTriggering"),
        AttributeContract::new("enablePileTriggering"),
        AttributeContract::new("listenTo").positionals(1, Some(1)),
        AttributeContract::new("when").positionals(1, Some(1)),
        AttributeContract::new("usage")
            .positionals(1, Some(2))
            .block()
            .binder(),
        AttributeContract::new("asSkillType").positionals(1, Some(1)),
        AttributeContract::new("bypassDefeatedFilter"),
        AttributeContract::new("defineSnippet").positionals(2, Some(2)),
    ]
}

/// Builds the official `genius-invokation` provider contract (the classes and
/// attributes exposed by `packages/core/src/gts/vm_impl/*` as summarized in
/// `GTS_PORT_PLAN.md` §3.1).
pub fn official_provider_contract() -> ProviderContract {
    ProviderContract::new("root")
        .with_class(ProviderClassContract::new(
            "character",
            ProviderClassKind::Character,
            vec![
                AttributeContract::new("id")
                    .required()
                    .unique_key("id")
                    .positionals(1, Some(1))
                    .binder(),
                AttributeContract::new("since")
                    .unique_key("version")
                    .positionals(1, Some(1)),
                AttributeContract::new("until")
                    .unique_key("version")
                    .positionals(1, Some(1)),
                AttributeContract::new("tags").positionals(0, None),
                AttributeContract::new("health").positionals(1, Some(1)),
                AttributeContract::new("energy").positionals(1, Some(1)),
                AttributeContract::new("skills").positionals(0, None),
                AttributeContract::new("associateNightsoul").positionals(1, Some(1)),
                AttributeContract::new("enabledLunarReactions").positionals(0, None),
                AttributeContract::new("specialEnergy").positionals(0, Some(2)),
            ],
        ))
        .with_class(ProviderClassContract::new(
            "skill",
            ProviderClassKind::Skill,
            skill_attributes(),
        ))
        .with_class(ProviderClassContract::new(
            "status",
            ProviderClassKind::Entity,
            entity_attributes(),
        ))
        .with_class(ProviderClassContract::new(
            "combatStatus",
            ProviderClassKind::Entity,
            entity_attributes(),
        ))
        .with_class(ProviderClassContract::new(
            "summon",
            ProviderClassKind::Entity,
            entity_attributes(),
        ))
        .with_class(ProviderClassContract::new(
            "support",
            ProviderClassKind::Card,
            card_class_attributes(),
        ))
        .with_class(ProviderClassContract::new(
            "equipment",
            ProviderClassKind::Card,
            card_class_attributes(),
        ))
        .with_class(ProviderClassContract::new(
            "eventCard",
            ProviderClassKind::Card,
            card_class_attributes(),
        ))
        .with_class(ProviderClassContract::new(
            "attachment",
            ProviderClassKind::Attachment,
            vec![
                AttributeContract::new("since")
                    .unique_key("version")
                    .positionals(1, Some(1)),
                AttributeContract::new("until")
                    .unique_key("version")
                    .positionals(1, Some(1)),
                AttributeContract::new("tags").positionals(0, None),
                AttributeContract::new("addCost").positionals(1, Some(2)),
                AttributeContract::new("deductCost").positionals(1, Some(2)),
                AttributeContract::new("changeCostType").positionals(2, Some(2)),
                AttributeContract::new("changeTuningTarget"),
                AttributeContract::new("makeEffectless"),
                AttributeContract::new("disableTuning"),
            ],
        ))
        .with_class(ProviderClassContract::new(
            "extension",
            ProviderClassKind::Extension,
            vec![
                AttributeContract::new("idHint")
                    .required()
                    .unique_key("id")
                    .positionals(1, Some(1)),
                AttributeContract::new("schema").positionals(1, Some(1)),
                AttributeContract::new("initialState").positionals(1, Some(1)),
                AttributeContract::new("description").positionals(1, Some(1)),
                AttributeContract::new("mutateWhen").positionals(1, Some(1)).block(),
            ],
        ))
        .with_snippet(SnippetContract::new("default"))
}
