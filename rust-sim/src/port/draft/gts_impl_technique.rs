// Draft Rust port of packages/core/src/gts/vm_impl/technique.ts
// (piovium/genius-invokation).
//
// Translates TechniqueSkillModel / TechniqueSkillViewModel, TechniqueModel /
// TechniqueViewModel (`target`, `nightsoul`, `skill`) on top of gts_vm.rs,
// gts_impl_skill.rs, gts_impl_entity.rs and gts_impl_card.rs.
//
// TODO(runtime-glue):
//   - The nightsoul skills query `$.typeStatus.tag("nightsoulsBlessing").at($.id(...))`
//     through SkillContextHost::query_ids and dispose queried targets through
//     dispose_target; when the full SkillContext/query port lands these should
//     use typed reactive queries and `.dispose()` exactly like TS.
//
// This file is a draft and is intentionally NOT wired into src/port/mod.rs.

#![allow(dead_code)]

use super::gts_impl_card::CardModel;
use super::gts_impl_skill::{
    apply_initiative_skill_view_attribute, build_initiative_skill_definition_for,
    build_triggered_skill_definition, GtsEventTrigger,
};
use super::gts_vm::{
    arg_f64, arg_i64, arg_str, AttrCall, GtsError, GtsFilter, GtsOp, GtsUsageOptions, ListenTo,
    SkillContextHost, SkillContextOptions, SkillDefinition, SkillType, TargetGetter,
    TriggeredSkillModel, UsageOpt, UsagePerRoundOpt, View,
};
use crate::port::state::{AnyState, VariableValue};
use std::rc::Rc;

fn state_variable(state: &AnyState, name: &str) -> Option<i32> {
    let vars = match state {
        AnyState::Character(c) => &c.variables,
        AnyState::Entity(e) => &e.variables,
        AnyState::Attachment(a) => &a.variables,
    };
    match vars.get(name) {
        Some(VariableValue::Int(v)) => Some(*v),
        _ => None,
    }
}

fn query_target_getter(query: String) -> TargetGetter {
    Rc::new(move |c| {
        c.query_ids(&query)
            .into_iter()
            .filter_map(|id| c.state_by_id(id))
            .collect()
    })
}

// ---------------------------------------------------------------------------
// TechniqueSkillModel / TechniqueSkillViewModel (technique.ts)
// ---------------------------------------------------------------------------

pub struct TechniqueSkillModel {
    pub initiative: super::gts_vm::InitiativeSkillModel,
    pub usage_opt: Option<UsageOpt>,
    pub usage_per_round_opt: Option<UsagePerRoundOpt>,
}

impl TechniqueSkillModel {
    pub fn new() -> Self {
        let mut initiative =
            super::gts_vm::InitiativeSkillModel::new("equipment", SkillContextOptions::new());
        initiative.skill_type = Some(SkillType::Technique);
        Self {
            initiative,
            usage_opt: None,
            usage_per_round_opt: None,
        }
    }

    pub fn owner_type(&self) -> &'static str {
        "equipment"
    }

    pub fn set_usage(
        &mut self,
        caller: &mut super::gts_impl_entity::EntityModel,
        count: i32,
        option: &GtsUsageOptions,
    ) -> Result<String, GtsError> {
        let per_round = option.per_round;
        let auto_decrease = option.auto_decrease.unwrap_or(true);
        let name = super::gts_impl_entity::EntityModel::set_usage(caller, count, option)?;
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
        self.initiative
            .base
            .user_filters
            .insert(0, Rc::new(move |c| c.get_variable(&filter_name) > 0));
        Ok(name)
    }

    /// `TechniqueSkillModel.buildSkillDefinition()`: usage auto-decrement
    /// post-operations + super.buildSkillDefinition override.
    pub fn build_skill_definition(&mut self) -> SkillDefinition {
        // 【可用次数自动扣除】
        if let Some(opt) = &self.usage_per_round_opt {
            if opt.auto_decrease {
                self.initiative.base.post_operations.push(Rc::new(|c| {
                    c.consume_usage_per_round(1);
                }));
            }
        }
        if let Some(opt) = &self.usage_opt {
            if opt.auto_decrease {
                if opt.name == "usage" {
                    // 变量名为 usage 时通过 consumeUsage 处理可能的自动弃置。
                    self.initiative.base.post_operations.push(Rc::new(|c| {
                        c.consume_usage(1);
                    }));
                } else {
                    let name = opt.name.clone();
                    self.initiative.base.post_operations.push(Rc::new(move |c| {
                        c.add_variable(&name, -1);
                    }));
                }
            }
        }
        build_initiative_skill_definition_for(
            &self.initiative,
            self.usage_per_round_opt.as_ref().map(|o| o.name.clone()),
        )
    }
}

impl Default for TechniqueSkillModel {
    fn default() -> Self {
        Self::new()
    }
}

pub struct TechniqueSkillViewModel;

impl TechniqueSkillViewModel {
    /// Parse the `skill { ... }` sub-view. `caller` is the equipment
    /// EntityModel whose `setUsage` receives the usage variable.
    pub fn parse(
        view: &View,
        caller: &mut super::gts_impl_entity::EntityModel,
    ) -> Result<TechniqueSkillModel, GtsError> {
        let mut model = TechniqueSkillModel::new();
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
                        options.variable.visible = Some(false);
                    }
                    model.set_usage(caller, count, &options)?;
                }
                _ => {
                    apply_initiative_skill_view_attribute(&mut model.initiative, attr)?;
                }
            }
        }
        Ok(model)
    }
}

// ---------------------------------------------------------------------------
// TechniqueModel / TechniqueViewModel (technique.ts)
// ---------------------------------------------------------------------------

pub struct TechniqueModel {
    pub model: CardModel,
}

impl TechniqueModel {
    pub fn new(model: CardModel) -> Self {
        Self { model }
    }
}

pub struct TechniqueViewModel;

impl TechniqueViewModel {
    /// Apply the `technique` attribute of `EquipmentViewModel`:
    /// pushes the `technique` tag, then parses the TechniqueViewModel sub-view.
    pub fn apply_technique_equipment_attribute(
        card: &mut CardModel,
        attr: &AttrCall,
    ) -> Result<(), GtsError> {
        card.entity.tags.push("technique".to_string());
        Self::parse(&attr.block, card)
    }

    /// Parse TechniqueViewModel attributes (`target`, `nightsoul`, `skill`).
    pub fn parse(view: &View, card: &mut CardModel) -> Result<(), GtsError> {
        for attr in view.iter() {
            Self::apply_attribute(card, attr)?;
        }
        Ok(())
    }

    pub fn apply_attribute(card: &mut CardModel, attr: &AttrCall) -> Result<bool, GtsError> {
        match attr.name.as_str() {
            "target" => {
                let getter = if let Some(getter) = &attr.target_getter {
                    getter.clone()
                } else if let Some(query) = attr.positionals.first().and_then(arg_str) {
                    // TODO(gts-frontend): queryFn callback form is lowered to
                    // AttrCall.target_getter; string form is the JSON query DSL.
                    query_target_getter(query.to_string())
                } else {
                    return Err(GtsError::data(
                        "target attribute requires a query or query function",
                    ));
                };
                card.play_skill.target_getters = vec![getter];
                Ok(true)
            }
            "nightsoul" => {
                Self::apply_nightsoul(card, attr)?;
                Ok(true)
            }
            "skill" => {
                let mut skill_model =
                    TechniqueSkillViewModel::parse(&attr.block, &mut card.entity)?;
                if skill_model.initiative.base.id == 0.0 {
                    skill_model.initiative.base.id = card.entity.get_sub_id()?;
                }
                let def = skill_model.build_skill_definition();
                card.entity.skill_list.push(def);
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn apply_nightsoul(card: &mut CardModel, attr: &AttrCall) -> Result<(), GtsError> {
        let options = super::gts_vm::TechniqueNightsoulOptions::from_view(&attr.block);
        card.entity.obtainable = false;

        // Dispose self before action when the master's nightsoul blessing
        // has nightsoul <= 0.
        let mut dispose_by_nightsoul = TriggeredSkillModel::new(
            &card.entity.entity_type,
            card.entity.context_options.clone(),
            "beforeAction",
        );
        dispose_by_nightsoul.base.id = card.entity.get_sub_id()?;
        dispose_by_nightsoul.listen_to = ListenTo::All;
        dispose_by_nightsoul.base.action = Rc::new(|c: &mut dyn SkillContextHost| {
            let master_id = c.self_master_id();
            let query = format!(
                "$.typeStatus.tag(\"nightsoulsBlessing\").at($.id({master_id}))"
            );
            if let Some(blessing_id) = c.query_ids(&query).into_iter().next() {
                if let Some(state) = c.state_by_id(blessing_id) {
                    if state_variable(&state, "nightsoul").unwrap_or(0) <= 0 {
                        c.dispose();
                    }
                }
            }
        });
        card.entity
            .skill_list
            .push(build_triggered_skill_definition(&dispose_by_nightsoul)?);

        if options.also_dispose_nightsouls_blessing {
            let mut dispose_nightsoul = TriggeredSkillModel::new(
                &card.entity.entity_type,
                card.entity.context_options.clone(),
                "selfDispose",
            );
            dispose_nightsoul.base.id = card.entity.get_sub_id()?;
            dispose_nightsoul.base.action = Rc::new(|c: &mut dyn SkillContextHost| {
                // DisposeEventArg: `(c.eventArg as DisposeEventArg).area`
                let area = c
                    .event_arg()
                    .get("area")
                    .cloned()
                    .or_else(|| c.event_arg().get("from").cloned());
                let Some(area) = area else {
                    return;
                };
                let area_type = area.get("type").and_then(|v| v.as_str()).unwrap_or("");
                if area_type != "characters" {
                    return;
                }
                let character_id = area
                    .get("characterId")
                    .or_else(|| area.get("character_id"))
                    .and_then(arg_i64);
                let Some(character_id) = character_id else {
                    return;
                };
                let query = format!(
                    "$.typeStatus.tag(\"nightsoulsBlessing\").at($.id({character_id}))"
                );
                if let Some(blessing_id) = c.query_ids(&query).into_iter().next() {
                    c.dispose_target(blessing_id, false, None);
                }
            });
            card.entity
                .skill_list
                .push(build_triggered_skill_definition(&dispose_nightsoul)?);
        }
        Ok(())
    }
}

// Keep unused type imports referenced for future wiring.
fn _touch(_: Option<GtsOp>, _: Option<GtsFilter>, _: Option<GtsEventTrigger>) {}
