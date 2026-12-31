// Draft Rust port of packages/core/src/gts/vm_impl/entity.ts
// (piovium/genius-invokation).
//
// Translates EntityModel + EntityViewModel attributes on top of the draft
// GTS VM layer in gts_vm.rs and existing ported definitions/enums in
// src/port/{entity,state,attachment,version}.rs.
//
// This file is a draft and is intentionally NOT wired into src/port/mod.rs.

#![allow(dead_code)]

use super::gts_vm::{
    arg_bool, arg_f64, arg_i64, arg_str, block_operation, create_variable_config, get_sub_id,
    DescriptionDictionary, DescriptionDictionaryGetter, EntryResult, GtsError, GtsOp,
    GtsUsageOptions, GtsVariableOptions, HintDynamicPreset, HintOptions, ICaller, ListenTo,
    NightsoulOptions, PrepareOptions, SkillContextOptions, SkillDefinition, TriggeredSkillModel,
    View, DEFAULT_VARIABLE_UPPER_BOUND,
};
use crate::port::attachment::{
    AttachmentDefinition, AttachmentModification,
};
use crate::port::entity::{
    ConflictWithConfig, EntityDefinition, VariableConfig, VariableConfigs,
    VariableRecreateBehavior, USAGE_PER_ROUND_VARIABLE_NAMES,
};
use crate::port::state::{AnyState, GameState};
use crate::port::version::{VersionInfo, VERSIONS};
use std::collections::HashMap;
use std::rc::Rc;

// ---------------------------------------------------------------------------
// Helper types
// ---------------------------------------------------------------------------

/// Parent model passed to nested constructors (`new EntityViewModel.parse(
/// subView, "character", model)` in skill.ts).
#[derive(Clone)]
pub struct ParentModel {
    pub id: f64,
    pub context_options: SkillContextOptions,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredUsageInfo {
    pub auto_dispose: bool,
    pub per_round: bool,
}

#[derive(Clone)]
pub enum ModificationEntry {
    Static(AttachmentModification),
    /// `(state, id) => AttachmentModification`.
    Dynamic(Rc<dyn Fn(&GameState, &AnyState) -> AttachmentModification>),
}

pub type ModificationGetter =
    Rc<dyn Fn(&GameState, &AnyState) -> Vec<AttachmentModification>>;

/// Entry emitted for `type === "entities"`.
#[derive(Clone)]
pub struct EntityEntry {
    /// Existing port definition. Note: `skill_ids` is filled with top-level ids
    /// only; fractional sub-skill ids live in `skills`.
    pub definition: EntityDefinition,
    pub version: VersionInfo,
    pub skills: Vec<SkillDefinition>,
    pub description_dictionary: DescriptionDictionary,
}

/// Entry emitted for `type === "attachment"`.
#[derive(Clone)]
pub struct AttachmentEntry {
    pub definition: AttachmentDefinition,
    pub version: VersionInfo,
    pub skills: Vec<SkillDefinition>,
    pub modifications: ModificationGetter,
    pub tags: Vec<String>,
    pub description_dictionary: DescriptionDictionary,
}

/// `CharacterPassiveSkillEntry` (from entity.ts `getEntry` character branch).
#[derive(Clone)]
pub struct CharacterPassiveSkillEntry {
    pub id: f64,
    pub version: VersionInfo,
    pub var_configs: VariableConfigs,
    pub skills: Vec<SkillDefinition>,
}

#[derive(Clone)]
pub enum GetEntryResult {
    CharacterPassiveSkill(CharacterPassiveSkillEntry),
    Attachment(AttachmentEntry),
    Entity(EntityEntry),
}

fn version_info_from(predicate: &str, version: &str) -> Result<VersionInfo, GtsError> {
    // Existing src/port/version.rs stores &'static str; resolve from VERSIONS.
    let known = VERSIONS
        .iter()
        .copied()
        .find(|v| *v == version)
        .ok_or_else(|| GtsError::data(format!("Unknown version {version}")))?;
    match predicate {
        "since" => Ok(VersionInfo::OfficialSince(known)),
        "until" => Ok(VersionInfo::OfficialUntil(known)),
        _ => Err(GtsError::data(format!("Unknown version predicate {predicate}"))),
    }
}

fn config_equal(a: &VariableConfig, b: &VariableConfig) -> bool {
    a.initial_value == b.initial_value
        && a.lower_bound == b.lower_bound
        && a.upper_bound == b.upper_bound
        && match (&a.recreate_behavior, &b.recreate_behavior) {
            (VariableRecreateBehavior::Default, VariableRecreateBehavior::Default) => true,
            (VariableRecreateBehavior::Overwrite, VariableRecreateBehavior::Overwrite) => true,
            (VariableRecreateBehavior::Keep, VariableRecreateBehavior::Keep) => true,
            (VariableRecreateBehavior::TakeMax, VariableRecreateBehavior::TakeMax) => true,
            (
                VariableRecreateBehavior::Append {
                    append_limit: al1,
                    append_value: av1,
                },
                VariableRecreateBehavior::Append {
                    append_limit: al2,
                    append_value: av2,
                },
            ) => al1 == al2 && av1 == av2,
            _ => false,
        }
}

fn swirled_element_from_reaction_name(reaction: &str) -> Option<&'static str> {
    match reaction {
        "Cryo Swirl" => Some("Cryo"),
        "Hydro Swirl" => Some("Hydro"),
        "Pyro Swirl" => Some("Pyro"),
        "Electro Swirl" => Some("Electro"),
        _ => None,
    }
}

fn hint_icon_i32(value: &serde_json::Value) -> i32 {
    if let Some(n) = arg_i64(value) {
        return n as i32;
    }
    if let Some(s) = arg_str(value) {
        // DamageType values are used as variable values in TS. Map to a stable
        // numeric counterpart until typings' numeric enum is ported.
        return match s {
            "Physical" => 0,
            "Cryo" => 1,
            "Hydro" => 2,
            "Pyro" => 3,
            "Electro" => 4,
            "Anemo" => 5,
            "Geo" => 6,
            "Dendro" => 7,
            "Piercing" => 8,
            "Heal" => 9,
            _ => 0,
        };
    }
    0
}

// ---------------------------------------------------------------------------
// EntityModel (entity.ts)
// ---------------------------------------------------------------------------

pub struct EntityModel {
    pub reserved: bool,
    pub usage_per_round_index: usize,
    pub id: f64,
    pub entity_type: String,
    pub tags: Vec<String>,
    pub version_info: Option<VersionInfo>,
    pub obtainable: bool,
    pub disable_tuning: bool,
    pub var_configs: VariableConfigs,
    pub declared_usages: HashMap<String, DeclaredUsageInfo>,
    pub skill_list: Vec<SkillDefinition>,
    pub dispose_when_usage_is_zero: bool,
    pub dispose_on_master_defeated: bool,
    pub conflict_with: Option<ConflictWithConfig>,
    pub visible_var_name: Option<String>,
    pub hint_text: Option<String>,
    pub description_dictionary: DescriptionDictionary,
    pub staged_operations: Vec<GtsOp>,
    pub context_options: SkillContextOptions,
    /// `Some` while this model is played by `AttachmentModel` (TS subclass
    /// overrides `getAttachmentModifications`).
    pub modifications: Option<Vec<ModificationEntry>>,
}

impl EntityModel {
    pub fn new(entity_type: &str, parent: Option<&ParentModel>) -> Self {
        let (id, context_options) = match parent {
            Some(parent) => (parent.id, parent.context_options.clone()),
            None => (0.0, SkillContextOptions::new()),
        };
        Self {
            reserved: false,
            usage_per_round_index: 0,
            id,
            entity_type: entity_type.to_string(),
            tags: Vec::new(),
            version_info: None,
            obtainable: true,
            disable_tuning: false,
            var_configs: HashMap::new(),
            declared_usages: HashMap::new(),
            skill_list: Vec::new(),
            dispose_when_usage_is_zero: false,
            dispose_on_master_defeated: entity_type == "status" || entity_type == "equipment",
            conflict_with: None,
            visible_var_name: None,
            hint_text: None,
            description_dictionary: HashMap::new(),
            staged_operations: Vec::new(),
            context_options,
            modifications: None,
        }
    }

    pub fn get_sub_id(&self) -> Result<f64, GtsError> {
        // Equivalent to sub_id.ts global pool; f64 keeps fractional part.
        get_sub_id(self.id as i64)
    }

    /// Returns all skills including implicit defeated dispose and roundEnd
    /// cleanup skills.
    pub fn get_skills(&mut self) -> Result<Vec<SkillDefinition>, GtsError> {
        if self.dispose_on_master_defeated {
            // Default defeated dispose skill (always bypasses defeated filter).
            let mut skill_model = TriggeredSkillModel::new(
                &self.entity_type,
                self.context_options.clone(),
                "defeated",
            );
            skill_model.base.id = self.get_sub_id()?;
            skill_model.base.action = Rc::new(|c| c.dispose());
            skill_model.bypass_defeated_filter = true;
            let def = skill_model.build_skill_definition()?;
            self.skill_list.insert(0, def);
        }

        // Clean-up roundEnd skill for usagePerRound variables / duration.
        let usage_per_round_names: Vec<String> = USAGE_PER_ROUND_VARIABLE_NAMES
            .iter()
            .filter(|name| self.var_configs.contains_key(**name))
            .map(|name| name.to_string())
            .collect();
        let has_duration = self.var_configs.contains_key("duration");
        let mut skills = self.skill_list.clone();
        if !usage_per_round_names.is_empty() || has_duration {
            let mut round_end_skill = TriggeredSkillModel::new(
                &self.entity_type,
                self.context_options.clone(),
                "roundEnd",
            );
            round_end_skill.base.id = self.get_sub_id()?;
            let initial_values: Vec<(String, i32)> = usage_per_round_names
                .iter()
                .filter_map(|prop| {
                    self.var_configs
                        .get(prop)
                        .map(|cfg| (prop.clone(), cfg.initial_value))
                })
                .collect();
            round_end_skill.base.action = Rc::new(move |c| {
                // Restore per-round usage counts.
                for (prop, initial) in &initial_values {
                    c.set_variable(prop, *initial);
                }
                // Decrease duration; dispose when reaching 0.
                if has_duration {
                    c.add_variable("duration", -1);
                    if c.get_variable("duration") <= 0 {
                        c.dispose();
                    }
                }
            });
            skills.push(round_end_skill.build_skill_definition()?);
        }
        Ok(skills)
    }

    fn get_attachment_modifications(&self) -> Result<ModificationGetter, GtsError> {
        let entries = self.modifications.clone().ok_or_else(|| {
            GtsError::internal("Unreachable; AttachmentModel should override this")
        })?;
        Ok(Rc::new(move |state, self_state| {
            entries
                .iter()
                .map(|entry| match entry {
                    ModificationEntry::Static(m) => m.clone(),
                    ModificationEntry::Dynamic(getter) => getter(state, self_state),
                })
                .collect()
        }))
    }

    pub fn get_entry(&mut self) -> Result<EntryResult<GetEntryResult>, GtsError> {
        if self.reserved {
            return Ok(EntryResult::Reserved);
        }
        let skills = self.get_skills()?;
        if self.entity_type == "character" {
            let version = self.version_info.clone().unwrap_or(VersionInfo::Unspecified);
            return Ok(EntryResult::Value(GetEntryResult::CharacterPassiveSkill(
                CharacterPassiveSkillEntry {
                    id: self.id,
                    version,
                    var_configs: self.var_configs.clone(),
                    skills,
                },
            )));
        }
        if self.entity_type == "attachment" {
            let version = self.version_info.clone().unwrap_or(VersionInfo::Unspecified);
            let modifications = self.get_attachment_modifications()?;
            let def = AttachmentDefinition {
                id: self.id as u32,
                name: String::new(),
                tags: self.tags.clone(),
                visible_var_name: self.visible_var_name.clone(),
                var_configs: self.var_configs.clone(),
                skill_ids: skills.iter().map(|s| s.id as u32).collect(),
            };
            return Ok(EntryResult::Value(GetEntryResult::Attachment(
                AttachmentEntry {
                    definition: def,
                    version,
                    skills,
                    modifications,
                    tags: self.tags.clone(),
                    description_dictionary: self.description_dictionary.clone(),
                },
            )));
        }
        let version = self.version_info.clone().unwrap_or(VersionInfo::Unspecified);
        let definition = EntityDefinition {
            entity_type: self.entity_type.clone(),
            id: self.id as u32,
            name: String::new(),
            obtainable: self.obtainable,
            visible_var_name: self.visible_var_name.clone(),
            tags: self.tags.clone(),
            hint_text: self.hint_text.clone(),
            disable_tuning: self.disable_tuning,
            var_configs: self.var_configs.clone(),
            dispose_when_usage_is_zero: self.dispose_when_usage_is_zero,
            dispose_on_master_defeated: self.dispose_on_master_defeated,
            conflict_with: self.conflict_with.clone(),
            skill_ids: skills.iter().map(|s| s.id as u32).collect(),
        };
        Ok(EntryResult::Value(GetEntryResult::Entity(EntityEntry {
            definition,
            version,
            skills,
            description_dictionary: self.description_dictionary.clone(),
        })))
    }

    fn set_variable_impl(
        &mut self,
        name: &str,
        init_value: i32,
        option: &GtsVariableOptions,
    ) -> Result<(), GtsError> {
        let var_config = create_variable_config(init_value, option)?;
        if self.var_configs.contains_key(name) {
            return Err(GtsError::data(format!(
                "Variable {name} already exists in entity {} ({})",
                self.id, self.entity_type
            )));
        }
        self.var_configs.insert(name.to_string(), var_config);
        if option.visible != Some(false) {
            self.visible_var_name = Some(name.to_string());
        }
        Ok(())
    }

    pub fn set_variable(
        &mut self,
        name: &str,
        init_value: i32,
        option: &GtsVariableOptions,
    ) -> Result<(), GtsError> {
        self.set_variable_impl(name, init_value, option)
    }

    /// `setUsage(count, option)`: returns the variable name used.
    pub fn set_usage(
        &mut self,
        count: i32,
        option: &GtsUsageOptions,
    ) -> Result<String, GtsError> {
        let per_round = option.per_round;
        let name: String = if let Some(name) = &option.name {
            name.clone()
        } else if self.entity_type == "character" {
            return Err(GtsError::data(
                "You must explicitly set the name of usage when defining passive skill. Be careful that different passive skill should have distinct usage name.",
            ));
        } else if per_round {
            if self.usage_per_round_index >= USAGE_PER_ROUND_VARIABLE_NAMES.len() {
                return Err(GtsError::internal(format!(
                    "Cannot specify more than {} usagePerRound.",
                    USAGE_PER_ROUND_VARIABLE_NAMES.len()
                )));
            }
            let name =
                USAGE_PER_ROUND_VARIABLE_NAMES[self.usage_per_round_index].to_string();
            self.usage_per_round_index += 1;
            name
        } else {
            "usage".to_string()
        };

        // Note: TS optionally warns when `autoDispose` is passed for a
        // non-per-round, non-default-named usage. No console in Rust.

        let auto_dispose = name == "usage" && option.auto_dispose != Some(false);
        if auto_dispose {
            if self.entity_type == "character" || self.entity_type == "attachment" {
                return Err(GtsError::data(format!(
                    "{} cannot be autoDisposed by usage reaching 0.",
                    self.entity_type
                )));
            }
            self.dispose_when_usage_is_zero = true;
        }

        let incoming_decl_info = DeclaredUsageInfo {
            per_round,
            auto_dispose,
        };
        let incoming_config = create_variable_config(count, &option.variable)?;
        if let Some(existing_config) = self.var_configs.get(&name) {
            let existing_decl_info = self.declared_usages.get(&name).cloned();
            let same_config = config_equal(existing_config, &incoming_config);
            let same_decl = existing_decl_info.as_ref() == Some(&incoming_decl_info);
            if same_config && same_decl {
                return Ok(name); // duplicateGuard -> "ignore"
            }
            return Err(GtsError::data(format!(
                "Incompatible usage \"{name}\" specified in entity {} ({})",
                self.id, self.entity_type
            )));
        }
        self.var_configs.insert(name.clone(), incoming_config);
        if option.variable.visible != Some(false) {
            self.visible_var_name = Some(name.clone());
        }
        self.declared_usages.insert(name.clone(), incoming_decl_info);
        Ok(name)
    }
}

impl ICaller for EntityModel {
    fn caller_type(&self) -> &str {
        &self.entity_type
    }
    fn context_options(&self) -> &SkillContextOptions {
        &self.context_options
    }
    fn set_usage(&mut self, count: i32, option: &GtsUsageOptions) -> Result<String, GtsError> {
        EntityModel::set_usage(self, count, option)
    }
}

// ---------------------------------------------------------------------------
// EntityViewModel attributes (entity.ts)
// ---------------------------------------------------------------------------

pub struct EntityViewModel;

impl EntityViewModel {
    /// Parse the attributes of a `define <type> { ... }` block.
    /// `parent` is present when parsed as a passive skill (`skillType passive`
    /// nests an EntityViewModel with type "character").
    pub fn parse(
        view: &View,
        entity_type: &str,
        parent: Option<&ParentModel>,
    ) -> Result<EntityModel, GtsError> {
        let mut model = EntityModel::new(entity_type, parent);
        for attr in view.iter() {
            Self::apply_attribute(&mut model, attr)?;
        }
        Ok(model)
    }

    /// Apply one entity attribute to an existing model (shared with card VMs).
    pub fn apply_attribute(
        model: &mut EntityModel,
        attr: &super::gts_vm::AttrCall,
    ) -> Result<(), GtsError> {
        match attr.name.as_str() {
                "id" => {
                    let id = attr
                        .positionals
                        .first()
                        .and_then(arg_f64)
                        .ok_or_else(|| GtsError::data("id attribute requires number"))?;
                    model.id = id;
                }
                "reserved" => {
                    model.reserved = true;
                }
                "associateExtension" => {
                    if let Some(id) = attr.positionals.first().and_then(arg_i64) {
                        model.context_options.associated_extension_id = Some(id as u32);
                    }
                }
                "since" => {
                    let v = attr.positionals.first().and_then(arg_str).unwrap_or("");
                    model.version_info = Some(version_info_from("since", v)?);
                }
                "until" => {
                    let v = attr.positionals.first().and_then(arg_str).unwrap_or("");
                    model.version_info = Some(version_info_from("until", v)?);
                }
                "tags" => {
                    for tag in &attr.positionals {
                        if let Some(s) = arg_str(tag) {
                            model.tags.push(s.to_string());
                        }
                    }
                }
                "defineSnippet" => {
                    let name = match attr.positionals.len() {
                        0 => "default".to_string(),
                        1 => attr
                            .positionals
                            .first()
                            .and_then(arg_str)
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| "default".to_string()),
                        _ => attr
                            .positionals
                            .first()
                            .and_then(arg_str)
                            .unwrap_or("default")
                            .to_string(),
                    };
                    let snippet_action: GtsOp = attr
                        .operation
                        .clone()
                        .unwrap_or_else(|| block_operation(&attr.block));
                    model.context_options.gts_snippets.insert(name, snippet_action);
                }
                "prepare" => {
                    Self::apply_prepare(model, attr)?;
                }
                "variable" => {
                    let name = attr
                        .positionals
                        .first()
                        .and_then(arg_str)
                        .ok_or_else(|| GtsError::data("variable requires name"))?
                        .to_string();
                    let init = attr
                        .positionals
                        .get(1)
                        .and_then(arg_i64)
                        .unwrap_or(0) as i32;
                    let options = GtsVariableOptions::from_view(&attr.block);
                    model.set_variable(&name, init, &options)?;
                }
                "usage" => {
                    let count = attr
                        .positionals
                        .first()
                        .and_then(arg_i64)
                        .unwrap_or(0) as i32;
                    let mut options = GtsUsageOptions::from_view(&attr.block);
                    options.per_round = false;
                    model.set_usage(count, &options)?;
                    if options.auto_dispose != Some(false) {
                        model.dispose_when_usage_is_zero = true;
                    }
                }
                "nightsoulsBlessing" => {
                    Self::apply_nightsouls_blessing(model, attr)?;
                }
                "shield" => {
                    Self::apply_shield(model, attr)?;
                }
                "duration" => {
                    let value = attr
                        .positionals
                        .first()
                        .and_then(arg_i64)
                        .unwrap_or(1) as i32;
                    let options = GtsVariableOptions::from_view(&attr.block);
                    model.set_variable("duration", value, &options)?;
                }
                "oneDuration" => {
                    let mut options = GtsVariableOptions::from_view(&attr.block);
                    options.visible = Some(false);
                    model.set_variable("duration", 1, &options)?;
                }
                "replaceDescription" => {
                    let key = attr
                        .positionals
                        .first()
                        .and_then(arg_str)
                        .ok_or_else(|| GtsError::data("replaceDescription requires key"))?
                        .to_string();
                    if model.description_dictionary.contains_key(&key) {
                        return Err(GtsError::data(format!(
                            "Description key {key} already exists"
                        )));
                    }
                    let getter: DescriptionDictionaryGetter = attr
                        .description_getter
                        .clone()
                        .unwrap_or_else(|| Rc::new(|_st, _self, _ext| serde_json::Value::Null));
                    model.description_dictionary.insert(key, getter);
                }
                "hint" => {
                    Self::apply_hint(model, attr)?;
                }
                "conflictWith" => {
                    let cross_character = attr
                        .positionals
                        .first()
                        .and_then(arg_str)
                        .map(|s| s == "crossCharacter")
                        .unwrap_or(false);
                    let ids_start = if cross_character { 1 } else { 0 };
                    let mut ids = vec![model.id as u32];
                    for v in attr.positionals.iter().skip(ids_start) {
                        if let Some(id) = arg_i64(v) {
                            ids.push(id as u32);
                        }
                    }
                    model.conflict_with = Some(ConflictWithConfig {
                        ids,
                        cross_character,
                    });
                }
                "noDefaultDispose" => {
                    model.dispose_on_master_defeated = false;
                }
                "on" => {
                    Self::apply_on(model, attr, false)?;
                }
                "once" => {
                    Self::apply_on(model, attr, true)?;
                }
                _ => {
                    // Unknown/option attributes are handled by sub-view parsers
                    // and the GTS front end; ignore here for forward compat.
                }
        }
        Ok(())
    }

    fn apply_prepare(
        model: &mut EntityModel,
        attr: &super::gts_vm::AttrCall,
    ) -> Result<(), GtsError> {
        let options = PrepareOptions::from_view(&attr.block);
        let skill_id: Option<u32> = attr.positionals.first().and_then(arg_i64).map(|n| n as u32);
        model.tags.push("preparingSkill".to_string());

        // replaceActionBySkill triggered skill, carrying the usage variable.
        let mut replace_skill = TriggeredSkillModel::new(
            &model.entity_type,
            model.context_options.clone(),
            "replaceActionBySkill",
        );
        replace_skill.base.id = model.get_sub_id()?;
        let usage_option = GtsUsageOptions {
            variable: GtsVariableOptions {
                visible: Some(options.usage.is_some()),
                ..Default::default()
            },
            per_round: false,
            ..Default::default()
        };
        replace_skill.set_usage(model, options.usage.unwrap_or(1), &usage_option)?;
        if let Some(hint_count) = options.hint_count {
            model.set_variable(
                "hintCount",
                hint_count,
                &GtsVariableOptions {
                    visible: Some(false),
                    ..Default::default()
                },
            )?;
        }
        let next_status = options.next_status;
        let next_status_create_opt = options.next_status_create_opt.clone();
        let skill_id_for_action = skill_id;
        replace_skill.base.action = Rc::new(move |c| {
            let master = c.self_master_id();
            if let Some(status) = next_status {
                // TODO: pass nextStatusCreateOpt into the full create primitive.
                let _ = &next_status_create_opt;
                c.character_status(status, master);
            }
            c.use_skill(skill_id_for_action);
        });

        // switchActive triggered skill: dispose when master switches away.
        let mut switch_skill = TriggeredSkillModel::new(
            &model.entity_type,
            model.context_options.clone(),
            "switchActive",
        );
        switch_skill.base.id = model.get_sub_id()?;
        switch_skill.base.user_filters.push(Rc::new(|c| {
            let from_id = c
                .event_arg()
                .get("switchInfo")
                .and_then(|v| v.get("from"))
                .and_then(|v| v.get("id"))
                .and_then(arg_i64);
            from_id == Some(c.self_master_id())
        }));
        switch_skill.base.action = Rc::new(|c| c.dispose());

        model
            .skill_list
            .push(replace_skill.build_skill_definition()?);
        model
            .skill_list
            .push(switch_skill.build_skill_definition()?);
        Ok(())
    }

    fn apply_nightsouls_blessing(
        model: &mut EntityModel,
        attr: &super::gts_vm::AttrCall,
    ) -> Result<(), GtsError> {
        let count = attr
            .positionals
            .first()
            .and_then(arg_i64)
            .unwrap_or(0) as i32;
        let nightsoul_options = NightsoulOptions {
            variable: GtsVariableOptions::from_view(&attr.block),
            auto_dispose: attr
                .block
                .positionals("autoDispose")
                .first()
                .and_then(arg_bool),
        };
        model.tags.push("nightsoulsBlessing".to_string());
        // setVariable("nightsoul", 0, { append: true, range: count, ...options })
        let merged = GtsVariableOptions {
            append: Some(super::gts_vm::GtsAppendSpec::Bool(true)),
            range: Some(super::gts_vm::GtsVariableRange::Upper(count)),
            ..nightsoul_options.variable.clone()
        };
        model.set_variable("nightsoul", 0, &merged)?;
        if nightsoul_options.auto_dispose == Some(true) {
            let mut dispose_skill = TriggeredSkillModel::new(
                &model.entity_type,
                model.context_options.clone(),
                "beforeAction",
            );
            dispose_skill.base.id = model.get_sub_id()?;
            dispose_skill.base.user_filters.push(Rc::new(|c| {
                c.get_variable("nightsoul") <= 0
            }));
            dispose_skill.listen_to = ListenTo::All;
            dispose_skill.base.action = Rc::new(|c| c.dispose());
            model
                .skill_list
                .push(dispose_skill.build_skill_definition()?);
        }
        Ok(())
    }

    fn apply_shield(
        model: &mut EntityModel,
        attr: &super::gts_vm::AttrCall,
    ) -> Result<(), GtsError> {
        let count = attr
            .positionals
            .first()
            .and_then(arg_i64)
            .unwrap_or(0) as i32;
        let max: i32 = match attr.positionals.get(1) {
            Some(serde_json::Value::String(s)) if s == "open" => DEFAULT_VARIABLE_UPPER_BOUND,
            Some(v) => arg_i64(v).unwrap_or(count as i64) as i32,
            None => count,
        };
        model.tags.push("shield".to_string());
        model.set_variable(
            "shield",
            count,
            &GtsVariableOptions {
                append: Some(super::gts_vm::GtsAppendSpec::Number(max)),
                ..Default::default()
            },
        )?;
        let mut decrease_skill = TriggeredSkillModel::new(
            &model.entity_type,
            model.context_options.clone(),
            "decreaseDamaged",
        );
        decrease_skill.base.id = model.get_sub_id()?;
        decrease_skill.base.user_filters.push(Rc::new(|c| {
            if c.self_area_type() == "combatStatuses" {
                // Combat-status shield only applies to the active character.
                c.event_target_is_active()
            } else {
                true
            }
        }));
        decrease_skill.base.action = Rc::new(|c| {
            let shield = c.get_variable("shield");
            let current_value = c
                .event_arg()
                .get("value")
                .and_then(arg_i64)
                .unwrap_or(0) as i32;
            let decreased = shield.min(current_value);
            if let Some(obj) = c.event_arg_mut().as_object_mut() {
                obj.insert(
                    "value".to_string(),
                    serde_json::json!(current_value - decreased),
                );
            }
            c.add_variable("shield", -decreased);
            if shield <= current_value {
                c.dispose();
            }
        });
        model
            .skill_list
            .push(decrease_skill.build_skill_definition()?);
        Ok(())
    }

    fn apply_hint(
        model: &mut EntityModel,
        attr: &super::gts_vm::AttrCall,
    ) -> Result<(), GtsError> {
        let icon = attr
            .positionals
            .first()
            .map(hint_icon_i32)
            .unwrap_or(0);
        let hint_options = HintOptions::from_view(&attr.block);
        match hint_options.dynamic_preset {
            Some(HintDynamicPreset::Swirled) => {
                let mut deal_dmg_skill = TriggeredSkillModel::new(
                    &model.entity_type,
                    model.context_options.clone(),
                    "dealDamage",
                );
                deal_dmg_skill.base.id = model.get_sub_id()?;
                deal_dmg_skill.base.user_filters.push(Rc::new(|c| {
                    c.event_arg()
                        .get("damages")
                        .and_then(|d| d.as_array())
                        .map(|damages| {
                            damages.iter().any(|dmg| {
                                let swirled = dmg
                                    .get("reaction")
                                    .and_then(arg_str)
                                    .and_then(swirled_element_from_reaction_name);
                                let source_type = dmg
                                    .get("source")
                                    .and_then(|s| s.get("definition"))
                                    .and_then(|d| d.get("type"))
                                    .and_then(arg_str);
                                swirled.is_some()
                                    && matches!(source_type, Some("character") | Some("summon"))
                            })
                        })
                        .unwrap_or(false)
                }));
                deal_dmg_skill.set_usage(
                    model,
                    1,
                    &GtsUsageOptions {
                        name: Some("swirledUsage".to_string()),
                        variable: GtsVariableOptions {
                            visible: Some(false),
                            ..Default::default()
                        },
                        per_round: false,
                        ..Default::default()
                    },
                )?;
                deal_dmg_skill.base.action = Rc::new(|c| {
                    if let Some(damages) = c
                        .event_arg()
                        .get("damages")
                        .and_then(|d| d.as_array())
                    {
                        if let Some(dmg) = damages.iter().find(|dmg| {
                            let swirled = dmg
                                .get("reaction")
                                .and_then(arg_str)
                                .and_then(swirled_element_from_reaction_name);
                            let source_type = dmg
                                .get("source")
                                .and_then(|s| s.get("definition"))
                                .and_then(|d| d.get("type"))
                                .and_then(arg_str);
                            swirled.is_some()
                                && matches!(source_type, Some("character") | Some("summon"))
                        }) {
                            if let Some(reaction) = dmg.get("reaction").and_then(arg_str) {
                                if let Some(element) =
                                    swirled_element_from_reaction_name(reaction)
                                {
                                    c.set_variable("hintIcon", hint_icon_i32(
                                        &serde_json::json!(element),
                                    ));
                                }
                            }
                        }
                    }
                });
                model
                    .skill_list
                    .push(deal_dmg_skill.build_skill_definition()?);
            }
            Some(HintDynamicPreset::ChpeDamaged) => {
                let mut on_dmg_skill = TriggeredSkillModel::new(
                    &model.entity_type,
                    model.context_options.clone(),
                    "damaged",
                );
                on_dmg_skill.base.id = model.get_sub_id()?;
                on_dmg_skill.base.user_filters.push(Rc::new(|c| {
                    c.event_arg()
                        .get("firstSwirlableType")
                        .map(|v| !v.is_null())
                        .unwrap_or(false)
                }));
                on_dmg_skill.set_usage(
                    model,
                    1,
                    &GtsUsageOptions {
                        name: Some("chpeDamagedUsage".to_string()),
                        variable: GtsVariableOptions {
                            visible: Some(false),
                            ..Default::default()
                        },
                        per_round: false,
                        ..Default::default()
                    },
                )?;
                on_dmg_skill.base.action = Rc::new(|c| {
                    if let Some(v) = c.event_arg().get("firstSwirlableType") {
                        let icon = hint_icon_i32(v);
                        c.set_variable("hintIcon", icon);
                    }
                });
                model
                    .skill_list
                    .push(on_dmg_skill.build_skill_definition()?);
            }
            None => {}
        }

        model.set_variable(
            "hintIcon",
            icon,
            &GtsVariableOptions {
                force_overwrite: true,
                visible: Some(false),
                ..Default::default()
            },
        )?;

        // text may be a string | number | description getter.
        if let Some(getter) = attr.description_getter.clone() {
            let hint_replacement = "[GCG_TOKEN_HINT_TEXT]".to_string();
            model.hint_text = Some(format!("${{{hint_replacement}}}"));
            if model.description_dictionary.contains_key(&hint_replacement) {
                return Err(GtsError::data(format!(
                    "Description key {hint_replacement} already exists"
                )));
            }
            model
                .description_dictionary
                .insert(hint_replacement, getter);
        } else if let Some(text) = attr.positionals.get(1) {
            model.hint_text = match text {
                serde_json::Value::Number(n) => Some(n.to_string()),
                serde_json::Value::String(s) => Some(s.clone()),
                serde_json::Value::Null => None,
                _ => None,
            };
        }
        Ok(())
    }

    /// Shared `on`/`once` attribute handler. Card view models call this for
    /// inherited entity `on` handling (except EventCard's overrides).
    pub fn apply_on(
        model: &mut EntityModel,
        attr: &super::gts_vm::AttrCall,
        once: bool,
    ) -> Result<(), GtsError> {
        let event_name = attr
            .positionals
            .first()
            .and_then(arg_str)
            .ok_or_else(|| GtsError::data("on attribute requires event name"))?
            .to_string();

        if event_name == "staged" {
            let staged_action: GtsOp = attr
                .operation
                .clone()
                .unwrap_or_else(|| block_operation(&attr.block));
            model.staged_operations.push(staged_action);
            return Ok(());
        }
        if event_name == "selfEnter"
            && !matches!(model.entity_type.as_str(), "status" | "combatStatus" | "summon")
        {
            return Err(GtsError::data(
                "Only status, combatStatus, and summon can have `selfEnter` handling. For support and equipment, use `on staged { ... };` instead.",
            ));
        }
        if event_name == "selfActivated" && model.entity_type != "character" {
            return Err(GtsError::data(
                "Only character can handle `selfActivated` event.",
            ));
        }

        let mut skill_model = TriggeredSkillModel::new(
            &model.entity_type,
            model.context_options.clone(),
            &event_name,
        );
        skill_model.base.id = model.get_sub_id()?;
        // The GTS front end attaches the compiled body closure to this attr.
        if let Some(op) = &attr.operation {
            skill_model.base.action = op.clone();
        } else if let Some(op) = attr.block.find("~action").and_then(|a| a.operation.clone()) {
            skill_model.base.action = op;
        }
        if once {
            skill_model.set_usage(
                model,
                1,
                &GtsUsageOptions {
                    variable: GtsVariableOptions {
                        visible: Some(false),
                        ..Default::default()
                    },
                    per_round: false,
                    ..Default::default()
                },
            )?;
        }
        let def = skill_model.build_skill_definition()?;
        model.skill_list.push(def);
        Ok(())
    }
}
