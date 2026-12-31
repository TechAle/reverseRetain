// Ported from packages/core/src/base/reaction.ts (piovium/genius-invokation).
#![allow(dead_code)]
use super::enums::{Aura, DamageType, LunarReaction, Reaction};

pub type ReactionEntry = (Aura, Option<Reaction>);

/// Complete REACTION_MAP including CryoDendro dual aura.
pub fn reaction_map(aura: Aura, dmg: DamageType) -> ReactionEntry {
    use Aura as A; use DamageType as D; use Reaction as R;
    match (aura, dmg) {
        (A::None, D::Cryo) => (A::Cryo, None), (A::None, D::Hydro) => (A::Hydro, None),
        (A::None, D::Pyro) => (A::Pyro, None), (A::None, D::Electro) => (A::Electro, None),
        (A::None, D::Anemo) => (A::None, None), (A::None, D::Geo) => (A::None, None),
        (A::None, D::Dendro) => (A::Dendro, None),
        (A::Cryo, D::Cryo) => (A::Cryo, None), (A::Cryo, D::Hydro) => (A::None, Some(R::Frozen)),
        (A::Cryo, D::Pyro) => (A::None, Some(R::Melt)), (A::Cryo, D::Electro) => (A::None, Some(R::Superconduct)),
        (A::Cryo, D::Anemo) => (A::None, Some(R::SwirlCryo)), (A::Cryo, D::Geo) => (A::None, Some(R::CrystallizeCryo)),
        (A::Cryo, D::Dendro) => (A::CryoDendro, None),
        (A::Hydro, D::Cryo) => (A::None, Some(R::Frozen)), (A::Hydro, D::Hydro) => (A::Hydro, None),
        (A::Hydro, D::Pyro) => (A::None, Some(R::Vaporize)), (A::Hydro, D::Electro) => (A::None, Some(R::ElectroCharged)),
        (A::Hydro, D::Anemo) => (A::None, Some(R::SwirlHydro)), (A::Hydro, D::Geo) => (A::None, Some(R::CrystallizeHydro)),
        (A::Hydro, D::Dendro) => (A::None, Some(R::Bloom)),
        (A::Pyro, D::Cryo) => (A::None, Some(R::Melt)), (A::Pyro, D::Hydro) => (A::None, Some(R::Vaporize)),
        (A::Pyro, D::Pyro) => (A::Pyro, None), (A::Pyro, D::Electro) => (A::None, Some(R::Overloaded)),
        (A::Pyro, D::Anemo) => (A::None, Some(R::SwirlPyro)), (A::Pyro, D::Geo) => (A::None, Some(R::CrystallizePyro)),
        (A::Pyro, D::Dendro) => (A::None, Some(R::Burning)),
        (A::Electro, D::Cryo) => (A::None, Some(R::Superconduct)), (A::Electro, D::Hydro) => (A::None, Some(R::ElectroCharged)),
        (A::Electro, D::Pyro) => (A::None, Some(R::Overloaded)), (A::Electro, D::Electro) => (A::Electro, None),
        (A::Electro, D::Anemo) => (A::None, Some(R::SwirlElectro)), (A::Electro, D::Geo) => (A::None, Some(R::CrystallizeElectro)),
        (A::Electro, D::Dendro) => (A::None, Some(R::Quicken)),
        (A::Dendro, D::Cryo) => (A::CryoDendro, None), (A::Dendro, D::Hydro) => (A::None, Some(R::Bloom)),
        (A::Dendro, D::Pyro) => (A::None, Some(R::Burning)), (A::Dendro, D::Electro) => (A::None, Some(R::Quicken)),
        (A::Dendro, D::Anemo) => (A::Dendro, None), (A::Dendro, D::Geo) => (A::Dendro, None),
        (A::Dendro, D::Dendro) => (A::Dendro, None),
        (A::CryoDendro, D::Cryo) => (A::CryoDendro, None), (A::CryoDendro, D::Hydro) => (A::Dendro, Some(R::Frozen)),
        (A::CryoDendro, D::Pyro) => (A::Dendro, Some(R::Melt)), (A::CryoDendro, D::Electro) => (A::Dendro, Some(R::Superconduct)),
        (A::CryoDendro, D::Anemo) => (A::Dendro, Some(R::SwirlCryo)), (A::CryoDendro, D::Geo) => (A::Dendro, Some(R::CrystallizeCryo)),
        (A::CryoDendro, D::Dendro) => (A::CryoDendro, None),
        (_, D::Physical) | (_, D::Piercing) | (_, D::Heal) => (aura, None),
    }
}

pub fn reaction_relatives(reaction: Reaction) -> (DamageType, DamageType) {
    use DamageType as D; use Reaction as R;
    match reaction {
        R::Melt => (D::Pyro, D::Cryo), R::Vaporize => (D::Pyro, D::Hydro), R::Overloaded => (D::Pyro, D::Electro),
        R::Superconduct => (D::Cryo, D::Electro), R::ElectroCharged => (D::Hydro, D::Electro),
        R::Frozen => (D::Cryo, D::Hydro), R::SwirlCryo => (D::Cryo, D::Anemo), R::SwirlHydro => (D::Hydro, D::Anemo),
        R::SwirlPyro => (D::Pyro, D::Anemo), R::SwirlElectro => (D::Electro, D::Anemo),
        R::CrystallizeCryo => (D::Cryo, D::Geo), R::CrystallizeHydro => (D::Hydro, D::Geo),
        R::CrystallizePyro => (D::Pyro, D::Geo), R::CrystallizeElectro => (D::Electro, D::Geo),
        R::Burning => (D::Pyro, D::Dendro), R::Bloom => (D::Dendro, D::Hydro), R::Quicken => (D::Dendro, D::Electro),
        R::LunarElectroCharged => (D::Hydro, D::Electro), R::LunarBloom => (D::Dendro, D::Hydro),
        R::LunarCrystallizeHydro => (D::Hydro, D::Geo),
    }
}

pub fn luna_remapping(r: Reaction) -> Reaction {
    use Reaction as R;
    match r { R::ElectroCharged => R::LunarElectroCharged, R::Bloom => R::LunarBloom, R::CrystallizeHydro => R::LunarCrystallizeHydro, _ => r }
}

pub fn get_reaction(target_aura: Aura, dmg: DamageType, enabled_lunar: &[LunarReaction]) -> (Aura, Option<Reaction>) {
    if matches!(dmg, DamageType::Physical | DamageType::Piercing | DamageType::Heal) {
        return (target_aura, None);
    }
    let (new_aura, r) = reaction_map(target_aura, dmg);
    let Some(r) = r else { return (new_aura, None); };
    let remapped = luna_remapping(r);
    if enabled_lunar.contains(&remapped) { (new_aura, Some(remapped)) } else { (new_aura, Some(r)) }
}

pub fn is_reaction_related_to(target_aura: Aura, dmg: DamageType, target: DamageType) -> bool {
    let (_, reaction) = get_reaction(target_aura, dmg, &[]);
    match reaction { Some(r) => { let (a, b) = reaction_relatives(r); a == target || b == target }, None => false }
}

pub fn get_swirled_element(reaction: Option<Reaction>) -> Option<DamageType> {
    use DamageType as D; use Reaction as R;
    match reaction { Some(R::SwirlCryo) => Some(D::Cryo), Some(R::SwirlElectro) => Some(D::Electro), Some(R::SwirlHydro) => Some(D::Hydro), Some(R::SwirlPyro) => Some(D::Pyro), _ => None }
}

// Conversions between the sandbox's string model and the typed port.
pub fn aura_from_str(s: Option<&str>) -> Aura {
    match s { None => Aura::None, Some("Cryo") => Aura::Cryo, Some("Hydro") => Aura::Hydro, Some("Pyro") => Aura::Pyro, Some("Electro") => Aura::Electro, Some("Dendro") => Aura::Dendro, Some("CryoDendro") => Aura::CryoDendro, _ => Aura::None }
}
pub fn aura_to_str(a: Aura) -> Option<String> {
    match a { Aura::None => None, Aura::Cryo => Some("Cryo".into()), Aura::Hydro => Some("Hydro".into()), Aura::Pyro => Some("Pyro".into()), Aura::Electro => Some("Electro".into()), Aura::Dendro => Some("Dendro".into()), Aura::CryoDendro => Some("CryoDendro".into()) }
}
pub fn damage_from_str(s: &str) -> DamageType {
    match s { "Physical" => DamageType::Physical, "Cryo" => DamageType::Cryo, "Hydro" => DamageType::Hydro, "Pyro" => DamageType::Pyro, "Electro" => DamageType::Electro, "Anemo" => DamageType::Anemo, "Geo" => DamageType::Geo, "Dendro" => DamageType::Dendro, "Piercing" => DamageType::Piercing, "Heal" => DamageType::Heal, _ => DamageType::Physical }
}
