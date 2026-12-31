// Draft Rust port of packages/core/src/gts/vm_impl/attachment.ts
// (piovium/genius-invokation).
//
// Translates AttachmentModel / AttachmentViewModel attributes on top of
// EntityModel (gts_impl_entity.rs) and existing AttachmentModification types.
//
// NOTE: `AttachmentModification` in gts_impl_entity::ModificationEntry::Dynamic
// receives `(state, self_state)` whereas TS's AttachmentModel closures receive
// `(state, id)` and look the entity up via getEntityById; both resolve to the
// same attachment state, so the Rust draft adapts the closure arity while
// keeping the cost-function signature `(state, self)` from attachment.ts.
//
// This file is a draft and is intentionally NOT wired into src/port/mod.rs.

#![allow(dead_code)]

use super::gts_impl_entity::{EntityModel, EntityViewModel, ModificationEntry, ModificationGetter};
use super::gts_impl_skill::dice_type_from_value;
use super::gts_vm::{arg_i64, arg_str, AttrCall, GtsError, View};
use crate::port::attachment::AttachmentModification;
use crate::port::entity::EntityArea;
use crate::port::state::{AnyState, GameState};
use std::rc::Rc;

/// `CostCountFn<Vars>` from attachment.ts (Vars is a compile-time record key
/// set in TS; Rust distinguishes the attachment state dynamically).
pub type CostCountFn = Rc<dyn Fn(&GameState, &AnyState) -> i32>;

/// `AttachmentStateCb<Vars>`: alias for the attachment state passed at runtime.
/// The TS type adds a readonly `variables: Record<Vars, number>` view, which
/// `AnyState` already carries via `variables`.
pub type AttachmentStateCb = AnyState;

#[derive(Clone)]
pub enum CostChangeValue {
    Fixed(i32),
    Dynamic(CostCountFn),
}

// ---------------------------------------------------------------------------
// AttachmentModel (attachment.ts)
// ---------------------------------------------------------------------------

/// `AttachmentModel extends EntityModel`. The underlying EntityModel is created
/// with type `"attachment"` and its `modifications` list populated through the
/// draft `EntityModel::modifications` override hook.
pub struct AttachmentModel {
    pub entity: EntityModel,
}

impl AttachmentModel {
    pub fn new() -> Self {
        let mut entity = EntityModel::new("attachment", None);
        // EntityModel::get_entry uses `modifications` for attachment entries;
        // initialize the override list eagerly (TS initializes [] in field).
        entity.modifications = Some(Vec::new());
        Self { entity }
    }

    pub fn into_entity(self) -> EntityModel {
        self.entity
    }

    pub fn get_sub_id(&self) -> Result<f64, GtsError> {
        self.entity.get_sub_id()
    }

    /// `getAttachmentModifications()` from AttachmentModel.
    pub fn get_attachment_modifications(&self) -> Result<ModificationGetter, GtsError> {
        modifications_getter(&self.entity)
    }

    pub fn get_entry(
        &mut self,
    ) -> Result<super::gts_vm::EntryResult<super::gts_impl_entity::GetEntryResult>, GtsError> {
        self.entity.get_entry()
    }
}

impl Default for AttachmentModel {
    fn default() -> Self {
        Self::new()
    }
}

/// Build the `ModificationGetter` from EntityModel's `modifications` entries.
pub fn modifications_getter(entity: &EntityModel) -> Result<ModificationGetter, GtsError> {
    let entries = entity.modifications.clone().ok_or_else(|| {
        GtsError::internal("Unreachable; AttachmentModel should override this")
    })?;
    Ok(Rc::new(move |state: &GameState, self_state: &AnyState| {
        entries
            .iter()
            .map(|entry| match entry {
                ModificationEntry::Static(m) => m.clone(),
                ModificationEntry::Dynamic(getter) => getter(state, self_state),
            })
            .collect()
    }))
}

/// Helper used by addCost/deductCost to append a static or state-dependent
/// cost modification to the model.
pub fn push_cost_modification(
    model: &mut AttachmentModel,
    increase: bool,
    value: CostChangeValue,
) {
    if model.entity.modifications.is_none() {
        model.entity.modifications = Some(Vec::new());
    }
    let entry = match value {
        CostChangeValue::Fixed(v) => {
            if increase {
                ModificationEntry::Static(AttachmentModification::IncreaseCardCost { value: v })
            } else {
                ModificationEntry::Static(AttachmentModification::DecreaseCardCost { value: v })
            }
        }
        CostChangeValue::Dynamic(f) => ModificationEntry::Dynamic(Rc::new(move |state, self_state| {
            let value = f(state, self_state);
            if increase {
                AttachmentModification::IncreaseCardCost { value }
            } else {
                AttachmentModification::DecreaseCardCost { value }
            }
        })),
    };
    model
        .entity
        .modifications
        .as_mut()
        .expect("initialized above")
        .push(entry);
}

fn push_static_modification(model: &mut AttachmentModel, modification: AttachmentModification) {
    if model.entity.modifications.is_none() {
        model.entity.modifications = Some(Vec::new());
    }
    model
        .entity
        .modifications
        .as_mut()
        .expect("initialized above")
        .push(ModificationEntry::Static(modification));
}

fn parse_cost_value(
    attr: &AttrCall,
    dynamic_cost: Option<CostCountFn>,
) -> Result<CostChangeValue, GtsError> {
    if let Some(v) = attr.positionals.first().and_then(arg_i64) {
        return Ok(CostChangeValue::Fixed(v as i32));
    }
    if let Some(f) = dynamic_cost {
        return Ok(CostChangeValue::Dynamic(f));
    }
    Err(GtsError::data(
        "addCost/deductCost requires a number or a CostCountFn getter",
    ))
}

// ---------------------------------------------------------------------------
// AttachmentViewModel (attachment.ts)
// ---------------------------------------------------------------------------

pub struct AttachmentViewModel;

impl AttachmentViewModel {
    /// Parse a `define attachment { ... }` view into an AttachmentModel.
    pub fn parse(view: &View) -> Result<AttachmentModel, GtsError> {
        Self::parse_with_cost_resolver(view, |_| None)
    }

    /// Parse while resolving state-dependent `addCost`/`deductCost` callbacks
    /// (`CostCountFn`) that are not representable in raw declarative AttrCall
    /// positionals.
    pub fn parse_with_cost_resolver<F>(
        view: &View,
        resolve_cost_fn: F,
    ) -> Result<AttachmentModel, GtsError>
    where
        F: Fn(&AttrCall) -> Option<CostCountFn>,
    {
        let mut model = AttachmentModel::new();
        for attr in view.iter() {
            let dynamic_cost = resolve_cost_fn(attr);
            Self::apply_attribute(&mut model, attr, dynamic_cost)?;
        }
        Ok(model)
    }

    /// Apply one AttachmentViewModel attribute. Returns Ok(true) if handled.
    pub fn apply_attribute(
        model: &mut AttachmentModel,
        attr: &AttrCall,
        dynamic_cost: Option<CostCountFn>,
    ) -> Result<bool, GtsError> {
        match attr.name.as_str() {
            "tags" => {
                // AttachmentViewModel extends EntityViewModel with its own
                // simpleAttribute `tags` (same behavior as EntityViewModel).
                for tag in &attr.positionals {
                    if let Some(s) = arg_str(tag) {
                        model.entity.tags.push(s.to_string());
                    }
                }
                Ok(true)
            }
            "addCost" => {
                let value = parse_cost_value(attr, dynamic_cost)?;
                push_cost_modification(model, true, value);
                Ok(true)
            }
            "deductCost" => {
                let value = parse_cost_value(attr, dynamic_cost)?;
                push_cost_modification(model, false, value);
                Ok(true)
            }
            "changeCostType" => {
                let to_type = attr
                    .positionals
                    .first()
                    .and_then(dice_type_from_value)
                    .ok_or_else(|| GtsError::data("changeCostType requires a DiceType"))?;
                push_static_modification(
                    model,
                    AttachmentModification::ChangeCardCostType { to_type },
                );
                Ok(true)
            }
            "changeTuningTarget" => {
                let tuning_target = attr
                    .positionals
                    .first()
                    .and_then(dice_type_from_value)
                    .ok_or_else(|| GtsError::data("changeTuningTarget requires a DiceType"))?;
                push_static_modification(
                    model,
                    AttachmentModification::ChangeCardTuningTarget { tuning_target },
                );
                Ok(true)
            }
            "makeEffectless" => {
                push_static_modification(model, AttachmentModification::MakeEffectless);
                Ok(true)
            }
            "disableTuning" => {
                // Overrides EntityViewModel's disableTuning simpleAttribute:
                // attachments add a card-cost modification instead of setting
                // `entity.disableTuning`.
                push_static_modification(model, AttachmentModification::DisableCardTuning);
                Ok(true)
            }
            _ => EntityViewModel::apply_attribute(&mut model.entity, attr).map(|_| true),
        }
    }
}

// Keep imports referenced for documentation/future runtime expansion.
fn _keep_imports_used(_: Option<EntityArea>) {}
