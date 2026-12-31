//! Port of `packages/core/src/runtime/reactive/*`
//! (base.ts, entity.ts, character.ts, attachment.ts, variable.ts, utils.ts,
//! index.ts) from piovium/genius-invokation.
#![allow(dead_code)]

pub mod base;
pub mod entity;
pub mod character;
pub mod attachment;
pub mod variable;
pub mod utils;

pub mod index;
pub use index::*;

pub use base::{
    LatestStateSymbol, RawStateSymbol, ReactiveKind, ReactiveStateBase, ReactiveStateSymbol,
};
pub use character::{Character, CharacterBase, CharacterPosition, ReadonlyCharacter, TypedCharacter};
pub use entity::{Entity, EntityWithoutMaster, ReadonlyEntity, ReadonlyEntityWithoutMaster, TypedEntity};
pub use attachment::{Attachment, ReadonlyAttachment, TypedAttachment};
pub use variable::{create_reactive_variables, ReactiveVariables, ReadonlyReactiveVariables};
pub use utils::{
    all_skills, dice_cost_size_of_card, dice_cost_size_of_card_with_runtime,
    element_of_character, get_active_character_index, get_entity_area, get_entity_by_id,
    is_character_initiative_skill, is_skill_disabled, nation_of_character, sort_dice,
    weapon_of_character, EntityDefinitionFilterFn, ExPlainEntityState, PlainAnyState,
    PlainAttachmentState, PlainCharacterState, PlainEntityState,
};
