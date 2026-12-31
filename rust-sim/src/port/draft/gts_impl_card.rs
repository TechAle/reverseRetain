// Draft Rust port of packages/core/src/gts/vm_impl/card.ts
// (piovium/genius-invokation).
//
// Translates CardModel / PlayCardSkillModel and the declarative attribute
// logic of CardViewModel, EventCardViewModel, SupportViewModel and
// EquipmentViewModel on top of gts_vm.rs + gts_impl_entity.rs.
//
// Remaining gaps (see GTS_PORT_PLAN.md):
//   - `TechniqueViewModel` (equipment `technique` attribute) is a TODO.
//   - `DisposeSameVM`'s `when`/`abortPreview` attributes use AttrCall fields
//     once the GTS front end lowers callback payloads.
//   - Event card triggered-skill bodies and hand-card triggers need the
//     remaining gts_impl_skill.rs / SkillContextHost implementations.
//
// This file is a draft and is intentionally NOT wired into src/port/mod.rs.

#![allow(dead_code)]

use super::gts_impl_entity::{EntityModel, EntityViewModel, GetEntryResult};
use super::gts_vm::{
    arg_i64, arg_str, block_operation, CombatFoodOptions, EntryResult, FoodOptions,
    GtsAppendSpec, GtsError, GtsUsageOptions, GtsVariableOptions, InitiativeSkillModel,
    SatiatedFilter, SkillContextHost, SkillContextOptions, SkillDefinition, SkillType,
    TargetGetter, TriggeredSkillModel, View,
};
use crate::port::enums::{DamageType, DiceType};
use crate::port::state::AnyState;
use std::rc::Rc;

/// `SATIATED_ID = 303300 as StatusHandle`.
pub const SATIATED_ID: u32 = 303300;

pub type TalentRequirement = &'static str;
pub type CardType = &'static str;

fn dice_type_from_str(s: &str) -> DiceType {
    match s {
        "Void" => DiceType::Void,
        "Cryo" => DiceType::Cryo,
        "Hydro" => DiceType::Hydro,
        "Pyro" => DiceType::Pyro,
        "Electro" => DiceType::Electro,
        "Anemo" => DiceType::Anemo,
        "Geo" => DiceType::Geo,
        "Dendro" => DiceType::Dendro,
        "Omni" => DiceType::Omni,
        "Aligned" => DiceType::Aligned,
        "Energy" => DiceType::Energy,
        "Legend" => DiceType::Legend,
        "SpecialEnergy" => DiceType::SpecialEnergy,
        _ => DiceType::Void,
    }
}

fn state_definition_id(state: &AnyState) -> u32 {
    match state {
        AnyState::Character(c) => c.definition.id,
        AnyState::Entity(e) => e.definition.id,
        AnyState::Attachment(a) => a.definition.id,
    }
}

fn event_target_ids(c: &dyn SkillContextHost) -> Vec<i64> {
    c.event_arg()
        .get("targets")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|t| {
                    if let Some(n) = arg_i64(t) {
                        Some(n)
                    } else {
                        t.get("id").and_then(arg_i64)
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn my_characters(c: &dyn SkillContextHost) -> Vec<AnyState> {
    c.query_ids("$.my.character")
        .into_iter()
        .filter_map(|id| c.state_by_id(id))
        .collect()
}

/// `TargetGetter` helper from a query string: map ids to latest states.
fn query_target_getter(query: &'static str) -> TargetGetter {
    Rc::new(move |c| {
        c.query_ids(query)
            .into_iter()
            .filter_map(|id| c.state_by_id(id))
            .collect()
    })
}

// ---------------------------------------------------------------------------
// CardModel (card.ts)
// ---------------------------------------------------------------------------

pub struct CardModel {
    pub entity: EntityModel,
    /// PlayCardSkillModel in TS: an InitiativeSkillModel whose ownerType /
    /// contextOptions delegate to the card.
    pub play_skill: InitiativeSkillModel,
    pub hand_skills: Vec<SkillDefinition>,
    pub do_same_when_disposed_skill_model: Option<TriggeredSkillModel>,
    pub only_self_hci: bool,
    pub satiated_target: Option<TargetGetter>,
}

impl CardModel {
    pub fn new(card_type: &str) -> Result<Self, GtsError> {
        let entity = EntityModel::new(card_type, None);
        let mut play_skill = InitiativeSkillModel::new(card_type, entity.context_options.clone());
        play_skill.skill_type = Some(SkillType::PlayCard);
        if card_type == "equipment" {
            // Default equipment target getter: any my character. `weapon`
            // attribute replaces this list in TS.
            play_skill.target_getters = vec![query_target_getter("$.my.character")];
        }
        Ok(Self {
            entity,
            play_skill,
            hand_skills: Vec::new(),
            do_same_when_disposed_skill_model: None,
            only_self_hci: false,
            satiated_target: None,
        })
    }

    /// `setTalentInfo(ch, requires)`.
    pub fn set_talent_info(
        &mut self,
        chs: &[u32],
        requires: &str,
    ) -> Result<(), GtsError> {
        self.entity.tags.push("talent".to_string());
        if requires == "action" || requires == "actionSkill" {
            self.entity.tags.push("action".to_string());
        }
        let chs_filter: Vec<u32> = chs.to_vec();
        if requires != "none" {
            let chs_filter = chs_filter.clone();
            // Playable only if active character is one of the talent characters.
            self.play_skill.base.user_filters.push(Rc::new(move |c| {
                let active = c.query_ids("$.my.active");
                active.into_iter().any(|id| {
                    c.state_by_id(id)
                        .map(|s| chs_filter.contains(&state_definition_id(&s)))
                        .unwrap_or(false)
                })
            }));
        }
        let chs_query = chs_filter.clone();
        self.play_skill.target_getters = vec![Rc::new(move |c| {
            my_characters(c)
                .into_iter()
                .filter(|s| chs_query.contains(&state_definition_id(s)))
                .collect()
        })];
        // TODO(actionSkill): additionally require target not controlled
        // (`!$.not.has($.typeStatus.tag("disableSkill"))`).
        Ok(())
    }

    /// `getSkills()` from card.ts.
    pub fn get_skills(&mut self) -> Result<Vec<SkillDefinition>, GtsError> {
        // `playSkill.id ??= this.getSubId();`
        if self.play_skill.base.id == 0.0 {
            self.play_skill.base.id = self.entity.get_sub_id()?;
        }
        // Keep playSkill contextOptions in sync with card contextOptions.
        self.play_skill.base.context_options = self.entity.context_options.clone();

        // Support adventureSpot: emit onAdventure event via staged operation.
        if self.entity.entity_type == "support"
            && self.entity.tags.iter().any(|t| t == "adventureSpot")
        {
            self.entity.staged_operations.push(Rc::new(|c| {
                let id = c.self_state().id();
                c.emit_event("onAdventure", id);
            }));
        }

        // Food card satiated post-operation.
        if let Some(satiated_target) = self.satiated_target.clone() {
            self.play_skill.base.post_operations.push(Rc::new(move |c| {
                let targets = satiated_target(c);
                for target in targets {
                    let target_id = target.id();
                    c.character_status(SATIATED_ID, target_id);
                }
            }));
        }

        // Event card: dispose self before play action unless onlySelfHci.
        if self.entity.entity_type == "eventCard" && !self.only_self_hci {
            self.play_skill.base.pre_operations.push(Rc::new(|c| {
                let id = c.self_id() as i64;
                c.dispose_target(id, true, Some("eventCardPlayed"));
            }));
        }

        // shouldFast() = !this.tags.includes("action")
        let tags = self.entity.tags.clone();
        self.play_skill.should_fast_fn =
            Some(Rc::new(move || !tags.iter().any(|t| t == "action")));

        // Default built-in play actions for equipment / support cards. The
        // staged operations list is captured at definition-build time (all
        // `on staged` / generated staging operations have been registered by
        // now).
        match self.entity.entity_type.as_str() {
            "equipment" => {
                let staged_operations = self.entity.staged_operations.clone();
                self.play_skill.base.action = Rc::new(move |c| {
                    // for (const ch of c.eventArg.targets) ch.equip(self)
                    let equipment_id = c.self_id() as i64;
                    for target_id in event_target_ids(c) {
                        c.equip(equipment_id, target_id);
                    }
                    for operation in &staged_operations {
                        operation(c);
                    }
                });
            }
            "support" => {
                let staged_operations = self.entity.staged_operations.clone();
                self.play_skill.base.action = Rc::new(move |c| {
                    // Target is the support card being replaced (if any).
                    let first_target = event_target_ids(c).into_iter().next();
                    if let Some(target) = first_target {
                        if c.query_by_id(target) {
                            c.dispose_target(
                                target,
                                true,
                                Some("targetOfSupportPlayed"),
                            );
                        }
                    }
                    let self_id = c.self_id() as i64;
                    let who = c.self_who();
                    let new_entity =
                        c.move_entity(self_id, who, "supports", "createSupport");
                    if new_entity.is_some() {
                        for operation in &staged_operations {
                            operation(c);
                        }
                    } else {
                        c.dispose_target(self_id, true, Some("overflow"));
                    }
                });
            }
            _ => {
                // eventCard uses `~action` from initiativeSkillAttributes;
                // action was already installed by the `~action` attribute.
            }
        }

        // `selfDiscard =play`: reuse play action for disposal-triggered skill.
        if let Some(skill_model) = self.do_same_when_disposed_skill_model.as_mut() {
            skill_model.base.action = self.play_skill.base.action.clone();
            let dispose_skill = skill_model.build_skill_definition()?;
            self.hand_skills.push(dispose_skill);
        }

        let mut skills = self.hand_skills.clone();
        skills.push(self.play_skill.build_skill_definition());
        skills.extend(self.entity.get_skills()?);
        Ok(skills)
    }

    pub fn get_entry(&mut self) -> Result<EntryResult<GetEntryResult>, GtsError> {
        self.entity.get_entry()
    }
}

// ---------------------------------------------------------------------------
// InitiativeSkill attributes shared with CardViewModel (card.ts + skill.ts)
// ---------------------------------------------------------------------------

fn apply_initiative_skill_attribute(card: &mut CardModel, attr: &super::gts_vm::AttrCall) -> bool {
    match attr.name.as_str() {
        "prepared" => {
            card.play_skill.attr_prepared();
            true
        }
        "hidden" => {
            card.play_skill.attr_hidden();
            true
        }
        "noEnergy" => {
            card.play_skill.attr_no_energy();
            true
        }
        "cost" => {
            let dice_type = attr
                .positionals
                .first()
                .and_then(arg_str)
                .map(dice_type_from_str)
                .unwrap_or(DiceType::Void);
            let amount = attr
                .positionals
                .get(1)
                .and_then(arg_i64)
                .unwrap_or(0) as i32;
            card.play_skill.attr_cost(dice_type, amount);
            true
        }
        "forcePlunging" => {
            card.play_skill.attr_force_plunging();
            true
        }
        "addTarget" => {
            if let Some(getter) = &attr.target_getter {
                card.play_skill.attr_add_target(getter.clone());
            }
            true
        }
        "filter" => {
            if let Some(filter) = &attr.filter {
                card.play_skill.attr_filter(filter.clone());
            }
            true
        }
        "~action" => {
            if let Some(operation) = &attr.operation {
                card.play_skill.attr_action(operation.clone());
            } else {
                card.play_skill.attr_action(block_operation(&attr.block));
            }
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// CardViewModel / EventCardViewModel / SupportViewModel / EquipmentViewModel
// ---------------------------------------------------------------------------

pub struct CardViewModel;

impl CardViewModel {
    /// CardViewModel attributes: EntityViewModel inherited `id` override,
    /// `undiscoverable`, `legend`, `disableTuning`, plus all
    /// `initiativeSkillAttributes`.
    pub fn apply_common_attribute(
        card: &mut CardModel,
        attr: &super::gts_vm::AttrCall,
    ) -> Result<bool, GtsError> {
        match attr.name.as_str() {
            "id" => {
                let id = attr
                    .positionals
                    .first()
                    .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
                    .map(|n| n as f64)
                    .ok_or_else(|| GtsError::data("id attribute requires number"))?;
                card.entity.id = id;
                card.play_skill.base.id = card.entity.get_sub_id()?;
                Ok(true)
            }
            "undiscoverable" => {
                card.entity.obtainable = false;
                Ok(true)
            }
            "legend" => {
                card.entity.tags.push("legend".to_string());
                card.play_skill.cost.insert(DiceType::Legend, 1);
                Ok(true)
            }
            "disableTuning" => {
                card.entity.disable_tuning = true;
                Ok(true)
            }
            _ => {
                if apply_initiative_skill_attribute(card, attr) {
                    Ok(true)
                } else {
                    Ok(false)
                }
            }
        }
    }
}

pub struct EventCardViewModel;

impl EventCardViewModel {
    pub fn parse(view: &View) -> Result<CardModel, GtsError> {
        let mut card = CardModel::new("eventCard")?;
        for attr in view.iter() {
            if CardViewModel::apply_common_attribute(&mut card, attr)? {
                continue;
            }
            match attr.name.as_str() {
                "on" => EventCardViewModel::apply_on(&mut card, attr)?,
                "once" => EntityViewModel::apply_on(&mut card.entity, attr, true)?,
                "talent" => {
                    let chs = parse_character_handles(attr.positionals.first());
                    let requires = attr
                        .positionals
                        .get(1)
                        .and_then(arg_str)
                        .unwrap_or("action");
                    card.entity.obtainable = false;
                    card.set_talent_info(&chs, requires)?;
                }
                "food" => EventCardViewModel::apply_food(&mut card, attr)?,
                _ => {
                    EntityViewModel::apply_attribute(&mut card.entity, attr)?;
                }
            }
        }
        Ok(card)
    }

    fn apply_on(
        card: &mut CardModel,
        attr: &super::gts_vm::AttrCall,
    ) -> Result<(), GtsError> {
        let event_name = attr
            .positionals
            .first()
            .and_then(arg_str)
            .unwrap_or("")
            .to_string();
        let maybe_mark = attr.positionals.get(1).and_then(arg_str);
        if event_name == "selfDiscard" && maybe_mark == Some("=play") {
            // DisposeSameVM.parse(subView, model)
            let mut skill_model = TriggeredSkillModel::new(
                &card.entity.entity_type,
                card.entity.context_options.clone(),
                "selfDiscard",
            );
            skill_model.base.id = card.entity.get_sub_id()?;
            apply_dispose_same_block(&mut skill_model, &attr.block)?;
            card.do_same_when_disposed_skill_model = Some(skill_model);
            return Ok(());
        }

        let only_self_hci = event_name == "selfHandCardInserted" && maybe_mark == Some("only");
        let mut skill_model = TriggeredSkillModel::new(
            &card.entity.entity_type,
            card.entity.context_options.clone(),
            &event_name,
        );
        skill_model.base.id = card.entity.get_sub_id()?;
        if let Some(filter) = &attr.filter {
            skill_model.base.user_filters.push(filter.clone());
        }
        if let Some(op) = &attr.operation {
            skill_model.base.action = op.clone();
        } else {
            skill_model.base.action = block_operation(&attr.block);
        }
        if only_self_hci {
            skill_model.base.post_operations.push(Rc::new(|c| {
                if c.self_area_type() != "removedEntities" {
                    let id = c.self_id() as i64;
                    c.dispose_target(id, true, Some("eventCardDrawn"));
                }
            }));
            card.only_self_hci = true;
        }
        let def = skill_model.build_skill_definition()?;
        card.hand_skills.push(def);
        Ok(())
    }

    fn apply_food(
        card: &mut CardModel,
        attr: &super::gts_vm::AttrCall,
    ) -> Result<(), GtsError> {
        card.entity.tags.push("food".to_string());
        match attr.positionals.first().and_then(arg_str) {
            Some("combat") => {
                card.satiated_target = Some(Rc::new(|c| {
                    my_characters(c)
                        .into_iter()
                        .filter(|s| {
                            // exclude characters that have Satiated status
                            !c.query_ids("$.has.typeStatus.def(303300)")
                                .contains(&s.id())
                        })
                        .collect()
                }));
                let options = CombatFoodOptions::from_view(&attr.block);
                let satiated_filter = options
                    .satiated_filter
                    .unwrap_or(SatiatedFilter::ExistsNot);
                match satiated_filter {
                    SatiatedFilter::AllNot => {
                        card.play_skill.base.user_filters.push(Rc::new(|c| {
                            !c.query_ids("$.my.character.has($.typeStatus.def(303300))")
                                .is_empty()
                        }));
                    }
                    SatiatedFilter::ExistsNot => {
                        card.play_skill.base.user_filters.push(Rc::new(|c| {
                            !c.query_ids(
                                "$.my.character.exclude($.has.typeStatus.def(303300))",
                            )
                            .is_empty()
                        }));
                    }
                }
            }
            _ => {
                let options = FoodOptions::from_view(&attr.block);
                if options.no_satiated != Some(true) {
                    card.satiated_target = Some(Rc::new(|c| {
                        // target is eventArg.targets[0]
                        c.event_arg()
                            .get("targets")
                            .and_then(|t| t.as_array())
                            .and_then(|arr| arr.first())
                            .and_then(|t| {
                                if let Some(id) = arg_i64(t) {
                                    Some(id)
                                } else {
                                    t.get("id").and_then(arg_i64)
                                }
                            })
                            .and_then(|id| c.state_by_id(id))
                            .into_iter()
                            .collect()
                    }));
                }
                let injured_only = options.injured_only.unwrap_or(false);
                let food_omit_injured_only = false; // TODO: read c.state.versionBehavior.foodOmitInjuredOnly at parse time
                card.play_skill.target_getters.push(Rc::new(move |c| {
                    let mut states = my_characters(c);
                    if injured_only && !food_omit_injured_only {
                        states.retain(|s| {
                            // query.var("health","<","maxHealth")
                            c.query_ids(&format!("$.var.health<maxHealth"))
                                .contains(&s.id())
                        });
                    }
                    states
                        .into_iter()
                        .filter(|s| {
                            !c.query_ids("$.has.typeStatus.def(303300)")
                                .contains(&s.id())
                        })
                        .collect()
                }));
            }
        }
        Ok(())
    }
}

/// Placeholder until versionBehavior lookup is threaded into the VM parse
/// context (the TS code reads `c.state.versionBehavior.foodOmitInjuredOnly`).
fn c_version_behavior_food_omit_flag(_c: &dyn SkillContextHost) -> bool {
    false
}

fn apply_dispose_same_block(
    skill_model: &mut TriggeredSkillModel,
    block: &View,
) -> Result<(), GtsError> {
    for attr in block.iter() {
        match attr.name.as_str() {
            "when" => {
                if let Some(filter) = &attr.filter {
                    skill_model.base.user_filters.push(filter.clone());
                }
            }
            "abortPreview" => {
                skill_model.base.pre_operations.push(Rc::new(|c| {
                    let _ = c.abort_preview();
                }));
            }
            _ => {}
        }
    }
    Ok(())
}

pub struct SupportViewModel;

impl SupportViewModel {
    pub fn parse(view: &View) -> Result<CardModel, GtsError> {
        let mut card = CardModel::new("support")?;
        for attr in view.iter() {
            if CardViewModel::apply_common_attribute(&mut card, attr)? {
                continue;
            }
            match attr.name.as_str() {
                "adventureSpot" => {
                    card.entity.obtainable = false;
                    card.entity.tags.push("adventureSpot".to_string());
                    card.entity.set_variable(
                        "exp",
                        1,
                        &GtsVariableOptions {
                            append: Some(GtsAppendSpec::Bool(true)),
                            ..Default::default()
                        },
                    )?;
                }
                "elementalBlessing" => {
                    SupportViewModel::apply_elemental_blessing(&mut card, attr)?;
                }
                _ => {
                    EntityViewModel::apply_attribute(&mut card.entity, attr)?;
                }
            }
        }
        Ok(card)
    }

    fn apply_elemental_blessing(
        card: &mut CardModel,
        attr: &super::gts_vm::AttrCall,
    ) -> Result<(), GtsError> {
        let type1 = attr
            .positionals
            .first()
            .and_then(arg_str)
            .map(dice_type_from_str)
            .unwrap_or(DiceType::Omni);
        let type2 = attr
            .positionals
            .get(1)
            .and_then(arg_str)
            .map(dice_type_from_str)
            .unwrap_or(DiceType::Omni);
        card.entity.obtainable = false;
        card.entity.tags.push("blessing".to_string());

        let mut auto_play_skill = TriggeredSkillModel::new(
            &card.entity.entity_type,
            card.entity.context_options.clone(),
            "actionPhase",
        );
        auto_play_skill.base.id = card.entity.get_sub_id()?;
        auto_play_skill.enable_hand_triggering = true;
        auto_play_skill.enable_pile_triggering = true;
        auto_play_skill.base.user_filters.push(Rc::new(move |c| {
            if c.self_area_type() == "supports" {
                return false;
            }
            let elements = c.player_elements();
            let want1 = dice_to_damage(type1);
            let want2 = dice_to_damage(type2);
            let mut set = elements;
            set.sort_by_key(|e| format!("{e:?}"));
            set.dedup();
            set.len() == 2
                && want1.map(|w| set.contains(&w)).unwrap_or(false)
                && want2.map(|w| set.contains(&w)).unwrap_or(false)
        }));
        auto_play_skill.base.action = Rc::new(move |c| {
            let self_state = c.self_state();
            let self_id = self_state.id();
            // If in pile, draw it first.
            if c.self_area_type() == "pile" {
                c.draw_cards(self_id);
            }
            // If not in hand (overflowed), do nothing.
            if c.self_area_type() != "hands" {
                return;
            }
            let definition_id = state_definition_id(&self_state);
            // Discard all cards with the same definition id off-stage.
            let same = c.query_ids(&format!("$.my.offStage.def({definition_id})"));
            for card_id in same {
                c.discard(card_id);
            }
            let who = c.self_who();
            c.create_entity("support", definition_id, who, "supports");
            c.convert_dice(type1, 2);
            c.convert_dice(type2, 2);
        });
        let def = auto_play_skill.build_skill_definition()?;
        card.entity.skill_list.push(def);
        Ok(())
    }
}

fn dice_to_damage(d: DiceType) -> Option<DamageType> {
    match d {
        DiceType::Cryo => Some(DamageType::Cryo),
        DiceType::Hydro => Some(DamageType::Hydro),
        DiceType::Pyro => Some(DamageType::Pyro),
        DiceType::Electro => Some(DamageType::Electro),
        DiceType::Anemo => Some(DamageType::Anemo),
        DiceType::Geo => Some(DamageType::Geo),
        DiceType::Dendro => Some(DamageType::Dendro),
        _ => None,
    }
}

pub struct EquipmentViewModel;

impl EquipmentViewModel {
    pub fn parse(view: &View) -> Result<CardModel, GtsError> {
        let mut card = CardModel::new("equipment")?;
        for attr in view.iter() {
            if CardViewModel::apply_common_attribute(&mut card, attr)? {
                continue;
            }
            match attr.name.as_str() {
                "weapon" => {
                    let weapon_type = attr
                        .positionals
                        .first()
                        .and_then(arg_str)
                        .unwrap_or("sword")
                        .to_string();
                    card.entity.tags.push("weapon".to_string());
                    card.entity.tags.push(weapon_type.clone());
                    let query_name: &'static str = match weapon_type.as_str() {
                        "sword" => "$.my.character.tag(sword)",
                        "claymore" => "$.my.character.tag(claymore)",
                        "pole" => "$.my.character.tag(pole)",
                        "catalyst" => "$.my.character.tag(catalyst)",
                        "bow" => "$.my.character.tag(bow)",
                        _ => "$.my.character",
                    };
                    card.play_skill.target_getters = vec![query_target_getter(query_name)];
                }
                "artifact" => {
                    card.entity.tags.push("artifact".to_string());
                }
                "technique" => {
                    card.entity.tags.push("technique".to_string());
                    // TODO: parse TechniqueViewModel attributes (`target`,
                    // `nightsoul`, `skill` -> TechniqueSkillViewModel) once the
                    // technique VM draft is ported. Body retains tags/skill
                    // wiring in the model layer.
                }
                "talent" => {
                    let chs = parse_character_handles(attr.positionals.first());
                    let requires = attr
                        .positionals
                        .get(1)
                        .and_then(arg_str)
                        .unwrap_or("actionSkill");
                    card.entity.obtainable = false;
                    card.set_talent_info(&chs, requires)?;
                }
                _ => {
                    EntityViewModel::apply_attribute(&mut card.entity, attr)?;
                }
            }
        }
        Ok(card)
    }
}

fn parse_character_handles(value: Option<&serde_json::Value>) -> Vec<u32> {
    match value {
        Some(v) => {
            if let Some(arr) = v.as_array() {
                arr.iter()
                    .filter_map(|x| arg_i64(x).map(|n| n as u32))
                    .collect()
            } else {
                arg_i64(v).map(|n| vec![n as u32]).unwrap_or_default()
            }
        }
        None => Vec::new(),
    }
}
