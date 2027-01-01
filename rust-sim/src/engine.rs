use crate::model::{capitalize, cost_text, CardDef, CostPart, Data, DeckDef, ELEMENTS, BASIC_ELEMENTS};
use rand::seq::SliceRandom;
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub type GResult = Result<String, String>;

macro_rules! logf {
    ($g:expr, $($arg:tt)*) => {{
        if $g.log_enabled { let _s = format!($($arg)*); $g.add_log(_s); }
    }};
}
pub(crate) use logf;


#[derive(Clone)]
enum DiceReq { Elem(String), Same(i32), Any(i32) }

pub fn transfiguration_pair(name: &str) -> Option<(&'static str, &'static str)> {
    match name {
        "Elemental Transfiguration: Superconduct Blessing" | "Superconduct Blessing: Deep Freeze" | "Superconduct Blessing: Electric Surge" => Some(("Cryo", "Electro")),
        "Elemental Transfiguration: Vaporize Blessing" | "Vaporize Blessing: Wild Waves" | "Vaporize Blessing: Searing Burn" => Some(("Hydro", "Pyro")),
        "Elemental Transfiguration: Bloom Blessing" | "Bloom Blessing: Amrita" | "Bloom Blessing: Overgrow" => Some(("Hydro", "Dendro")),
        "Elemental Transfiguration: Lava Blessing" | "Lava Blessing: Turnfire" | "Lava Blessing: Remelting" => Some(("Pyro", "Geo")),
        "Elemental Transfiguration: Rimegrass Blessing" | "Rimegrass Blessing: Thorn Frost" | "Rimegrass Blessing: Cold Vine" => Some(("Cryo", "Dendro")),
        "Elemental Transfiguration: Stormgale Blessing" | "Stormgale Blessing: Swift Bolt" | "Stormgale Blessing: Wind Force" => Some(("Electro", "Anemo")),
        "Elemental Transfiguration: Aquabreeze Blessing" | "Aquabreeze Blessing: Waterburst" | "Aquabreeze Blessing: Vortex" => Some(("Hydro", "Anemo")),
        "Elemental Transfiguration: Thunderbloom Blessing" | "Thunderbloom Blessing: Shatterbolt" | "Thunderbloom Blessing: Nexus" => Some(("Electro", "Dendro")),
        "Elemental Transfiguration: Overload Blessing" | "Overloaded: Pursuing Fire" | "Overloaded: Thunderstrike" => Some(("Electro", "Pyro")),
        "Elemental Transfiguration: Burning Blessing" | "Burning Blessing: Maximal Ferocity" | "Burning Blessing: Supreme Symphony" => Some(("Pyro", "Dendro")),
        "Elemental Transfiguration: Frozen Blessing" | "Frozen Blessing: Chillwater" | "Frozen Blessing: Frost Rupture" => Some(("Hydro", "Cryo")),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase { Mulligan, Choose, Action, GameOver }
impl Phase {
    pub fn label(&self) -> &'static str {
        match self { Phase::Mulligan => "mulligan", Phase::Choose => "choose", Phase::Action => "action", Phase::GameOver => "game_over" }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CardInst { pub id: String, pub cr: i32, pub emp: i32, #[serde(default)] pub cond: i32 }

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Equipment {
    pub weapon: Option<String>,
    pub artifact: Option<String>,
    pub talent: Vec<String>,
    pub technique: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Character {
    pub id: String,
    pub name: String,
    pub hp: i32,
    pub max_hp: i32,
    pub energy: i32,
    pub max_energy: i32,
    pub element: String,
    pub weapon: String,
    pub equipment: Equipment,
    pub statuses: HashMap<String, i32>,
    pub carapace: i32,
    pub nightsoul: i32,
    pub fighting_spirit: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Enemy {
    pub name: String,
    pub hp: i32,
    pub max_hp: i32,
    pub aura: Option<String>,
    pub shield: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Summon {
    pub uid: u64,
    pub kind: String,
    pub name: String,
    pub usage: i32,
    pub ferocity: i32,
    pub extra_dmg: i32,
    pub dmg_stacks: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EffectStatus {
    pub uid: u64,
    pub kind: String,
    pub name: String,
    pub usage: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Support {
    pub id: String,
    pub name: String,
    pub usage: Option<i32>,
    pub max_usage: Option<i32>,
    pub discount_available: bool,
    pub clues: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Flags {
    pub furina_seats_round: bool,
    pub furina_burst_round: bool,
    pub columbina_normal_round: bool,
    pub jahoda_cr_round: i32,
    pub illuga_cr_round: bool,
    pub shadow_draw_round: bool,
    pub albedo_book_draw: bool,
    pub next_weapon_artifact_discount: i32,
    pub unseen_razor_discount: i32,
    pub boar_princess_round: bool,
    pub boar_omni_gained: i32,
    pub lyresong_discount: i32,
    pub cards_played_round: i32,
    pub sunyata_support_discount: i32,
    pub tulpa_triggered_round: bool,
    pub sparkborne_uses_round: i32,
    pub turnfire_uses: i32,
    pub remelting_used_round: bool,
    pub revelry_duration: i32,
    pub revelry_stacks: i32,
    pub lunar_reactions: i32,
    pub enemy_actions_count: i32,
    pub zealous: i32,
    pub mavuika_ring_used_round: bool,
    pub mualani_talent_round: bool,
    pub tada_extra_draws: i32,
    pub next_round_omni: i32,
    pub next_round_energy: i32,
    pub last_skill_physical_or_piercing: bool,
    pub last_skill_reaction: bool,
    #[serde(default)]
    pub last_skill_electro_reaction: bool,
    pub heart_of_unity_used_round: bool,
    pub king_squire_discount: i32,
    pub streaming_song: bool,
    pub streaming_song_dmg_uses: i32,
    pub streaming_song_heal_uses: i32,
    pub frostmoon_active: bool,
    pub gladiator_used_round: bool,
    pub conclusive_used_round: bool,
    pub vortex_used_round: bool,
    pub tenacity_used_round: bool,
    pub opera_used_round: bool,
    pub sleepy_discount: i32,
    pub fiery_protection_used_round: bool,
    pub seymour_adventure_used_round: bool,
    pub seymour_adventures: i32,
    pub chasm_in_effect: bool,
    pub chasm_noninitial_cards_round: i32,
    pub bona_technique_used_round: bool,
    pub netochka_used_round: bool,
    pub power_of_research_uses: i32,
    pub sing_used_round: bool,
    pub golden_corrosion: i32,
    pub fell_support_discards: i32,
    pub fell_summon_discards: i32,
    pub varka_talent_round: bool,
    pub rather_lose_uses: i32,
    #[serde(default)]
    pub last_skill_elemental_damage: bool,
    #[serde(default)]
    pub last_action_was_skill: bool,
    pub adventure_completed: bool,
    pub vanarana_dice: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub phase: Phase,
    pub round: u32,
    pub dice: Vec<String>,
    pub active: usize,
    pub characters: Vec<Character>,
    pub hand: Vec<CardInst>,
    pub deck: Vec<CardInst>,
    pub discard: Vec<CardInst>,
    pub enemy: Enemy,
    pub player_summons: Vec<Summon>,
    pub enemy_summons: Vec<Summon>,
    pub enemy_team_hp: Vec<i32>,
    pub pending_damage: Vec<i32>,
    #[serde(default)]
    pub pending_piercing: Vec<bool>,
    #[serde(default)]
    pub pending_lowest: Vec<bool>,
    #[serde(default)]
    pub pending_swirl: Vec<(String, i32)>,
    #[serde(default)]
    pub pending_conductive: Vec<i32>,
    #[serde(default)]
    pub pending_enemy_hand_bottom: i32,
    #[serde(default)]
    pub duel_mode: bool,
    pub dice_gained_action: i32,
    pub player_effects: Vec<EffectStatus>,
    pub enemy_effects: Vec<EffectStatus>,
    pub enemy_bond_of_life: i32,
    pub player_supports: Vec<Support>,
    pub enemy_supports: Vec<Support>,
    pub arcane_used: bool,
    pub free_switch: i32,
    pub agile_switch: i32,
    pub efficient_switch: i32,
    pub pending_feast: i32,
    pub next_na_bonus: i32,
    pub player_shield: i32,
    pub starting_talent_count: i32,
    pub starting_talent_distinct: i32,
    pub starting_deck_names: HashSet<String>,
    #[serde(default)]
    pub played_card_ids: Vec<String>,
    pub ma_discount_used: bool,
    #[serde(default)]
    pub ma_equip_events: i32,
    pub gravity_interference_ready: bool,
    pub gravity_interference_used: bool,
    pub summon_inc_triggered: bool,
    pub summon_inc_stacks: i32,
    pub moon_homeland_pending: bool,
    pub moon_homeland_copy: Option<String>,
    pub charged_attack: bool,
    pub next_uid: u64,
    pub flags: Flags,
    pub total_damage: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LogEntry { pub round: u32, pub text: String }

#[derive(Clone)]
pub struct Snapshot { pub state: State, pub log_len: usize }

#[derive(Clone)]
pub struct Game {
    pub data: Arc<Data>,
    pub deck_name: String,
    pub deck: DeckDef,
    pub state: State,
    pub history: Vec<Snapshot>,
    pub log: Vec<LogEntry>,
    pub history_enabled: bool,
    pub log_enabled: bool,
    pub ablessing_choice: Option<usize>,
    pub card_option_choice: Option<usize>,
    pub support_replace_choice: Option<usize>,
}

impl Game {
    pub fn new(data: Arc<Data>, deck: DeckDef) -> Game {
        let mut g = Game {
            data, deck_name: deck.name.clone(), deck: deck.clone(),
            state: State {
                phase: Phase::Mulligan, round: 1, dice: vec![], active: 0, characters: vec![],
                hand: vec![], deck: vec![], discard: vec![],
                enemy: Enemy { name: "Dummy".into(), hp: 100, max_hp: 100, aura: None, shield: 0 },
                player_summons: vec![], enemy_summons: vec![], enemy_team_hp: vec![], pending_damage: vec![], pending_piercing: vec![], pending_lowest: vec![], pending_swirl: vec![], pending_conductive: vec![], pending_enemy_hand_bottom: 0, duel_mode: false, dice_gained_action: 0, player_effects: vec![], enemy_effects: vec![], enemy_bond_of_life: 0,
                player_supports: vec![], enemy_supports: vec![], arcane_used: false,
                free_switch: 0, agile_switch: 0, efficient_switch: 0, pending_feast: 0, next_na_bonus: 0, player_shield: 0,
                starting_talent_count: 0, starting_talent_distinct: 0, starting_deck_names: HashSet::new(), played_card_ids: vec![],
                ma_discount_used: false, ma_equip_events: 0, gravity_interference_ready: false, gravity_interference_used: false,
                summon_inc_triggered: false, summon_inc_stacks: 0, moon_homeland_pending: false,
                moon_homeland_copy: None, charged_attack: true, next_uid: 1, flags: Flags::default(), total_damage: 0,
            },
            history: vec![], log: vec![], history_enabled: true, log_enabled: true,
            ablessing_choice: None,
            card_option_choice: None,
            support_replace_choice: None,
        };
        g.init_deck();
        g
    }

    pub fn init_deck(&mut self) {
        let deck = self.deck.clone();
        let mut chars = Vec::new();
        for cid in &deck.characters {
            if let Some(cdef) = self.data.card(cid) {
                let name = cdef.name.clone();
                let carapace = if name == "Emperor of Fire and Iron" { 3 } else { 0 };
                chars.push(Character {
                    id: cid.clone(), name, hp: cdef.hp.unwrap_or(10), max_hp: cdef.hp.unwrap_or(10),
                    energy: 0, max_energy: cdef.energy.unwrap_or(2),
                    element: capitalize(cdef.element.as_deref().unwrap_or("Omni")),
                    weapon: cdef.weapon.clone().unwrap_or_default(),
                    equipment: Equipment::default(), statuses: HashMap::new(), carapace,
                    nightsoul: 0, fighting_spirit: 0,
                });
            }
        }
        for ch in chars.iter_mut() { if ch.name == "Cryo Hypostasis" { ch.statuses.insert("cryo_crystal_core".into(), 1); } }
        self.state.characters = chars;
        // initial pile
        let mut entries: Vec<CardInst> = vec![];
        let mut names = HashSet::new();
        let mut talent_names = HashSet::new();
        let mut talent_count = 0;
        for cid in &deck.cards {
            if let Some(c) = self.data.card(cid) {
                names.insert(c.name.clone());
                if c.tags.iter().any(|t| t == "Talent") {
                    talent_count += 1;
                    talent_names.insert(c.name.clone());
                }
            }
            entries.push(CardInst { id: cid.clone(), cr: 0, emp: 0, cond: 0 });
        }
        self.state.starting_deck_names = names;
        self.state.starting_talent_count = talent_count;
        self.state.starting_talent_distinct = talent_names.len() as i32;
        // Arcane Legend guaranteed in opening hand.
        let mut arcane = vec![];
        let mut rest = vec![];
        for e in entries.drain(..) {
            let is_arcane = self.data.card(&e.id).map(|c| c.is_arcane()).unwrap_or(false);
            if is_arcane { arcane.push(e); } else { rest.push(e); }
        }
        rest.shuffle(&mut rand::thread_rng());
        let mut hand = arcane;
        while hand.len() < 5 && !rest.is_empty() {
            hand.push(rest.remove(0));
        }
        self.state.hand = hand;
        self.state.deck = rest;
        self.state.discard.clear();
        logf!(self, "Caricato {}: {}. Fase mulligan: pescate 5 carte.", self.deck_name,
            self.state.characters.iter().map(|c| c.name.clone()).collect::<Vec<_>>().join(", "));
    }

    pub fn reset(&mut self) {
        let data = self.data.clone();
        let deck = self.deck.clone();
        let he = self.history_enabled; let le = self.log_enabled;
        *self = Game::new(data, deck);
        self.history_enabled = he; self.log_enabled = le;
    }

    pub fn set_history_enabled(&mut self, on: bool) { self.history_enabled = on; if !on { self.history.clear(); } }
    pub fn set_log_enabled(&mut self, on: bool) { self.log_enabled = on; }

    pub fn add_log(&mut self, s: impl Into<String>) {
        if !self.log_enabled { return; }
        self.log.push(LogEntry { round: self.state.round, text: s.into() });
        if self.log.len() > 400 { self.log.drain(0..50); }
    }
    pub fn last_log(&self) -> String { self.log.last().map(|l| l.text.clone()).unwrap_or_default() }

    pub fn push_history(&mut self) {
        if !self.history_enabled { return; }
        self.history.push(Snapshot { state: self.state.clone(), log_len: self.log.len() });
        if self.history.len() > 200 { self.history.remove(0); }
    }
    pub fn undo(&mut self) -> GResult {
        if let Some(s) = self.history.pop() {
            self.state = s.state;
            self.log.truncate(s.log_len);
            Ok("Azione annullata".into())
        } else { Err("Nessuna azione da annullare".into()) }
    }

    pub fn card(&self, id: &str) -> Option<&CardDef> { self.data.card(id) }
    pub fn card_inst(&self, e: &CardInst) -> Option<&CardDef> { self.data.card(&e.id) }
    pub fn card_name(&self, e: &CardInst) -> String { self.card_inst(e).map(|c| c.name.clone()).unwrap_or_else(|| e.id.clone()) }
    pub fn in_team(&self, name: &str) -> bool { self.state.characters.iter().any(|c| c.name == name) }
    pub fn alive_in_team(&self, name: &str) -> bool { self.state.characters.iter().any(|c| c.name == name && c.hp > 0) }
    pub fn char_idx_by_name(&self, name: &str) -> Option<usize> { self.state.characters.iter().position(|c| c.name == name) }
    pub fn team_elements(&self) -> HashSet<String> { self.state.characters.iter().map(|c| c.element.clone()).collect() }
    pub fn active_char(&self) -> &Character { &self.state.characters[self.state.active] }
    /// Official Prepare Skill: when active character has a ready prepared skill, that skill is the only action allowed.
    pub fn prepared_skill_name(&self) -> Option<&'static str> {
        let c = self.state.characters.get(self.state.active)?;
        if c.name == "Varka" {
            if c.statuses.get("varka_prep_four_winds").copied().unwrap_or(0) > 0 { return Some("Four Winds' Ascension"); }
            if c.statuses.get("varka_prep_azure").copied().unwrap_or(0) > 0 { return Some("Azure Devour"); }
        }
        if c.name == "Dehya" && c.statuses.get("incineration_drive").copied().unwrap_or(0) > 0 { return Some("Incineration Drive"); }
        None
    }
    pub fn active_char_mut(&mut self) -> &mut Character { &mut self.state.characters[self.state.active] }
    pub fn next_uid(&mut self) -> u64 { let u = self.state.next_uid; self.state.next_uid += 1; u }

    // ---------- cost helpers ----------
    pub fn effective_cost(&self, card: &CardDef, entry: &CardInst) -> Vec<CostPart> {
        let mut cost = card.cost.clone();
        // Empowerment: the card's Elemental Dice cost becomes Unaligned (Void) of the same total.
        if entry.emp > 0 {
            let mut total = 0;
            let mut kept: Vec<CostPart> = vec![];
            for p in cost.into_iter() {
                if p.kind == "energy" || p.kind == "arcane" || p.kind == "special_energy" {
                    kept.push(p);
                } else if p.count > 0 {
                    total += p.count;
                }
            }
            if total > 0 { kept.insert(0, CostPart { kind: "unaligned".into(), count: total }); }
            cost = kept;
        }
        // Cost Reduction follows gts deductOmniCost priority: Aligned (same) -> elements -> Void (unaligned).
        let mut red = entry.cr.max(0);
        if red > 0 {
            for part in cost.iter_mut() {
                if red <= 0 { break; }
                if part.kind == "same" && part.count > 0 {
                    let take = part.count.min(red); part.count -= take; red -= take;
                }
            }
            for el in ["cryo","hydro","pyro","electro","anemo","geo","dendro"] {
                if red <= 0 { break; }
                for part in cost.iter_mut() {
                    if part.kind.eq_ignore_ascii_case(el) && part.count > 0 {
                        let take = part.count.min(red); part.count -= take; red -= take;
                    }
                }
            }
            for part in cost.iter_mut() {
                if red <= 0 { break; }
                if part.kind == "unaligned" && part.count > 0 {
                    let take = part.count.min(red); part.count -= take; red -= take;
                }
            }
            for part in cost.iter_mut() {
                if red <= 0 { break; }
                if part.kind != "energy" && part.kind != "arcane" && part.kind != "special_energy" && part.count > 0 {
                    let take = part.count.min(red); part.count -= take; red -= take;
                }
            }
        }
        if card.is_artifact() && self.state.flags.lyresong_discount > 0 {
            for _ in 0..self.state.flags.lyresong_discount {
                if !Game::reduce_one_die(&mut cost) { break; }
            }
        }
        if card.is_talent() && self.state.flags.king_squire_discount > 0 {
            let mut red = self.state.flags.king_squire_discount.min(2);
            while red > 0 {
                if Game::reduce_one_die(&mut cost) { red -= 1; } else { break; }
            }
        }
        if self.state.flags.sleepy_discount > 0 && !self.state.starting_deck_names.contains(&card.name) {
            let mut red = self.state.flags.sleepy_discount.max(0);
            while red > 0 {
                if Game::reduce_one_die(&mut cost) { red -= 1; } else { break; }
            }
        }
        if card.is_support() && self.state.flags.sunyata_support_discount > 0 {
            Game::reduce_one_die(&mut cost);
        }
        cost.into_iter().filter(|p| p.count > 0).collect()
    }

    pub fn cost_dice_total(cost: &[CostPart]) -> i32 {
        cost.iter().filter(|p| p.kind != "energy" && p.kind != "arcane").map(|p| p.count).sum()
    }
    pub fn reduce_unaligned_cost(cost: &mut Vec<CostPart>) -> bool {
        for p in cost.iter_mut() {
            if p.kind == "unaligned" && p.count > 0 { p.count -= 1; return true; }
        }
        false
    }
    pub fn wolflord_has_beastly_corrosion(&self) -> bool {
        self.state.characters.iter().any(|c| c.name == "Golden Wolflord" && c.equipment.talent.iter().any(|id| self.data.card(id).map(|x| x.name == "Beastly Corrosion").unwrap_or(false)))
    }
    pub fn add_golden_corrosion(&mut self, n: i32) {
        let cap = if self.wolflord_has_beastly_corrosion() { 5 } else { 3 };
        self.state.flags.golden_corrosion = (self.state.flags.golden_corrosion + n).clamp(0, cap);
    }
    /// gts deductOmniCost priority: Aligned(same) -> Cryo, Hydro, Pyro, Electro, Anemo, Geo, Dendro -> Void(unaligned).
    pub fn reduce_one_die(cost: &mut Vec<CostPart>) -> bool {
        for part in cost.iter_mut() {
            if part.kind == "same" && part.count > 0 { part.count -= 1; cost.retain(|p| p.count > 0); return true; }
        }
        for el in ["cryo","hydro","pyro","electro","anemo","geo","dendro"] {
            for part in cost.iter_mut() {
                if part.kind.eq_ignore_ascii_case(el) && part.count > 0 { part.count -= 1; cost.retain(|p| p.count > 0); return true; }
            }
        }
        for part in cost.iter_mut() {
            if part.kind == "unaligned" && part.count > 0 { part.count -= 1; cost.retain(|p| p.count > 0); return true; }
        }
        for part in cost.iter_mut() {
            if part.kind != "energy" && part.kind != "arcane" && part.kind != "special_energy" && part.count > 0 {
                part.count -= 1; cost.retain(|p| p.count > 0); return true;
            }
        }
        false
    }
    pub fn ma_equipped_on_linnea(&self) -> bool {
        if let Some(i) = self.char_idx_by_name("Linnea") {
            return self.state.characters[i].equipment.talent.iter().any(|id| {
                self.data.card(id).map(|c| c.name == "Master Adventurer").unwrap_or(false)
            });
        }
        false
    }
    pub fn lair_available(&self) -> Option<usize> {
        self.state.player_supports.iter().position(|s| s.name == "Stormterror's Lair" && s.discount_available && s.usage.unwrap_or(0) > 0)
    }

    pub fn energy_req(cost: &[CostPart]) -> i32 {
        cost.iter().filter(|p| p.kind == "energy").map(|p| p.count).sum()
    }

    fn solve_dice(reqs: &[DiceReq], dice: &[String]) -> Option<Vec<usize>> {
        fn go(idx: usize, reqs: &[DiceReq], dice: &[String], used: &mut Vec<bool>, out: &mut Vec<usize>) -> bool {
            if idx >= reqs.len() { return true; }
            match &reqs[idx] {
                DiceReq::Elem(el) => {
                    let mut cands: Vec<usize> = (0..dice.len()).filter(|&i| !used[i] && dice[i] == *el).collect();
                    cands.extend((0..dice.len()).filter(|&i| !used[i] && dice[i] == "Omni"));
                    for i in cands {
                        used[i] = true; out.push(i);
                        if go(idx + 1, reqs, dice, used, out) { return true; }
                        out.pop(); used[i] = false;
                    }
                    false
                }
                DiceReq::Same(count) => {
                    let count = *count;
                    // Prefer exact elemental dice over Omni, and spend off-element dice
                    // before Geo/Hydro dice which are needed by character skills/cards.
                    let colors = ["Cryo","Pyro","Electro","Anemo","Dendro","Hydro","Geo"];
                    let mut opts: Vec<(usize, Vec<usize>)> = vec![];
                    for color in colors {
                        let exact: Vec<usize> = (0..dice.len()).filter(|&i| !used[i] && dice[i] == color).collect();
                        let omni: Vec<usize> = (0..dice.len()).filter(|&i| !used[i] && dice[i] == "Omni").collect();
                        if (exact.len() + omni.len()) < count as usize { continue; }
                        let max_exact = exact.len().min(count as usize);
                        let min_exact = count as usize - omni.len().min(count as usize);
                        for use_exact in (min_exact..=max_exact).rev() {
                            let use_omni = count as usize - use_exact;
                            if use_omni > omni.len() { continue; }
                            let pick: Vec<usize> = exact[..use_exact].iter().chain(omni[..use_omni].iter()).cloned().collect();
                            opts.push((use_omni, pick));
                        }
                    }
                    opts.sort_by_key(|(use_omni, _)| *use_omni);
                    for (_, pick) in opts {
                        for i in &pick { used[*i] = true; out.push(*i); }
                        if go(idx + 1, reqs, dice, used, out) { return true; }
                        for i in &pick { out.pop(); used[*i] = false; }
                    }
                    false
                }
                DiceReq::Any(count) => {
                    let rank = |el: &str| -> i32 {
                        match el { "Omni" => 3, "Geo" | "Hydro" => 2, _ => 1 }
                    };
                    let mut avail: Vec<usize> = (0..dice.len()).filter(|&i| !used[i]).collect();
                    avail.sort_by_key(|&i| (rank(&dice[i]), i));
                    if avail.len() < *count as usize { return false; }
                    let pick: Vec<usize> = avail[..*count as usize].to_vec();
                    for i in &pick { used[*i] = true; out.push(*i); }
                    if go(idx + 1, reqs, dice, used, out) { return true; }
                    for i in &pick { out.pop(); used[*i] = false; }
                    false
                }
            }
        }
        let mut elem_reqs = vec![];
        let mut same_reqs = vec![];
        let mut any_reqs = vec![];
        for r in reqs {
            match r {
                DiceReq::Elem(_) => elem_reqs.push(r.clone()),
                DiceReq::Same(_) => same_reqs.push(r.clone()),
                DiceReq::Any(_) => any_reqs.push(r.clone()),
            }
        }
        let mut ordered = vec![];
        ordered.extend(elem_reqs); ordered.extend(same_reqs); ordered.extend(any_reqs);
        let mut used = vec![false; dice.len()];
        let mut out = vec![];
        if go(0, &ordered, dice, &mut used, &mut out) { Some(out) } else { None }
    }

    pub fn check_pay(&self, cost: &[CostPart], char_idx: usize) -> Result<(Vec<usize>, i32), String> {
        let ch = self.state.characters.get(char_idx).ok_or("Personaggio non valido")?;
        let e_req = Self::energy_req(cost);
        if ch.energy < e_req {
            return Err(format!("Energia insufficiente ({} / {})", ch.energy, e_req));
        }
        let mut reqs = vec![];
        for p in cost {
            if p.kind == "energy" || p.kind == "arcane" || p.count <= 0 { continue; }
            match p.kind.as_str() {
                "unaligned" => reqs.push(DiceReq::Any(p.count)),
                "same" => reqs.push(DiceReq::Same(p.count)),
                "omni" => reqs.push(DiceReq::Any(p.count)),
                el => { let e = capitalize(el); for _ in 0..p.count { reqs.push(DiceReq::Elem(e.clone())); } }
            }
        }
        let idx = Self::solve_dice(&reqs, &self.state.dice)
            .ok_or_else(|| "Dadi insufficienti o colori sbagliati (clicca sui dadi per cambiarli)".to_string())?;
        Ok((idx, e_req))
    }

    pub fn payable_with_dice(cost: &[CostPart], dice: &[String], energy: i32) -> bool {
        let e_req = Self::energy_req(cost);
        if energy < e_req { return false; }
        let mut reqs = vec![];
        for p in cost {
            if p.kind == "energy" || p.kind == "arcane" || p.count <= 0 { continue; }
            match p.kind.as_str() {
                "unaligned" => reqs.push(DiceReq::Any(p.count)),
                "same" => reqs.push(DiceReq::Same(p.count)),
                "omni" => reqs.push(DiceReq::Any(p.count)),
                el => { let e = capitalize(el); for _ in 0..p.count { reqs.push(DiceReq::Elem(e.clone())); } }
            }
        }
        Self::solve_dice(&reqs, dice).is_some()
    }

    pub fn pay_cost(&mut self, cost: &[CostPart], char_idx: usize) -> Result<(Vec<String>, i32), String> {
        let (idx, e_req) = self.check_pay(cost, char_idx)?;
        let paid: Vec<String> = idx.iter().map(|&i| self.state.dice[i].clone()).collect();
        let remove: HashSet<usize> = idx.into_iter().collect();
        let mut nd = vec![];
        for (i, d) in self.state.dice.iter().enumerate() {
            if !remove.contains(&i) { nd.push(d.clone()); }
        }
        self.state.dice = nd;
        self.state.characters[char_idx].energy -= e_req;
        Ok((paid, e_req))
    }

    // ---------- dice / hand / deck ----------
    pub fn roll_dice_values(&self, n: usize) -> Vec<String> {
        let mut rng = rand::thread_rng();
        let mut out = vec![];
        if self.state.flags.streaming_song {
            for _ in 0..3.min(n) { out.push("Omni".into()); }
        }
        // Roll Phase supports that fix 2+2 dice (all implemented Elemental Transfigurations / secondaries).
        for sup in &self.state.player_supports {
            if let Some((a, b)) = transfiguration_pair(&sup.name) {
                if out.len() + 4 <= n {
                    out.push(a.into()); out.push(a.into());
                    out.push(b.into()); out.push(b.into());
                } else {
                    let mut k = 0;
                    while out.len() < n {
                        out.push(if k % 2 == 0 { a.into() } else { b.into() });
                        k += 1;
                    }
                }
            }
        }
        // Jade Chamber: 2 initial dice of the active character's element per copy on field.
        let jade_count = self.state.player_supports.iter().filter(|s| s.name == "Jade Chamber").count();
        if jade_count > 0 {
            let active_el = self.state.characters.get(self.state.active).map(|c| c.element.clone()).unwrap_or_else(|| "Omni".into());
            for _ in 0..(jade_count * 2) {
                if out.len() < n { out.push(active_el.clone()); }
            }
        }
        while out.len() < n {
            out.push(ELEMENTS[rng.gen_range(0..ELEMENTS.len())].to_string());
        }
        out.truncate(n);
        out
    }

    pub fn roll_dice(&mut self, n: usize) -> GResult {
        self.push_history();
        self.state.dice = self.roll_dice_values(n);
        let s = format!("Tirati {} dadi: {}", n, self.state.dice.join(", "));
        self.add_log(s.clone()); Ok(s)
    }
    pub fn set_die(&mut self, index: usize, element: &str) -> GResult {
        if !ELEMENTS.contains(&element) { return Err("Elemento non valido".into()); }
        if index >= self.state.dice.len() { return Err("Indice dado non valido".into()); }
        self.push_history();
        self.state.dice[index] = element.to_string();
        let s = format!("Dado {} → {}", index + 1, element);
        self.add_log(s.clone()); Ok(s)
    }
    pub fn cycle_die(&mut self, index: usize, dir: i32) -> GResult {
        if index >= self.state.dice.len() { return Err("Indice dado non valido".into()); }
        let cur = ELEMENTS.iter().position(|e| *e == self.state.dice[index]).unwrap_or(0) as i32;
        let ni = (cur + dir).rem_euclid(ELEMENTS.len() as i32) as usize;
        self.push_history();
        self.state.dice[index] = ELEMENTS[ni].to_string();
        Ok(format!("Dado {} → {}", index + 1, self.state.dice[index]))
    }
    pub fn add_dice_action(&mut self, el: &str) -> bool {
        if self.state.dice.len() < 16 {
            self.state.dice.push(el.to_string());
            self.state.dice_gained_action += 1;
            true
        } else { false }
    }

    pub fn add_die(&mut self, element: &str) -> GResult {
        let el = if ELEMENTS.contains(&element) { element } else { "Omni" };
        self.push_history();
        if self.state.dice.len() >= 16 { return Err("Limite di 16 dadi raggiunto".into()); }
        self.state.dice.push(el.to_string());
        let s = format!("Aggiunto dado {} (tot {})", el, self.state.dice.len());
        self.add_log(s.clone()); Ok(s)
    }
    pub fn remove_die(&mut self, index: usize) -> GResult {
        if index >= self.state.dice.len() { return Err("Indice dado non valido".into()); }
        self.push_history();
        let d = self.state.dice.remove(index);
        Ok(format!("Rimosso dado {} ({})", index + 1, d))
    }

    pub fn draw_entries(&mut self, n: usize, pred: Option<fn(&CardDef) -> bool>) -> Vec<String> {
        let mut drawn = vec![];
        for _ in 0..n {
            let mut found: Option<usize> = None;
            if let Some(p) = pred {
                // Official filtered draw: pick a random matching card from the Draw Pile; if none, draw nothing.
                let cands: Vec<usize> = self.state.deck.iter().enumerate()
                    .filter(|(_, e)| self.data.card(&e.id).map(|c| p(c)).unwrap_or(false))
                    .map(|(i, _)| i).collect();
                if !cands.is_empty() {
                    found = Some(cands[rand::thread_rng().gen_range(0..cands.len())]);
                }
            } else if !self.state.deck.is_empty() {
                // Draw Pile does not reshuffle the discard pile: if empty, draw nothing.
                found = Some(self.state.deck.len() - 1);
            }
            if let Some(i) = found {
                let e = self.state.deck.remove(i);
                let name = self.card_name(&e);
                let mut inst = e;
                let had_space = self.state.hand.len() < 10;
                if had_space { self.apply_on_card_added_to_hand(&inst.id, &mut inst.cr); }
                let cname = self.card_name(&inst);
                self.state.hand.push(inst);
                if cname == "The Eye of Ibni-Belum" {
                    let mut o = vec![];
                    self.heal_most_injured(1, false, &mut o);
                }
                drawn.push(name);
                while self.state.hand.len() > 10 {
                    if let Some(d) = self.state.hand.pop() {
                        // Overdraw destruction does not count as Discard.
                        self.state.discard.push(d);
                    }
                }
            } else { break; }
        }
        drawn
    }
    pub fn draw(&mut self, n: usize) -> GResult {
        self.push_history();
        let drawn = self.draw_entries(n, None);
        let s = format!("Pesca {}: {}", drawn.len(), if drawn.is_empty() { "—".into() } else { drawn.join(", ") });
        self.add_log(s.clone()); Ok(s)
    }
    pub fn draw_talent(&mut self, n: usize) -> Vec<String> { self.draw_entries(n, Some(|c| c.tags.iter().any(|t| t == "Talent"))) }
    pub fn draw_location(&mut self, n: usize) -> Vec<String> { self.draw_entries(n, Some(|c| c.tags.iter().any(|t| t == "Location"))) }
    pub fn draw_food_event(&mut self, n: usize) -> Vec<String> {
        self.draw_entries(n, Some(|c| c.tags.iter().any(|t| t == "Food") && c.type_line.contains("Event Card")))
    }
    /// To the Moon: draw 1 random Location card, then attach `bonus` Cost Reduction to that drawn card.
    pub fn draw_location_discounted(&mut self, bonus: i32) -> Option<String> {
        let cands: Vec<usize> = self.state.deck.iter().enumerate()
            .filter(|(_, e)| self.data.card(&e.id).map(|c| c.tags.iter().any(|t| t == "Location")).unwrap_or(false))
            .map(|(i, _)| i).collect();
        if cands.is_empty() { return None; }
        let i = cands[rand::thread_rng().gen_range(0..cands.len())];
        let mut inst = self.state.deck.remove(i);
        if self.state.hand.len() >= 10 {
            // Overdraw: the card is discarded immediately (hand card inserted triggers did not happen).
            self.state.discard.push(inst);
            return None;
        }
        self.apply_on_card_added_to_hand(&inst.id, &mut inst.cr);
        inst.cr += bonus.max(0);
        let name = self.card_name(&inst);
        self.state.hand.push(inst);
        Some(name)
    }
    /// Item support triggers on playing an Action Card (NRE, Lumenstone Adjuvant).
    pub fn on_action_card_played(&mut self, card: &CardDef, new_support_idx: Option<usize>) {
        let is_food = card.tags.iter().any(|t| t.eq_ignore_ascii_case("Food"));
        let mut dispose: Vec<usize> = vec![];
        for i in 0..self.state.player_supports.len() {
            let name = self.state.player_supports[i].name.clone();
            if name == "Lumenstone Adjuvant" {
                if Some(i) == new_support_idx { continue; }
                self.state.player_supports[i].clues += 1;
                let clues = self.state.player_supports[i].clues;
                let can = self.state.player_supports[i].discount_available && self.state.player_supports[i].usage.unwrap_or(0) > 0;
                if clues == 3 && can {
                    self.state.player_supports[i].discount_available = false;
                    let d = self.draw_entries(1, None);
                    self.add_dice_action("Omni");
                    if let Some(u) = self.state.player_supports[i].usage.as_mut() { *u -= 1; }
                    logf!(self, "Lumenstone Adjuvant: 3 carte nel round → pesca {} + 1 Omni (usi {})", d.len(), self.state.player_supports[i].usage.unwrap_or(0));
                    if self.state.player_supports[i].usage.unwrap_or(0) <= 0 { dispose.push(i); }
                }
            } else if name == "NRE" && is_food && self.state.player_supports[i].discount_available {
                self.state.player_supports[i].discount_available = false;
                let d = self.draw_food_event(1);
                logf!(self, "NRE: pesca Food ({})", d.join(", "));
            }
        }
        for i in dispose.into_iter().rev() {
            if i < self.state.player_supports.len() {
                let s = self.state.player_supports.remove(i);
                logf!(self, "{} scartato (usi esauriti)", s.name);
                self.on_support_discard();
            }
        }
    }
    pub fn consume_support_uses(&mut self, idxs: &[usize]) {
        let mut list: Vec<usize> = idxs.to_vec();
        list.sort_unstable(); list.dedup();
        let mut dispose: Vec<usize> = vec![];
        for &si in &list {
            if let Some(s) = self.state.player_supports.get_mut(si) {
                s.discount_available = false;
                if let Some(u) = s.usage.as_mut() {
                    *u = (*u - 1).max(0);
                    if *u <= 0 { dispose.push(si); }
                }
            }
        }
        dispose.sort_unstable(); dispose.dedup();
        for si in dispose.into_iter().rev() {
            if si < self.state.player_supports.len() {
                let s = self.state.player_supports.remove(si);
                logf!(self, "{} scartato (usi esauriti)", s.name);
                self.on_support_discard();
            }
        }
    }
    /// Parametric Transformer progress from our own skill use (own engine).
    pub fn trigger_parametric_progress(&mut self, count: usize) {
        if count == 0 { return; }
        let mut dispose: Vec<usize> = vec![];
        for i in 0..self.state.player_supports.len() {
            if self.state.player_supports[i].name != "Parametric Transformer" { continue; }
            self.state.player_supports[i].clues += count as i32;
            if self.state.player_supports[i].clues >= 3 {
                // generate 3 different basic elemental dice
                let mut pool: Vec<&str> = BASIC_ELEMENTS.to_vec();
                pool.shuffle(&mut rand::thread_rng());
                let picked: Vec<&str> = pool.into_iter().take(3).collect();
                for d in &picked { self.add_dice_action(d); }
                logf!(self, "Parametric Transformer: 3 progressi → 3 dadi base diversi ({}) e scartato", picked.join(", "));
                dispose.push(i);
            }
        }
        for i in dispose.into_iter().rev() {
            if i < self.state.player_supports.len() {
                let s = self.state.player_supports.remove(i);
                logf!(self, "{} scartato (progressi completi)", s.name);
                self.on_support_discard();
            }
        }
    }

    pub fn apply_on_card_added_to_hand(&mut self, id: &str, cr: &mut i32) {
        let cname = self.data.card(id).map(|c| c.name.clone()).unwrap_or_default();
        let not_initial = !self.state.starting_deck_names.contains(&cname);
        if !not_initial { return; }
        // Illuga passive: first card whose name is not in the initial deck added to hand each round gets CR
        // (only if its current Elemental Dice cost > 0).
        if self.alive_in_team("Illuga") && !self.state.flags.illuga_cr_round {
            if let Some(card) = self.data.card(id).cloned() {
                let orig_cr = *cr;
                let mut cost = card.cost.clone();
                let mut rem = orig_cr.max(0);
                while rem > 0 { if Game::reduce_one_die(&mut cost) { rem -= 1; } else { break; } }
                let dice: i32 = cost.iter().filter(|p| p.count > 0 && p.kind != "energy" && p.kind != "arcane" && p.kind != "special_energy").map(|p| p.count).sum();
                if dice > 0 {
                    *cr += 1;
                    self.state.flags.illuga_cr_round = true;
                    if self.log_enabled { self.add_log(format!("Illuga: Cost Reduction applicata a {cname}")); }
                }
            }
        }
        // Puff Pops: heal target character when a non-initial card is added to hand.
        let puff_idxs: Vec<usize> = self.state.characters.iter().enumerate().filter(|(_, c)| c.hp > 0 && c.statuses.get("puff_pops").copied().unwrap_or(0) > 0).map(|(i, _)| i).collect();
        for i in puff_idxs {
            if let Some(v) = self.state.characters[i].statuses.get_mut("puff_pops") { *v -= 1; if *v <= 0 { self.state.characters[i].statuses.remove("puff_pops"); } }
            let mut o = vec![];
            self.heal_character_amount(i, 1, false, &mut o);
        }
    }
    pub fn add_hand_id_raw(&mut self, id: &str, cr: i32) -> bool {
        if self.state.hand.len() >= 10 { return false; }
        self.state.hand.push(CardInst { id: id.to_string(), cr, emp: 0, cond: 0 });
        let cname = self.data.card(id).map(|c| c.name.clone()).unwrap_or_default();
        if cname == "The Eye of Ibni-Belum" {
            let mut o = vec![];
            self.heal_most_injured(1, false, &mut o);
        }
        true
    }
    pub fn add_hand_id_generated(&mut self, id: &str, mut cr: i32) -> bool {
        if self.state.hand.len() >= 10 {
            // Overdraw: card was never added to Hand (handCardInserted filters overflow), so no Illuga/Puff triggers.
            let c = CardInst { id: id.to_string(), cr, emp: 0, cond: 0 };
            self.state.discard.push(c);
            return false;
        }
        self.apply_on_card_added_to_hand(id, &mut cr);
        self.state.hand.push(CardInst { id: id.to_string(), cr, emp: 0, cond: 0 });
        let cname = self.data.card(id).map(|c| c.name.clone()).unwrap_or_default();
        if cname == "The Eye of Ibni-Belum" {
            let mut o = vec![];
            self.heal_most_injured(1, false, &mut o);
        }
        true
    }
    pub fn add_hand_by_name(&mut self, name: &str, cr: i32) -> bool {
        if let Some(id) = self.data.card_id_by_name(name) {
            self.add_hand_id_generated(&id, cr)
        } else { false }
    }
    pub fn add_card_to_hand(&mut self, query: &str) -> GResult {
        self.push_history();
        let card = self.data.card(query).cloned().or_else(|| self.data.card_by_name(query).cloned())
            .ok_or_else(|| format!("Carta sconosciuta: {query}"))?;
        if card.kind != "action" { return Err("Puoi aggiungere solo carte azione alla mano".into()); }
        let name = card.name.clone();
        let ok = self.add_hand_id_generated(&card.id, 0);
        let s = if ok { format!("Aggiunto {} in mano", name) } else { format!("{} aggiunto ma mano piena: scartato", name) };
        self.add_log(s.clone()); Ok(s)
    }
    pub fn remove_from_hand(&mut self, index: usize) -> GResult {
        if index >= self.state.hand.len() { return Err("Carta non valida".into()); }
        self.push_history();
        let e = self.state.hand.remove(index);
        let name = self.card_name(&e);
        self.on_discard_from_hand(&e);
        self.state.discard.push(e);
        let s = format!("Scartata {}", name);
        self.add_log(s.clone()); Ok(s)
    }
    pub fn on_discard_from_hand(&mut self, e: &CardInst) {
        let name = self.card_name(e);
        if name.contains("An Adventure Through the Morning Mist") {
            let av = self.adventure();
            for l in av { if self.log_enabled { self.add_log(format!("Morning Mist (scartata): {l}")); } }
        }
        let next = match name.as_str() {
            "Countdown to the Show: 3" => Some("Countdown to the Show: 2"),
            "Countdown to the Show: 2" => Some("Countdown to the Show: 1"),
            _ => None,
        };
        if let Some(n) = next {
            if let Some(id) = self.data.card_id_by_name(n) {
                // top of deck = end of Vec (draw_entries draws from the end)
                self.state.deck.push(CardInst { id, cr: 0, emp: 0, cond: 0 });
            }
        }
    }

    pub fn elemental_tuning(&mut self, hand_index: usize, die_index: usize) -> GResult {
        if self.state.phase != Phase::Action { return Err("Prima completa mulligan e inizio partita".into()); }
        if let Some(lock) = self.prepared_skill_name() { return Err(format!("Preparazione in corso: devi usare {lock}")); }
        if hand_index >= self.state.hand.len() { return Err("Seleziona una carta in mano".into()); }
        if die_index >= self.state.dice.len() { return Err("Seleziona un dado da convertire".into()); }
        self.state.flags.last_action_was_skill = false;
        let emp = self.state.hand[hand_index].emp > 0;
        let el = if emp { "Omni".to_string() } else { self.state.characters[self.state.active].element.clone() };
        let old = self.state.dice[die_index].clone();
        if old == "Omni" || old.eq_ignore_ascii_case(&el) {
            return Err(format!("Non puoi fare tuning di un dado {old} verso {el}"));
        }
        self.push_history();
        let e = self.state.hand.remove(hand_index);
        let name = self.card_name(&e);
        // Official rules: a card used for Elemental Tuning does NOT count as Discarded (no discard triggers).
        self.state.discard.push(e);
        self.state.dice[die_index] = el.clone();
        let msg = format!("Elemental Tuning: scartata {name} → dado {old} convertito in {el}");
        self.add_log(msg.clone());
        Ok(msg)
    }

    pub fn confirm_mulligan(&mut self, indices: &[usize]) -> GResult {
        if self.state.phase != Phase::Mulligan { return Err("Fase mulligan già conclusa".into()); }
        self.push_history();
        let set: HashSet<usize> = indices.iter().cloned().collect();
        let mut returned = vec![];
        let mut kept = vec![];
        for (i, e) in self.state.hand.drain(..).enumerate() {
            if set.contains(&i) { returned.push(e); } else { kept.push(e); }
        }
        let mut deck = std::mem::take(&mut self.state.deck);
        deck.extend(returned.iter().cloned());
        deck.shuffle(&mut rand::thread_rng());
        let mut hand = kept;
        let mut drawn = vec![];
        for _ in 0..returned.len() {
            if let Some(e) = deck.pop() {
                drawn.push(self.card_name(&e));
                hand.push(e);
            }
        }
        self.state.hand = hand; self.state.deck = deck;
        self.state.phase = Phase::Choose;
        logf!(self, "Mulligan: rimesse {}, pescate {}.", returned.len(), drawn.len());
        // Battle-start passive cards
        if self.in_team("Furina") {
            if let Some(id) = self.data.card_id_by_name("Seats Sacred and Secular") {
                self.add_hand_id_raw(&id, 0);
                if self.log_enabled { self.add_log("Furina: creata Seats Sacred and Secular in mano"); };
            }
        }
        if self.in_team("Jahoda") {
            if let Some(id) = self.data.card_id_by_name("Purr-loined Treasure Flask") {
                self.add_hand_id_raw(&id, 0);
                if self.log_enabled { self.add_log("Jahoda: creata Purr-loined Treasure Flask in mano"); };
            }
        }
        if self.in_team("Escoffier") && self.state.player_supports.len() < 4 {
            self.state.player_supports.push(Support { id: "token_allspectrum_mek".into(), name: "All-Spectrum Multi-Use Cooking Mek".into(), usage: Some(2), max_usage: Some(2), discount_available: true, clues: 0 });
            if self.log_enabled { self.add_log("Escoffier: creata All-Spectrum Multi-Use Cooking Mek"); };
        }
        Ok(format!("Mulligan: rimesse {}, pescate {}. Ora scegli il personaggio attivo e inizia.", returned.len(), drawn.len()))
    }

    pub fn choose_active(&mut self, index: usize) -> GResult {
        if index >= self.state.characters.len() { return Err("Personaggio non valido".into()); }
        match self.state.phase {
            Phase::Mulligan => Err("Prima completa il mulligan".into()),
            Phase::Choose => {
                self.push_history();
                self.state.active = index;
                let n = self.state.characters[index].name.clone();
                logf!(self, "Personaggio iniziale scelto: {n}");
                Ok(format!("Attivo scelto: {n}"))
            }
            Phase::Action => {
                if index == self.state.active { return Ok("Già attivo".into()); }
                if let Some(lock) = self.prepared_skill_name() { return Err(format!("Preparazione in corso: devi usare {lock}")); }
                if self.state.characters[index].hp <= 0 { return Err("Personaggio KO: non può diventare attivo".into()); }
                let solar_free = self.state.characters.iter().any(|c| c.equipment.artifact.as_deref().map(|id| self.data.card(id).map(|c| c.name == "Solar Isotoma").unwrap_or(false)).unwrap_or(false));
                // Changing Shifts / Efficient Switch reduce the 1-die switch cost; Agile Switch only makes it a Fast Action.
                let cost = if self.state.free_switch > 0 || self.state.efficient_switch > 0 || solar_free { 0 } else { 1 };
                if cost > 0 && self.state.dice.is_empty() { return Err("Serve 1 dado qualsiasi per cambiare personaggio".into()); }
                self.push_history();
                self.state.flags.last_action_was_skill = false;
                let paid = if cost > 0 {
                    let target_el = self.state.characters[index].element.clone();
                    let cur_el = self.state.characters[self.state.active].element.clone();
                    let pos = self.state.dice.iter().position(|d| d != "Omni" && d != &target_el && d != &cur_el)
                        .or_else(|| self.state.dice.iter().position(|d| d != "Omni" && d != &target_el))
                        .or_else(|| self.state.dice.iter().position(|d| d != "Omni"))
                        .unwrap_or(0);
                    let d = self.state.dice.remove(pos.min(self.state.dice.len() - 1)); Some(d)
                } else { None };
                // All cost-reduction statuses apply to this switch; Agile Switch is consumed on the switch it makes fast.
                if self.state.free_switch > 0 { self.state.free_switch -= 1; }
                if self.state.efficient_switch > 0 { self.state.efficient_switch -= 1; }
                if self.state.agile_switch > 0 { self.state.agile_switch -= 1; }
                let old_active = self.state.active;
                self.on_active_character_left(old_active);
                if self.state.characters.get(old_active).map(|c| c.name == "Varka").unwrap_or(false) {
                    self.state.characters[old_active].statuses.remove("varka_prep_four_winds");
                    self.state.characters[old_active].statuses.remove("varka_prep_azure");
                }
                self.state.active = index;
                // Red Feather Fan: after you switch characters, gain Efficient Switch + Agile Switch (once/round).
                for sup in self.state.player_supports.iter_mut() {
                    if sup.name == "Red Feather Fan" && sup.discount_available {
                        sup.discount_available = false;
                        self.state.efficient_switch += 1;
                        self.state.agile_switch += 1;
                    }
                }
                let name = self.state.characters[index].name.clone();
                let mut extra = String::new();
                // Mualani talent: switching in triggers End Phase of a random friendly summon (once per round).
                if self.state.characters[index].name == "Mualani"
                    && self.state.characters[index].equipment.talent.iter().any(|id| self.data.card(id).map(|c| c.name == "Night Realm's Gift: Crests and Troughs").unwrap_or(false))
                    && !self.state.flags.mualani_talent_round
                    && !self.state.player_summons.is_empty()
                {
                    self.state.flags.mualani_talent_round = true;
                    let uid = self.state.player_summons[rand::thread_rng().gen_range(0..self.state.player_summons.len())].uid;
                    let mut rr = vec![];
                    self.trigger_summon_uid(uid, &mut rr);
                    extra = format!(" · Night Realm's Gift: {}", rr.join("; "));
                }
                let s = match paid { Some(d) => format!("Cambio → {name} (pagato 1 dado {d}){extra}"), None => format!("Cambio gratuito → {name}{extra}") };
                self.add_log(s.clone()); Ok(s)
            }
            Phase::GameOver => Err("Partita terminata".into()),
        }
    }

    pub fn start_game(&mut self) -> GResult {
        if self.state.phase != Phase::Choose { return Err("Prima conferma il mulligan e scegli il personaggio".into()); }
        self.push_history();
        self.state.phase = Phase::Action;
        self.state.round = 1;
        let mut dice = self.roll_dice_values(8);
        self.state.dice = vec![];
        self.begin_action_phase_effects(&mut dice);
        self.state.dice = dice;
        self.state.charged_attack = self.state.dice.len() % 2 == 0;
        self.reset_round_flags();
        self.apply_frostmoon_action_phase();
        self.apply_action_phase_start_effects();
        logf!(self, "Inizia la partita! Round 1 — dadi: {}.", self.state.dice.join(", "));
        Ok(format!("Partita iniziata! Dadi: {}", self.state.dice.join(", ")))
    }

    pub fn begin_action_phase_effects(&mut self, dice: &mut Vec<String>) {
        // Elemental Transfiguration: all primary blessings auto take/discard/play when team has exactly their 2 elements.
        let elems = self.team_elements();
        let primaries = [
            ("Elemental Transfiguration: Superconduct Blessing", "Cryo", "Electro"),
            ("Elemental Transfiguration: Vaporize Blessing", "Hydro", "Pyro"),
            ("Elemental Transfiguration: Bloom Blessing", "Hydro", "Dendro"),
            ("Elemental Transfiguration: Lava Blessing", "Pyro", "Geo"),
            ("Elemental Transfiguration: Rimegrass Blessing", "Cryo", "Dendro"),
            ("Elemental Transfiguration: Stormgale Blessing", "Electro", "Anemo"),
            ("Elemental Transfiguration: Aquabreeze Blessing", "Hydro", "Anemo"),
            ("Elemental Transfiguration: Thunderbloom Blessing", "Electro", "Dendro"),
            ("Elemental Transfiguration: Overload Blessing", "Electro", "Pyro"),
            ("Elemental Transfiguration: Burning Blessing", "Pyro", "Dendro"),
            ("Elemental Transfiguration: Frozen Blessing", "Hydro", "Cryo"),
        ];
        for (name, a, b) in primaries {
            if elems.len() != 2 || !elems.iter().any(|e| e == a) || !elems.iter().any(|e| e == b) { continue; }
            let Some(cid) = self.data.card_id_by_name(name) else { continue; };
            let in_hand = self.state.hand.iter().position(|e| e.id == cid);
            let in_deck = self.state.deck.iter().position(|e| e.id == cid);
            if (in_hand.is_some() || in_deck.is_some()) && self.state.player_supports.len() < 4 {
                if let Some(i) = in_hand { self.state.hand.remove(i); }
                else if let Some(i) = in_deck { self.state.deck.remove(i); }
                self.state.player_supports.push(Support { id: cid, name: name.to_string(), usage: None, max_usage: None, discount_available: true, clues: 0 });
                let mut convert_idx: Vec<usize> = (0..dice.len()).filter(|&i| dice[i] != a && dice[i] != b).collect();
                for i in 0..dice.len() { if convert_idx.len() < 4 && !convert_idx.contains(&i) { convert_idx.push(i); } }
                convert_idx.truncate(4);
                let mut ca = 0; let mut cb = 0;
                for (k, &i) in convert_idx.iter().enumerate() {
                    if k % 2 == 0 && ca < 2 { dice[i] = a.to_string(); ca += 1; }
                    else if cb < 2 { dice[i] = b.to_string(); cb += 1; }
                    else if ca < 2 { dice[i] = a.to_string(); ca += 1; }
                    else { dice[i] = b.to_string(); cb += 1; }
                }
                if self.log_enabled { self.add_log(format!("{name} attivata automaticamente (4 dadi convertiti)")); };
            }
        }
        // Mavuika Flamestrider: Full Throttle / next_round_omni
        let omni_bonus = self.state.flags.next_round_omni;
        if omni_bonus > 0 {
            for _ in 0..omni_bonus { if dice.len() < 16 { dice.push("Omni".into()); } }
            self.state.flags.next_round_omni = 0;
        }
    }

    pub fn end_round(&mut self) -> GResult {
        if self.state.phase != Phase::Action { return Err("Non siamo in Action Phase".into()); }
        if let Some(lock) = self.prepared_skill_name() { return Err(format!("Preparazione in corso: devi usare {lock}")); }
        self.push_history();
        let results = self.resolve_end_phase_effects();
        self.start_next_round(results)
    }

    /// Resolve only the End Phase effects for this side (without advancing the Round).
    pub fn resolve_end_phase_effects(&mut self) -> Vec<String> {
        let mut results = vec![];
        logf!(self, "Dichiara fine round {} → End Phase", self.state.round);
        // Calligraphy Tavern: on declareEnd trigger 1 random friendly Simulanka summon's End Phase effect (usage 3)
        let tavern_count = self.state.player_supports.iter().filter(|s| s.name == "Calligraphy Tavern").count();
        for _ in 0..tavern_count {
            let Some(ti) = self.state.player_supports.iter().position(|s| s.name == "Calligraphy Tavern") else { break; };
            if self.state.player_supports[ti].usage.unwrap_or(0) <= 0 {
                self.state.player_supports.remove(ti);
                self.on_support_discard();
                continue;
            }
            let sim_kinds = ["toyguard", "toy_guard", "origami_squirrel", "paper_frog", "origami_hamster"];
            let candidates: Vec<u64> = self.state.player_summons.iter().filter(|sm| sm.usage > 0 && sim_kinds.contains(&sm.kind.as_str())).map(|sm| sm.uid).collect();
            self.state.player_supports[ti].usage = Some(self.state.player_supports[ti].usage.unwrap_or(1) - 1);
            if !candidates.is_empty() {
                let uid = candidates[rand::thread_rng().gen_range(0..candidates.len())];
                let sname = self.state.player_summons.iter().find(|sm| sm.uid == uid).map(|sm| sm.name.clone()).unwrap_or_default();
                logf!(self, "Calligraphy Tavern: trigger End Phase di {sname}");
                self.trigger_summon_uid(uid, &mut results);
            }
            if self.state.player_supports.get(ti).map(|s| s.usage == Some(0)).unwrap_or(false) {
                self.state.player_supports.remove(ti);
                logf!(self, "Calligraphy Tavern scaduta");
                self.on_support_discard();
            }
        }
        // Flow Convergence: after declaring end, if equipped Hydro Tulpa HP >= 3 and summon slot free
        let has_flow = self.state.characters.iter().any(|c| c.name == "Hydro Tulpa" && c.equipment.talent.iter().any(|id| self.data.card(id).map(|cd| cd.name == "Flow Convergence").unwrap_or(false)));
        if has_flow {
            if let Some(ti) = self.char_idx_by_name("Hydro Tulpa") {
                if self.state.characters[ti].hp >= 3 && self.state.player_summons.len() < 4 {
                    let mut po = vec![];
                    self.damage_friendly_piercing(ti, 2, &mut po);
                    self.spawn_half_tulpa();
                    results.push("Flow Convergence: Hydro Tulpa -2 Piercing + Half-Tulpa".into());
                    results.extend(po);
                }
            }
        }
        // The Eye of Ibni-Belum: if in hand when declaring end, randomly place into deck
        if let Some(pos) = self.state.hand.iter().position(|e| self.card_name(e) == "The Eye of Ibni-Belum") {
            let e = self.state.hand.remove(pos);
            let idx = if self.state.deck.is_empty() { 0 } else { rand::thread_rng().gen_range(0..=self.state.deck.len()) };
            self.state.deck.insert(idx, e);
            if self.log_enabled { self.add_log("The Eye of Ibni-Belum: rimessa nel deck (fine round)"); }
        }
        // End Phase supports: The Eye of Ibni-Belum grants CR to 4 random hand cards
        let eye_count = self.state.player_supports.iter().filter(|x| x.name == "The Eye of Ibni-Belum").count();
        for _ in 0..eye_count {
            self.grant_random_hand_cr(4);
            results.push("The Eye of Ibni-Belum: CR a 4 carte in mano".into());
        }
        // 0b) Adventurers' Guild End Phase Adventure
        let guild_positions: Vec<usize> = self.state.player_supports.iter().enumerate().filter(|(_, s)| s.name.contains("Adventurers") && s.usage.unwrap_or(0) > 0).map(|(i, _)| i).collect();
        for _ in guild_positions {
            if let Some(pos) = self.state.player_supports.iter().position(|s| s.name.contains("Adventurers") && s.usage.unwrap_or(0) > 0) {
                let u = self.state.player_supports[pos].usage.unwrap_or(0) - 1;
                self.state.player_supports[pos].usage = Some(u);
                results.push("Adventurers' Guild: Adventure".into());
                let ao = self.adventure();
                results.extend(ao);
                if u <= 0 {
                    if let Some(p) = self.state.player_supports.iter().position(|s| s.name.contains("Adventurers")) {
                        let s = self.state.player_supports.remove(p);
                        results.push(format!("{} scaduta", s.name));
                        self.on_support_discard();
                    }
                }
            }
        }
        // 0c) Hall of a Thousand Pillars End Phase: absorb up to 2 unused dice -> collectibles
        let hall_count = self.state.player_supports.iter().filter(|s| s.name == "Hall of a Thousand Pillars").count();
        if hall_count > 0 {
            let take = self.state.dice.len().min(2 * hall_count);
            for _ in 0..take {
                self.state.dice.pop();
                let n = self.add_random_collectible();
                results.push(format!("Hall of a Thousand Pillars: assorbito dado → {n}"));
            }
        }
        // 1) player effects (Gravity Ripple etc.)
        let effects = std::mem::take(&mut self.state.player_effects);
        for mut e in effects {
            if e.usage <= 0 { continue; }
            if e.kind == "turbo_drill_field" {
                self.state.player_effects.push(e);
                continue;
            }
            // Nightingale's Song, Lunar Domain and Catalyzing Field are passive combat statuses: they only consume usage on their own triggers.
            if e.kind == "nightingale" || e.kind == "lunar_domain" || e.kind == "catalyzing" {
                self.state.player_effects.push(e);
                continue;
            }
            match e.kind.as_str() {
                "gravity" => {
                    self.damage_enemy(1, "Hydro", DmgSource::Effect, DamageOpts::effect());
                    results.push(format!("{}: 1 Hydro", e.name));
                }
                "robots" => {
                    let el = if self.active_char().element == "Geo" || self.active_char().element == "Dendro" { "Anemo".to_string() } else { self.active_char().element.clone() };
                    self.damage_enemy(1, &el, DmgSource::Effect, DamageOpts::effect());
                    results.push(format!("{}: 1 {}", e.name, el));
                    self.heal_most_injured(2, false, &mut results);
                    results.push(format!("{}: cura 2 al più ferito", e.name));
                }
                _ => {}
            }
            e.usage -= 1;
            let ekind = e.kind.clone();
            let ename = e.name.clone();
            if e.usage > 0 { self.state.player_effects.push(e); } else { logf!(self, "Effetto scaduto: {ename}"); }
            if ekind == "gravity" && self.state.player_effects.iter().all(|x| x.kind != "gravity") {
                if self.log_enabled { self.add_log("Gravity Ripple scaduto"); };
            }
        }
        // 1a) Conductive attachments on hand cards: End Phase, deal Piercing equal to layers to your highest-HP character.
        let conds: Vec<i32> = self.state.hand.iter().map(|e| e.cond).collect();
        for layer in conds {
            if layer <= 0 { continue; }
            if let Some(target) = self.get_max_hp_alive_idx() {
                let mut po = vec![];
                self.damage_friendly_piercing(target, layer, &mut po);
                results.push(format!("Conductive (hand card): {} Piercing a {}", layer, self.state.characters[target].name));
                results.extend(po);
            }
        }
        // 1b) supports with End Phase effects: Silver and Melus
        let supports = std::mem::take(&mut self.state.player_supports);
        let mut keep_supports = vec![];
        for sup in supports {
            if sup.name == "Silver and Melus" {
                let points = (sup.clues as u32).count_ones().min(4) as usize;
                if points >= 3 {
                    let d = self.draw_entries(points, None);
                    results.push(format!("Silver and Melus: {} tipi elementali → scartata, pesca {} ({})", points, d.len(), d.join(", ")));
                    self.on_support_discard();
                    continue;
                }
            }
            keep_supports.push(sup);
        }
        self.state.player_supports = keep_supports;
        // 2) player summons in entry order
        let uids: Vec<u64> = self.state.player_summons.iter().map(|s| s.uid).collect();
        for uid in uids {
            if self.state.player_summons.iter().any(|s| s.uid == uid && s.usage > 0) {
                self.trigger_summon_uid(uid, &mut results);
            }
        }
        // Golden Wolflord: Golden Corrosion End Phase (only active dummy matters with Beastly Corrosion talent)
        if self.state.flags.golden_corrosion > 0 && self.wolflord_has_beastly_corrosion() {
            let stacks = self.state.flags.golden_corrosion;
            self.damage_enemy(stacks, "Piercing", DmgSource::Effect, DamageOpts { is_piercing: true, no_reaction: true, no_turnfire: true, ..Default::default() });
            results.push(format!("Golden Corrosion: {stacks} Piercing all'active (stack {}→{})", stacks, stacks - 1));
            self.state.flags.golden_corrosion = (stacks - 1).max(0);
        }
        // 3) enemy summons end phase (in duel these live on the opponent's own side and resolve there)
        if !self.state.duel_mode {
            let enemy_sum = std::mem::take(&mut self.state.enemy_summons);
            let mut keep_enemy = vec![];
            for mut s in enemy_sum {
                if s.kind == "rare" {
                    s.usage -= 1;
                    if s.usage > 0 { keep_enemy.push(s); } else { logf!(self, "{} nemico scaduto", s.name); }
                } else if s.kind == "enemy_toy" || s.kind == "toyguard" || s.kind == "toy_guard" || s.name == "Toy Guard" {
                    let dmg = 1 + s.dmg_stacks;
                    let idx = self.state.active;
                    let tname = self.state.characters[idx].name.clone();
                    results.push(format!("{} colpisce {}: {} Physical", s.name, tname, dmg));
                    self.damage_friendly_character(idx, dmg, &mut results);
                    s.usage -= 1;
                    if s.usage > 0 { keep_enemy.push(s); } else { logf!(self, "{} nemico scaduto", s.name); }
                } else {
                    s.usage -= 1;
                    if s.usage > 0 { keep_enemy.push(s); }
                }
            }
            self.state.enemy_summons = keep_enemy;
        }
        // Flickering Four-Leaf Sigil: at End Phase switch to each attached character (in order)
        let sigil_idxs: Vec<usize> = self.state.characters.iter().enumerate().filter(|(_, c)| c.statuses.get("four_leaf_sigil").copied().unwrap_or(0) > 0).map(|(i, _)| i).collect();
        for si in sigil_idxs {
            if si != self.state.active {
                let old = self.state.active;
                let target_name = self.state.characters[si].name.clone();
                let source = self.data.card(&self.state.characters[si].id).map(|c| c.name.clone()).unwrap_or_default();
                self.on_active_character_left(old);
                self.state.active = si;
                results.push(format!("Flickering Four-Leaf Sigil ({source}): switch a {target_name}"));
            }
        }
        // Vanarana: collect up to 2 unused dice per copy at End Phase; reclaimed next Action Phase start.
        let van_count = self.state.player_supports.iter().filter(|s| s.name == "Vanarana").count();
        for _ in 0..van_count {
            let take = 2.min(self.state.dice.len());
            if take > 0 {
                let start = self.state.dice.len() - take;
                let taken: Vec<String> = self.state.dice.drain(start..).collect();
                for d in &taken { self.state.flags.vanarana_dice.push(d.clone()); }
                results.push(format!("Vanarana: raccolti {} dadi ({})", taken.len(), taken.join(", ")));
            }
        }
        results
    }

    /// After all sides' End Phases resolved, advance to the next Round (roll, draw 2, start-of-round effects).
    pub fn start_next_round(&mut self, mut results: Vec<String>) -> GResult {
        // Moon and Homeland expires at the end of this Round if no next card was played.
        self.state.moon_homeland_pending = false;
        // 4) round transition
        self.state.round += 1;
        self.state.flags.revelry_duration = (self.state.flags.revelry_duration - 1).max(0);
        // Revelry stacks persist until consumed even after Universal Revelry expires.
        let mut dice = self.roll_dice_values(8);
        let feast = self.state.pending_feast;
        self.state.pending_feast = 0;
        if feast > 0 {
            for _ in 0..(2 * feast) { if dice.len() < 16 { dice.push(ELEMENTS[rand::thread_rng().gen_range(0..BASIC_ELEMENTS.len())].to_string()); } }
        }
        let stored_van = std::mem::take(&mut self.state.flags.vanarana_dice);
        if !stored_van.is_empty() {
            let mut reclaimed = 0;
            for d in stored_van {
                if dice.len() < 16 { dice.push(d); reclaimed += 1; }
            }
            if reclaimed > 0 {
                results.push(format!("Vanarana: reclamati {} dadi", reclaimed));
                if self.log_enabled { self.add_log(format!("Vanarana: reclamati {} dadi", reclaimed)); }
            }
        }
        self.begin_action_phase_effects(&mut dice);
        self.state.dice = dice;
        self.state.charged_attack = self.state.dice.len() % 2 == 0;
        let extra_draws = 2 + 2 * feast + self.state.flags.tada_extra_draws.max(0);
        self.state.flags.tada_extra_draws = 0;
        // End Phase draw 2 still belongs to the round just ended: previous-round per-round usages still apply.
        let drawn = self.draw_entries(extra_draws as usize, None);
        // Round transition resets per-round usages/durations before new-round Action Phase start effects.
        self.reset_round_flags();
        if let Some(copy_id) = self.state.moon_homeland_copy.take() {
            let name = self.data.card(&copy_id).map(|c| c.name.clone()).unwrap_or(copy_id.clone());
            let ok = self.add_hand_id_generated(&copy_id, 0);
            if ok { logf!(self, "Moon and Homeland: creata copia di {name} in mano"); }
        }
        self.apply_frostmoon_action_phase();
        self.apply_action_phase_start_effects();
        let msg = format!("Round {}: nuovi dadi + {} carte{}", self.state.round, drawn.len(),
            if results.is_empty() { String::new() } else { format!(" · End Phase: {}", results.join("; ")) });
        self.add_log(msg.clone());
        Ok(msg)
    }

    pub fn is_adventure_spot_name(name: &str) -> bool {
        matches!(name, "Tonatiuh" | "Chenyu Vale" | "Tower of Ipsissimus" | "The Chasm" | "Hall of a Thousand Pillars")
    }

    pub fn convert_one_die_to_omni(&mut self) -> bool {
        if let Some(d) = self.state.dice.iter_mut().find(|d| d.as_str() != "Omni") { *d = "Omni".into(); true } else { false }
    }

    pub fn add_random_event_cards_to_deck(&mut self, n: usize) -> Vec<String> {
        let mut pool: Vec<String> = self.data.cards.values().filter(|c| {
            c.kind == "action" && c.type_line.contains("Event Card") && !c.tags.iter().any(|t| t == "Undiscoverable" || t == "Arcane Legend" || t == "Token")
        }).map(|c| c.id.clone()).collect();
        let mut added = vec![];
        if pool.is_empty() { return added; }
        pool.shuffle(&mut rand::thread_rng());
        for id in pool.into_iter().take(n) {
            let name = self.data.card(&id).map(|c| c.name.clone()).unwrap_or_default();
            let idx = if self.state.deck.is_empty() { 0 } else { rand::thread_rng().gen_range(0..=self.state.deck.len()) };
            self.state.deck.insert(idx, CardInst { id, cr: 0, emp: 0, cond: 0 });
            added.push(name);
        }
        added
    }

    pub fn add_random_event_to_deck(&mut self) -> String {
        self.add_random_event_cards_to_deck(1).into_iter().next().unwrap_or_default()
    }

    pub fn add_random_collectible(&mut self) -> String {
        let ids = ["301043", "301044", "301045"];
        let id = ids[rand::thread_rng().gen_range(0..ids.len())];
        let nm = self.data.card(id).map(|c| c.name.clone()).unwrap_or_else(|| id.to_string());
        if self.add_hand_id_generated(id, 0) { nm } else { format!("{nm} (mano piena)") }
    }

    pub fn adventure(&mut self) -> Vec<String> {
        if std::env::var("GI_ADVENTURE_DISABLED").ok().as_deref() == Some("1") { return vec![]; }
        let pref = std::env::var("GI_ADVENTURE_SPOT").unwrap_or_else(|_| "Hall of a Thousand Pillars".to_string());
        let spot = if Self::is_adventure_spot_name(&pref) { pref } else { "Hall of a Thousand Pillars".to_string() };
        self.adventure_with_spot(Some(&spot))
    }

    /// Run one Adventure step. If no spot is active, `forced` (or Hall of a Thousand Pillars) is staged.
    pub fn adventure_with_spot(&mut self, forced: Option<&str>) -> Vec<String> {
        let mut out = vec![];
        if let Some(pos) = self.state.player_supports.iter().position(|s| Self::is_adventure_spot_name(&s.name)) {
            let name = self.state.player_supports[pos].name.clone();
            let exp = self.state.player_supports[pos].clues + 1;
            self.state.player_supports[pos].clues = exp;
            out.push(format!("Avventura: {} exp {exp}", name));
            out.extend(self.on_adventure_exp(&name, exp));
            return out;
        }
        let spot = forced.filter(|x| Self::is_adventure_spot_name(x)).unwrap_or("Hall of a Thousand Pillars").to_string();
        if self.state.player_supports.len() >= 4 {
            out.push("Avventura: Support Zone piena, spot non evocato".into());
            return out;
        }
        let id = self.data.card_id_by_name(&spot).unwrap_or_else(|| "321034".to_string());
        self.state.player_supports.push(Support { id, name: spot.clone(), usage: None, max_usage: Some(0), discount_available: false, clues: 1 });
        out.push(format!("Avventura: scelto {spot} (exp 1)"));
        // On staged effects
        match spot.as_str() {
            "Tonatiuh" => { if self.convert_one_die_to_omni() { out.push("Tonatiuh: 1 dado → Omni".into()); } }
            "Tower of Ipsissimus" => {
                let mut po = vec![];
                let a = self.state.active;
                self.damage_friendly_piercing(a, 1, &mut po);
                out.push("Tower of Ipsissimus: 1 Piercing al personaggio attivo".into());
                out.extend(po);
            }
            "The Chasm" => {
                for _ in 0..5 { let n = self.add_random_event_to_deck(); if !n.is_empty() { out.push(format!("The Chasm: aggiunto evento {n} al deck")); } }
            }
            "Hall of a Thousand Pillars" => { let n = self.add_random_collectible(); out.push(format!("Hall of a Thousand Pillars: creato {n}")); }
            _ => {}
        }
        out.extend(self.on_adventure_exp(&spot, 1));
        out
    }

    pub fn finish_adventure(&mut self, spot: &str) -> Vec<String> {
        let mut out = vec![];
        if let Some(pos) = self.state.player_supports.iter().position(|s| s.name == spot) {
            self.state.player_supports.remove(pos);
            self.state.flags.adventure_completed = true;
            out.push(format!("Avventura completata: {spot} rimosso"));
            self.on_support_discard();
        }
        out
    }

    fn on_adventure_exp(&mut self, spot: &str, exp: i32) -> Vec<String> {
        let mut out = vec![];
        let pos = self.state.player_supports.iter().position(|s| s.name == spot);
        let Some(pos) = pos else { return out; };
        let mut mask = self.state.player_supports[pos].max_usage.unwrap_or(0);
        let mut set_bit = |bit: i32, mask: &mut i32| -> bool { if *mask & (1 << bit) == 0 { *mask |= 1 << bit; true } else { false } };
        match spot {
            "Tonatiuh" => {
                if exp != 1 && self.convert_one_die_to_omni() { out.push("Tonatiuh: 1 dado → Omni".into()); }
                if exp >= 2 && set_bit(0, &mut mask) {
                    let d = self.draw_entries(1, None);
                    out.push(format!("Tonatiuh exp>=2: pesca 1 ({})", d.join(", ")));
                }
                if exp >= 4 && set_bit(1, &mut mask) {
                    let a = self.state.active;
                    *self.state.characters[a].statuses.entry("battle_plan".into()).or_insert(0) += 2;
                    out.push("Tonatiuh exp>=4: BattlePlan 2 all'attivo".into());
                }
                if exp >= 6 && set_bit(2, &mut mask) {
                    if !self.state.enemy_summons.is_empty() {
                        let idx = rand::thread_rng().gen_range(0..self.state.enemy_summons.len());
                        let s = self.state.enemy_summons.remove(idx);
                        out.push(format!("Tonatiuh exp>=6: scartato summon nemico {}", s.name));
                    }
                    self.add_summon("tide_lord", "Tide-Turning Sacred Lord", 3);
                    out.push("Tonatiuh exp>=6: evocato Tide-Turning Sacred Lord".into());
                    if let Some(p) = self.state.player_supports.iter().position(|s| s.name == spot) { self.state.player_supports[p].max_usage = Some(mask); }
                    out.extend(self.finish_adventure(spot));
                    return out;
                }
            }
            "Chenyu Vale" => {
                if exp >= 2 && set_bit(0, &mut mask) {
                    if let Some(id) = self.data.card_id_by_name("Chenyu Brew") {
                        self.add_hand_id_generated(&id, 0); self.add_hand_id_generated(&id, 0);
                        out.push("Chenyu Vale exp>=2: 2 Chenyu Brew in mano".into());
                    }
                }
                if exp >= 4 && set_bit(1, &mut mask) {
                    self.state.efficient_switch += 3;
                    self.state.agile_switch += 3;
                    out.push("Chenyu Vale exp>=4: 3 Efficient/Agile Switch".into());
                }
                if exp >= 8 && set_bit(2, &mut mask) {
                    out.push("Chenyu Vale exp>=8: heal/max HP (danno nullo) e avventura completata".into());
                    if let Some(p) = self.state.player_supports.iter().position(|s| s.name == spot) { self.state.player_supports[p].max_usage = Some(mask); }
                    out.extend(self.finish_adventure(spot));
                    return out;
                }
            }
            "Tower of Ipsissimus" => {
                if exp % 2 == 0 {
                    let d = BASIC_ELEMENTS[rand::thread_rng().gen_range(0..BASIC_ELEMENTS.len())];
                    self.add_dice_action(d);
                    out.push(format!("Tower of Ipsissimus exp pari: creato dado {d}"));
                }
                if exp >= 5 && set_bit(0, &mut mask) {
                    if let Some(id) = self.data.card_id_by_name("Wooden Toy Sword") { self.add_hand_id_generated(&id, 0); out.push("Tower exp>=5: Wooden Toy Sword in mano".into()); }
                }
                if exp >= 12 && set_bit(1, &mut mask) {
                    if let Some(id) = self.data.card_id_by_name("Reforge the Holy Blade") { self.add_hand_id_generated(&id, 0); out.push("Tower exp>=12: Reforge the Holy Blade in mano".into()); }
                    if let Some(p) = self.state.player_supports.iter().position(|s| s.name == spot) { self.state.player_supports[p].max_usage = Some(mask); }
                    out.extend(self.finish_adventure(spot));
                    return out;
                }
            }
            "The Chasm" => {
                if exp % 2 == 0 {
                    let d = BASIC_ELEMENTS[rand::thread_rng().gen_range(0..BASIC_ELEMENTS.len())];
                    self.add_dice_action(d);
                    let dr = self.draw_entries(1, None);
                    out.push(format!("The Chasm exp pari: dado {d} + pesca ({})", dr.join(", ")));
                }
                if exp >= 10 && set_bit(0, &mut mask) {
                    self.state.flags.chasm_in_effect = true;
                    out.push("The Chasm exp>=10: The Chasm in Effect attivo".into());
                }
            }
            "Hall of a Thousand Pillars" => {}
            _ => {}
        }
        if let Some(p) = self.state.player_supports.iter().position(|s| s.name == spot) {
            self.state.player_supports[p].max_usage = Some(mask);
        }
        out
    }

    pub fn grant_random_hand_cr(&mut self, n: usize) {
        // GTS: randomSubset(myHandsNotFree, n) — only distinct cards with current cost > 0.
        let mut eligible: Vec<usize> = Vec::new();
        for i in 0..self.state.hand.len() {
            let e = &self.state.hand[i];
            let positive = self.card_inst(e).map(|c| Self::cost_dice_total(&self.effective_cost(c, e)) > 0).unwrap_or(false);
            if positive { eligible.push(i); }
        }
        eligible.shuffle(&mut rand::thread_rng());
        for &i in eligible.iter().take(n) { self.state.hand[i].cr += 1; }
    }

    pub fn apply_frostmoon_action_phase(&mut self) {
        if self.state.flags.frostmoon_active && !self.state.hand.is_empty() {
            let i = rand::thread_rng().gen_range(0..self.state.hand.len());
            self.state.hand[i].cr += 1;
            let n = self.card_name(&self.state.hand[i].clone());
            logf!(self, "The Other Side of the Frostmoon: CR +1 su {n}");
        }
    }

    pub fn varka_apply_infusion_from_team(&mut self, idx: usize) -> Option<String> {
        if idx >= self.state.characters.len() { return None; }
        let team_els: Vec<String> = self.state.characters.iter().map(|c| c.element.clone()).collect();
        let mut chosen: Option<&str> = None;
        for p in ["Pyro","Hydro","Electro","Cryo"] {
            if team_els.iter().any(|e| e.eq_ignore_ascii_case(p)) { chosen = Some(p); break; }
        }
        for el in ["Pyro","Hydro","Electro","Cryo"] {
            self.state.characters[idx].statuses.remove(&format!("varka_infusion_{}", el.to_lowercase()));
        }
        if let Some(el) = chosen {
            self.state.characters[idx].statuses.insert(format!("varka_infusion_{}", el.to_lowercase()), 2);
        }
        chosen.map(|s| s.to_string())
    }

    pub fn apply_action_phase_start_effects(&mut self) {
        // Item supports at Action Phase start: Lumenstone resets its round counter; Kusava discards up to (2-memory) highest-cost cards to gain memory.
        for s in self.state.player_supports.iter_mut() {
            if s.name == "Lumenstone Adjuvant" { s.clues = 0; }
        }
        let kusava_idxs: Vec<usize> = self.state.player_supports.iter().enumerate().filter(|(_, s)| s.name == "Kusava").map(|(i, _)| i).collect();
        for ki in kusava_idxs {
            let mem = self.state.player_supports[ki].clues.min(2);
            if mem < 2 {
                let need = (2 - mem) as usize;
                let mut scored: Vec<(usize, i32)> = self.state.hand.iter().enumerate().map(|(i, e)| {
                    let cost = self.card_inst(e).map(|c| Self::cost_dice_total(&self.effective_cost(c, e))).unwrap_or(0);
                    (i, cost)
                }).collect();
                scored.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                let mut idxs: Vec<usize> = scored.into_iter().take(need.min(self.state.hand.len())).map(|(i, _)| i).collect();
                idxs.sort_unstable();
                let mut removed = 0i32;
                for &hi in idxs.iter().rev() {
                    if hi < self.state.hand.len() {
                        let e = self.state.hand.remove(hi);
                        self.on_discard_from_hand(&e);
                        self.state.discard.push(e);
                        removed += 1;
                    }
                }
                self.state.player_supports[ki].clues = (self.state.player_supports[ki].clues + removed).min(2);
                logf!(self, "Kusava: scartate {removed} carte → Memorie {}", self.state.player_supports[ki].clues);
            }
        }
        // Varka delayed Windbound Execution statuses: remove 1 die, switch to Varka, then prepare the chosen skill.
        for idx in 0..self.state.characters.len() {
            if self.state.characters[idx].name != "Varka" || self.state.characters[idx].hp <= 0 { continue; }
            let has_fw = self.state.characters[idx].statuses.get("four_winds_effect").copied().unwrap_or(0) > 0;
            let has_ad = self.state.characters[idx].statuses.get("azure_devour_effect").copied().unwrap_or(0) > 0;
            if !has_fw && !has_ad { continue; }
            if has_fw {
                self.state.characters[idx].statuses.remove("four_winds_effect");
                if !self.state.dice.is_empty() { let d = self.state.dice.remove(0); logf!(self, "Four Winds' Ascension (In Effect): removed die {d}"); }
                if self.state.active != idx {
                    let old = self.state.active;
                    self.on_active_character_left(old);
                    if self.state.characters.get(old).map(|c| c.name == "Varka").unwrap_or(false) {
                        self.state.characters[old].statuses.remove("varka_prep_four_winds");
                        self.state.characters[old].statuses.remove("varka_prep_azure");
                    }
                    self.state.active = idx;
                }
                let cur = self.state.characters[idx].statuses.get("varka_prep_four_winds").copied().unwrap_or(0);
                self.state.characters[idx].statuses.insert("varka_prep_four_winds".into(), cur.max(1));
                logf!(self, "Four Winds' Ascension: Varka attivo, skill preparata");
            }
            if has_ad {
                self.state.characters[idx].statuses.remove("azure_devour_effect");
                if !self.state.dice.is_empty() { let d = self.state.dice.remove(0); logf!(self, "Azure Devour (In Effect): removed die {d}"); }
                if self.state.active != idx {
                    let old = self.state.active;
                    self.on_active_character_left(old);
                    if self.state.characters.get(old).map(|c| c.name == "Varka").unwrap_or(false) {
                        self.state.characters[old].statuses.remove("varka_prep_four_winds");
                        self.state.characters[old].statuses.remove("varka_prep_azure");
                    }
                    self.state.active = idx;
                }
                let inf = self.varka_apply_infusion_from_team(idx);
                let cur = self.state.characters[idx].statuses.get("varka_prep_azure").copied().unwrap_or(0);
                self.state.characters[idx].statuses.insert("varka_prep_azure".into(), cur.max(2));
                logf!(self, "Azure Devour: Varka attivo, infusione {:?}, 2 skill preparate", inf);
            }
        }
        // Song of Days Past: heal at Action Phase start based on Yearning stacks
        let song_idxs: Vec<usize> = self.state.characters.iter().enumerate().filter(|(_, c)| c.equipment.artifact.as_ref().and_then(|id| self.data.card(id)).map(|x| x.name == "Song of Days Past").unwrap_or(false)).map(|(i, _)| i).collect();
        for i in song_idxs {
            let longing = self.state.characters[i].statuses.get("song_longing").copied().unwrap_or(0);
            let heal = longing / 2 + if longing >= 4 { 1 } else { 0 };
            if heal > 0 {
                let mut o = vec![];
                self.heal_character_amount(i, heal, true, &mut o);
                for l in o { if self.log_enabled { self.add_log(format!("Song of Days Past: {l}")); } }
            }
        }
        // Tenacity of the Millelith: at Action Phase start each equipped char gains 2 Shield
        let ten = self.state.characters.iter().filter(|c| c.equipment.artifact.as_ref().and_then(|id| self.data.card(id)).map(|x| x.name == "Tenacity of the Millelith").unwrap_or(false)).count() as i32;
        for _ in 0..ten { self.add_shield(2); }
        // Jade Chamber: at Action Phase start, if hand <= 3 discard it and create 1 Omni die.
        while self.state.hand.len() <= 3 {
            let Some(pos) = self.state.player_supports.iter().position(|s| s.name == "Jade Chamber") else { break; };
            let sup = self.state.player_supports.remove(pos);
            if self.state.dice.len() < 16 { self.state.dice.push("Omni".into()); }
            let msg = format!("{}: scartato, creato 1 Omni", sup.name);
            if self.log_enabled { self.add_log(msg); }
            self.on_support_discard();
        }
        // Opera Epiclese: once/round before action, if equipped cost >= opponent equipped cost (0 vs dummy)
        self.trigger_opera_epiclese();
    }

    pub fn trigger_opera_epiclese(&mut self) {
        if self.state.flags.opera_used_round { return; }
        let Some(pos) = self.state.player_supports.iter().position(|s| s.name == "Opera Epiclese" && s.usage.unwrap_or(0) > 0) else { return; };
        self.state.flags.opera_used_round = true;
        let el = self.state.characters.get(self.state.active).map(|c| c.element.clone()).unwrap_or_else(|| "Omni".into());
        if self.state.dice.len() < 16 { self.state.dice.push(el.clone()); }
        let u = self.state.player_supports[pos].usage.unwrap_or(0) - 1;
        self.state.player_supports[pos].usage = Some(u);
        logf!(self, "Opera Epiclese: creato 1 dado {} (usi rimasti {})", el, u);
        if u <= 0 {
            let s = self.state.player_supports.remove(pos);
            if self.log_enabled { self.add_log(format!("{} scaduto", s.name)); }
            self.on_support_discard();
        }
    }

    pub fn reset_round_flags(&mut self) {
        self.state.ma_discount_used = false;
        self.state.gravity_interference_ready = self.alive_in_team("Columbina");
        self.state.gravity_interference_used = false;
        self.state.summon_inc_triggered = false;
        // Summon DMG Increase stacks persist across rounds until consumed by a summon damage instance.
        self.state.flags.furina_seats_round = false;
        self.state.flags.furina_burst_round = false;
        self.state.flags.columbina_normal_round = false;
        self.state.flags.jahoda_cr_round = 0;
        self.state.flags.illuga_cr_round = false;
        self.state.flags.shadow_draw_round = false;
        for ch in self.state.characters.iter_mut() {
            ch.statuses.remove("flowing_used");
            ch.statuses.remove("heart_draw_used");
            ch.statuses.remove("shadow_draw_used");
            ch.statuses.remove("gladiator_used");
            ch.statuses.remove("skyward_harp_used");
            ch.statuses.remove("maiden_used");
            ch.statuses.remove("mystique_fury");
            ch.statuses.remove("mystique_providence");
            ch.statuses.remove("monocle_used");
            ch.statuses.remove("nymph_used");
            ch.statuses.remove("minty_meat_rolls");
            ch.statuses.remove("northern_smoked_chicken");
            ch.statuses.remove("satiated");
            ch.statuses.remove("lotus_crisp");
            for k in ["varka_infusion_hydro","varka_infusion_electro","varka_infusion_pyro","varka_infusion_cryo","sturm_und_drang","twilight_meditation"] {
                if let Some(v) = ch.statuses.get(k).copied() {
                    if v <= 1 {
                        ch.statuses.remove(k);
                        if k == "sturm_und_drang" { ch.statuses.remove("sturm_na_count"); }
                    } else { ch.statuses.insert(k.into(), v - 1); }
                }
            }
        }
        self.state.next_na_bonus = 0;
        self.state.flags.turnfire_uses = 0;
        for sup in self.state.player_supports.iter_mut() {
            if sup.name.contains(" Blessing: ") || sup.name.starts_with("Overloaded:") { sup.clues = 0; }
        }
        self.state.flags.boar_princess_round = false;
        self.state.flags.boar_omni_gained = 0;
        self.state.flags.lyresong_discount = 0;
        self.state.flags.unseen_razor_discount = 0;
        self.state.flags.cards_played_round = 0;
        self.state.flags.sunyata_support_discount = 0;
        self.state.flags.tulpa_triggered_round = false;
        self.state.flags.sparkborne_uses_round = 0;
        self.state.flags.remelting_used_round = false;
        self.state.flags.mavuika_ring_used_round = false;
        self.state.flags.mualani_talent_round = false;
        self.state.flags.heart_of_unity_used_round = false;
        self.state.flags.king_squire_discount = 0;
        self.state.flags.streaming_song_dmg_uses = 0;
        self.state.flags.streaming_song_heal_uses = 0;
        self.state.flags.gladiator_used_round = false;
        self.state.flags.varka_talent_round = false;
        self.state.flags.rather_lose_uses = 0;
        self.state.flags.conclusive_used_round = false;
        self.state.flags.vortex_used_round = false;
        self.state.flags.tenacity_used_round = false;
        self.state.flags.opera_used_round = false;
        self.state.flags.fiery_protection_used_round = false;
        self.state.flags.seymour_adventure_used_round = false;
        self.state.flags.chasm_noninitial_cards_round = 0;
        self.state.flags.bona_technique_used_round = false;
        self.state.flags.netochka_used_round = false;
        self.state.flags.sing_used_round = false;
        for ch in self.state.characters.iter_mut() { ch.statuses.remove("fishing_gained"); }
        for ch in self.state.characters.iter_mut() { ch.statuses.remove("next_dmg_bonus"); }
        for s in self.state.player_supports.iter_mut() {
            s.discount_available = true;
            if s.name == "Zeitlind" { s.clues = 0; }
        }
    }

    pub fn total_damage_dealt(&self) -> i32 { self.state.total_damage }

    pub fn use_skill(&mut self, skill_index: usize) -> GResult {
        if self.state.phase != Phase::Action { return Err("Prima completa mulligan e inizio partita".into()); }
        self.state.flags.last_action_was_skill = true;
        let active = self.state.active;
        let card_id = self.state.characters[active].id.clone();
        let card = self.data.card(&card_id).cloned().ok_or("Personaggio non trovato")?;
        let skill = card.skills.get(skill_index).cloned().ok_or("Skill non valida")?;
        if skill.kind.contains("Passive") { return Err("Skill passiva non utilizzabile".into()); }
        if let Some(lock) = self.prepared_skill_name() {
            if skill.name != lock { return Err(format!("Preparazione in corso: devi usare {lock}")); }
        }
        if let Some(reason) = self.skill_block_reason(active, &card, &skill) { return Err(reason); }
        let mut ctx = self.compute_skill_cost(&skill, &card);
        let eol_fishing = if self.state.characters[active].equipment.weapon.as_ref().and_then(|id| self.data.card(id)).map(|c| c.name == "End of the Line").unwrap_or(false) { self.state.characters[active].statuses.get("fishing").copied().unwrap_or(0) } else { 0 };
        if eol_fishing > 0 { ctx.bonus_damage += 1; }
        let charged_klee = card.name == "Klee" && skill.kind.contains("Normal Attack") && self.state.dice.len() % 2 == 0;
        let reforge_charged = skill.kind.contains("Normal Attack") && self.state.dice.len() % 2 == 0 && self.state.characters[active].statuses.contains_key("reforge_blade");
        let _check = self.check_pay(&ctx.cost, active)?;
        self.push_history();
        let (paid, _energy) = self.pay_cost(&ctx.cost, active)?;
        // consume context flags
        if let Some(si) = ctx.consume_lair {
            if si < self.state.player_supports.len() {
                self.state.player_supports[si].discount_available = false;
                if let Some(u) = self.state.player_supports[si].usage.as_mut() { *u -= 1; }
                if self.state.player_supports[si].usage == Some(0) {
                    let s = self.state.player_supports.remove(si);
                    logf!(self, "Supporto scaduto: {}", s.name);
                    self.on_support_discard();
                }
            }
        }
        if ctx.consume_ma_discount { self.state.ma_discount_used = true; }
        if ctx.consume_king_squire { self.state.flags.king_squire_discount = 0; }
        if ctx.consume_gladiator { self.state.characters[active].statuses.insert("gladiator_used".into(), 1); }
        if ctx.consume_mystique_providence { self.state.characters[active].statuses.remove("mystique_providence"); }
        if ctx.consume_battle_plan {
            let v = self.state.characters[active].statuses.get("battle_plan").copied().unwrap_or(0);
            if v > 1 { self.state.characters[active].statuses.insert("battle_plan".into(), v - 1); } else { self.state.characters[active].statuses.remove("battle_plan"); }
        }
        if ctx.consume_wavekissed {
            let v = self.state.characters[active].statuses.get("wavekissed").copied().unwrap_or(0);
            if v > 1 { self.state.characters[active].statuses.insert("wavekissed".into(), v - 1); }
            else { self.state.characters[active].statuses.remove("wavekissed"); }
        }
        if ctx.consume_spark {
            if let Some(v) = self.state.characters[active].statuses.get_mut("explosive_spark") { *v = (*v - 1).max(0); }
        }
        if ctx.consume_northern { self.state.characters[active].statuses.remove("northern_smoked_chicken"); }
        if let Some(si) = ctx.consume_kusava {
            if let Some(s) = self.state.player_supports.get_mut(si) {
                if s.name == "Kusava" { s.clues = (s.clues - 1).max(0); }
            }
        }
        if skill.kind == "Prepared" {
            // Prepare Skills omit use-skill events (gts attr_prepared); they do not count as skill use for trigger listeners.
            self.state.flags.last_action_was_skill = false;
            let key = if skill.name == "Four Winds' Ascension" { Some("varka_prep_four_winds") }
                else if skill.name == "Azure Devour" { Some("varka_prep_azure") } else { None };
            if let Some(k) = key {
                let v = self.state.characters[active].statuses.get(k).copied().unwrap_or(0);
                if v <= 1 { self.state.characters[active].statuses.remove(k); }
                else { self.state.characters[active].statuses.insert(k.into(), v - 1); }
            }
        }
        if ctx.consume_minty {
            let v = self.state.characters[active].statuses.get("minty_meat_rolls").copied().unwrap_or(0);
            if v > 1 { self.state.characters[active].statuses.insert("minty_meat_rolls".into(), v - 1); }
            else { self.state.characters[active].statuses.remove("minty_meat_rolls"); }
        }
        self.state.flags.last_skill_physical_or_piercing = false;
        self.state.flags.last_skill_reaction = false;
        self.state.flags.last_skill_electro_reaction = false;
        self.state.flags.last_skill_elemental_damage = false;
        let gain_energy = !skill.kind.contains("Burst") && !skill.kind.contains("Passive") && skill.kind != "Technique" && skill.kind != "Prepared"
            && !skill.effect.contains("cannot gain Energy") && !card.name.eq_ignore_ascii_case("Mavuika") && !(card.name == "Sethos" && skill.kind.contains("Normal Attack"));
        if gain_energy {
            let ch = &mut self.state.characters[active];
            if ch.energy < ch.max_energy { ch.energy += 1; }
        }
        let mut applied = self.apply_skill_effect(&card, &skill, ctx.bonus_damage);
        if eol_fishing > 0 {
            self.state.characters[active].statuses.remove("fishing");
            let d = self.draw_entries(eol_fishing as usize, None);
            applied.push(format!("End of the Line: +1 DMG, pesca {} ({})", d.len(), d.join(", ")));
        }
        if reforge_charged {
            let el = self.state.characters[active].element.clone();
            let d = self.damage_enemy(5, &el, DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
            applied.push(format!("Reforge the Holy Blade (Charged Attack): {d} {el} DMG"));
        }
        if skill.kind == "Technique" {
            if self.state.player_supports.iter().any(|s| s.name == "Bona and Cocouik") && !self.state.flags.bona_technique_used_round {
                self.state.flags.bona_technique_used_round = true;
                let av = self.adventure();
                for l in av { logf!(self, "Bona and Cocouik (Technique): {l}"); }
            }
        } else if skill.kind != "Prepared" { self.after_skill_used(&card, &skill); }
        if charged_klee {
            let has_sb = self.state.characters[active].equipment.talent.iter().any(|id| self.data.card(id).map(|c| c.name == "Sparkborne Magic").unwrap_or(false));
            if has_sb && self.state.flags.sparkborne_uses_round < 2 {
                self.state.flags.sparkborne_uses_round += 1;
                let dmg = self.damage_enemy(2, "Pyro", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                applied.push(format!("Sparkborne Magic: {dmg} Pyro DMG"));
            }
        }
        let paid_s = if paid.is_empty() { String::new() } else { format!(" — pagati: {}", paid.join(", ")) };
        let msg = format!("Usa skill: {} ({}){}{}", skill.name, card.name, paid_s,
            if applied.is_empty() { String::new() } else { format!(" — {}", applied.join(", ")) });
        self.add_log(msg.clone());
        Ok(msg)
    }

    pub fn compute_skill_cost(&self, skill: &crate::model::SkillDef, card: &CardDef) -> CostContext {
        let mut cost = skill.cost.clone();
        let mut ctx = CostContext { cost: vec![], consume_lair: None, consume_ma_discount: false, consume_spark: false, consume_king_squire: false, consume_wavekissed: false, consume_gladiator: false, consume_mystique_providence: false, consume_battle_plan: false, consume_minty: false, consume_northern: false, consume_kusava: None, bonus_damage: 0 };
        let active = self.state.active;
        let orig_total = Self::cost_dice_total(&skill.cost);
        // Wavekissed Sands: next Skill costs 1 fewer Elemental Die
        if self.state.flags.king_squire_discount == 0 && skill.kind != "Technique" && self.state.characters[active].statuses.get("wavekissed").copied().unwrap_or(0) > 0 {
            if Self::reduce_one_die(&mut cost) { ctx.consume_wavekissed = true; }
        }
        // Mystique Soup Providence: next Skill costs 2 fewer dice
        if skill.kind != "Passive" && self.state.characters[active].statuses.get("mystique_providence").copied().unwrap_or(0) > 0 {
            let mut red = 2;
            while red > 0 {
                if Self::reduce_one_die(&mut cost) { red -= 1; ctx.consume_mystique_providence = true; } else { break; }
            }
        }
        // BattlePlan (Tonatiuh exp4): next Skill costs 1 fewer die per usage
        if skill.kind != "Passive" && self.state.characters[active].statuses.get("battle_plan").copied().unwrap_or(0) > 0 {
            if Self::reduce_one_die(&mut cost) { ctx.consume_battle_plan = true; }
        }
        // King's Squire: next Elemental Skill this round costs 2 fewer dice
        if skill.kind.contains("Elemental Skill") && self.state.flags.king_squire_discount > 0 {
            let mut red = self.state.flags.king_squire_discount.min(2);
            while red > 0 {
                if Self::reduce_one_die(&mut cost) { red -= 1; } else { break; }
            }
            ctx.consume_king_squire = true;
        }
        // MA Capture Protocol discount (once per round, not for free immediate capture)
        if card.name == "Linnea" && skill.name == "Capture Protocol" && self.ma_equipped_on_linnea() && !self.state.ma_discount_used {
            let mut red = 2;
            for part in cost.iter_mut() {
                if red <= 0 { break; }
                if part.kind == "unaligned" { let t = part.count.min(red); part.count -= t; red -= t; }
            }
            ctx.consume_ma_discount = true;
        }
        // Gladiator's Triumphus: Normal Attack costs 1 fewer die when hand <= 2 (once/round)
        if skill.kind.contains("Normal Attack") && self.state.characters[active].statuses.get("gladiator_used").copied().unwrap_or(0) <= 0 && self.state.hand.len() <= 2 {
            let glad = self.state.characters[active].equipment.artifact.as_ref().and_then(|id| self.data.card(id)).map(|c| c.name == "Gladiator's Triumphus").unwrap_or(false);
            if glad && Self::reduce_one_die(&mut cost) { ctx.consume_gladiator = true; }
        }
        // Sethos Twilight Meditation: normal attack costs 1 fewer unaligned
        if card.name == "Sethos" && skill.kind.contains("Normal Attack") && self.state.characters[active].statuses.get("twilight_meditation").copied().unwrap_or(0) > 0 {
            Self::reduce_unaligned_cost(&mut cost);
        }
        // Food: Northern Smoked Chicken (next Normal Attack -1 unaligned) / Minty Meat Rolls (next 3 Normal Attacks -1 unaligned each)
        if skill.kind.contains("Normal Attack") {
            if self.state.characters[active].statuses.get("northern_smoked_chicken").copied().unwrap_or(0) > 0 && Self::reduce_unaligned_cost(&mut cost) {
                ctx.consume_northern = true;
            }
            if self.state.characters[active].statuses.get("minty_meat_rolls").copied().unwrap_or(0) > 0 && Self::reduce_unaligned_cost(&mut cost) {
                ctx.consume_minty = true;
            }
        }
        // Klee Explosive Spark: Charged Attack costs 1 less Pyro and +1 DMG
        if card.name == "Klee" && skill.kind.contains("Normal Attack") && self.state.dice.len() % 2 == 0 {
            if self.state.characters[active].statuses.get("explosive_spark").copied().unwrap_or(0) > 0 {
                for part in cost.iter_mut() {
                    if part.kind == "pyro" && part.count > 0 { part.count -= 1; ctx.consume_spark = true; ctx.bonus_damage += 1; break; }
                }
            }
        }
        cost.retain(|p| p.count > 0);
        // Stormterror's Lair discount once/round
        if orig_total >= 4 {
            if let Some(si) = self.lair_available() {
                if Self::reduce_one_die(&mut cost) { ctx.consume_lair = Some(si); }
            }
        }
        // Kusava: if no Action Card was played this round, consume 1 Memory to reduce Skill cost by 1 die.
        if self.state.flags.cards_played_round == 0 && !skill.kind.contains("Passive") && skill.kind != "Technique" {
            if let Some(si) = self.state.player_supports.iter().position(|s| s.name == "Kusava" && s.clues > 0) {
                if Self::reduce_one_die(&mut cost) { ctx.consume_kusava = Some(si); }
            }
        }
        ctx.cost = cost;
        ctx
    }

    pub fn after_skill_used(&mut self, card: &CardDef, skill: &crate::model::SkillDef) {
        let active = self.state.active;
        if card.name == "Sethos" && skill.kind.contains("Normal Attack") {
            let tw = self.state.characters[active].statuses.get("twilight_meditation").copied().unwrap_or(0) > 0;
            if tw {
                self.damage_enemy(1, "Piercing", DmgSource::Character { char_idx: active, normal: false }, DamageOpts { is_piercing: true, no_reaction: true, no_turnfire: true, lowest_hp: true, ..Default::default() });
                if self.log_enabled { self.add_log("Twilight Meditation: 1 Piercing"); }
            }
            let e = self.state.characters[active].energy;
            if e > 0 {
                self.state.characters[active].energy = 0;
                self.damage_enemy(e + 1, "Piercing", DmgSource::Character { char_idx: active, normal: false }, DamageOpts { is_piercing: true, no_reaction: true, no_turnfire: true, lowest_hp: true, ..Default::default() });
                if self.log_enabled { self.add_log(format!("Black Kite's Enigma: consumati {e} Energy → {} Piercing", e + 1)); }
            }
        }
        if card.name == "Varka" && skill.kind.contains("Normal Attack") {
            if self.state.characters[active].statuses.get("sturm_und_drang").copied().unwrap_or(0) > 0 {
                self.damage_enemy(1, "Anemo", DmgSource::Character { char_idx: active, normal: false }, DamageOpts::character(false));
                if self.log_enabled { self.add_log("Sturm und Drang: 1 Anemo DMG dopo Normal Attack"); }
                let c = self.state.characters[active].statuses.get("sturm_na_count").copied().unwrap_or(0) + 1;
                if c >= 2 {
                    self.state.characters[active].statuses.insert("sturm_na_count".into(), 0);
                    if let Some(id) = self.data.card_id_by_name("Windbound Execution") { self.add_hand_id_generated(&id, 0); if self.log_enabled { self.add_log("Sturm und Drang: creata Windbound Execution"); } }
                } else { self.state.characters[active].statuses.insert("sturm_na_count".into(), c); }
            }
        }
        // Adventure artifacts: Fell Dragon's Monocle (Elemental Skill 1/round), Nymph's Dream (any Skill 2/round)
        let art_name = self.state.characters[active].equipment.artifact.as_ref().and_then(|id| self.data.card(id)).map(|c| c.name.clone()).unwrap_or_default();
        if art_name.contains("Fell Dragon's Monocle") && skill.kind.contains("Elemental Skill") && self.state.characters[active].statuses.get("monocle_used").copied().unwrap_or(0) == 0 {
            self.state.characters[active].statuses.insert("monocle_used".into(), 1);
            let av = self.adventure();
            for l in av { if self.log_enabled { self.add_log(format!("Fell Dragon's Monocle: {l}")); } }
        }
        if art_name.contains("Nymph's Dream") && self.state.characters[active].statuses.get("nymph_used").copied().unwrap_or(0) < 2 {
            let u = self.state.characters[active].statuses.get("nymph_used").copied().unwrap_or(0) + 1;
            self.state.characters[active].statuses.insert("nymph_used".into(), u);
            let av = self.adventure();
            for l in av { if self.log_enabled { self.add_log(format!("Nymph's Dream: {l}")); } }
        }
        // Rimegrass Blessing: Cold Vine: after skill on CryoDendro aura
        if self.state.enemy.aura.as_deref() == Some("CryoDendro") {
            if let Some(pos) = self.state.player_supports.iter().position(|s| s.name == "Rimegrass Blessing: Cold Vine") {
                if self.state.player_supports[pos].clues < 2 {
                    self.state.player_supports[pos].clues += 1;
                    self.state.enemy.aura = Some("Dendro".into());
                    let d = self.draw_entries(1, None);
                    logf!(self, "Rimegrass Cold Vine: pesca 1 ({})", d.join(", "));
                    self.damage_enemy(2, "Dendro", DmgSource::Effect, DamageOpts::effect());
                }
            }
        }
        // Vortex Vanquisher: after Elemental Skill, if there is a Shield, add 1 Shield point (once/round)
        if skill.kind.contains("Elemental Skill") && self.state.player_shield > 0 && !self.state.flags.vortex_used_round {
            let has_vortex = self.state.characters[active].equipment.weapon.as_ref().and_then(|id| self.data.card(id)).map(|c| c.name == "Vortex Vanquisher").unwrap_or(false);
            if has_vortex {
                self.state.flags.vortex_used_round = true;
                self.add_shield(1);
            }
        }
        // Flowing Rings
        if skill.kind.contains("Normal Attack") {
            let rings = self.state.characters[active].equipment.artifact.as_deref()
                .and_then(|id| self.data.card(id)).map(|c| c.name == "Flowing Rings").unwrap_or(false);
            let used = self.state.characters[active].statuses.get("flowing_used").copied().unwrap_or(0) > 0;
            if rings && !used {
                self.state.characters[active].statuses.insert("flowing_used".into(), 1);
                let d = self.draw_entries(1, None);
                logf!(self, "Flowing Rings: pesca 1 ({})", d.join(", "));
            }
            // Mavuika passive: every Normal Attack by any of your characters grants 1 Fighting Spirit.
            if let Some(mi) = self.char_idx_by_name("Mavuika") { self.state.characters[mi].fighting_spirit += 1; }
            if self.state.characters[active].name == "Eula" && self.state.player_summons.iter().any(|s| s.kind == "lightfall") {
                if let Some(s) = self.state.player_summons.iter_mut().find(|s| s.kind == "lightfall") { s.dmg_stacks += 2; }
            }
        }
        if (skill.kind.contains("Normal Attack") || skill.kind.contains("Elemental Skill")) && card.name == "Eula" {
            if let Some(s) = self.state.player_summons.iter_mut().find(|s| s.kind == "lightfall") { s.dmg_stacks += 2; }
        }
        // Pyronado: after your character uses a Skill, deal 2 Pyro, consume usage
        let pyro_indices: Vec<usize> = self.state.player_summons.iter().enumerate().filter(|(_, s)| s.kind == "pyronado" && s.usage > 0).map(|(i, _)| i).collect();
        for _ in 0..pyro_indices.len() {
            if let Some(pos) = self.state.player_summons.iter().position(|s| s.kind == "pyronado" && s.usage > 0) {
                let uid = self.state.player_summons[pos].uid;
                self.damage_enemy(2, "Pyro", DmgSource::Summon(uid), DamageOpts::summon());
                self.state.player_summons[pos].usage -= 1;
                if self.state.player_summons[pos].usage <= 0 {
                    let s = self.state.player_summons.remove(pos);
                    let k = s.kind.clone();
                    logf!(self, "{} scaduto", s.name);
                    self.on_summon_leave(&k);
                }
            }
        }
        // Chang the Ninth: after either side uses a Skill, if Physical/Piercing DMG or reaction -> inspiration
        let triggers_chang = self.state.flags.last_skill_physical_or_piercing || self.state.flags.last_skill_reaction;
        if triggers_chang {
            let mut remove = vec![];
            for i in 0..self.state.player_supports.len() {
                if self.state.player_supports[i].name == "Chang the Ninth" {
                    self.state.player_supports[i].clues += 1;
                    if self.state.player_supports[i].clues >= 3 { remove.push(i); }
                }
            }
            for i in remove.into_iter().rev() {
                let s = self.state.player_supports.remove(i);
                logf!(self, "{}: 3 Inspiration → scartato, pesca 2", s.name);
                self.on_support_discard();
                let d = self.draw_entries(2, None);
                logf!(self, "Chang the Ninth pesca: {}", d.join(", "));
            }
        }
        // Treasure-Seeking Seelie
        let mut remove = vec![];
        for i in 0..self.state.player_supports.len() {
            if self.state.player_supports[i].name == "Treasure-Seeking Seelie" {
                self.state.player_supports[i].clues += 1;
                if self.state.player_supports[i].clues >= 3 { remove.push(i); }
            }
        }
        for i in remove.into_iter().rev() {
            let s = self.state.player_supports.remove(i);
            logf!(self, "{}: 3 Treasure Clues → scartato, pesca 3", s.name);
            self.on_support_discard();
            let d = self.draw_entries(3, None);
            logf!(self, "Treasure-Seeking Seelie pesca: {}", d.join(", "));
        }
        // Mavuika Ring of Searing Radiance (simple): after another char uses NA/Technique, Mavuika consumes 1 Nightsoul deals 1 Pyro
        if self.alive_in_team("Mavuika") && card.name != "Mavuika" && skill.kind.contains("Normal Attack") {
            if let Some(mi) = self.char_idx_by_name("Mavuika") {
                if self.state.characters[mi].nightsoul > 0 && !self.state.flags.mavuika_ring_used_round {
                    self.state.characters[mi].nightsoul -= 1;
                    self.state.flags.mavuika_ring_used_round = true;
                    let _ = self.damage_enemy(1, "Pyro", DmgSource::Effect, DamageOpts::effect());
                    self.state.characters[mi].fighting_spirit += 1;
                }
            }
        }
        // Item: Parametric Transformer gains 1 progress when a Skill deals Elemental DMG (either side, once per skill).
        if self.state.flags.last_skill_elemental_damage {
            self.trigger_parametric_progress(1);
        }
        // Sethos Thunder Convergence: after your character triggers an Electro-related reaction during this skill,
        // gain 1 Energy (once; resolves after the skill's own after-use triggers such as Black Kite's Enigma).
        if self.state.flags.last_skill_electro_reaction {
            let holders: Vec<usize> = self.state.characters.iter().enumerate().filter(|(_, c)| c.hp > 0 && c.statuses.get("thunder_convergence").copied().unwrap_or(0) > 0).map(|(i, _)| i).collect();
            for i in holders {
                self.state.characters[i].statuses.remove("thunder_convergence");
                self.state.characters[i].energy = (self.state.characters[i].energy + 1).min(self.state.characters[i].max_energy);
                logf!(self, "Thunder Convergence: +1 Energia a {}", self.state.characters[i].name);
            }
        }
    }
}

pub fn is_electro_related_reaction(rn: &str) -> bool {
    rn.contains("Electro") || matches!(rn, "Superconduct" | "ElectroCharged" | "Overloaded" | "Electro Crystallize" | "Quicken" | "Lunar-Charged")
}

#[derive(Clone, Debug)]
pub enum DmgSource {
    Character { char_idx: usize, normal: bool },
    Summon(u64),
    Effect,
    GravityInterference,
}

#[derive(Clone, Debug, Default)]
pub struct DamageOpts {
    pub is_summon: bool,
    pub is_piercing: bool,
    pub no_turnfire: bool,
    pub no_reaction: bool,
    /// Sethos Twilight Meditation / Black Kite's Enigma: deal this instance to the opposing character with the lowest HP.
    pub lowest_hp: bool,
}
impl DamageOpts {
    pub fn summon() -> Self { DamageOpts { is_summon: true, ..Default::default() } }
    pub fn effect() -> Self { DamageOpts::default() }
    pub fn piercing_summon() -> Self { DamageOpts { is_summon: true, is_piercing: true, no_reaction: true, no_turnfire: true, ..Default::default() } }
    pub fn character(normal: bool) -> Self { DamageOpts { ..Default::default() } }
}

#[derive(Clone, Debug)]
pub struct CostContext {
    pub cost: Vec<CostPart>,
    pub consume_lair: Option<usize>,
    pub consume_ma_discount: bool,
    pub consume_spark: bool,
    pub consume_king_squire: bool,
    pub consume_wavekissed: bool,
    pub consume_gladiator: bool,
    pub consume_mystique_providence: bool,
    pub consume_battle_plan: bool,
    pub consume_minty: bool,
    pub consume_northern: bool,
    pub consume_kusava: Option<usize>,
    pub bonus_damage: i32,
}

impl Game {
    // ---------- damage / reaction ----------
    pub fn damage_enemy(&mut self, base: i32, element: &str, source: DmgSource, opts: DamageOpts) -> i32 {
        let mut dmg = base.max(0);
        // Physical -> elemental conversions:
        // Varka's Elemental Infusion converts any Physical DMG dealt by Varka (Normal Attacks and Azure Devour).
        // Arlecchino passive: while she has Bond of Life, her Physical DMG converts to Pyro.
        let mut conv_el = element.to_string();
        if conv_el == "Physical" {
            if let DmgSource::Character { char_idx, .. } = &source {
                if let Some(c) = self.state.characters.get(*char_idx) {
                    if c.name == "Varka" {
                        if let Some(el) = self.varka_infused_element(*char_idx) { conv_el = el; }
                    } else if c.name == "Arlecchino" && c.statuses.get("bond_of_life").copied().unwrap_or(0) > 0 {
                        conv_el = "Pyro".into();
                    }
                }
            }
        }
        let element = conv_el.as_str();
        // Varka talent: next Anemo DMG and next matching Swirled element DMG each +1 (team-wide combat status).
        if element == "Anemo" {
            for c in self.state.characters.iter_mut() {
                if let Some(v) = c.statuses.remove("varka_next_anemo") { dmg += v; break; }
            }
        }
        for el in ["Pyro","Hydro","Electro","Cryo"] {
            if element.eq_ignore_ascii_case(el) {
                let key = format!("varka_next_{}", el.to_lowercase());
                for c in self.state.characters.iter_mut() {
                    if let Some(v) = c.statuses.remove(&key) { dmg += v; break; }
                }
            }
        }
        let is_elem = ["Cryo","Hydro","Pyro","Electro","Anemo","Geo","Dendro"].contains(&element);
        let is_piercing = opts.is_piercing || element == "Piercing";
        if is_elem && !is_piercing { self.state.flags.last_skill_elemental_damage = true; }
        let char_idx = match source { DmgSource::Character { char_idx, .. } => Some(char_idx), _ => None };
        if !is_piercing {
            if let Some(ci) = char_idx {
                let mf = self.state.characters[ci].statuses.get("mystique_fury").copied().unwrap_or(0);
                if mf > 0 {
                    dmg += 1;
                    if mf > 1 { self.state.characters[ci].statuses.insert("mystique_fury".into(), mf - 1); }
                    else { self.state.characters[ci].statuses.remove("mystique_fury"); }
                }
            }
        }
        // Summon DMG Increase
        if opts.is_summon && !opts.is_piercing && self.state.summon_inc_stacks > 0 {
            dmg += 1;
            self.state.summon_inc_stacks -= 1;
        }
        // Character bonuses (skipped for Piercing DMG: cannot be increased by bonuses)
        if !is_piercing {
        if let DmgSource::Character { char_idx, normal } = source {
            let wname = self.state.characters[char_idx].equipment.weapon.as_ref().and_then(|id| self.data.card(id)).map(|c| c.name.clone()).unwrap_or_default();
            if wname == "King's Squire" { dmg += 1; }
            if wname == "Vortex Vanquisher" { dmg += 1; }
            if wname == "Fruit of Fulfillment" { dmg += 1; }
            if wname == "Skyward Harp" { dmg += 1; }
            if let Some(v) = self.state.characters[char_idx].statuses.get("next_dmg_bonus").copied() {
                if v > 0 { dmg += v; self.state.characters[char_idx].statuses.remove("next_dmg_bonus"); }
            }
            let art_name = self.state.characters[char_idx].equipment.artifact.as_ref().and_then(|id| self.data.card(id)).map(|c| c.name.clone()).unwrap_or_default();
            if art_name.contains("Nymph's Dream") && self.state.flags.adventure_completed { dmg += 1; }
            if normal {
                if self.state.next_na_bonus > 0 { dmg += self.state.next_na_bonus; self.state.next_na_bonus = 0; }
                if let Some(v) = self.state.characters[char_idx].statuses.get_mut("shattering_ice") {
                    if *v > 0 { dmg += 2; *v -= 1; }
                }
                if let Some(weapon_id) = self.state.characters[char_idx].equipment.weapon.as_ref() {
                    if let Some(c) = self.data.card(weapon_id) {
                        if c.name == "White Iron Greatsword" { dmg += 1; }
                    }
                }
                if wname == "Skyward Harp" && self.state.characters[char_idx].statuses.get("skyward_harp_used").copied().unwrap_or(0) == 0 {
                    if let Some(ch) = self.state.characters.get_mut(char_idx) { ch.statuses.insert("skyward_harp_used".into(), 1); }
                    dmg += 1;
                }
            }
            // Fervent gets handled on reaction below. Heavy strike charged extra already in next_na_bonus.
        }
        }
        // Nightingale's Song: enemy takes +1 Geo DMG, consumes 1 usage
        if !is_piercing && element == "Geo" {
            if let Some(pos) = self.state.player_effects.iter().position(|e| e.kind == "nightingale" && e.usage > 0) {
                self.state.player_effects[pos].usage -= 1;
                dmg += 1;
                let mut removed = false;
                if self.state.player_effects[pos].usage <= 0 { removed = true; }
                if removed { self.state.player_effects.remove(pos); }
                // Elk With Fanged Antlers: every 2 consumed Nightingale -> Aedon in hand
                if let Some(ill) = self.char_idx_by_name("Illuga") {
                    let has_elk = self.state.characters[ill].equipment.talent.iter().any(|id| self.data.card(id).map(|c| c.name == "Elk With Fanged Antlers").unwrap_or(false));
                    if has_elk {
                        let cur = self.state.characters[ill].statuses.get("elk_consumed").copied().unwrap_or(0) + 1;
                        if cur >= 2 {
                            self.state.characters[ill].statuses.insert("elk_consumed".into(), cur - 2);
                            if let Some(aid) = self.data.card_id_by_name("Aedon") { self.add_hand_id_generated(&aid, 0); }
                        } else { self.state.characters[ill].statuses.insert("elk_consumed".into(), cur); }
                    }
                }
            }
        }
        // Catalyzing Field: our Electro/Dendro DMG to opposing active +1 (2 usages total).
        if !is_piercing && (element == "Electro" || element == "Dendro") {
            if let Some(pos) = self.state.player_effects.iter().position(|e| e.kind == "catalyzing" && e.usage > 0) {
                dmg += 1;
                self.state.player_effects[pos].usage -= 1;
                if self.state.player_effects[pos].usage <= 0 { self.state.player_effects.remove(pos); }
                if self.log_enabled { self.add_log("Catalyzing Field: +1 DMG (Electro/Dendro)"); }
            }
        }
        // Song of Days Past: equipped character +1 DMG at 4 Yearning
        if !is_piercing {
        if let DmgSource::Character { char_idx, .. } = &source {
            let c = &self.state.characters[*char_idx];
            let has_song = c.equipment.artifact.as_ref().and_then(|id| self.data.card(id)).map(|x| x.name == "Song of Days Past").unwrap_or(false);
            if has_song && c.statuses.get("song_longing").copied().unwrap_or(0) >= 4 { dmg += 1; }
        }
        }
        // Vortex Vanquisher: while active is protected by a Shield, you deal +1 DMG (if team has Vortex)
        if !is_piercing && self.state.player_shield > 0 && self.state.characters.iter().any(|c| c.equipment.weapon.as_ref().and_then(|id| self.data.card(id)).map(|x| x.name == "Vortex Vanquisher").unwrap_or(false)) {
            dmg += 1;
        }
        // Conclusive Ovation: Lyney / Grin-Malkin Hat +2 DMG to Pyro-affected target (once/round)
        if !is_piercing && !self.state.flags.conclusive_used_round && self.state.enemy.aura.as_deref().map(|a| a.to_lowercase().contains("pyro")).unwrap_or(false) {
            let has_ovation = self.state.characters.iter().any(|c| c.name == "Lyney" && c.equipment.talent.iter().any(|id| self.data.card(id).map(|x| x.name == "Conclusive Ovation").unwrap_or(false)));
            if has_ovation {
                let src_ok = match source {
                    DmgSource::Character { char_idx, .. } => self.state.characters[char_idx].name == "Lyney",
                    DmgSource::Summon(uid) => self.state.player_summons.iter().any(|s| s.uid == uid && s.kind == "grin_malkin_hat"),
                    _ => false,
                };
                if src_ok { dmg += 2; self.state.flags.conclusive_used_round = true; }
            }
        }
        // Frozen Blessing: Frost Rupture: all Physical DMG +1
        if !is_piercing && element == "Physical" && self.state.player_supports.iter().any(|s| s.name == "Frozen Blessing: Frost Rupture") {
            dmg += 1;
        }
        // Turnfire bonus (Pyro/Geo, 3 times per round): requires a Shield status on the ACTIVE character.
        // Emperor's Armored Crab Carapace is self-only on Emperor and does NOT count while Linnea is active.
        let has_turnfire = self.state.player_supports.iter().any(|s| s.name == "Lava Blessing: Turnfire");
        let active_idx = self.state.active;
        let has_shield = self.state.player_shield > 0 || self.state.characters.get(active_idx).map(|c| c.carapace > 0).unwrap_or(false);
        if !is_piercing && !opts.no_turnfire && has_turnfire && has_shield && (element == "Pyro" || element == "Geo") && self.state.flags.turnfire_uses < 3 {
            dmg += 1;
            self.state.flags.turnfire_uses += 1;
        }
        // Revelry stacks (next friendly damage instance +1 per stack)
        if !is_piercing && self.state.flags.revelry_stacks > 0 {
            dmg += 1;
            self.state.flags.revelry_stacks -= 1;
        }
        // Reaction
        let mut reaction_name: Option<String> = None;
        let mut reaction_extra = 0;
        let mut lunar = false;
        if is_elem && !opts.is_piercing && !opts.no_reaction {
            let (rn, extra, is_lunar) = self.apply_reaction(element);
            reaction_name = rn; reaction_extra = extra; lunar = is_lunar;
        }
        // Aquabreeze Blessing: Vortex: Swirl-related DMG +1 (2/round)
        if let Some(rn) = reaction_name.as_ref() {
            if rn.contains("Swirl") {
                if let Some(pos) = self.state.player_supports.iter().position(|s| s.name == "Aquabreeze Blessing: Vortex") {
                    if self.state.player_supports[pos].clues < 2 {
                        self.state.player_supports[pos].clues += 1;
                        dmg += 1;
                    }
                }
            }
        }
        if let Some(rn) = reaction_name.as_ref() {
            // Lunar Domain: our Lunar-Charged reaction DMG +2 (while the domain is active).
            if rn == "Lunar-Charged" && self.state.player_effects.iter().any(|e| e.kind == "lunar_domain" && e.usage > 0) {
                dmg += 2;
                if self.log_enabled { self.add_log("Lunar Domain: Lunar-Charged +2 DMG"); }
            }
            if reaction_extra != 0 {
                // Fervent Flames: active char next Pyro-related reaction +3
                let mut fervent_bonus = 0;
                let pyro_rel = rn.contains("Pyro") || matches!(rn.as_str(), "Melt" | "Vaporize" | "Overloaded" | "Burning");
                if pyro_rel && self.state.characters[self.state.active].statuses.get("fervent").copied().unwrap_or(0) > 0 {
                    if let DmgSource::Character { char_idx, .. } = source {
                        if char_idx == self.state.active {
                            fervent_bonus = 3;
                            if let Some(v) = self.state.characters[self.state.active].statuses.get_mut("fervent") { *v = (*v - 1).max(0); }
                        }
                    }
                }
                dmg += reaction_extra + fervent_bonus;
            }
            self.state.flags.last_skill_reaction = true;
            if is_electro_related_reaction(rn) { self.state.flags.last_skill_electro_reaction = true; }
            if self.state.duel_mode && rn.contains("Swirl") {
                let sw_el = if rn.contains("Cryo") { "Cryo" } else if rn.contains("Hydro") { "Hydro" } else if rn.contains("Pyro") { "Pyro" } else if rn.contains("Electro") { "Electro" } else { "" };
                if !sw_el.is_empty() { self.state.pending_swirl.push((sw_el.to_string(), 1)); }
            }
            if self.state.flags.streaming_song {
                if self.state.flags.streaming_song_dmg_uses < 3 {
                    dmg += 1;
                    self.state.flags.streaming_song_dmg_uses += 1;
                }
                if self.state.flags.streaming_song_heal_uses < 3 {
                    self.state.flags.streaming_song_heal_uses += 1;
                    let mut hres = vec![];
                    self.heal_most_injured(1, false, &mut hres);
                    if self.log_enabled { for l in hres { self.add_log(format!("Streaming Song: {l}")); } }
                }
            }
        }
        if element == "Piercing" || opts.is_piercing {
            self.state.flags.last_skill_physical_or_piercing = true;
        }
        if element == "Physical" { self.state.flags.last_skill_physical_or_piercing = true; }
        // Turnfire + Remelting triggers? Remelting after opponent affected by Pyro/Geo DMG
        if (element == "Pyro" || element == "Geo") && !opts.is_piercing {
            let has_remelt = self.state.player_supports.iter().any(|s| s.name == "Lava Blessing: Remelting");
            if has_remelt && !self.state.flags.remelting_used_round {
                self.state.flags.remelting_used_round = true;
                self.add_shield(2);
                if self.log_enabled { self.add_log("Lava Blessing: Remelting → 2 Shield stacks"); };
            }
        }
        // apply damage
        if dmg > 0 {
            self.state.pending_damage.push(dmg);
            self.state.pending_piercing.push(opts.is_piercing || element == "Piercing");
            self.state.pending_lowest.push(opts.lowest_hp);
        }
        let hp_before = self.state.enemy.hp;
        self.state.enemy.hp = (self.state.enemy.hp - dmg).max(0);
        self.state.total_damage += dmg;
        if is_elem && !opts.is_piercing {
            if let Some(bit_idx) = crate::model::BASIC_ELEMENTS.iter().position(|e| *e == element) {
                let bit = 1u32 << bit_idx;
                for sup in self.state.player_supports.iter_mut() {
                    if sup.name == "Silver and Melus" {
                        let mask = sup.clues as u32;
                        if mask.count_ones() < 4 && (mask & bit) == 0 { sup.clues = (mask | bit) as i32; }
                    }
                }
            }
        }
        if hp_before > 0 && self.state.enemy.hp <= 0 && !self.state.duel_mode {
            let active = self.state.active;
            let has_gambler = self.state.characters[active].equipment.artifact.as_ref().and_then(|id| self.data.card(id)).map(|c| c.name == "Gambler's Earrings").unwrap_or(false);
            if has_gambler {
                let used = self.state.characters[active].statuses.get("gambler_uses").copied().unwrap_or(0);
                if used < 3 {
                    self.state.characters[active].statuses.insert("gambler_uses".into(), used + 1);
                    for _ in 0..2 { self.add_dice_action("Omni"); }
                    if self.log_enabled { self.add_log("Gambler's Earrings: +2 dadi Omni (personaggio avversario sconfitto)"); }
                }
            }
        }
        // Blood-Debt Directive on opponent: after enemy takes DMG, attach 2 Bond of Life to our Arlecchino (usage 3)
        if let Some(pos) = self.state.enemy_effects.iter().position(|e| e.kind == "blooddebt_directive" && e.usage > 0) {
            self.state.enemy_effects[pos].usage -= 1;
            let left = self.state.enemy_effects[pos].usage;
            self.state.enemy_bond_of_life += 2;
            if let Some(ai) = self.char_idx_by_name("Arlecchino") {
                let cur = self.state.characters[ai].statuses.get("bond_of_life").copied().unwrap_or(0);
                self.state.characters[ai].statuses.insert("bond_of_life".into(), cur + 2);
            }
            if self.log_enabled { self.add_log(format!("Blood-Debt Directive: Bond of Life +2 al bersaglio e ad Arlecchino (usi rimasti {left})")); }
            if left <= 0 { self.state.enemy_effects.remove(pos); }
        }
        let rtxt = reaction_name.as_ref().map(|r| format!(" [{r}]")).unwrap_or_default();
        logf!(self, "Danno: -{} HP{}{} (dummy {}/{})", dmg,
            if element == "Piercing" { " Piercing".into() } else { format!(" {}", element) },
            rtxt, self.state.enemy.hp, self.state.enemy.max_hp);
        // Silver Ferocity: gains +1 whenever another friendly Summon deals DMG (not from characters/effects).
        if opts.is_summon {
            if let DmgSource::Summon(uid) = source {
                for s in self.state.player_summons.iter_mut() {
                    if s.kind == "silver" && s.uid != uid { s.ferocity += 1; }
                }
            }
        }
        // Shadow of the Sand King draw on reaction (once per round)
        if reaction_name.is_some() {
            let active = self.state.active;
            let shadow = self.state.characters[active].equipment.artifact.as_deref()
                .and_then(|id| self.data.card(id)).map(|c| c.name == "Shadow of the Sand King").unwrap_or(false);
            let shadow_used = self.state.characters[active].statuses.get("shadow_draw_used").copied().unwrap_or(0) > 0;
            if shadow && !shadow_used {
                self.state.characters[active].statuses.insert("shadow_draw_used".into(), 1);
                let d = self.draw_entries(1, None);
                logf!(self, "Shadow of the Sand King: pesca 1 ({})", d.join(", "));
            }
        }
        // Elemental reactions: transfiguration hooks, trigger listeners, core reaction effects (including Lunar/Gravity).
        if let Some(rn) = reaction_name.clone() {
            self.trigger_transfiguration_reaction(&rn);
            self.on_reaction_triggered(&rn);
            self.apply_reaction_core_effects(&rn, lunar);
        }
        if self.state.enemy.aura.as_deref() == Some("CryoDendro") {
            self.trigger_rimegrass_aura();
        }
        dmg
    }

    /// Applies elemental application without damage (e.g. Sethos Ancient Rite). Reactions still occur;
    /// damage-dealing / damage-increasing parts are skipped, while non-damage core effects and trigger
    /// effects (Gravity Interference, Lunar Domain rules, Thunder Convergence, ...) apply.
    pub fn apply_element_no_damage(&mut self, elem: &str) -> Option<String> {
        use crate::port::enums::Reaction;
        use crate::port::reaction::{aura_from_str, aura_to_str, damage_from_str, get_reaction};
        let has_linnea = self.in_team("Linnea");
        let has_columbina = self.in_team("Columbina");
        let target_aura = aura_from_str(self.state.enemy.aura.as_deref());
        let dmg_ty = damage_from_str(elem);
        let mut enabled_lunar = vec![];
        if has_linnea || has_columbina { enabled_lunar.push(Reaction::LunarCrystallizeHydro); }
        if has_columbina { enabled_lunar.push(Reaction::LunarElectroCharged); enabled_lunar.push(Reaction::LunarBloom); }
        let (new_aura, reaction) = get_reaction(target_aura, dmg_ty, &enabled_lunar);
        self.state.enemy.aura = aura_to_str(new_aura);
        let Some(r) = reaction else {
            if self.log_enabled { self.add_log(format!("Applica {elem} (nessuna reazione)")); }
            return None;
        };
        let rn = r.as_str().to_string();
        if self.log_enabled { self.add_log(format!("Applica {elem}: reazione {rn} (danno ignorato)")); }
        let lunar = r.is_lunar();
        if is_electro_related_reaction(&rn) { self.state.flags.last_skill_electro_reaction = true; }
        self.trigger_transfiguration_reaction(&rn);
        self.on_reaction_triggered(&rn);
        self.apply_reaction_core_effects(&rn, lunar);
        Some(rn)
    }

    pub fn apply_reaction_core_effects(&mut self, rn: &str, lunar: bool) {
        // Standard Crystallize: shield for the triggering side's active character.
        match rn {
            "Cryo Crystallize" | "Hydro Crystallize" | "Electro Crystallize" => { self.add_shield(1); }
            "Pyro Crystallize" => { self.add_shield(1); self.trigger_pyro_crystallize(); }
            _ => {}
        }
        let cryo_related = matches!(rn, "Melt" | "Superconduct" | "Frozen" | "Cryo Swirl" | "Cryo Crystallize");
        if cryo_related { self.on_cryo_related_reaction(); }
        let is_swirl = rn.contains("Swirl");
        if self.alive_in_team("Jahoda") && (is_swirl || lunar) && self.state.flags.jahoda_cr_round < 2 {
            self.state.flags.jahoda_cr_round += 1;
            for e in self.state.hand.iter_mut() {
                if self.data.card(&e.id).map(|c| c.name == "Purr-loined Treasure Flask").unwrap_or(false) { e.cr += 1; }
            }
            if self.log_enabled { self.add_log("Jahoda: Cost Reduction sui Flask in mano"); };
        }
        if rn == "Quicken" { self.add_effect("catalyzing", "Catalyzing Field", 2); }
        if !lunar { return; }
        self.state.flags.lunar_reactions += 1;
        if self.log_enabled { self.add_log("Reazione Lunar!"); }
        if self.state.player_supports.iter().any(|s| s.name == "Netochka") && !self.state.flags.netochka_used_round {
            self.state.flags.netochka_used_round = true;
            let a = self.state.active;
            *self.state.characters[a].statuses.entry("battle_plan".into()).or_insert(0) += 1;
            logf!(self, "Netochka: Battle Plan +1 all'attivo (reazione Lunar, 1/round)");
        }
        let domain_active = self.state.player_effects.iter().any(|e| e.kind == "lunar_domain" && e.usage > 0);
        match rn {
            "Lunar-Charged" => {
                let dv = if domain_active { 3 } else { 2 };
                self.summon_thundercloud(dv);
                if domain_active {
                    if self.log_enabled { self.add_log("Lunar Domain: Lunar-Charged → Thundercloud 3 DMG + 3 Conductive"); }
                    self.state.pending_conductive.push(3);
                }
            }
            "Lunar-Bloom" => {
                let times = if domain_active { 3 } else { 1 };
                if domain_active && self.log_enabled { self.add_log("Lunar Domain: Lunar-Bloom → 3 Cost Reduction"); }
                // gts snapshot: candidates = myHandsNotFree computed once; each of the `times` attachments picks a random candidate.
                let eligible: Vec<usize> = self.state.hand.iter().enumerate().filter_map(|(i, e)| {
                    let c = self.card_inst(e)?;
                    let cost = self.effective_cost(c, e);
                    if Self::cost_dice_total(&cost) > 0 { Some(i) } else { None }
                }).collect();
                for _ in 0..times {
                    if eligible.is_empty() { break; }
                    let i = eligible[rand::thread_rng().gen_range(0..eligible.len())];
                    self.state.hand[i].cr += 1;
                    let n = self.card_name(&self.state.hand[i].clone());
                    if self.log_enabled { self.add_log(format!("Cost Reduction +1 su {n}")); }
                }
            }
            "Lunar-Crystallize" => {
                let times = if domain_active { 3 } else { 1 };
                if domain_active && self.log_enabled { self.add_log("Lunar Domain: Lunar-Crystallize → 3 Moondrift Harmony"); }
                if let Some(id) = self.data.card_id_by_name("Moondrift Harmony") {
                    for _ in 0..times {
                        if self.add_hand_id_generated(&id, 0) && self.log_enabled { self.add_log("Lunar-Crystallize: creata Moondrift Harmony in mano"); }
                    }
                }
            }
            _ => {}
        }
        if domain_active {
            if let Some(e) = self.state.player_effects.iter_mut().find(|e| e.kind == "lunar_domain" && e.usage > 0) {
                e.usage -= 1;
                if e.usage <= 0 {
                    if self.log_enabled { self.add_log("Lunar Domain scaduto"); }
                }
            }
            self.state.player_effects.retain(|e| !(e.kind == "lunar_domain" && e.usage <= 0));
        }
        // Gravity Interference (Columbina passive): once per Round, after an opposing Lunar reaction,
        // deal 1 normal matching elemental DMG to the opposing active (Electro/GEO/Dendro).
        if self.state.gravity_interference_ready && !self.state.gravity_interference_used {
            self.state.gravity_interference_used = true;
            let bonus_el = match rn {
                x if x.contains("Crystallize") => "Geo",
                x if x.contains("Charged") => "Electro",
                x if x.contains("Bloom") => "Dendro",
                _ => "Geo",
            };
            if self.log_enabled { self.add_log(format!("Gravity Interference: 1 {bonus_el} DMG elementale")); }
            self.damage_enemy(1, bonus_el, DmgSource::GravityInterference, DamageOpts::effect());
        }
    }

    pub fn summon_thundercloud(&mut self, damage_value: i32) -> u64 {
        let uid = self.add_summon("thundercloud", "Thundercloud", 1);
        if uid != 0 {
            if let Some(s) = self.state.player_summons.iter_mut().find(|s| s.kind == "thundercloud") {
                // forceOverwrite damageValue: newly created/refreshed Thundercloud takes the incoming value (2 or 3).
                s.extra_dmg = damage_value;
            }
            // Thundercloud: when entering play or gaining Usage, attach 1 Conductive to a random opponent hand card.
            self.state.pending_conductive.push(1);
            if self.log_enabled { self.add_log(format!("Thundercloud evocato (danno {damage_value}, usage {})", self.state.player_summons.iter().find(|s| s.kind == "thundercloud").map(|s| s.usage).unwrap_or(0))); }
        }
        uid
    }

    pub fn add_random_cost_reduction_hand(&mut self) -> bool {
        let eligible: Vec<usize> = self.state.hand.iter().enumerate().filter_map(|(i, e)| {
            let c = self.card_inst(e)?;
            let cost = self.effective_cost(c, e);
            let dice: i32 = cost.iter().filter(|p| p.count > 0 && p.kind != "energy" && p.kind != "arcane" && p.kind != "special_energy").map(|p| p.count).sum();
            if dice > 0 { Some(i) } else { None }
        }).collect();
        if eligible.is_empty() { return false; }
        let i = eligible[rand::thread_rng().gen_range(0..eligible.len())];
        self.state.hand[i].cr += 1;
        if self.log_enabled {
            let n = self.card_name(&self.state.hand[i].clone());
            self.add_log(format!("Cost Reduction +1 su {n}"));
        }
        true
    }

    pub fn add_conductive_to_random_hand_cards(&mut self, n: usize) {
        if self.state.hand.is_empty() || n == 0 { return; }
        let mut idxs: Vec<usize> = (0..self.state.hand.len()).collect();
        idxs.shuffle(&mut rand::thread_rng());
        let take = n.min(idxs.len());
        let mut names = vec![];
        for &i in idxs.iter().take(take) {
            self.state.hand[i].cond += 1;
            names.push(self.card_name(&self.state.hand[i].clone()));
        }
        if self.log_enabled { self.add_log(format!("Conductive: +1 layer su {}", names.join(", "))); }
    }

    pub fn trigger_transfiguration_reaction(&mut self, reaction: &str) {
        // Secondaries first (they add extra damage)
        if reaction == "Superconduct" {
            if let Some(pos) = self.state.player_supports.iter().position(|s| s.name == "Superconduct Blessing: Electric Surge") {
                if self.state.player_supports[pos].clues < 3 {
                    self.state.player_supports[pos].clues += 1;
                    self.damage_enemy(1, "Piercing", DmgSource::Effect, DamageOpts { is_piercing: true, no_reaction: true, no_turnfire: true, ..Default::default() });
                }
            }
        }
        if reaction == "Vaporize" {
            if let Some(pos) = self.state.player_supports.iter().position(|s| s.name == "Vaporize Blessing: Wild Waves") {
                if self.state.player_supports[pos].clues < 2 {
                    self.state.player_supports[pos].clues += 1;
                    let a = self.state.active;
                    *self.state.characters[a].statuses.entry("next_dmg_bonus".into()).or_insert(0) += 1;
                }
            }
        }
        if let Some(pos) = self.state.player_supports.iter().position(|s| s.name == "Bloom Blessing: Overgrow") {
            if self.state.player_supports[pos].clues < 1 {
                self.state.player_supports[pos].clues += 1;
                self.damage_enemy(1, "Hydro", DmgSource::Effect, DamageOpts::effect());
            }
        }
        if reaction.contains("Swirl") {
            if let Some(pos) = self.state.player_supports.iter().position(|s| s.name == "Stormgale Blessing: Wind Force") {
                if self.state.player_supports[pos].clues < 1 {
                    self.state.player_supports[pos].clues += 1;
                    self.damage_enemy(2, "Anemo", DmgSource::Effect, DamageOpts::effect());
                }
            }
        }
        // Primary transfigurations: discard and choose a secondary by reaction
        let mapping: [(&str, &[&str], &str); 9] = [
            ("Elemental Transfiguration: Superconduct Blessing", &["Superconduct"], "Superconduct Blessing: Electric Surge"),
            ("Elemental Transfiguration: Vaporize Blessing", &["Vaporize"], "Vaporize Blessing: Wild Waves"),
            ("Elemental Transfiguration: Bloom Blessing", &["Bloom", "Lunar-Bloom"], "Bloom Blessing: Overgrow"),
            ("Elemental Transfiguration: Stormgale Blessing", &["Electro Swirl"], "Stormgale Blessing: Wind Force"),
            ("Elemental Transfiguration: Aquabreeze Blessing", &["Hydro Swirl"], "Aquabreeze Blessing: Vortex"),
            ("Elemental Transfiguration: Thunderbloom Blessing", &["Quicken"], "Thunderbloom Blessing: Nexus"),
            ("Elemental Transfiguration: Overload Blessing", &["Overloaded"], "Overloaded: Thunderstrike"),
            ("Elemental Transfiguration: Burning Blessing", &["Burning"], "Burning Blessing: Maximal Ferocity"),
            ("Elemental Transfiguration: Frozen Blessing", &["Frozen"], "Frozen Blessing: Frost Rupture"),
        ];
        for (prim, rns, tok) in mapping {
            if !rns.contains(&reaction) { continue; }
            if let Some(pos) = self.state.player_supports.iter().position(|s| s.name == prim) {
                self.state.player_supports.remove(pos);
                self.on_support_discard();
                if let Some(tid) = self.data.card_id_by_name(tok) {
                    self.add_hand_id_generated(&tid, 0);
                    if self.log_enabled { self.add_log(format!("Elemental Transfiguration: {tok} aggiunto in mano")); }
                }
            }
        }
    }

    pub fn on_reaction_triggered(&mut self, rn: &str) {
        // Varka talent: after Swirl while Varka active with talent equipped, next Anemo + matching element +1 (once/round)
        if rn.contains("Swirl") && !self.state.flags.varka_talent_round {
            let a = self.state.active;
            let is_varka = self.state.characters.get(a).map(|c| c.name == "Varka").unwrap_or(false);
            let has_talent = self.state.characters.get(a).map(|c| c.equipment.talent.iter().any(|id| self.data.card(id).map(|cd| cd.name.contains("For None May Take")).unwrap_or(false))).unwrap_or(false);
            if is_varka && has_talent {
                self.state.flags.varka_talent_round = true;
                self.state.characters[a].statuses.insert("varka_next_anemo".into(), 1);
                let el = if rn.contains("Electro") { Some("Electro") } else if rn.contains("Hydro") { Some("Hydro") } else if rn.contains("Pyro") { Some("Pyro") } else if rn.contains("Cryo") { Some("Cryo") } else { None };
                if let Some(el) = el {
                    self.state.characters[a].statuses.insert(format!("varka_next_{}", el.to_lowercase()), 1);
                }
                logf!(self, "For None May Take...: prossimo Anemo +1{}", el.map(|e| format!(" e prossimo {e} +1")).unwrap_or_default());
            }
        }
    }

    pub fn trigger_rimegrass_aura(&mut self) {
        if let Some(pos) = self.state.player_supports.iter().position(|s| s.name == "Elemental Transfiguration: Rimegrass Blessing") {
            self.state.player_supports.remove(pos);
            self.on_support_discard();
            if let Some(tid) = self.data.card_id_by_name("Rimegrass Blessing: Cold Vine") {
                self.add_hand_id_generated(&tid, 0);
                if self.log_enabled { self.add_log("Elemental Transfiguration: Cold Vine aggiunto in mano (CryoDendro)"); }
            }
        }
    }

    fn apply_reaction(&mut self, elem: &str) -> (Option<String>, i32, bool) {
        use crate::port::enums::Reaction;
        use crate::port::reaction::{aura_from_str, aura_to_str, damage_from_str, get_reaction};
        let has_linnea = self.in_team("Linnea");
        let has_columbina = self.in_team("Columbina");
        let target_aura = aura_from_str(self.state.enemy.aura.as_deref());
        let dmg = damage_from_str(elem);
        let mut enabled_lunar = vec![];
        if has_linnea || has_columbina { enabled_lunar.push(Reaction::LunarCrystallizeHydro); }
        if has_columbina { enabled_lunar.push(Reaction::LunarElectroCharged); enabled_lunar.push(Reaction::LunarBloom); }
        let (new_aura, reaction) = get_reaction(target_aura, dmg, &enabled_lunar);
        self.state.enemy.aura = aura_to_str(new_aura);
        let Some(r) = reaction else { return (None, 0, false); };
        let bonus = match r {
            Reaction::Melt | Reaction::Vaporize | Reaction::Overloaded => 2,
            Reaction::Superconduct | Reaction::ElectroCharged | Reaction::Frozen | Reaction::Burning
            | Reaction::Bloom | Reaction::Quicken => 1,
            Reaction::SwirlCryo | Reaction::SwirlHydro | Reaction::SwirlPyro | Reaction::SwirlElectro => 0,
            Reaction::CrystallizeCryo | Reaction::CrystallizeHydro | Reaction::CrystallizePyro | Reaction::CrystallizeElectro => 1,
            Reaction::LunarBloom | Reaction::LunarCrystallizeHydro => 1,
            Reaction::LunarElectroCharged => 0,
        };
        let lunar = r.is_lunar();
        let rn = r.as_str().to_string();
        logf!(self, "Reazione: {} (+{} dmg)", rn, bonus);
        (Some(rn), bonus, lunar)
    }

    pub fn trigger_pyro_crystallize(&mut self) {
        let mut removed = vec![];
        for i in (0..self.state.player_supports.len()).rev() {
            if self.state.player_supports[i].name == "Elemental Transfiguration: Lava Blessing" {
                removed.push(self.state.player_supports.remove(i));
            }
        }
        for s in removed {
            if self.log_enabled { self.add_log("Pyro Crystallize: Lava Blessing scartata dalla Support Zone"); };
            self.on_support_discard();
            if let Some(id) = self.data.card_id_by_name("Lava Blessing: Turnfire") {
                self.add_hand_id_generated(&id, 0);
                if self.log_enabled { self.add_log("Aggiunta Lava Blessing: Turnfire in mano"); };
            }
        }
    }

    pub fn add_shield(&mut self, points: i32) {
        // Emperor passive: cancels any other shield status after action and gains +2 Carapace per effect canceled.
        if let Some(emp) = self.char_idx_by_name("Emperor of Fire and Iron") {
            self.state.characters[emp].carapace += 2;
            logf!(self, "Emperor: Shield convertito → +2 Armored Crab Carapace (ora {})", self.state.characters[emp].carapace);
            return;
        }
        self.state.player_shield = (self.state.player_shield + points).max(0);
        logf!(self, "Shield: +{} (tot {})", points, self.state.player_shield);
    }

    pub fn on_equipment_discard(&mut self) {
        if self.state.flags.boar_princess_round && self.state.flags.boar_omni_gained < 2 && self.state.dice.len() < 16 {
            self.add_dice_action("Omni");
            self.state.flags.boar_omni_gained += 1;
            if self.log_enabled { self.add_log("The Boar Princess: +1 dado Omni (equipaggiamento sostituito)"); }
        }
    }

    pub fn on_summon_leave(&mut self, kind: &str) {
        self.on_summon_discard();
        if kind == "tide_lord" {
            let my_max_hp = self.state.characters.iter().map(|c| c.hp).max().unwrap_or(0);
            if my_max_hp > self.state.enemy.hp {
                if let Some(i) = self.state.characters.iter().enumerate().max_by_key(|(_, c)| c.hp).map(|(i, _)| i) {
                    let mut o = vec![]; self.damage_friendly_piercing(i, 3, &mut o);
                }
            } else {
                self.damage_enemy(3, "Piercing", DmgSource::Effect, DamageOpts { is_piercing: true, no_reaction: true, no_turnfire: true, ..Default::default() });
            }
            if self.log_enabled { self.add_log("Tide-Turning Sacred Lord (dispose): 3 Piercing"); }
        }
        if kind.starts_with("half_tulpa") {
            if let Some(ti) = self.char_idx_by_name("Hydro Tulpa") {
                let mut o = vec![];
                self.heal_character_amount(ti, 2, false, &mut o);
                if self.log_enabled { self.add_log("Half-Tulpa scartato: cura 2 HP a Hydro Tulpa"); }
            }
            return;
        }
        let Some(ti) = self.char_idx_by_name("Hydro Tulpa") else { return; };
        if self.state.characters[ti].hp < 3 { return; }
        let mut po = vec![];
        self.damage_friendly_piercing(ti, 2, &mut po);
        if self.log_enabled { self.add_log("Branching Flow: Hydro Tulpa subisce 2 Piercing"); }
        self.spawn_half_tulpa();
    }

    pub fn on_support_discard(&mut self) {
        self.state.flags.fell_support_discards = (self.state.flags.fell_support_discards + 1).min(4);
        let mut gains = 0;
        for s in self.state.player_summons.iter_mut() {
            if s.kind == "fell" { s.usage = (s.usage + 1).min(1 + self.state.flags.fell_support_discards); gains += 1; }
        }
        if gains > 0 { if self.log_enabled { self.add_log("Fell Dragon: +1 Usage (scarto Support Zone)"); }; }
    }
    pub fn on_summon_discard(&mut self) {
        self.state.flags.fell_summon_discards = (self.state.flags.fell_summon_discards + 1).min(4);
        let mut gains = 0;
        for s in self.state.player_summons.iter_mut() {
            if s.kind == "fell" { s.dmg_stacks = (s.dmg_stacks + 1).min(4); gains += 1; }
        }
        if gains > 0 { if self.log_enabled { self.add_log("Fell Dragon: +1 Effect (scarto Summon Zone)"); }; }
    }

    pub fn manual_damage(&mut self, n: i32) -> GResult {
        self.push_history();
        let n = n.max(0);
        self.state.enemy.hp = (self.state.enemy.hp - n).max(0);
        self.state.total_damage += n;
        let s = format!("Danno manuale al dummy: {} → HP {}/{}", n, self.state.enemy.hp, self.state.enemy.max_hp);
        self.add_log(s.clone()); Ok(s)
    }
    pub fn set_enemy_hp(&mut self, hp: i32) -> GResult {
        self.push_history();
        self.state.enemy.hp = hp.clamp(0, self.state.enemy.max_hp);
        Ok(format!("HP dummy = {}", self.state.enemy.hp))
    }
    pub fn heal_character(&mut self, index: usize, n: i32) -> GResult {
        if index >= self.state.characters.len() { return Err("Personaggio non valido".into()); }
        self.push_history();
        let c = &mut self.state.characters[index];
        c.hp = (c.hp + n).clamp(0, c.max_hp);
        let s = format!("{} {} HP ({}/{})", c.name, if n >= 0 { format!("+{n}") } else { n.to_string() }, c.hp, c.max_hp);
        self.add_log(s.clone()); Ok(s)
    }
    pub fn add_energy(&mut self, index: usize, n: i32) -> GResult {
        if index >= self.state.characters.len() { return Err("Personaggio non valido".into()); }
        self.push_history();
        let c = &mut self.state.characters[index];
        c.energy = (c.energy + n).clamp(0, c.max_energy);
        let s = format!("{} Energy {}/{}", c.name, c.energy, c.max_energy);
        self.add_log(s.clone()); Ok(s)
    }
}
