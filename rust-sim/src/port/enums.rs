// Ported from packages/typings/src/common_enums.ts (piovium/genius-invokation).
#![allow(dead_code)]
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DiceType {
    Void, Cryo, Hydro, Pyro, Electro, Anemo, Geo, Dendro, Omni,
    Aligned, Energy, Legend, SpecialEnergy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DamageType {
    Physical, Cryo, Hydro, Pyro, Electro, Anemo, Geo, Dendro, Piercing, Heal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Aura { None, Cryo, Hydro, Pyro, Electro, Dendro, CryoDendro }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Reaction {
    Melt, Vaporize, Overloaded, Superconduct, ElectroCharged, Frozen,
    SwirlCryo, SwirlHydro, SwirlPyro, SwirlElectro,
    CrystallizeCryo, CrystallizeHydro, CrystallizePyro, CrystallizeElectro,
    Burning, Bloom, Quicken,
    LunarElectroCharged, LunarBloom, LunarCrystallizeHydro,
}

impl Reaction {
    pub fn as_str(&self) -> &'static str {
        match self {
            Reaction::Melt => "Melt", Reaction::Vaporize => "Vaporize", Reaction::Overloaded => "Overloaded",
            Reaction::Superconduct => "Superconduct", Reaction::ElectroCharged => "Electro-Charged",
            Reaction::Frozen => "Frozen", Reaction::SwirlCryo => "Cryo Swirl", Reaction::SwirlHydro => "Hydro Swirl",
            Reaction::SwirlPyro => "Pyro Swirl", Reaction::SwirlElectro => "Electro Swirl",
            Reaction::CrystallizeCryo => "Cryo Crystallize", Reaction::CrystallizeHydro => "Hydro Crystallize",
            Reaction::CrystallizePyro => "Pyro Crystallize", Reaction::CrystallizeElectro => "Electro Crystallize",
            Reaction::Burning => "Burning", Reaction::Bloom => "Bloom", Reaction::Quicken => "Quicken",
            Reaction::LunarElectroCharged => "Lunar-Charged", Reaction::LunarBloom => "Lunar-Bloom",
            Reaction::LunarCrystallizeHydro => "Lunar-Crystallize",
        }
    }
    pub fn is_lunar(&self) -> bool {
        matches!(self, Reaction::LunarElectroCharged | Reaction::LunarBloom | Reaction::LunarCrystallizeHydro)
    }
}

pub type LunarReaction = Reaction;

pub const CHARACTER_TAG_SHIELD: u32 = 1 << 0;
pub const CHARACTER_TAG_BARRIER: u32 = 1 << 1;
pub const CHARACTER_TAG_DISABLE_SKILL: u32 = 1 << 2;
pub const CHARACTER_TAG_NIGHTSOULS_BLESSING: u32 = 1 << 3;
pub const CHARACTER_TAG_BOND_OF_LIFE: u32 = 1 << 4;
pub const CARD_TAG_ABYSS: u32 = 1 << 0;
pub const CARD_TAG_CONDUCTIVE: u32 = 1 << 1;
