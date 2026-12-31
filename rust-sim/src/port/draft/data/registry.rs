//! Draft port of `packages/core/src/data/registry.ts`
//! (piovium/genius-invokation).
//!
//! The registration store and resolution semantics are ported closely:
//! definitions are collected per id with a versioned entry, `resolve` picks one
//! candidate per id via version resolvers, expands a character's `skill_ids`
//! into a combined skill list, merges passive-skill variable configs
//! (rejecting overlapping keys), and links `associatedNightsoulsBlessing`.
//!
//! Shape gaps in the current ported definitions:
//! - `CharacterDefinition` has no `skills: SkillDefinition[]` field (only
//!   `skill_ids`), so resolved skills are returned in `GameData::character_skills`.
//! - `EntityDefinition` / `AttachmentDefinition` / `ExtensionDefinition` have no
//!   `version` field, so `resolve` works on versioned wrappers (`EntityEntry`,
//!   `AttachmentEntry`, `ExtensionEntry`).
//! - Immutable freezing is represented by a flag; Rust maps remain owned data.
#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;

use crate::port::attachment::AttachmentDefinition;
use crate::port::character::CharacterDefinition;
use crate::port::entity::{EntityDefinition, VariableConfig};
use crate::port::extension::ExtensionDefinition;
use crate::port::version::{version_compare, VersionInfo};

use super::super::engine::contracts::SkillDefinition;
use super::super::error::GiTcgError;

pub type RegisterId = u32;

// ---------------------------------------------------------------------------
// Entries
// ---------------------------------------------------------------------------

/// `CharacterEntry` from `registry.ts`.
#[derive(Clone, Debug)]
pub struct CharacterEntry {
    pub id: u32,
    pub name: String,
    pub tags: Vec<crate::port::character::CharacterTag>,
    pub var_configs: HashMap<String, VariableConfig>,
    pub skill_ids: Vec<u32>,
    pub associated_nightsouls_blessing_id: Option<u32>,
    pub enabled_lunar_reactions: Vec<crate::port::enums::LunarReaction>,
    pub special_energy: Option<crate::port::character::SpecialEnergyConfig>,
    pub version: VersionInfo,
}

impl CharacterEntry {
    pub fn from_definition(def: &CharacterDefinition) -> Self {
        Self {
            id: def.id,
            name: def.name.clone(),
            tags: def.tags.clone(),
            var_configs: def.var_configs.clone(),
            skill_ids: def.skill_ids.clone(),
            associated_nightsouls_blessing_id: def
                .associated_nightsouls_blessing
                .as_ref()
                .map(|e| e.id),
            enabled_lunar_reactions: def.enabled_lunar_reactions.clone(),
            special_energy: def.special_energy.clone(),
            version: VersionInfo::Unspecified,
        }
    }
}

/// `CharacterPassiveSkillEntry` from `registry.ts`.
#[derive(Clone)]
pub struct CharacterPassiveSkillEntry {
    pub id: u32,
    pub version: VersionInfo,
    pub var_configs: HashMap<String, VariableConfig>,
    pub skills: Vec<Arc<SkillDefinition>>,
}

/// `CharacterInitiativeSkillEntry` from `registry.ts`.
#[derive(Clone)]
pub struct CharacterInitiativeSkillEntry {
    pub id: u32,
    pub version: VersionInfo,
    pub skill: Arc<SkillDefinition>,
}

/// Versioned wrapper for `EntityDefinition` registration (the ported
/// definition lacks its own `version` field).
#[derive(Clone, Debug)]
pub struct EntityEntry {
    pub definition: EntityDefinition,
    pub version: VersionInfo,
}

impl From<EntityDefinition> for EntityEntry {
    fn from(definition: EntityDefinition) -> Self {
        Self {
            definition,
            version: VersionInfo::Unspecified,
        }
    }
}

impl EntityEntry {
    pub fn id(&self) -> u32 {
        self.definition.id
    }
}

#[derive(Clone, Debug)]
pub struct AttachmentEntry {
    pub definition: AttachmentDefinition,
    pub version: VersionInfo,
}

impl From<AttachmentDefinition> for AttachmentEntry {
    fn from(definition: AttachmentDefinition) -> Self {
        Self {
            definition,
            version: VersionInfo::Unspecified,
        }
    }
}

impl AttachmentEntry {
    pub fn id(&self) -> u32 {
        self.definition.id
    }
}

#[derive(Clone, Debug)]
pub struct ExtensionEntry {
    pub definition: ExtensionDefinition,
    pub version: VersionInfo,
}

impl From<ExtensionDefinition> for ExtensionEntry {
    fn from(definition: ExtensionDefinition) -> Self {
        Self {
            definition,
            version: VersionInfo::Unspecified,
        }
    }
}

impl ExtensionEntry {
    pub fn id(&self) -> u32 {
        self.definition.id
    }
}

// ---------------------------------------------------------------------------
// Data store
// ---------------------------------------------------------------------------

/// `DataStore` from `registry.ts` (maps preserve TS insertion order by key;
/// `BTreeMap` gives deterministic iteration in Rust).
#[derive(Clone, Default)]
pub struct DataStore {
    pub characters: BTreeMap<u32, Vec<CharacterEntry>>,
    pub entities: BTreeMap<u32, Vec<EntityEntry>>,
    pub initiative_skills: BTreeMap<u32, Vec<CharacterInitiativeSkillEntry>>,
    pub passive_skills: BTreeMap<u32, Vec<CharacterPassiveSkillEntry>>,
    pub extensions: BTreeMap<u32, Vec<ExtensionEntry>>,
    pub attachments: BTreeMap<u32, Vec<AttachmentEntry>>,
}

/// `GameData` from `registry.ts`.
#[derive(Clone, Default)]
pub struct GameData {
    pub extensions: HashMap<u32, ExtensionDefinition>,
    pub characters: HashMap<u32, CharacterDefinition>,
    pub entities: HashMap<u32, EntityDefinition>,
    pub attachments: HashMap<u32, AttachmentDefinition>,
    /// Gap fill: resolved skill definitions per character (the ported
    /// `CharacterDefinition` only carries `skill_ids`).
    pub character_skills: HashMap<u32, Vec<Arc<SkillDefinition>>>,
}

// ---------------------------------------------------------------------------
// Version resolvers (registry.ts + base/version.ts)
// ---------------------------------------------------------------------------

pub trait VersionResolver {
    fn resolve_characters(&self, _items: &[CharacterEntry]) -> Option<CharacterEntry> {
        None
    }
    fn resolve_entities(&self, _items: &[EntityEntry]) -> Option<EntityEntry> {
        None
    }
    fn resolve_extensions(&self, _items: &[ExtensionEntry]) -> Option<ExtensionEntry> {
        None
    }
    fn resolve_initiative_skills(
        &self,
        _items: &[CharacterInitiativeSkillEntry],
    ) -> Option<CharacterInitiativeSkillEntry> {
        None
    }
    fn resolve_passive_skills(
        &self,
        _items: &[CharacterPassiveSkillEntry],
    ) -> Option<CharacterPassiveSkillEntry> {
        None
    }
    fn resolve_attachments(&self, _items: &[AttachmentEntry]) -> Option<AttachmentEntry> {
        None
    }
}

/// `createOfficialVersionResolver` core selection logic (the full dependency
/// propagation/version map from `base/version.ts` is a TODO).
#[derive(Clone)]
pub struct OfficialVersionResolver {
    pub base_version: String,
    pub versions: HashMap<u32, String>,
}

impl OfficialVersionResolver {
    pub fn new(base_version: impl Into<String>) -> Self {
        Self {
            base_version: base_version.into(),
            versions: HashMap::new(),
        }
    }

    pub fn with_versions(
        base_version: impl Into<String>,
        versions: HashMap<u32, String>,
    ) -> Self {
        Self {
            base_version: base_version.into(),
            versions,
        }
    }

    fn version_for(&self, id: u32) -> &str {
        self.versions
            .get(&id)
            .map(|s| s.as_str())
            .unwrap_or(self.base_version.as_str())
    }
}

fn resolve_official<'a, T>(
    candidates: &'a [T],
    required_version: &str,
    id_of: impl Fn(&T) -> u32,
    version_of: impl Fn(&T) -> &VersionInfo,
) -> Option<T>
where
    T: Clone,
{
    if candidates.is_empty() {
        return None;
    }
    let _ = id_of(&candidates[0]);
    let since = candidates.iter().find(|c| {
        matches!(version_of(c), VersionInfo::OfficialSince(_))
    });
    let Some(since) = since else {
        return None;
    };
    let VersionInfo::OfficialSince(since_version) = version_of(since) else {
        unreachable!()
    };
    if version_compare(since_version, required_version) > 0 {
        return None;
    }
    let mut until: Vec<&T> = candidates
        .iter()
        .filter(|c| match version_of(c) {
            VersionInfo::OfficialUntil(v) => version_compare(v, required_version) >= 0,
            _ => false,
        })
        .collect();
    until.sort_by(|a, b| match (version_of(a), version_of(b)) {
        (VersionInfo::OfficialUntil(va), VersionInfo::OfficialUntil(vb)) => {
            version_compare(va, vb).cmp(&0)
        }
        _ => std::cmp::Ordering::Equal,
    });
    if let Some(first) = until.first() {
        return Some((*first).clone());
    }
    Some(since.clone())
}

impl VersionResolver for OfficialVersionResolver {
    fn resolve_characters(&self, items: &[CharacterEntry]) -> Option<CharacterEntry> {
        let id = items.first()?.id;
        resolve_official(items, self.version_for(id), |e| e.id, |e| &e.version)
    }
    fn resolve_entities(&self, items: &[EntityEntry]) -> Option<EntityEntry> {
        let id = items.first()?.id();
        resolve_official(items, self.version_for(id), EntityEntry::id, |e| &e.version)
    }
    fn resolve_extensions(&self, items: &[ExtensionEntry]) -> Option<ExtensionEntry> {
        let id = items.first()?.id();
        resolve_official(items, self.version_for(id), ExtensionEntry::id, |e| &e.version)
    }
    fn resolve_initiative_skills(
        &self,
        items: &[CharacterInitiativeSkillEntry],
    ) -> Option<CharacterInitiativeSkillEntry> {
        let id = items.first()?.id;
        resolve_official(items, self.version_for(id), |e| e.id, |e| &e.version)
    }
    fn resolve_passive_skills(
        &self,
        items: &[CharacterPassiveSkillEntry],
    ) -> Option<CharacterPassiveSkillEntry> {
        let id = items.first()?.id;
        resolve_official(items, self.version_for(id), |e| e.id, |e| &e.version)
    }
    fn resolve_attachments(&self, items: &[AttachmentEntry]) -> Option<AttachmentEntry> {
        let id = items.first()?.id();
        resolve_official(items, self.version_for(id), AttachmentEntry::id, |e| &e.version)
    }
}

// ---------------------------------------------------------------------------
// Registration scope (process/thread-local current scope)
// ---------------------------------------------------------------------------

thread_local! {
    static CURRENT_SCOPE: RefCell<Option<Rc<RefCell<DataStore>>>> = const { RefCell::new(None) };
}

/// `IRegistrationScope`.
pub struct RegistrationScope {
    store: Rc<RefCell<DataStore>>,
    active: bool,
}

impl RegistrationScope {
    pub fn begin(&mut self) -> Result<(), GiTcgError> {
        CURRENT_SCOPE.with(|current| {
            let mut current = current.borrow_mut();
            if current.is_some() {
                return Err(GiTcgError::data("Already in registration"));
            }
            *current = Some(self.store.clone());
            Ok(())
        })
    }

    pub fn end(&mut self) -> Result<(), GiTcgError> {
        if !self.active {
            return Err(GiTcgError::data("Not in this registration"));
        }
        CURRENT_SCOPE.with(|current| {
            let mut current = current.borrow_mut();
            match current.as_ref() {
                Some(store) if Rc::ptr_eq(store, &self.store) => {
                    *current = None;
                    Ok(())
                }
                _ => Err(GiTcgError::data("Not in this registration")),
            }
        })?;
        self.active = false;
        Ok(())
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// `RegistrationScope.register(type, value)`.
    pub fn register_character(value: CharacterEntry) -> Result<(), GiTcgError> {
        Self::with_current(|store| {
            store.characters.entry(value.id).or_default().push(value);
        })
    }
    pub fn register_entity(value: EntityEntry) -> Result<(), GiTcgError> {
        Self::with_current(|store| {
            store.entities.entry(value.id()).or_default().push(value);
        })
    }
    pub fn register_attachment(value: AttachmentEntry) -> Result<(), GiTcgError> {
        Self::with_current(|store| {
            store.attachments.entry(value.id()).or_default().push(value);
        })
    }
    pub fn register_passive_skill(
        value: CharacterPassiveSkillEntry,
    ) -> Result<(), GiTcgError> {
        Self::with_current(|store| {
            store.passive_skills.entry(value.id).or_default().push(value);
        })
    }
    pub fn register_initiative_skill(
        value: CharacterInitiativeSkillEntry,
    ) -> Result<(), GiTcgError> {
        Self::with_current(|store| {
            store
                .initiative_skills
                .entry(value.id)
                .or_default()
                .push(value);
        })
    }
    pub fn register_extension(value: ExtensionEntry) -> Result<(), GiTcgError> {
        Self::with_current(|store| {
            store.extensions.entry(value.id()).or_default().push(value);
        })
    }

    fn with_current<T>(f: impl FnOnce(&mut DataStore) -> T) -> Result<T, GiTcgError> {
        CURRENT_SCOPE.with(|current| {
            let store = current
                .borrow()
                .clone()
                .ok_or_else(|| GiTcgError::data("Not in registration"))?;
            let mut borrow = store.borrow_mut();
            Ok(f(&mut borrow))
        })
    }
}

impl Drop for RegistrationScope {
    fn drop(&mut self) {
        if self.active {
            let _ = self.end();
        }
    }
}

impl std::ops::Deref for RegistrationScope {
    type Target = ();
    fn deref(&self) -> &Self::Target {
        &()
    }
}

// ---------------------------------------------------------------------------
// Registry
// ---------------------------------------------------------------------------

pub struct Registry {
    store: Rc<RefCell<DataStore>>,
    freezed: Rc<Cell<bool>>,
}

impl Clone for Registry {
    fn clone(&self) -> Self {
        let source = self.store.borrow();
        let cloned = DataStore {
            characters: source.characters.clone(),
            entities: source.entities.clone(),
            initiative_skills: source.initiative_skills.clone(),
            passive_skills: source.passive_skills.clone(),
            extensions: source.extensions.clone(),
            attachments: source.attachments.clone(),
        };
        Self {
            store: Rc::new(RefCell::new(cloned)),
            freezed: Rc::new(Cell::new(self.freezed.get())),
        }
    }
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    pub fn new() -> Self {
        Self {
            store: Rc::new(RefCell::new(DataStore::default())),
            freezed: Rc::new(Cell::new(false)),
        }
    }

    /// `clone()` from `registry.ts`: copies every category's definition lists;
    /// the clone is mutable even if the source was frozen.
    pub fn clone_mutable(&self) -> Self {
        let mut cloned = self.clone();
        cloned.freezed = Rc::new(Cell::new(false));
        cloned
    }

    pub fn freeze(&self) {
        self.freezed.set(true);
    }

    pub fn is_frozen(&self) -> bool {
        self.freezed.get()
    }

    /// `begin()` from `registry.ts`. Returns an error when frozen or when
    /// another registration scope is active.
    pub fn begin(&self) -> Result<RegistrationScope, GiTcgError> {
        if self.freezed.get() {
            return Err(GiTcgError::data("Registry is frozen"));
        }
        let mut scope = RegistrationScope {
            store: self.store.clone(),
            active: true,
        };
        if let Err(e) = scope.begin() {
            scope.active = false;
            return Err(e);
        }
        Ok(scope)
    }

    /// `resolve(...resolvers)` from `registry.ts`.
    pub fn resolve(&self, resolvers: &[&dyn VersionResolver]) -> Result<GameData, GiTcgError> {
        let store = self.store.borrow().clone();

        let mut extensions: HashMap<u32, ExtensionDefinition> = HashMap::new();
        for (id, items) in &store.extensions {
            if let Some(c) = pick(resolvers, items, |r, i| r.resolve_extensions(i)) {
                extensions.insert(*id, c.definition);
            }
        }

        let mut initiative_skills: BTreeMap<u32, CharacterInitiativeSkillEntry> =
            BTreeMap::new();
        for (id, items) in &store.initiative_skills {
            if let Some(c) = pick(resolvers, items, |r, i| r.resolve_initiative_skills(i)) {
                initiative_skills.insert(*id, c);
            }
        }

        let mut passive_skills: BTreeMap<u32, CharacterPassiveSkillEntry> = BTreeMap::new();
        for (id, items) in &store.passive_skills {
            if let Some(c) = pick(resolvers, items, |r, i| r.resolve_passive_skills(i)) {
                passive_skills.insert(*id, c);
            }
        }

        let mut entities: HashMap<u32, EntityDefinition> = HashMap::new();
        for (id, items) in &store.entities {
            if let Some(c) = pick(resolvers, items, |r, i| r.resolve_entities(i)) {
                entities.insert(*id, c.definition);
            }
        }

        let mut attachments: HashMap<u32, AttachmentDefinition> = HashMap::new();
        for (id, items) in &store.attachments {
            if let Some(c) = pick(resolvers, items, |r, i| r.resolve_attachments(i)) {
                attachments.insert(*id, c.definition);
            }
        }

        let mut characters: HashMap<u32, CharacterDefinition> = HashMap::new();
        let mut character_skills: HashMap<u32, Vec<Arc<SkillDefinition>>> = HashMap::new();
        for (id, items) in &store.characters {
            let Some(ch_entry) = pick(resolvers, items, |r, i| r.resolve_characters(i)) else {
                continue;
            };
            let mut skills: Vec<Arc<SkillDefinition>> = Vec::new();
            let mut var_configs = ch_entry.var_configs.clone();
            for skill_id in &ch_entry.skill_ids {
                if let Some(initiative) = initiative_skills.get(skill_id) {
                    skills.push(initiative.skill.clone());
                    continue;
                }
                if let Some(passive) = passive_skills.get(skill_id) {
                    var_configs = combine_object(&var_configs, &passive.var_configs)?;
                    skills.extend(passive.skills.iter().cloned());
                }
            }
            let associated_nightsouls_blessing = ch_entry
                .associated_nightsouls_blessing_id
                .and_then(|nid| entities.get(&nid).cloned());
            let definition = CharacterDefinition {
                id: ch_entry.id,
                name: ch_entry.name.clone(),
                tags: ch_entry.tags.clone(),
                var_configs,
                skill_ids: ch_entry.skill_ids.clone(),
                associated_nightsouls_blessing,
                enabled_lunar_reactions: ch_entry.enabled_lunar_reactions.clone(),
                special_energy: ch_entry.special_energy.clone(),
            };
            characters.insert(*id, definition);
            character_skills.insert(*id, skills);
        }

        Ok(GameData {
            extensions,
            entities,
            characters,
            attachments,
            character_skills,
        })
    }
}

fn pick<T: Clone>(
    resolvers: &[&dyn VersionResolver],
    items: &[T],
    resolve: impl Fn(&dyn VersionResolver, &[T]) -> Option<T>,
) -> Option<T> {
    for resolver in resolvers {
        if let Some(chosen) = resolve(*resolver, items) {
            return Some(chosen);
        }
    }
    None
}

/// `combineObject` from `registry.ts`: throws if any key of `a` also exists in
/// `b`.
pub fn combine_object(
    a: &HashMap<String, VariableConfig>,
    b: &HashMap<String, VariableConfig>,
) -> Result<HashMap<String, VariableConfig>, GiTcgError> {
    let overlapping: Vec<&String> = a.keys().filter(|k| b.contains_key(*k)).collect();
    if !overlapping.is_empty() {
        let names = overlapping
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(GiTcgError::core_internal(format!(
            "Properties {names} are overlapping"
        )));
    }
    let mut combined = a.clone();
    combined.extend(b.iter().map(|(k, v)| (k.clone(), v.clone())));
    Ok(combined)
}

// ---------------------------------------------------------------------------
// Free registration functions (registry.ts)
// ---------------------------------------------------------------------------

pub fn register_character(value: CharacterEntry) -> Result<(), GiTcgError> {
    RegistrationScope::register_character(value)
}
pub fn register_entity(value: impl Into<EntityEntry>) -> Result<(), GiTcgError> {
    RegistrationScope::register_entity(value.into())
}
pub fn register_attachment(value: impl Into<AttachmentEntry>) -> Result<(), GiTcgError> {
    RegistrationScope::register_attachment(value.into())
}
pub fn register_passive_skill(value: CharacterPassiveSkillEntry) -> Result<(), GiTcgError> {
    RegistrationScope::register_passive_skill(value)
}
pub fn register_initiative_skill(
    value: CharacterInitiativeSkillEntry,
) -> Result<(), GiTcgError> {
    RegistrationScope::register_initiative_skill(value)
}
pub fn register_extension(value: impl Into<ExtensionEntry>) -> Result<(), GiTcgError> {
    RegistrationScope::register_extension(value.into())
}
