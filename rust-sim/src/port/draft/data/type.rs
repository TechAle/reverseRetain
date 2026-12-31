//! Draft port of `packages/core/src/data/type.ts` (piovium/genius-invokation).
//!
//! TS uses branded numeric types carrying compile-time metadata
//! (`Handle<Meta, Brand>`). Runtime values are plain numeric definition ids;
//! the Rust port keeps that representation with aliases newtyped only for
//! documentation, plus marker traits for the entity categories.
#![allow(dead_code)]

use crate::port::character::CharacterTag;
use crate::port::entity::EntityType;
use crate::port::enums::DamageType;
use crate::port::state::{AttachmentState, CharacterState, EntityState};

pub type HandleId = u32;

/// `HandleMeta` from `type.ts` (type-level metadata only).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandleMeta {
    pub id: u32,
    pub variables: String,
}

/// `Handle<Meta, Brand>`: runtime numeric id; compile-time metadata is erased.
pub type Handle = HandleId;

pub type CharacterHandle = Handle;
pub type SkillHandle = Handle;
pub type PassiveSkillHandle = Handle;
pub type EntityHandle = Handle;
pub type CardHandle = Handle;
pub type StatusHandle = Handle;
pub type CombatStatusHandle = Handle;
pub type SummonHandle = Handle;
pub type SupportHandle = Handle;
pub type EquipmentHandle = Handle;
pub type AttachmentHandle = Handle;
pub type ExtensionHandle = Handle;

/// `ExEntityType`.
pub const EX_ENTITY_CHARACTER: &str = "character";
pub const EX_ENTITY_ATTACHMENT: &str = "attachment";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExEntityType {
    Character,
    Attachment,
    Entity(EntityKind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntityKind {
    EventCard,
    Status,
    CombatStatus,
    Equipment,
    Support,
    Summon,
}

impl EntityKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            EntityKind::EventCard => "eventCard",
            EntityKind::Status => "status",
            EntityKind::CombatStatus => "combatStatus",
            EntityKind::Equipment => "equipment",
            EntityKind::Support => "support",
            EntityKind::Summon => "summon",
        }
    }
    pub fn from_str(s: &str) -> Option<Self> {
        Some(match s {
            "eventCard" => EntityKind::EventCard,
            "status" => EntityKind::Status,
            "combatStatus" => EntityKind::CombatStatus,
            "equipment" => EntityKind::Equipment,
            "support" => EntityKind::Support,
            "summon" => EntityKind::Summon,
            _ => return None,
        })
    }
    pub fn from_entity_type(t: EntityType) -> Option<Self> {
        Self::from_str(t)
    }
}

impl ExEntityType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ExEntityType::Character => "character",
            ExEntityType::Attachment => "attachment",
            ExEntityType::Entity(k) => k.as_str(),
        }
    }
}

/// `ExEntityState<Ty>`: Rust equivalent keeps the concrete state enum.
#[derive(Clone, Debug)]
pub enum ExEntityState {
    Character(CharacterState),
    Attachment(AttachmentState),
    Entity(EntityState),
}

/// `ExTag<TypeT>`: runtime tags are strings in the ported definitions.
pub type ExTag = String;
pub type CharacterTagRef = CharacterTag;
pub type EntityTagRef = String;

/// `AppliableDamageType`.
pub const APPLIABLE_DAMAGE_TYPES: [DamageType; 6] = [
    DamageType::Cryo,
    DamageType::Hydro,
    DamageType::Pyro,
    DamageType::Electro,
    DamageType::Anemo,
    DamageType::Geo,
];

// Re-export tag marker types for parity with the TS surface.
pub use crate::port::character::CharacterTag as CharacterTagExport;
pub type EntityTagExport = String;
