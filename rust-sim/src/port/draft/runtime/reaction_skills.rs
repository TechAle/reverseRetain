//! Port of `packages/core/src/runtime/reaction_skills.ts`
//! (piovium/genius-invokation).
//!
//! Built-in reaction skill definitions for elemental / lunar reactions. Each
//! definition triggers on `modifyReaction` and runs an inline action built with
//! `SkillContext.wrapCallback(SkillContextOptions.plain, ...)`, marking the
//! context with `CALLED_FROM_REACTION` so `SkillContext.damage` / `switchActive`
//! propagate `fromReaction`.
//!
//! The TS file registers these lazily via `getReactionSkill(reaction)`; Rust
//! exposes both a single lookup and a full map/vector for `SkillRuntime`.
#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::Arc;

use crate::port::draft::engine::contracts::{
    self, DamageInfo, EngineError, EventArgKind, ModifyReactionEventArgData, SkillDefinition,
    TriggerOn,
};
use crate::port::draft::engine::contracts::EventName;
use crate::port::draft::query::dollar::Dollar;
use crate::port::draft::runtime::skill_context::{
    SkillContext, SkillContextOptions, Target,
};
use crate::port::draft::runtime::reactive::RxEntityState;
use crate::port::enums::{DamageType, Reaction};

// ---------------------------------------------------------------------------
// Handles (numeric definition ids from data/type.ts)
// ---------------------------------------------------------------------------

pub const FROZEN: u32 = 106;
pub const CRYSTALLIZE: u32 = 111;
pub const BURNING_FLAME: u32 = 115;
pub const DENDRO_CORE: u32 = 116;
pub const CATALYZING_FIELD: u32 = 117;
pub const THUNDERCLOUD: u32 = 205;
pub const LUNAR_SYMPHONY: u32 = 211;

/// Marker corresponding to `export const CALLED_FROM_REACTION: unique symbol`.
/// The real reaction value is stored in [`SkillContext::called_from_reaction`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalledFromReaction;

pub const CALLED_FROM_REACTION: CalledFromReaction = CalledFromReaction;

/// `ReactionSkillDefinition = TriggeredSkillDefinition<"modifyReaction">`.
/// The ported engine draft uses one concrete `SkillDefinition` shape; the
/// trigger is `TriggerOn::Event(EventName::ModifyReaction)`.
pub type ReactionSkillDefinition = SkillDefinition;

/// Stable numeric id for a reaction skill definition. TS uses the reaction
/// enum number (`id: reaction`); the Rust port keeps a deterministic mapping.
pub fn reaction_skill_id(reaction: Reaction) -> u32 {
    match reaction {
        Reaction::Melt => 1,
        Reaction::Vaporize => 2,
        Reaction::Overloaded => 3,
        Reaction::Superconduct => 4,
        Reaction::ElectroCharged => 5,
        Reaction::Frozen => 6,
        Reaction::SwirlCryo => 7,
        Reaction::SwirlHydro => 8,
        Reaction::SwirlPyro => 9,
        Reaction::SwirlElectro => 10,
        Reaction::CrystallizeCryo => 11,
        Reaction::CrystallizeHydro => 12,
        Reaction::CrystallizePyro => 13,
        Reaction::CrystallizeElectro => 14,
        Reaction::Burning => 15,
        Reaction::Bloom => 16,
        Reaction::Quicken => 17,
        Reaction::LunarElectroCharged => 18,
        Reaction::LunarBloom => 19,
        Reaction::LunarCrystallizeHydro => 20,
    }
}

// ---------------------------------------------------------------------------
// Definition helper
// ---------------------------------------------------------------------------

type ReactionAction =
    Arc<dyn Fn(&mut SkillContext) -> Result<(), EngineError> + Send + Sync>;

fn define_reaction_skill(reaction: Reaction, action: ReactionAction) -> Arc<SkillDefinition> {
    let options = SkillContextOptions::plain();
    let action_for_cb = action.clone();
    let wrapped_action = SkillContext::wrap_action_callback(options.clone(), move |context| {
        // `Reflect.set(context, CALLED_FROM_REACTION, reaction)` in TS.
        context.called_from_reaction = Some(reaction);
        action_for_cb(context)
    });
    let wrapped_filter =
        SkillContext::wrap_filter_callback(options, move |_context| Ok(true));
    Arc::new(SkillDefinition {
        owner_type: contracts::OwnerType::Character,
        skill_type: None,
        id: reaction_skill_id(reaction),
        action: wrapped_action,
        filter: wrapped_filter,
        usage_per_round_variable_name: None,
        trigger_on: TriggerOn::Event(EventName::ModifyReaction),
        initiative_skill_config: None,
    })
}

// ---------------------------------------------------------------------------
// Event-arg helpers (TS accesses context.eventArg as ModifyReactionEventArg)
// ---------------------------------------------------------------------------

fn reaction_data(context: &SkillContext) -> Option<&ModifyReactionEventArgData> {
    match &context.raw_event_arg.kind {
        EventArgKind::ModifyReaction(d) => Some(d),
        _ => None,
    }
}

fn reaction_target_id(context: &SkillContext) -> Option<i64> {
    reaction_data(context).map(|d| d.reaction_info.target.id)
}

fn reaction_where(context: &SkillContext) -> &'static str {
    reaction_data(context).map(|d| d.where_).unwrap_or("my")
}

fn reaction_here(context: &SkillContext) -> &'static str {
    reaction_data(context).map(|d| d.here).unwrap_or("opp")
}

fn reaction_from_damage(context: &SkillContext) -> Option<DamageInfo> {
    reaction_data(context).and_then(|d| d.reaction_info.from_damage.clone())
}

fn where_to_who(where_: &str) -> crate::port::draft::runtime::skill_context::Who {
    use crate::port::draft::runtime::skill_context::Who;
    if where_ == "opp" {
        Who::Opp
    } else {
        Who::My
    }
}

/// `charactersExcept(context)`: characters of `eventArg.where` excluding the
/// reaction target id.
fn characters_except_target(context: &SkillContext, target_id: i64) -> Target {
    let dollar = Dollar::new();
    let base = if reaction_where(context) == "my" {
        dollar.my().character()
    } else {
        dollar.opp().character()
    };
    let excluded = base.exclude(&dollar.id(target_id));
    Target::query(&excluded)
}

fn target_is_active(context: &SkillContext, target_id: i64) -> bool {
    let state = context.raw_state();
    let Some(area) = contracts::get_entity_area(&state, target_id).ok() else {
        return false;
    };
    let who = contracts::area_who(&area);
    state.players[who as usize].active_character_id == target_id
}

// ---------------------------------------------------------------------------
// Reaction skill table
// ---------------------------------------------------------------------------

fn build_reaction_skills() -> HashMap<Reaction, Arc<SkillDefinition>> {
    let mut skills: HashMap<Reaction, Arc<SkillDefinition>> = HashMap::new();

    // Overloaded: if the target is active, switch the owner to their next
    // character.
    skills.insert(
        Reaction::Overloaded,
        define_reaction_skill(
            Reaction::Overloaded,
            Arc::new(|context| {
                let Some(target_id) = reaction_target_id(context) else {
                    return Ok(());
                };
                if target_is_active(context, target_id) {
                    let next = if reaction_where(context) == "my" {
                        Target::my_next()
                    } else {
                        Target::opp_next()
                    };
                    context.switch_active(next)?;
                }
                Ok(())
            }),
        ),
    );

    // Superconduct / Electro-Charged: piercing 1 to all other characters of the
    // target's side when the reaction was triggered from damage.
    let pierce_to_other: ReactionAction = Arc::new(|context| {
        if reaction_from_damage(context).is_some() {
            if let Some(target_id) = reaction_target_id(context) {
                let targets = characters_except_target(context, target_id);
                context.damage(DamageType::Piercing, 1, targets)?;
            }
        }
        Ok(())
    });
    skills.insert(
        Reaction::Superconduct,
        define_reaction_skill(Reaction::Superconduct, pierce_to_other.clone()),
    );
    skills.insert(
        Reaction::ElectroCharged,
        define_reaction_skill(Reaction::ElectroCharged, pierce_to_other),
    );

    // Frozen: apply Frozen status to the target character.
    skills.insert(
        Reaction::Frozen,
        define_reaction_skill(
            Reaction::Frozen,
            Arc::new(|context| {
                let Some(target_id) = reaction_target_id(context) else {
                    return Ok(());
                };
                context.character_status(
                    FROZEN,
                    Some(Target::id(target_id)),
                    Default::default(),
                )?;
                Ok(())
            }),
        ),
    );

    // Swirl variants: 1 elemental damage to all other characters of that side.
    fn swirl_skill(reaction: Reaction, element: DamageType) -> Arc<SkillDefinition> {
        define_reaction_skill(
            reaction,
            Arc::new(move |context| {
                let Some(target_id) = reaction_target_id(context) else {
                    return Ok(());
                };
                let targets = characters_except_target(context, target_id);
                context.damage(element, 1, targets)
            }),
        )
    }
    skills.insert(Reaction::SwirlCryo, swirl_skill(Reaction::SwirlCryo, DamageType::Cryo));
    skills.insert(Reaction::SwirlHydro, swirl_skill(Reaction::SwirlHydro, DamageType::Hydro));
    skills.insert(Reaction::SwirlPyro, swirl_skill(Reaction::SwirlPyro, DamageType::Pyro));
    skills.insert(Reaction::SwirlElectro, swirl_skill(Reaction::SwirlElectro, DamageType::Electro));

    // Crystallize: create the Crystallize combat status on the target's side.
    fn crystallize_skill(reaction: Reaction) -> Arc<SkillDefinition> {
        define_reaction_skill(
            reaction,
            Arc::new(|context| {
                let who = where_to_who(reaction_here(context));
                context.combat_status(CRYSTALLIZE, who, Default::default())?;
                Ok(())
            }),
        )
    }
    skills.insert(
        Reaction::CrystallizeCryo,
        crystallize_skill(Reaction::CrystallizeCryo),
    );
    skills.insert(
        Reaction::CrystallizeHydro,
        crystallize_skill(Reaction::CrystallizeHydro),
    );
    skills.insert(
        Reaction::CrystallizePyro,
        crystallize_skill(Reaction::CrystallizePyro),
    );
    skills.insert(
        Reaction::CrystallizeElectro,
        crystallize_skill(Reaction::CrystallizeElectro),
    );

    // Burning: summon Burning Flame on the target's side.
    skills.insert(
        Reaction::Burning,
        define_reaction_skill(
            Reaction::Burning,
            Arc::new(|context| {
                let who = where_to_who(reaction_here(context));
                context.summon(BURNING_FLAME, who, Default::default())?;
                Ok(())
            }),
        ),
    );

    // Bloom: combat status Dendro Core.
    skills.insert(
        Reaction::Bloom,
        define_reaction_skill(
            Reaction::Bloom,
            Arc::new(|context| {
                let who = where_to_who(reaction_here(context));
                context.combat_status(DENDRO_CORE, who, Default::default())?;
                Ok(())
            }),
        ),
    );

    // Quicken: combat status Catalyzing Field.
    skills.insert(
        Reaction::Quicken,
        define_reaction_skill(
            Reaction::Quicken,
            Arc::new(|context| {
                let who = where_to_who(reaction_here(context));
                context.combat_status(CATALYZING_FIELD, who, Default::default())?;
                Ok(())
            }),
        ),
    );

    // Lunar Electro-Charged: summon Thundercloud.
    skills.insert(
        Reaction::LunarElectroCharged,
        define_reaction_skill(
            Reaction::LunarElectroCharged,
            Arc::new(|context| {
                let who = where_to_who(reaction_here(context));
                context.summon(THUNDERCLOUD, who, Default::default())?;
                Ok(())
            }),
        ),
    );

    // Lunar Bloom: attach cost reduction to a random non-free hand card on the
    // target's side (myHandsNotFree / oppHandsNotFree macros).
    skills.insert(
        Reaction::LunarBloom,
        define_reaction_skill(
            Reaction::LunarBloom,
            Arc::new(|context| {
                let dollar = Dollar::new();
                let macro_query = if reaction_here(context) == "my" {
                    dollar.macros().myHandsNotFree()
                } else {
                    dollar.macros().oppHandsNotFree()
                };
                let hands: Vec<RxEntityState> = context.query_all(&macro_query);
                if !hands.is_empty() {
                    let chosen = context
                        .random(&hands)
                        .unwrap_or_else(|| hands[0].clone());
                    context.attach_cost_reduction(Target::id(chosen.id()), 1)?;
                }
                Ok(())
            }),
        ),
    );

    // Lunar Crystallize (Hydro): create Lunar Symphony hand card on the target's
    // side.
    skills.insert(
        Reaction::LunarCrystallizeHydro,
        define_reaction_skill(
            Reaction::LunarCrystallizeHydro,
            Arc::new(|context| {
                let who = where_to_who(reaction_here(context));
                context.create_hand_card(LUNAR_SYMPHONY, who)?;
                Ok(())
            }),
        ),
    );

    skills
}

/// `getReactionSkill(reaction)` from reaction_skills.ts.
///
/// TS lazily initializes the table once; Rust builds the map deterministically
/// (definitions are cheap, `Arc` cloned) which avoids hidden global state.
pub fn get_reaction_skill(reaction: Reaction) -> Option<Arc<ReactionSkillDefinition>> {
    build_reaction_skills().remove(&reaction)
}

/// Full reaction -> skill map (useful for `SkillRuntime::reaction_skill`
/// implementations and tests).
pub fn reaction_skills() -> HashMap<Reaction, Arc<ReactionSkillDefinition>> {
    build_reaction_skills()
}

/// All reaction skill definitions as a vector.
pub fn all_reaction_skills() -> Vec<Arc<ReactionSkillDefinition>> {
    build_reaction_skills().into_values().collect()
}

/// Reactions that actually define a built-in core skill. `Melt`, `Vaporize`,
/// and `LunarCrystallizeElectro` have only damage-reaction multipliers and no
/// extra on-reaction skill body in TS.
pub const REACTIONS_WITH_SKILLS: &[Reaction] = &[
    Reaction::Overloaded,
    Reaction::Superconduct,
    Reaction::ElectroCharged,
    Reaction::Frozen,
    Reaction::SwirlCryo,
    Reaction::SwirlHydro,
    Reaction::SwirlPyro,
    Reaction::SwirlElectro,
    Reaction::CrystallizeCryo,
    Reaction::CrystallizeHydro,
    Reaction::CrystallizePyro,
    Reaction::CrystallizeElectro,
    Reaction::Burning,
    Reaction::Bloom,
    Reaction::Quicken,
    Reaction::LunarElectroCharged,
    Reaction::LunarBloom,
    Reaction::LunarCrystallizeHydro,
];

/// TS name alias for [`get_reaction_skill`].
pub fn getReactionSkill(reaction: Reaction) -> Option<Arc<ReactionSkillDefinition>> {
    get_reaction_skill(reaction)
}
