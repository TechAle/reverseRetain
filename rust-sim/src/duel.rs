//! Separate policy-vs-policy duel simulator (HP-aware bot battles).
//! Each side runs the existing single-sided engine; HP/auras/active/KO and support triggers are synchronized here.
use crate::client::Client;
use crate::engine::Phase;
use crate::policy::runner::{duel_policy_step, prepare_policy_client, DuelStepResult, PolicyRuntime};
use crate::policy::PolicyProgram;
use crate::retaim::{RetaimAction, RetaimLease, execute_action, legal_actions, state_json, execute_action_with_option};
use rand::seq::SliceRandom;
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};

const MIRROR_UID_BIT: u64 = 1u64 << 62;

#[derive(Clone, Debug)]
pub struct DuelOptions {
    pub max_rounds: u32,
    pub trace: bool,
    pub first: usize,
}

#[derive(Clone, Debug)]
pub struct DuelRun {
    pub winner: Option<usize>,
    pub rounds: u32,
    pub actions: usize,
    pub hp: [i32; 2],
    pub log: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct DuelSimResult {
    pub games: usize,
    pub wins: [usize; 2],
    /// wins_by_first[first_player][winner]
    pub wins_by_first: [[usize; 2]; 2],
    /// draws_by_first[first_player]
    pub draws_by_first: [usize; 2],
    pub draws: usize,
    pub failures: usize,
    pub avg_rounds: f64,
    pub avg_hp: [f64; 2],
    pub elapsed_ms: f64,
    pub first_result: Option<DuelRun>,
    pub last_result: Option<DuelRun>,
}

struct DuelSide {
    client: Client,
    runtime: Option<PolicyRuntime>,
    auras: Vec<Option<String>>,
    declared_end: bool,
    zeitlind_used: i32,
}

impl DuelSide {
    fn new(program: &PolicyProgram, deck_idx: usize) -> Result<Self, String> {
        let mut client = Client::new(deck_idx)?;
        client.set_history_enabled(false);
        client.set_log_enabled(false);
        client.game_mut().state.duel_mode = true;
        prepare_policy_client(program, &mut client)?;
        let runtime = Some(PolicyRuntime::new(program));
        let auras = vec![None; client.state().characters.len()];
        Ok(Self { client, runtime, auras, declared_end: false, zeitlind_used: 0 })
    }
    fn new_bare(deck_idx: usize) -> Result<Self, String> {
        let mut side = Self::new_raw(deck_idx)?;
        side.client.set_log_enabled(true);
        let _ = side.client.confirm_mulligan(&[]);
        let active = side.client.state().characters.iter().position(|c| c.name == "Linnea").unwrap_or(0);
        side.client.choose_initial_active(active)?;
        side.client.start_game()?;
        Ok(side)
    }
    fn new_raw(deck_idx: usize) -> Result<Self, String> {
        let mut client = Client::new(deck_idx)?;
        client.set_history_enabled(false);
        client.set_log_enabled(false);
        client.game_mut().state.duel_mode = true;
        let auras = vec![None; client.state().characters.len()];
        Ok(Self { client, runtime: None, auras, declared_end: false, zeitlind_used: 0 })
    }
    fn prepare_policy(&mut self, program: &PolicyProgram) -> Result<(), String> {
        prepare_policy_client(program, &mut self.client)?;
        self.runtime = Some(PolicyRuntime::new(program));
        Ok(())
    }
    fn active_hp(&self) -> i32 { self.client.state().characters.get(self.client.state().active).map(|c| c.hp.max(0)).unwrap_or(0) }
    fn total_hp(&self) -> i32 { self.client.state().characters.iter().filter(|c| c.hp > 0).map(|c| c.hp).sum() }
    fn alive(&self) -> bool { self.client.state().characters.iter().any(|c| c.hp > 0) }
    fn alive_count(&self) -> usize { self.client.state().characters.iter().filter(|c| c.hp > 0).count() }
}

fn observe_retaim_state(bridge: &mut RetaimLease, sides: &[DuelSide; 2], ended: [bool; 2], round: u32, current_turn: usize, bot_who: usize, action: Option<serde_json::Value>) {
    let mut stj = state_json(
        [&sides[0].client, &sides[1].client],
        [sides[0].auras.as_slice(), sides[1].auras.as_slice()],
        ended, round, current_turn, None, bot_who,
    );
    if let (Some(obj), Some(act)) = (stj.as_object_mut(), action.as_ref()) {
        obj.insert("observe_action".into(), act.clone());
    }
    let _ = bridge.observe(&stj);
}

fn init_state_json(sides: &[DuelSide; 2], current_turn: usize, bot_who: usize) -> serde_json::Value {
    state_json(
        [&sides[0].client, &sides[1].client],
        [sides[0].auras.as_slice(), sides[1].auras.as_slice()],
        [false, false], 1, current_turn, None, bot_who,
    )
}

/// Ask Retaim for its native mulligan and initial active choices before the game starts.
fn init_one_v9_side(sides: &mut [DuelSide; 2], seat: usize, bridge: &mut RetaimLease, prod_log: &mut Vec<String>, trace: bool) -> Result<(), String> {
    let hand_len = sides[seat].client.state().hand.len();
    let stj = init_state_json(sides, seat, seat);
    let discard = bridge.decide_mulligan(&stj).map_err(|e| format!("mulligan P{seat}: {e}"))?;
    let discard: Vec<usize> = discard.into_iter().filter(|&i| i < hand_len).collect();
    sides[seat].client.confirm_mulligan(&discard).map_err(|e| format!("confirm mulligan P{seat}: {e}"))?;
    if trace { prod_log.push(format!("P{seat} mulligan scarta {:?}", discard)); }
    let stj = init_state_json(sides, seat, seat);
    let active = bridge.decide_active(&stj).map_err(|e| format!("choose active P{seat}: {e}"))?;
    let n = sides[seat].client.state().characters.len();
    let active = active.min(n.saturating_sub(1));
    sides[seat].client.choose_initial_active(active).map_err(|e| format!("choose active P{seat}: {e}"))?;
    if trace {
        let name = sides[seat].client.state().characters.get(active).map(|c| c.name.clone()).unwrap_or_default();
        prod_log.push(format!("P{seat} attivo iniziale -> {name}"));
    }
    sides[seat].client.start_game().map_err(|e| format!("start P{seat}: {e}"))?;
    Ok(())
}

fn init_two_v9_sides(sides: &mut [DuelSide; 2], bridges: &mut [RetaimLease; 2], prod_log: &mut Vec<String>, trace: bool) -> Result<(), String> {
    for seat in 0..2 {
        let hand_len = sides[seat].client.state().hand.len();
        let stj = init_state_json(sides, seat, seat);
        let discard = bridges[seat].decide_mulligan(&stj).map_err(|e| format!("mulligan P{seat}: {e}"))?;
        let discard: Vec<usize> = discard.into_iter().filter(|&i| i < hand_len).collect();
        sides[seat].client.confirm_mulligan(&discard).map_err(|e| format!("confirm mulligan P{seat}: {e}"))?;
        if trace { prod_log.push(format!("P{seat} mulligan scarta {:?}", discard)); }
    }
    for seat in 0..2 {
        let stj = init_state_json(sides, seat, seat);
        let active = bridges[seat].decide_active(&stj).map_err(|e| format!("choose active P{seat}: {e}"))?;
        let n = sides[seat].client.state().characters.len();
        let active = active.min(n.saturating_sub(1));
        sides[seat].client.choose_initial_active(active).map_err(|e| format!("choose active P{seat}: {e}"))?;
        if trace {
            let name = sides[seat].client.state().characters.get(active).map(|c| c.name.clone()).unwrap_or_default();
            prod_log.push(format!("P{seat} attivo iniziale -> {name}"));
        }
    }
    for seat in 0..2 {
        sides[seat].client.start_game().map_err(|e| format!("start P{seat}: {e}"))?;
    }
    Ok(())
}

fn sync_enemy(actor: &mut DuelSide, opp: &DuelSide) {
    let oa = opp.client.state().active;
    let oc = match opp.client.state().characters.get(oa) { Some(c) => c.clone(), None => return };
    let hp_vec: Vec<i32> = opp.client.state().characters.iter().map(|c| c.hp.max(0)).collect();
    let aura = opp.auras.get(oa).cloned().flatten();
    let st = &mut actor.client.game_mut().state;
    st.enemy.name = oc.name.clone();
    st.enemy.hp = oc.hp.max(0);
    st.enemy.max_hp = oc.max_hp;
    st.enemy.aura = aura;
    st.enemy.shield = 0;
    st.enemy_team_hp = hp_vec;
}


fn ensure_own_active(side: &mut DuelSide) {
    if side.active_hp() > 0 { return; }
    let idx = side.client.state().characters.iter().enumerate().filter(|(_, c)| c.hp > 0).max_by_key(|(_, c)| c.hp).map(|(i, _)| i);
    if let Some(i) = idx { side.client.game_mut().state.active = i; }
}

fn own_summon_uids(side: &DuelSide) -> HashSet<u64> {
    side.client.state().player_summons.iter().map(|s| s.uid).collect()
}

/// The actor's `enemy_summons` is a live mirror of the opponent's actual Summon Zone (needed for
/// Capture Protocol / Master Adventurer / Ultimate Surfing Buddy targeting).
fn sync_enemy_summons(actor: &mut DuelSide, opp: &DuelSide) {
    let mut opp_s = opp.client.state().player_summons.clone();
    // Tag mirrored opponent summons with a high uid bit so they can never collide with actor-generated uids.
    for sm in opp_s.iter_mut() { sm.uid = sm.uid | MIRROR_UID_BIT; }
    actor.client.game_mut().state.enemy_summons = opp_s;
}

/// Lost Legacies in the Sand (Opzione A): move the opponent's highest-current-cost hand card
/// to the bottom of their deck. The engine records the request in `pending_enemy_hand_bottom`.
pub(crate) fn apply_lost_legacies_option_a(actor: &mut Client, opp: &mut Client) -> Vec<String> {
    let n = std::mem::take(&mut actor.game_mut().state.pending_enemy_hand_bottom);
    let mut moved = Vec::new();
    for _ in 0..n {
        if opp.state().hand.is_empty() { continue; }
        let best = {
            let opp_client = &*opp;
            let st = opp_client.state();
            st.hand.iter().enumerate().map(|(i, e)| {
                let cost = opp_client.data().card(&e.id)
                    .map(|c| crate::engine::Game::cost_dice_total(&opp_client.game().effective_cost(c, e)))
                    .unwrap_or(0);
                (i, cost)
            }).max_by_key(|&(i, cost)| (cost, std::cmp::Reverse(i))).map(|(i, _)| i).unwrap_or(0)
        };
        let card = opp.game_mut().state.hand.remove(best);
        let name = opp.data().card(&card.id).map(|c| c.name.clone()).unwrap_or_else(|| card.id.clone());
        opp.game_mut().state.deck.insert(0, card);
        moved.push(name);
    }
    moved
}

fn resolve_pending_enemy_hand_bottom(actor: &mut DuelSide, opp: &mut DuelSide, trace: bool, log: &mut Vec<String>) {
    let moved = apply_lost_legacies_option_a(&mut actor.client, &mut opp.client);
    if trace {
        if moved.is_empty() && actor.client.state().pending_enemy_hand_bottom == 0 {
            // nothing to do
        }
        for name in moved { log.push(format!("  Lost Legacies A: {} in fondo al mazzo avversario", name)); }
    }
}

fn drain_conductive(actor: &mut DuelSide, opp: &mut DuelSide, trace: bool, log: &mut Vec<String>) {
    let reqs = std::mem::take(&mut actor.client.game_mut().state.pending_conductive);
    for n in reqs {
        opp.client.game_mut().add_conductive_to_random_hand_cards(n.max(0) as usize);
        if trace { log.push(format!("  Conductive: +{} carte in mano avversaria", n)); }
    }
}

fn reconcile_enemy_summons(actor: &mut DuelSide, opp: &mut DuelSide, trace: bool, log: &mut Vec<String>) {
    let mirror = actor.client.state().enemy_summons.clone();
    let opp_before = opp.client.state().player_summons.clone();
    let clean_uid = |u: u64| u & !MIRROR_UID_BIT;
    let mut new_opp: Vec<crate::engine::Summon> = vec![];
    for os in &opp_before {
        if let Some(ms) = mirror.iter().find(|ms| (ms.uid & MIRROR_UID_BIT) != 0 && clean_uid(ms.uid) == os.uid) {
            let mut copy = ms.clone();
            copy.uid = os.uid;
            new_opp.push(copy);
        }
    }
    let mut new_mirror = mirror.clone();
    let mut transferred = 0usize;
    for (idx, ms) in mirror.iter().enumerate() {
        if (ms.uid & MIRROR_UID_BIT) != 0 { continue; }
        // New summon placed on the opponent's side by the actor (e.g. Rare-Colored Capybara / enemy Toy Guard).
        let new_uid = opp.client.game_mut().next_uid();
        let mut ns = ms.clone();
        ns.uid = new_uid;
        // Enemy-side stubs become ordinary own-side summons for their owner.
        if ns.kind == "enemy_toy" { ns.kind = "toyguard".into(); }
        new_mirror[idx].uid = new_uid | MIRROR_UID_BIT;
        new_mirror[idx].kind = ns.kind.clone();
        new_opp.push(ns);
        transferred += 1;
    }
    let removed_kinds: Vec<String> = opp_before.iter()
        .filter(|os| !mirror.iter().any(|ms| (ms.uid & MIRROR_UID_BIT) != 0 && clean_uid(ms.uid) == os.uid))
        .map(|os| os.kind.clone()).collect();
    // Write back authoritative opponent Summon Zone.
    opp.client.game_mut().state.player_summons = new_opp;
    actor.client.game_mut().state.enemy_summons = new_mirror;
    if trace && (transferred > 0 || !removed_kinds.is_empty()) {
        log.push(format!("  Summon sync: {} trasferiti, {} rimossi sul lato avversario", transferred, removed_kinds.len()));
    }
    for kind in removed_kinds {
        opp.client.game_mut().on_summon_leave(&kind);
    }
    for _ in 0..transferred {
        // The new summon is on the opponent's side: their own Linnea/Illuga entry triggers apply.
        opp.client.game_mut().notify_external_summon_entered(true);
    }
}

fn notify_own_new_summons(actor: &DuelSide, opp: &mut DuelSide, before: &HashSet<u64>) {
    let new_count = actor.client.state().player_summons.iter().filter(|s| !before.contains(&s.uid)).count();
    for _ in 0..new_count {
        // Any summon entering the field triggers an opponent Linnea's once/round Summon DMG Increase.
        opp.client.game_mut().notify_external_summon_entered(false);
    }
}

/// Apply each damage instance made by actor's action or End Phase to the opponent's active character,
/// then switch on KO. Each hit is capped at the current active HP before switching (no spillover).
fn on_ko_gambler(actor: &mut DuelSide, trace: bool, log: &mut Vec<String>) {
    let active = actor.client.state().active;
    let has_gambler = actor.client.state().characters.get(active)
        .and_then(|c| c.equipment.artifact.as_ref())
        .and_then(|id| actor.client.data().card(id))
        .map(|c| c.name == "Gambler's Earrings").unwrap_or(false);
    if !has_gambler { return; }
    let used = actor.client.state().characters[active].statuses.get("gambler_uses").copied().unwrap_or(0);
    if used >= 3 { return; }
    actor.client.game_mut().state.characters[active].statuses.insert("gambler_uses".into(), used + 1);
    let mut added = 0;
    for _ in 0..2 {
        if actor.client.state().dice.len() < 16 && actor.client.game_mut().add_dice_action("Omni") {
            added += 1;
        } else { break; }
    }
    if trace { log.push(format!("  Gambler's Earrings: +{added} Omni (KO avversario, uso {})", used + 1)); }
}

fn notify_opponent_gambler_for_self_kos(actor: &DuelSide, opp: &mut DuelSide, hp_before: &[i32], trace: bool, log: &mut Vec<String>) {
    let now: Vec<i32> = actor.client.state().characters.iter().map(|c| c.hp).collect();
    for i in 0..now.len() {
        if hp_before.get(i).copied().unwrap_or(0) > 0 && now[i] <= 0 {
            if trace { log.push(format!("  KO proprio ({}): trigger Gambler avversario", actor.client.state().characters[i].name)); }
            on_ko_gambler(opp, trace, log);
        }
    }
}

fn propagate(actor: &mut DuelSide, opp: &mut DuelSide, _before_opp_hp: i32, trace: bool, log: &mut Vec<String>) -> bool {
    let hits = std::mem::take(&mut actor.client.game_mut().state.pending_damage);
    let piercings = std::mem::take(&mut actor.client.game_mut().state.pending_piercing);
    let lowests = std::mem::take(&mut actor.client.game_mut().state.pending_lowest);
    let swirls = std::mem::take(&mut actor.client.game_mut().state.pending_swirl);
    let initial_active = opp.client.state().active;
    if hits.is_empty() {
        // No damage instance, but the action may still have applied an element/aura (e.g. Sethos skill).
        let aura = actor.client.state().enemy.aura.clone();
        if initial_active < opp.auras.len() { opp.auras[initial_active] = aura; }
    } else {
        for (hit_idx, raw) in hits.into_iter().enumerate() {
            let is_piercing = piercings.get(hit_idx).copied().unwrap_or(false);
            let lowest = lowests.get(hit_idx).copied().unwrap_or(false);
            let mut dealt = raw.max(0);
            if dealt <= 0 { continue; }
            let target = if lowest {
                match opp.client.state().characters.iter().enumerate()
                    .filter(|(_, c)| c.hp > 0)
                    .min_by_key(|(_, c)| c.hp).map(|(i, _)| i) {
                    Some(i) => i,
                    None => return true,
                }
            } else {
                let mut oa = opp.client.state().active;
                if opp.client.state().characters.get(oa).map(|c| c.hp <= 0).unwrap_or(true) {
                    if let Some(ni) = opp.client.state().characters.iter().enumerate().filter(|(_, c)| c.hp > 0).max_by_key(|(_, c)| c.hp).map(|(i, _)| i) {
                        opp.client.game_mut().state.active = ni;
                        oa = ni;
                    } else { return true; }
                }
                oa
            };
            let target_is_active = target == opp.client.state().active;
            // Damage reductions apply before Shields (Lotus Flower Crisp: -3 to the next DMG instance).
            // Piercing DMG skips the whole damage-modification stage (no Lotus reduction/consumption, no Shield).
            if !is_piercing && opp.client.state().characters.get(target).map(|c| c.statuses.get("lotus_crisp").copied().unwrap_or(0) > 0).unwrap_or(false) {
                let red = dealt.min(3);
                dealt -= red;
                if let Some(c) = opp.client.game_mut().state.characters.get_mut(target) { c.statuses.remove("lotus_crisp"); }
                if trace { log.push(format!("  Lotus Flower Crisp riduce {red} danno")); }
            }
            // Shields only protect the active character, and Piercing DMG ignores Shields.
            if target_is_active && !is_piercing && dealt > 0 {
                let shield = opp.client.state().player_shield;
                if shield > 0 {
                    let absorbed = dealt.min(shield);
                    dealt -= absorbed;
                    opp.client.game_mut().state.player_shield = (shield - absorbed).max(0);
                    if trace { log.push(format!("  Scudo avversario assorbe {absorbed} (resta {})", shield - absorbed)); }
                }
            }
            if target_is_active && raw > 0 {
                // Damage events are emitted even if Shields/Lotus reduce the value to 0: Universal Revelry & Heart still trigger.
                opp.client.game_mut().on_external_active_damaged(1);
                let has_heart = opp.client.state().characters[target].equipment.artifact.as_ref()
                    .and_then(|id| opp.client.data().card(id))
                    .map(|c| c.name == "Heart of Khvarena's Brilliance").unwrap_or(false);
                let used = opp.client.state().characters[target].statuses.get("heart_draw_used").copied().unwrap_or(0) > 0;
                if has_heart && !used {
                    if let Some(c) = opp.client.game_mut().state.characters.get_mut(target) { c.statuses.insert("heart_draw_used".into(), 1); }
                    let d = opp.client.game_mut().draw_entries(1, None);
                    if trace { log.push(format!("  Heart of Khvarena: pesca {} ({})", d.len(), d.join(", "))); }
                }
            }
            if dealt <= 0 { continue; }
            let hp_before = opp.client.state().characters[target].hp.max(0);
            let hp_after = (hp_before - dealt).max(0);
            let taken = hp_before - hp_after;
            opp.client.game_mut().state.characters[target].hp = hp_after;
            if trace { log.push(format!("  Danno {taken} a {} ({} → {})", opp.client.state().characters[target].name, hp_before, hp_after)); }
            if hp_after == 0 {
                let name = opp.client.state().characters[target].name.clone();
                if trace { log.push(format!("  {name} KO")); }
                opp.client.game_mut().cleanup_defeated_character(target);
                on_ko_gambler(actor, trace, log);
                if target_is_active {
                    if let Some(ni) = opp.client.state().characters.iter().enumerate().filter(|(_, c)| c.hp > 0).max_by_key(|(_, c)| c.hp).map(|(i, _)| i) {
                        opp.client.game_mut().state.active = ni;
                        if trace { log.push(format!("  {name} KO → entra {}", opp.client.state().characters[ni].name)); }
                    } else { return true; }
                }
                if !opp.alive() { return true; }
            }
        }
        // Copy/reaction aura only when the opposing active did not change mid-action.
        if opp.client.state().active == initial_active {
            let aura = actor.client.state().enemy.aura.clone();
            if initial_active < opp.auras.len() { opp.auras[initial_active] = aura; }
        }
    }
    // Swirl secondary damage: 1 matching elemental DMG to all opposing characters except the original target.
    for (element, amount) in swirls {
        for i in 0..opp.client.state().characters.len() {
            if i == initial_active { continue; }
            if opp.client.state().characters[i].hp <= 0 { continue; }
            let mut dealt = amount.max(0);
            if opp.client.state().characters[i].statuses.get("lotus_crisp").copied().unwrap_or(0) > 0 {
                let red = dealt.min(3);
                dealt -= red;
                if let Some(c) = opp.client.game_mut().state.characters.get_mut(i) { c.statuses.remove("lotus_crisp"); }
            }
            if dealt <= 0 { continue; }
            let hp_before = opp.client.state().characters[i].hp.max(0);
            let hp_after = (hp_before - dealt).max(0);
            opp.client.game_mut().state.characters[i].hp = hp_after;
            if trace { log.push(format!("  Swirl {element}: {dealt} a {} ({} → {})", opp.client.state().characters[i].name, hp_before, hp_after)); }
            if ["Cryo","Hydro","Pyro","Electro","Dendro"].contains(&element.as_str()) {
                let cur = opp.auras.get(i).cloned().flatten();
                let new_aura = match cur.as_deref() {
                    None => Some(element.clone()),
                    Some(a) if a == element => Some(a.to_string()),
                    Some(_) => None,
                };
                if i < opp.auras.len() { opp.auras[i] = new_aura; }
            }
            if hp_after == 0 {
                let name = opp.client.state().characters[i].name.clone();
                if trace { log.push(format!("  {name} KO (Swirl)")); }
                opp.client.game_mut().cleanup_defeated_character(i);
                on_ko_gambler(actor, trace, log);
                if i == opp.client.state().active {
                    if let Some(ni) = opp.client.state().characters.iter().enumerate().filter(|(_, c)| c.hp > 0).max_by_key(|(_, c)| c.hp).map(|(j, _)| j) {
                        opp.client.game_mut().state.active = ni;
                    } else { return true; }
                }
                if !opp.alive() { return true; }
            }
        }
    }
    // Resynchronize actor's dummy view to the opponent's final active character and team HP.
    sync_enemy(actor, opp);
    !opp.alive()
}

fn heal_most_injured(side: &mut DuelSide, n: i32, trace: bool, log: &mut Vec<String>) -> bool {
    let idx = side.client.state().characters.iter().enumerate().filter(|(_, c)| c.hp > 0 && c.hp < c.max_hp)
        .max_by_key(|(_, c)| c.max_hp - c.hp).map(|(i, _)| i);
    if let Some(i) = idx {
        let before = side.client.state().characters[i].hp;
        let max = side.client.state().characters[i].max_hp;
        let after = (before + n).min(max);
        side.client.game_mut().state.characters[i].hp = after;
        if trace { log.push(format!("  Zeitlind cura {} +{} ({}→{})", side.client.state().characters[i].name, n, before, after)); }
        true
    } else { false }
}

fn trigger_zeitlind(_actor: &DuelSide, opp: &mut DuelSide, played_card: &str, trace: bool, log: &mut Vec<String>) {
    // Official wording: "When your opponent plays a card whose name was not included in your initial deck"
    // -> compare against the Zeitlind owner's (opp's) initial deck names.
    if opp.client.state().starting_deck_names.contains(played_card) { return; }
    let mut i = 0;
    while i < opp.client.state().player_supports.len() {
        if opp.client.state().player_supports[i].name == "Zeitlind" && opp.client.state().player_supports[i].clues < 2 {
            opp.client.game_mut().state.player_supports[i].clues += 1;
            let uses = opp.client.state().player_supports[i].clues;
            let mut ho = vec![];
            opp.client.game_mut().heal_most_injured(1, false, &mut ho);
            if trace {
                let l = ho.first().cloned().unwrap_or_else(|| "nessun ferito".into());
                log.push(format!("  Zeitlind cura 1: {l} (usi round copia {uses})"));
            }
        }
        i += 1;
    }
}

fn process_rather_lose_chains(a: &mut DuelSide, b: &mut DuelSide, trace: bool, log: &mut Vec<String>) {
    let mut pending_a = a.client.state().dice_gained_action;
    let mut pending_b = b.client.state().dice_gained_action;
    a.client.game_mut().state.dice_gained_action = 0;
    b.client.game_mut().state.dice_gained_action = 0;
    for _ in 0..16 {
        if pending_a == 0 && pending_b == 0 { break; }
        if pending_a > 0 {
            let n = pending_a; pending_a = 0;
            let before_b = b.client.state().dice_gained_action;
            trigger_rather_lose(a, b, n, trace, log);
            let delta = (b.client.state().dice_gained_action - before_b).max(0);
            b.client.game_mut().state.dice_gained_action = 0;
            pending_b += delta;
        }
        if pending_b > 0 {
            let n = pending_b; pending_b = 0;
            let before_a = a.client.state().dice_gained_action;
            trigger_rather_lose(b, a, n, trace, log);
            let delta = (a.client.state().dice_gained_action - before_a).max(0);
            a.client.game_mut().state.dice_gained_action = 0;
            pending_a += delta;
        }
    }
}

fn trigger_rather_lose(actor: &DuelSide, opp: &mut DuelSide, gained: i32, trace: bool, log: &mut Vec<String>) {
    if gained <= 0 { return; }
    let mut uses = opp.client.state().flags.rather_lose_uses;
    if uses <= 0 { return; }
    let owner_ended = opp.declared_end;
    let mut n = gained.min(uses);
    let mut added = 0;
    while n > 0 {
        if owner_ended {
            opp.client.game_mut().state.player_shield += 1;
            added += 1;
        } else {
            if opp.client.state().dice.len() < 16 && opp.client.game_mut().add_dice_action("Omni") {
                added += 1;
            }
        }
        uses -= 1;
        n -= 1;
    }
    opp.client.game_mut().state.flags.rather_lose_uses = uses;
    if trace { log.push(format!("  I'd Rather Lose Money Myself...: +{added} {} (usi rimasti {})", if owner_ended { "Shield" } else { "Omni" }, uses)); }
}

fn resolve_side_end(actor: &mut DuelSide, opp: &mut DuelSide, actor_idx: usize, trace: bool, log: &mut Vec<String>) -> Option<usize> {
    ensure_own_active(actor);
    sync_enemy(actor, opp);
    sync_enemy_summons(actor, opp);
    let before = actor.client.state().enemy.hp;
    let own_before = own_summon_uids(actor);
    let own_hp_before: Vec<i32> = actor.client.state().characters.iter().map(|c| c.hp).collect();
    actor.client.game_mut().state.pending_damage.clear();
    actor.client.game_mut().state.pending_piercing.clear();
    actor.client.game_mut().state.pending_lowest.clear();
    actor.client.game_mut().state.pending_swirl.clear();
    actor.client.game_mut().state.pending_conductive.clear();
        actor.client.game_mut().state.pending_enemy_hand_bottom = 0;
    actor.client.game_mut().state.dice_gained_action = 0;
    opp.client.game_mut().state.dice_gained_action = 0;
    let end_results = actor.client.game_mut().resolve_end_phase_effects();
    if trace && !end_results.is_empty() {
        log.push(format!("  End Phase P{}: {}", actor_idx, end_results.join("; ")));
    }
    // Effects triggered during End Phase can attach Conductive or create summons.
    drain_conductive(actor, opp, trace, log);
    notify_own_new_summons(actor, opp, &own_before);
    notify_opponent_gambler_for_self_kos(actor, opp, &own_hp_before, trace, log);
    process_rather_lose_chains(actor, opp, trace, log);
    let opp_dead = propagate(actor, opp, before, trace, log);
    if opp_dead { return Some(actor_idx); }
    // resolve self-KO just in case
    ensure_own_active(actor);
    if !actor.alive() { return Some(1 - actor_idx); }
    None
}

fn begin_next_round(actor: &mut DuelSide, _opp: &mut DuelSide, trace: bool, log: &mut Vec<String>) {
    let r = actor.client.game_mut().start_next_round(vec![]);
    if trace {
        match r {
            Ok(msg) => log.push(format!("  Inizio nuovo round: {}", msg.lines().next().unwrap_or(""))),
            Err(e) => log.push(format!("  Errore inizio round: {}", e)),
        }
    }
}

pub fn run_duel_game(programs: [&PolicyProgram; 2], decks: [usize; 2], opts: &DuelOptions) -> Result<DuelRun, String> {
    let mut sides = [
        DuelSide::new(programs[0], decks[0])?,
        DuelSide::new(programs[1], decks[1])?,
    ];
    let mut log: Vec<String> = vec![];
    if opts.trace {
        log.push(format!("Duel: {} (deck {}) vs {} (deck {})", programs[0].name, decks[0], programs[1].name, decks[1]));
        sides[0].client.set_log_enabled(true);
        sides[1].client.set_log_enabled(true);
    }
    let mut first = opts.first % 2;
    let mut actions = 0usize;
    let mut winner: Option<usize> = None;
    let mut current = first;
    let mut ended = [false, false];
    let max_rounds = opts.max_rounds.max(1);
    let mut safety = 0usize;

    'duel: loop {
        let round = sides[0].client.state().round.max(sides[1].client.state().round);
        if round > max_rounds {
            // Official rules: if neither side has won by the maximum round limit, the match is a draw.
            winner = None;
            break;
        }
        // action phase: players alternate after Combat Actions; Fast Actions keep the turn.
        ended = [false, false];
        let mut end_declarer: Option<usize> = None;
        while !(ended[0] && ended[1]) {
            safety += 1;
            if safety > 5000 { break 'duel; }
            if !sides[0].alive() { winner = Some(1); break 'duel; }
            if !sides[1].alive() { winner = Some(0); break 'duel; }
            if ended[current] {
                current = 1 - current;
                if ended[current] { break; }
            }
            {
                let (actor_opt, opp_opt) = if current == 0 { let (a, b) = sides.split_at_mut(1); (Some(&mut a[0]), Some(&mut b[0])) } else { let (a, b) = sides.split_at_mut(1); (Some(&mut b[0]), Some(&mut a[0])) };
                let actor = actor_opt.unwrap(); let opp = opp_opt.unwrap();
                ensure_own_active(actor);
                sync_enemy(actor, opp);
                sync_enemy_summons(actor, opp);
                let own_before = own_summon_uids(actor);
                let before = actor.client.state().enemy.hp;
                actor.client.game_mut().state.pending_damage.clear();
                actor.client.game_mut().state.pending_piercing.clear();
                actor.client.game_mut().state.pending_lowest.clear();
                actor.client.game_mut().state.pending_swirl.clear();
                actor.client.game_mut().state.pending_conductive.clear();
        actor.client.game_mut().state.pending_enemy_hand_bottom = 0;
                actor.client.game_mut().state.dice_gained_action = 0;
                opp.client.game_mut().state.dice_gained_action = 0;
                actor.client.game_mut().state.flags.last_action_was_skill = false;
                actor.client.game_mut().state.flags.last_skill_elemental_damage = false;
                let actor_hp_before: Vec<i32> = actor.client.state().characters.iter().map(|c| c.hp).collect();
                // Expose "opponent already declared Round End" to policies that opt in via flag("opponent_ended").
                if let Some(fi) = programs[current].flag_index("opponent_ended") {
                    if let Some(rt) = actor.runtime.as_mut() { if let Some(f) = rt.flags.get_mut(fi) { *f = ended[1 - current]; } }
                }
                let step = duel_policy_step(programs[current], actor.runtime.as_mut().ok_or("runtime mancante")?, &mut actor.client, false);
                match step {
                    DuelStepResult::Action { desc, result, played_card, pass_turn, .. } => {
                        actions += 1;
                        if opts.trace { log.push(format!("[R{}] P{}: {} — {}", round, current, desc, result)); }
                        // Keep actor's own log lines when tracing
                        if opts.trace { for l in actor.client.log().iter().rev().take(4).collect::<Vec<_>>().into_iter().rev() { log.push(format!("    {}", l.text)); } }
                        resolve_pending_enemy_hand_bottom(actor, opp, opts.trace, &mut log);
                        if propagate(actor, opp, before, opts.trace, &mut log) { winner = Some(current); break 'duel; }
                        drain_conductive(actor, opp, opts.trace, &mut log);
                        reconcile_enemy_summons(actor, opp, opts.trace, &mut log);
                        notify_own_new_summons(actor, opp, &own_before);
                        if let Some(card) = played_card { trigger_zeitlind(actor, opp, &card, opts.trace, &mut log); }
                        if actor.client.state().flags.last_action_was_skill && actor.client.state().flags.last_skill_elemental_damage {
                            opp.client.game_mut().trigger_parametric_progress(1);
                        }
                        notify_opponent_gambler_for_self_kos(actor, opp, &actor_hp_before, opts.trace, &mut log);
                        process_rather_lose_chains(actor, opp, opts.trace, &mut log);
                        ensure_own_active(actor);
                        if !actor.alive() { winner = Some(1 - current); break 'duel; }
                        if !opp.alive() { winner = Some(current); break 'duel; }
                        // Combat Actions pass the turn to the opponent; Fast Actions keep the same player's turn.
                        if pass_turn && !ended[1 - current] { current = 1 - current; }
                    }
                    DuelStepResult::EndRound | DuelStepResult::Stop => {
                        ended[current] = true;
                        if end_declarer.is_none() { end_declarer = Some(current); }
                        sides[current].declared_end = true;
                        if opts.trace { log.push(format!("[R{}] P{} dichiara fine round", round, current)); }
                        if !ended[1 - current] { current = 1 - current; }
                    }
                }
            }
        }
        if winner.is_some() { break; }
        // The first player to declare Round End becomes first player next round and resolves End Phase first.
        let next_first = end_declarer.unwrap_or(first);
        let order: [usize; 2] = if next_first == 0 { [0, 1] } else { [1, 0] };
        // Phase A: both sides resolve End Phase effects in first-player order before the next Round begins.
        for &s in &order {
            let (ai, oi) = (s, 1 - s);
            let win = {
                let (a, b) = sides.split_at_mut(1);
                let (actor, opp) = if ai == 0 { (&mut a[0], &mut b[0]) } else { (&mut b[0], &mut a[0]) };
                resolve_side_end(actor, opp, ai, opts.trace, &mut log)
            };
            if let Some(w) = win { winner = Some(w); break 'duel; }
            let (a, b) = sides.split_at_mut(1);
            let (s_side, o_side) = if s == 0 { (&mut a[0], &mut b[0]) } else { (&mut b[0], &mut a[0]) };
            ensure_own_active(s_side);
            sync_enemy(o_side, s_side);
        }
        if winner.is_some() { break; }
        if !sides[0].alive() { winner = Some(1); break; }
        if !sides[1].alive() { winner = Some(0); break; }
        // Phase B: advance both sides to the next Round (roll dice, draw 2, reset round flags, action-phase start).
        for &s in &order {
            let (ai, oi) = (s, 1 - s);
            let (a, b) = sides.split_at_mut(1);
            let (actor, opp) = if ai == 0 { (&mut a[0], &mut b[0]) } else { (&mut b[0], &mut a[0]) };
            begin_next_round(actor, opp, opts.trace, &mut log);
            ensure_own_active(actor);
            sync_enemy(opp, actor);
            let _ = oi;
        }
        // reset per-round markers
        sides[0].declared_end = false; sides[1].declared_end = false;
        sides[0].zeitlind_used = 0; sides[1].zeitlind_used = 0;
        first = next_first;
        current = first;
        ended = [false, false];
        let r0 = sides[0].client.state().round;
        let r1 = sides[1].client.state().round;
        if r0 > max_rounds || r1 > max_rounds {
            winner = None;
            break;
        }
    }
    let hp = [sides[0].total_hp(), sides[1].total_hp()];
    let rounds = sides[0].client.state().round.max(sides[1].client.state().round).min(max_rounds + 1);
    Ok(DuelRun { winner, rounds, actions, hp, log })
}


/// Run one duel where `bot_seat` (usually 1) is driven by the local Retaim v7 bridge
/// while the other seat uses its normal PolicyProgram step-by-step.
pub fn run_duel_vs_retaim(
    programs: [&PolicyProgram; 2],
    decks: [usize; 2],
    opts: &DuelOptions,
    bot_seat: usize,
) -> Result<DuelRun, String> {
    use crate::retaim::{execute_action, legal_actions, state_json, RetaimAction, RetaimLease};
    let bot = bot_seat % 2;
    let other = 1 - bot;
    let mut sides = [DuelSide::new_raw(decks[0])?, DuelSide::new_raw(decks[1])?];
    let mut bridge = RetaimLease::acquire(bot)?;
    let advise = std::env::var("RETAIM_ADVISE").is_ok();
    let mut advisor: Option<RetaimLease> = if advise {
        let code = if decks[other] == 23 { V9_DECK23_CODE } else { V9_DECK24_CODE };
        Some(RetaimLease::acquire_fresh_v9(other, code)?)
    } else { None };
    let mut log: Vec<String> = vec![];
    if opts.trace {
        log.push(format!("Duel(Retaim P{}) : {} (deck {}) vs {} (deck {})", bot, programs[0].name, decks[0], programs[1].name, decks[1]));
    }
    // Let Retaim use its native mulligan and initial active choice on the bot seat.
    init_one_v9_side(&mut sides, bot, &mut bridge, &mut log, opts.trace)?;
    sides[other].prepare_policy(programs[other])?;
    if opts.trace {
        sides[0].client.set_log_enabled(true);
        sides[1].client.set_log_enabled(true);
    }
    let mut first = opts.first % 2;
    let mut actions = 0usize;
    let mut winner: Option<usize> = None;
    let mut current = first;
    let mut ended = [false, false];
    // Sync the bot's session with the fully initialized board before the first action.
    observe_retaim_state(&mut bridge, &sides, ended, 1, current, bot, None);
    let max_rounds = opts.max_rounds.max(1);
    let mut safety = 0usize;

    'duel: loop {
        let round = sides[0].client.state().round.max(sides[1].client.state().round);
        if round > max_rounds { winner = None; break; }
        ended = [false, false];
        let mut end_declarer: Option<usize> = None;
        while !(ended[0] && ended[1]) {
            safety += 1;
            if safety > 5000 { break 'duel; }
            if !sides[0].alive() { winner = Some(1); break 'duel; }
            if !sides[1].alive() { winner = Some(0); break 'duel; }
            if ended[current] {
                current = 1 - current;
                if ended[current] { break; }
            }
            let mut pending_observe: Option<serde_json::Value> = None;
            {
                let (actor_opt, opp_opt) = if current == 0 {
                    let (a, b) = sides.split_at_mut(1); (Some(&mut a[0]), Some(&mut b[0]))
                } else {
                    let (a, b) = sides.split_at_mut(1); (Some(&mut b[0]), Some(&mut a[0]))
                };
                let actor = actor_opt.unwrap(); let opp = opp_opt.unwrap();
                ensure_own_active(actor);
                sync_enemy(actor, opp);
                sync_enemy_summons(actor, opp);
                let own_before = own_summon_uids(actor);
                let before = actor.client.state().enemy.hp;
                actor.client.game_mut().state.pending_damage.clear();
                actor.client.game_mut().state.pending_piercing.clear();
                actor.client.game_mut().state.pending_lowest.clear();
                actor.client.game_mut().state.pending_swirl.clear();
                actor.client.game_mut().state.pending_conductive.clear();
        actor.client.game_mut().state.pending_enemy_hand_bottom = 0;
                actor.client.game_mut().state.dice_gained_action = 0;
                opp.client.game_mut().state.dice_gained_action = 0;
                actor.client.game_mut().state.flags.last_action_was_skill = false;
                actor.client.game_mut().state.flags.last_skill_elemental_damage = false;
                let actor_hp_before: Vec<i32> = actor.client.state().characters.iter().map(|c| c.hp).collect();
                let step = if current == bot_seat {
                    let acts = legal_actions(&actor.client);
                    if acts.is_empty() {
                        DuelStepResult::EndRound
                    } else {
                        let acts_json: Vec<serde_json::Value> = acts.iter().map(|a| a.to_json()).collect();
                        let (c0, c1) = if current == 0 { (&actor.client, &opp.client) } else { (&opp.client, &actor.client) };
                        let (au0, au1) = if current == 0 { (&actor.auras, &opp.auras) } else { (&opp.auras, &actor.auras) };
                        let stj = state_json([c0, c1], [au0.as_slice(), au1.as_slice()], ended, round, current, None, bot_seat);
                        let chosen = match bridge.decide(&stj, &acts_json) {
                            Ok(i) => i,
                            Err(e) => return Err(format!("[R{}] Retaim bridge error: {e}", round)),
                        };
                        let idx = chosen.min(acts.len() - 1);
                        let act = &acts[idx];
                        if matches!(act, RetaimAction::End) {
                            if opts.trace { log.push(format!("[R{}] P{}: Retaim end round (idx {idx})", round, current)); }
                            DuelStepResult::EndRound
                        } else {
                            match execute_action(&mut actor.client, act) {
                                Ok((desc, result, played_card, pass_turn)) => {
                                    DuelStepResult::Action { desc, result, played_card, pass_turn, observe: Some(crate::retaim::retaim_action_observe_json(current, act)) }
                                }
                                Err(e) => return Err(format!("[R{}] Retaim action error {:?}: {e}", round, act)),
                            }
                        }
                    }
                } else {
                    if let Some(fi) = programs[current].flag_index("opponent_ended") {
                        if let Some(rt) = actor.runtime.as_mut() { if let Some(f) = rt.flags.get_mut(fi) { *f = ended[1 - current]; } }
                    }
                    let mut adv_label: Option<String> = None;
                    let mut adv_state = String::new();
                    if let Some(adv) = advisor.as_mut() {
                        let acts = crate::retaim::legal_actions(&actor.client);
                        let (c0, c1) = if current == 0 { (&actor.client, &opp.client) } else { (&opp.client, &actor.client) };
                        let (au0, au1) = if current == 0 { (&actor.auras, &opp.auras) } else { (&opp.auras, &actor.auras) };
                        let stj = state_json([c0, c1], [au0.as_slice(), au1.as_slice()], ended, round, current, None, current);
                        let st = actor.client.state();
                        let hand: Vec<String> = st.hand.iter().filter_map(|e| actor.client.data().card(&e.id).map(|c| c.name.clone())).collect();
                        adv_state = format!("active={} hp={:?} en={} hand=[{}] dice=[{}]",
                            st.characters.get(st.active).map(|c| c.name.clone()).unwrap_or_default(),
                            st.characters.iter().map(|c| (c.name.clone(), c.hp)).collect::<Vec<_>>(),
                            st.characters.get(st.active).map(|c| c.energy).unwrap_or(0),
                            hand.join(","), st.dice.join(","));
                        if !acts.is_empty() {
                            let acts_json: Vec<serde_json::Value> = acts.iter().map(|a| a.to_json()).collect();
                            match adv.decide(&stj, &acts_json) {
                                Ok(i) => {
                                    let idx = i.min(acts.len()-1);
                                    adv_label = Some(acts[idx].human_label());
                                    if let Ok(path) = std::env::var("RETAIM_ADVISE_DATA") {
                                        use std::io::Write;
                                        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
                                            let rec = serde_json::json!({
                                                "round": round, "state": stj, "actions": acts_json,
                                                "chosen_index": idx, "chosen": acts[idx].to_json()
                                            });
                                            let _ = writeln!(f, "{}", rec);
                                        }
                                    }
                                }
                                Err(e) => { adv_label = Some(format!("ADV_ERR:{e}")); }
                            }
                        } else { adv_label = Some("NONE".into()); }
                    }
                    let step = match actor.runtime.as_mut() {
                        Some(rt) => duel_policy_step(programs[current], rt, &mut actor.client, false),
                        None => DuelStepResult::EndRound,
                    };
                    if opts.trace && adv_label.is_some() {
                        let pdesc = match &step {
                            DuelStepResult::Action { desc, .. } => desc.clone(),
                            DuelStepResult::EndRound => "END".into(),
                            DuelStepResult::Stop => "STOP".into(),
                        };
                        log.push(format!("[ADV R{} P{}] policy={} | v9={} | {}", round, current, pdesc, adv_label.unwrap(), adv_state));
                    }
                    step
                };
                match step {
                    DuelStepResult::Action { desc, result, played_card, pass_turn, observe } => {
                        actions += 1;
                        if opts.trace { log.push(format!("[R{}] P{}: {} — {}", round, current, desc, result)); }
                        if opts.trace { for l in actor.client.log().iter().rev().take(4).collect::<Vec<_>>().into_iter().rev() { log.push(format!("    {}", l.text)); } }
                        resolve_pending_enemy_hand_bottom(actor, opp, opts.trace, &mut log);
                        if propagate(actor, opp, before, opts.trace, &mut log) { winner = Some(current); break 'duel; }
                        drain_conductive(actor, opp, opts.trace, &mut log);
                        reconcile_enemy_summons(actor, opp, opts.trace, &mut log);
                        notify_own_new_summons(actor, opp, &own_before);
                        if let Some(card) = played_card { trigger_zeitlind(actor, opp, &card, opts.trace, &mut log); }
                        if actor.client.state().flags.last_action_was_skill && actor.client.state().flags.last_skill_elemental_damage {
                            opp.client.game_mut().trigger_parametric_progress(1);
                        }
                        notify_opponent_gambler_for_self_kos(actor, opp, &actor_hp_before, opts.trace, &mut log);
                        process_rather_lose_chains(actor, opp, opts.trace, &mut log);
                        ensure_own_active(actor);
                        if !actor.alive() { winner = Some(1 - current); break 'duel; }
                        if !opp.alive() { winner = Some(current); break 'duel; }
                        let mut obs = observe.unwrap_or_else(|| serde_json::json!({"kind":"none"}));
                        if let Some(obj) = obs.as_object_mut() { obj.insert("actor".into(), serde_json::json!(current)); }
                        pending_observe = Some(obs);
                        if pass_turn && !ended[1 - current] { current = 1 - current; }
                    }
                    DuelStepResult::EndRound | DuelStepResult::Stop => {
                        ended[current] = true;
                        if end_declarer.is_none() { end_declarer = Some(current); }
                        sides[current].declared_end = true;
                        if opts.trace { log.push(format!("[R{}] P{} dichiara fine round", round, current)); }
                        pending_observe = Some(serde_json::json!({"actor": current, "kind": "end"}));
                        if !ended[1 - current] { current = 1 - current; }
                    }
                }
            }
            if let Some(obs) = pending_observe {
                observe_retaim_state(&mut bridge, &sides, ended, round, current, bot, Some(obs));
            }
        }
        if winner.is_some() { break; }
        let next_first = end_declarer.unwrap_or(first);
        let order: [usize; 2] = if next_first == 0 { [0, 1] } else { [1, 0] };
        for &s in &order {
            let (ai, _oi) = (s, 1 - s);
            let win = {
                let (a, b) = sides.split_at_mut(1);
                let (actor, opp) = if ai == 0 { (&mut a[0], &mut b[0]) } else { (&mut b[0], &mut a[0]) };
                resolve_side_end(actor, opp, ai, opts.trace, &mut log)
            };
            if let Some(w) = win { winner = Some(w); break 'duel; }
            let (a, b) = sides.split_at_mut(1);
            let (s_side, o_side) = if s == 0 { (&mut a[0], &mut b[0]) } else { (&mut b[0], &mut a[0]) };
            ensure_own_active(s_side);
            sync_enemy(o_side, s_side);
        }
        if winner.is_some() { break; }
        if !sides[0].alive() { winner = Some(1); break; }
        if !sides[1].alive() { winner = Some(0); break; }
        for &s in &order {
            let (ai, _oi) = (s, 1 - s);
            let (a, b) = sides.split_at_mut(1);
            let (actor, opp) = if ai == 0 { (&mut a[0], &mut b[0]) } else { (&mut b[0], &mut a[0]) };
            begin_next_round(actor, opp, opts.trace, &mut log);
            ensure_own_active(actor);
            sync_enemy(opp, actor);
        }
        sides[0].declared_end = false; sides[1].declared_end = false;
        sides[0].zeitlind_used = 0; sides[1].zeitlind_used = 0;
        first = next_first;
        current = first;
        ended = [false, false];
        let r0 = sides[0].client.state().round;
        let r1 = sides[1].client.state().round;
        if r0 > max_rounds || r1 > max_rounds { winner = None; break; }
        observe_retaim_state(&mut bridge, &sides, ended, r0.max(r1), current, bot, None);
    }
    let hp = [sides[0].total_hp(), sides[1].total_hp()];
    let rounds = sides[0].client.state().round.max(sides[1].client.state().round).min(max_rounds + 1);
    Ok(DuelRun { winner, rounds, actions, hp, log })
}


/// Interactive local PvP session: seat 0 is the human (our Client/GUI), seat 1 is Retaim v7
/// through the local stdio bridge. All state transitions reuse the duel sync helpers above.
pub struct PvpRetaim {
    sides: [DuelSide; 2],
    bridge: RetaimLease,
    pub bot_seat: usize,
    pub current: usize,
    pub winner: Option<usize>,
    pub ended: [bool; 2],
    pub round: u32,
    end_declarer: Option<usize>,
    first: usize,
    pub log: Vec<String>,
    pub actions_count: usize,
    pub game_over: bool,
    max_rounds: u32,
    prep_ready: bool,
    prep_own_before: HashSet<u64>,
    prep_actor_hp_before: Vec<i32>,
    advisor: Option<RetaimLease>,
    pub advice: Option<String>,
}

impl PvpRetaim {
    pub fn new(deck_human: usize, deck_bot: usize, bot_seat: usize, max_rounds: u32) -> Result<Self, String> {
        let mut sides = [DuelSide::new_bare(deck_human)?, DuelSide::new_raw(deck_bot)?];
        let mut bridge = RetaimLease::acquire(bot_seat % 2)?;
        let mut log = vec![format!("PvP vs Retaim v7 — deck {} vs deck {} (bot P{})", deck_human, deck_bot, bot_seat % 2)];
        if bot_seat % 2 == 1 {
            init_one_v9_side(&mut sides, 1, &mut bridge, &mut log, true)?;
        } else {
            sides[0].client.set_log_enabled(true);
            sides[0].client.confirm_mulligan(&[])?;
            let active = sides[0].client.state().characters.iter().position(|c| c.name == "Linnea").unwrap_or(0);
            sides[0].client.choose_initial_active(active)?;
            sides[0].client.start_game()?;
        }
        let mut slf = Self {
            sides, bridge, bot_seat: bot_seat % 2, current: 0, winner: None,
            ended: [false, false], round: 1, end_declarer: None, first: 0,
            log,
            actions_count: 0, game_over: false, max_rounds: max_rounds.max(1),
            prep_ready: false, prep_own_before: HashSet::new(), prep_actor_hp_before: Vec::new(),
            advisor: None, advice: None,
        };
        slf.sync_both();
        slf.advance_until_human_or_over()?;
        Ok(slf)
    }

    /// Adopt an already-started human Client (after the normal GUI mulligan/active/start flow)
    /// and launch the Retaim bot side with the same bot deck. The human Client stays in the GUI;
    /// this session keeps a placeholder and swaps it in/out via `with_human`.
    pub fn new_adopted(human_deck: usize, deck_bot: usize, bot_seat: usize, max_rounds: u32, human: &mut Client) -> Result<Self, String> {
        let placeholder = Client::new(human_deck)?;
        let bot = DuelSide::new_raw(deck_bot)?;
        human.set_log_enabled(true);
        human.game_mut().state.duel_mode = true;
        let human_chars = human.state().characters.len();
        let bridge = RetaimLease::acquire(1)?;
        let mut slf = Self {
            sides: [
                DuelSide { client: placeholder, runtime: None, auras: vec![None; human_chars], declared_end: false, zeitlind_used: 0 },
                bot,
            ],
            bridge, bot_seat: 1, current: 0, winner: None,
            ended: [false, false], round: human.state().round.max(1), end_declarer: None, first: 0,
            log: vec![format!("PvP vs Retaim v7 — umano deck {} vs bot deck {}", human_deck, deck_bot)],
            actions_count: 0, game_over: false, max_rounds: max_rounds.max(1),
            prep_ready: false, prep_own_before: HashSet::new(), prep_actor_hp_before: Vec::new(),
            advisor: None, advice: None,
        };
        slf.with_human(human, |s| -> Result<(), String> {
            init_one_v9_side(&mut s.sides, 1, &mut s.bridge, &mut s.log, true)?;
            s.round = s.sides[0].client.state().round.max(1);
            s.sync_both();
            Ok(())
        })?;
        Ok(slf)
    }

    /// Ask a second Retaim v7 instance (initialized as seat 0) for the best human action label.
    fn advisor_state(&self) -> serde_json::Value {
        state_json(
            [&self.sides[0].client, &self.sides[1].client],
            [self.sides[0].auras.as_slice(), self.sides[1].auras.as_slice()],
            self.ended, self.round, 0, None, 0,
        )
    }

    pub fn refresh_advice(&mut self, human: &mut Client) -> Result<Option<String>, String> {
        let res = self.with_human(human, |s| -> Result<Option<String>, String> {
            if !s.is_human_turn() { return Ok(None); }
            // Pending GUI choices: ask Retaim to pick among the exact options shown in the modal.
            if let Some(opt) = s.sides[0].client.pending_option() {
                if opt.options.is_empty() { return Ok(None); }
                let labels: Vec<String> = opt.options.iter().map(|o| format!("{} — {}: {}", o.label, o.title, o.description)).collect();
                if s.advisor.is_none() { s.advisor = Some(RetaimLease::acquire(0)?); }
                let stj = s.advisor_state();
                let idx = s.advisor.as_mut().unwrap().decide_choice_prompt(&stj, &format!("{}: {}", opt.card_name, opt.prompt), &labels)?;
                let idx = idx.min(opt.options.len() - 1);
                let chosen = &opt.options[idx];
                return Ok(Some(format!("{}: scegli {} — {}", opt.card_name, chosen.label, chosen.title)));
            }
            if let Some(hi) = s.sides[0].client.pending_ablessing() {
                let cname = s.sides[0].client.state().hand.get(hi).and_then(|e| s.sides[0].client.data().card(&e.id)).map(|c| c.name.clone()).unwrap_or_else(|| "A Blessing From 'M'".into());
                let summons = s.sides[0].client.state().player_summons.clone();
                if summons.is_empty() { return Ok(Some(format!("{cname}: nessun summon disponibile"))); }
                let opts: Vec<String> = summons.iter().map(|x| format!("{} (usage {}, {})", x.name, x.usage, x.kind)).collect();
                if s.advisor.is_none() { s.advisor = Some(RetaimLease::acquire(0)?); }
                let stj = s.advisor_state();
                let idx = s.advisor.as_mut().unwrap().decide_choice(&stj, &opts)?;
                let idx = idx.min(summons.len() - 1);
                return Ok(Some(format!("{cname}: scegli {} — usage {} ({})", summons[idx].name, summons[idx].usage, summons[idx].kind)));
            }
            if let Some(hi) = s.sides[0].client.pending_equip() {
                let card = s.sides[0].client.state().hand.get(hi).and_then(|e| s.sides[0].client.data().card(&e.id).cloned());
                if let Some(card) = card {
                    let targets: Vec<crate::client::EquipTargetInfo> = s.sides[0].client.equip_targets_for_card(&card).into_iter().filter(|t| t.valid).collect();
                    if targets.is_empty() { return Ok(Some(format!("{}: nessun target valido", card.name))); }
                    let opts: Vec<String> = targets.iter().map(|t| t.name.clone()).collect();
                    if s.advisor.is_none() { s.advisor = Some(RetaimLease::acquire(0)?); }
                    let stj = s.advisor_state();
                    let idx = s.advisor.as_mut().unwrap().decide_choice(&stj, &opts)?;
                    let idx = idx.min(targets.len() - 1);
                    return Ok(Some(format!("{}: equip su {}", card.name, targets[idx].name)));
                }
            }
            if let Some(hi) = s.sides[0].client.pending_tuning() {
                let cname = s.sides[0].client.state().hand.get(hi).and_then(|e| s.sides[0].client.data().card(&e.id)).map(|c| c.name.clone()).unwrap_or_default();
                let dice = s.sides[0].client.state().dice.clone();
                if dice.is_empty() { return Ok(Some(format!("Tuning {cname}: nessun dado"))); }
                let opts: Vec<String> = dice.clone();
                if s.advisor.is_none() { s.advisor = Some(RetaimLease::acquire(0)?); }
                let stj = s.advisor_state();
                let idx = s.advisor.as_mut().unwrap().decide_choice(&stj, &opts)?;
                let idx = idx.min(dice.len() - 1);
                let el = s.sides[0].client.state().characters.get(s.sides[0].client.state().active).map(|c| c.element.clone()).unwrap_or_default();
                return Ok(Some(format!("Tuning {cname}: usa dado {} (indice {}, → {})", dice[idx], idx + 1, el)));
            }
            if let Some(target) = s.sides[0].client.pending_switch() {
                let name = s.sides[0].client.state().characters.get(target).map(|c| c.name.clone()).unwrap_or_default();
                return Ok(Some(format!("Conferma switch → {name}")));
            }
            if !s.can_human_act() { return Ok(None); }
            if s.advisor.is_none() { s.advisor = Some(RetaimLease::acquire(0)?); }
            let acts = legal_actions(&s.sides[0].client);
            if acts.is_empty() { return Ok(None); }
            let acts_json: Vec<serde_json::Value> = acts.iter().map(|a| a.to_json()).collect();
            let stj = s.advisor_state();
            let chosen = s.advisor.as_mut().unwrap().decide(&stj, &acts_json)?;
            let idx = chosen.min(acts.len() - 1);
            Ok(Some(acts[idx].human_label()))
        });
        self.advice = res.clone().unwrap_or(None);
        res
    }

    pub fn bot_history(&self) -> Vec<String> {
        self.log.iter().filter(|l| l.contains(" P1:") || l.contains(" P1 ") || l.contains("P1 dichiara") || l.contains("End Phase P1")).cloned().collect()
    }

    fn sync_both(&mut self) {
        let (a, b) = self.sides.split_at_mut(1);
        ensure_own_active(&mut a[0]); ensure_own_active(&mut b[0]);
        sync_enemy(&mut a[0], &b[0]);
        sync_enemy(&mut b[0], &a[0]);
        sync_enemy_summons(&mut a[0], &b[0]);
        sync_enemy_summons(&mut b[0], &a[0]);
        let s0 = a[0].client.state().player_supports.clone();
        let s1 = b[0].client.state().player_supports.clone();
        a[0].client.game_mut().state.enemy_supports = s1;
        b[0].client.game_mut().state.enemy_supports = s0;
    }

    pub fn state(&self, seat: usize) -> &crate::engine::State { self.sides[seat].client.state() }
    pub fn state_mut(&mut self, seat: usize) -> &mut crate::engine::State { &mut self.sides[seat].client.game_mut().state }
    pub fn auras(&self, seat: usize) -> &[Option<String>] { &self.sides[seat].auras }
    pub fn can_human_act(&self) -> bool { !self.game_over && self.winner.is_none() && self.current == 0 && !self.ended[0] && self.sides[0].client.state().phase == Phase::Action }

    pub fn human_legal_actions(&self) -> Vec<RetaimAction> {
        if !self.can_human_act() { return vec![]; }
        legal_actions(&self.sides[0].client)
    }

    pub fn is_human_turn(&self) -> bool { !self.game_over && self.winner.is_none() && self.current == 0 && !self.ended[0] }

    /// Temporarily lend the human Client into this session (for GUI-driven actions).
    pub fn exchange_human(&mut self, human: &mut Client) {
        std::mem::swap(human, &mut self.sides[0].client);
    }

    pub fn with_human<R>(&mut self, human: &mut Client, f: impl FnOnce(&mut Self) -> R) -> R {
        std::mem::swap(human, &mut self.sides[0].client);
        let r = f(self);
        std::mem::swap(human, &mut self.sides[0].client);
        r
    }

    /// Snapshot the pre-action state before the GUI mutates the human Client.
    pub fn prepare_human_action(&mut self) {
        self.prep_ready = false;
        if self.game_over || self.winner.is_some() || self.current != 0 || self.ended[0] { return; }
        let (a, b) = self.sides.split_at_mut(1);
        let actor = &mut a[0];
        let opp = &mut b[0];
        ensure_own_active(actor);
        sync_enemy(actor, opp);
        sync_enemy_summons(actor, opp);
        self.prep_own_before = own_summon_uids(actor);
        self.prep_actor_hp_before = actor.client.state().characters.iter().map(|c| c.hp).collect();
        let st = &mut actor.client.game_mut().state;
        st.pending_damage.clear();
        st.pending_piercing.clear();
        st.pending_lowest.clear();
        st.pending_swirl.clear();
        st.pending_conductive.clear();
        st.pending_enemy_hand_bottom = 0;
        st.dice_gained_action = 0;
        st.flags.last_action_was_skill = false;
        st.flags.last_skill_elemental_damage = false;
        opp.client.game_mut().state.dice_gained_action = 0;
        self.prep_ready = true;
    }

    /// Complete a GUI-driven human action that was already applied to the (lent) human Client.
    pub fn finish_prepared_human_action(&mut self, desc: String, result: String, played_card: Option<String>, pass_turn: bool) -> Result<(), String> {
        if !self.prep_ready { return Ok(()); }
        self.prep_ready = false;
        let round = self.round;
        let own_before = std::mem::take(&mut self.prep_own_before);
        let hp_before = std::mem::take(&mut self.prep_actor_hp_before);
        self.actions_count += 1;
        self.log.push(format!("[R{}] P0: {} — {}", round, desc, result));
        {
            let (a, b) = self.sides.split_at_mut(1);
            let actor = &mut a[0];
            let opp = &mut b[0];
            resolve_pending_enemy_hand_bottom(actor, opp, false, &mut self.log);
            if propagate(actor, opp, 0, false, &mut self.log) {
                self.winner = Some(0);
                self.game_over = true;
            } else {
                drain_conductive(actor, opp, false, &mut self.log);
                reconcile_enemy_summons(actor, opp, false, &mut self.log);
                notify_own_new_summons(actor, opp, &own_before);
                if let Some(card) = played_card { trigger_zeitlind(actor, opp, &card, false, &mut self.log); }
                if actor.client.state().flags.last_action_was_skill && actor.client.state().flags.last_skill_elemental_damage {
                    opp.client.game_mut().trigger_parametric_progress(1);
                }
                notify_opponent_gambler_for_self_kos(actor, opp, &hp_before, false, &mut self.log);
                process_rather_lose_chains(actor, opp, false, &mut self.log);
                ensure_own_active(actor);
                if !actor.alive() { self.winner = Some(1); self.game_over = true; }
                else if !opp.alive() { self.winner = Some(0); self.game_over = true; }
                else if pass_turn && !self.ended[1] { self.current = 1; }
            }
        }
        self.sync_both();
        if !self.game_over && self.winner.is_none() {
            self.advance_until_human_or_over()?;
        }
        Ok(())
    }

    pub fn human_declare_end(&mut self) -> Result<(), String> {
        if self.game_over || self.winner.is_some() || self.current != 0 || self.ended[0] { return Err("Non puoi dichiarare fine turno ora".into()); }
        self.ended[0] = true;
        if self.end_declarer.is_none() { self.end_declarer = Some(0); }
        self.sides[0].declared_end = true;
        self.log.push(format!("[R{}] P0 dichiara fine turno", self.round));
        if !self.ended[1] { self.current = 1; }
        self.sync_both();
        self.advance_until_human_or_over()
    }

    fn finish_round(&mut self) -> Result<(), String> {
        let next_first = self.end_declarer.unwrap_or(self.first);
        let order: [usize; 2] = if next_first == 0 { [0, 1] } else { [1, 0] };
        for &s in &order {
            let ai = s;
            let win = {
                let (a, b) = self.sides.split_at_mut(1);
                let (actor, opp) = if ai == 0 { (&mut a[0], &mut b[0]) } else { (&mut b[0], &mut a[0]) };
                resolve_side_end(actor, opp, ai, false, &mut self.log)
            };
            if let Some(w) = win { self.winner = Some(w); self.game_over = true; return Ok(()); }
            let (a, b) = self.sides.split_at_mut(1);
            let (s_side, o_side) = if s == 0 { (&mut a[0], &mut b[0]) } else { (&mut b[0], &mut a[0]) };
            ensure_own_active(s_side);
            sync_enemy(o_side, s_side);
        }
        if !self.sides[0].alive() { self.winner = Some(1); self.game_over = true; return Ok(()); }
        if !self.sides[1].alive() { self.winner = Some(0); self.game_over = true; return Ok(()); }
        for &s in &order {
            let ai = s;
            let (a, b) = self.sides.split_at_mut(1);
            let (actor, opp) = if ai == 0 { (&mut a[0], &mut b[0]) } else { (&mut b[0], &mut a[0]) };
            begin_next_round(actor, opp, false, &mut self.log);
            ensure_own_active(actor);
            sync_enemy(opp, actor);
        }
        self.sides[0].declared_end = false; self.sides[1].declared_end = false;
        self.sides[0].zeitlind_used = 0; self.sides[1].zeitlind_used = 0;
        self.first = next_first;
        self.current = self.first;
        self.ended = [false, false];
        self.end_declarer = None;
        self.round = self.sides[0].client.state().round.max(self.sides[1].client.state().round);
        if self.round > self.max_rounds { self.winner = None; self.game_over = true; }
        self.sync_both();
        Ok(())
    }

    fn apply_seat_action(&mut self, who: usize, act: &RetaimAction) -> Result<(), String> {
        if matches!(act, RetaimAction::End) {
            self.ended[who] = true;
            if self.end_declarer.is_none() { self.end_declarer = Some(who); }
            self.sides[who].declared_end = true;
            self.log.push(format!("[R{}] P{} dichiara fine turno", self.round, who));
            if !self.ended[1 - who] { self.current = 1 - who; }
            self.sync_both();
            return Ok(());
        }
        let round = self.round;
        let (actor, opp) = if who == 0 {
            let (a, b) = self.sides.split_at_mut(1); (&mut a[0], &mut b[0])
        } else {
            let (a, b) = self.sides.split_at_mut(1); (&mut b[0], &mut a[0])
        };
        ensure_own_active(actor); sync_enemy(actor, opp); sync_enemy_summons(actor, opp);
        let own_before = own_summon_uids(actor);
        let before = actor.client.state().enemy.hp;
        actor.client.game_mut().state.pending_damage.clear();
        actor.client.game_mut().state.pending_piercing.clear();
        actor.client.game_mut().state.pending_lowest.clear();
        actor.client.game_mut().state.pending_swirl.clear();
        actor.client.game_mut().state.pending_conductive.clear();
        actor.client.game_mut().state.pending_enemy_hand_bottom = 0;
        actor.client.game_mut().state.dice_gained_action = 0;
        opp.client.game_mut().state.dice_gained_action = 0;
        actor.client.game_mut().state.flags.last_action_was_skill = false;
        actor.client.game_mut().state.flags.last_skill_elemental_damage = false;
        let actor_hp_before: Vec<i32> = actor.client.state().characters.iter().map(|c| c.hp).collect();
        let (desc, result, played_card, pass_turn) = execute_action(&mut actor.client, act)?;
        self.actions_count += 1;
        self.log.push(format!("[R{}] P{}: {} — {}", round, who, desc, result));
        resolve_pending_enemy_hand_bottom(actor, opp, false, &mut self.log);
        if propagate(actor, opp, before, false, &mut self.log) { self.winner = Some(who); self.game_over = true; return Ok(()); }
        drain_conductive(actor, opp, false, &mut self.log);
        reconcile_enemy_summons(actor, opp, false, &mut self.log);
        notify_own_new_summons(actor, opp, &own_before);
        if let Some(card) = played_card { trigger_zeitlind(actor, opp, &card, false, &mut self.log); }
        if actor.client.state().flags.last_action_was_skill && actor.client.state().flags.last_skill_elemental_damage {
            opp.client.game_mut().trigger_parametric_progress(1);
        }
        notify_opponent_gambler_for_self_kos(actor, opp, &actor_hp_before, false, &mut self.log);
        process_rather_lose_chains(actor, opp, false, &mut self.log);
        ensure_own_active(actor);
        if !actor.alive() { self.winner = Some(1 - who); self.game_over = true; return Ok(()); }
        if !opp.alive() { self.winner = Some(who); self.game_over = true; return Ok(()); }
        if pass_turn && !self.ended[1 - who] { self.current = 1 - who; }
        self.sync_both();
        Ok(())
    }

    fn bot_step(&mut self) -> Result<(), String> {
        let who = self.bot_seat;
        let round = self.round;
        let (actor, opp) = if who == 0 {
            let (a, b) = self.sides.split_at_mut(1); (&mut a[0], &mut b[0])
        } else {
            let (a, b) = self.sides.split_at_mut(1); (&mut b[0], &mut a[0])
        };
        ensure_own_active(actor); sync_enemy(actor, opp); sync_enemy_summons(actor, opp);
        let acts = legal_actions(&actor.client);
        if acts.is_empty() { self.ended[who] = true; if self.end_declarer.is_none() { self.end_declarer = Some(who); } self.sides[who].declared_end = true; return Ok(()); }
        let acts_json: Vec<serde_json::Value> = acts.iter().map(|a| a.to_json()).collect();
        let (c0, c1) = if who == 0 { (&actor.client, &opp.client) } else { (&opp.client, &actor.client) };
        let (au0, au1) = if who == 0 { (&actor.auras, &opp.auras) } else { (&opp.auras, &actor.auras) };
        let stj = state_json([c0, c1], [au0.as_slice(), au1.as_slice()], self.ended, round, who, None, self.bot_seat);
        let chosen = match self.bridge.decide(&stj, &acts_json) {
            Ok(i) => i.min(acts.len() - 1),
            Err(e) => { self.log.push(format!("[R{}] Errore bridge Retaim: {e}", round)); acts.len() - 1 }
        };
        let act = acts[chosen].clone();
        self.apply_seat_action(who, &act)
    }

    fn advance_until_human_or_over(&mut self) -> Result<(), String> {
        let mut guard = 0usize;
        loop {
            guard += 1;
            if guard > 2000 { return Err("troppi step PvP".into()); }
            self.sync_both();
            if self.game_over || self.winner.is_some() { break; }
            if self.ended[0] && self.ended[1] { self.finish_round()?; continue; }
            if self.ended[self.current] { self.current = 1 - self.current; continue; }
            if self.current == self.bot_seat {
                self.bot_step()?;
                continue;
            }
            break;
        }
        Ok(())
    }

    pub fn human_act(&mut self, act: RetaimAction) -> Result<(), String> {
        if !self.can_human_act() { return Err("Non è il turno del giocatore".into()); }
        self.apply_seat_action(0, &act)?;
        self.advance_until_human_or_over()?;
        Ok(())
    }
}


/// Share codes used by the built-in v9 spectator mode (P0 = deck24, P1 = deck23).
pub const V9_DECK24_CODE: &str = "KJHi6xoPJ6PTRoAlKFHy9TQQFEMyBJQhGjMyBaAhDUOhB8shDmORa9onDqOxc+olD0EB";
pub const V9_DECK23_CODE: &str = "JlISOH4NFpDC2R0YJKJwf/QkEHEyugYgEDIyOAYYIKBCygMnJPBQyvQhG+KiHgQmJKAA";

/// Spectator match: P0 is Retaim v9 piloting deck24, P1 is Retaim v9 piloting deck23.
/// Both seats use independent Retaim v9 bridge workers bound to their own deck share code.
/// Step one visible action at a time; the GUI can also query P1's Client to preview what our
/// deck23 policy would choose in the exact current state without mutating the live game.
pub struct SpectatorRetaim {
    sides: [DuelSide; 2],
    bridges: [RetaimLease; 2],
    pub current: usize,
    pub winner: Option<usize>,
    pub ended: [bool; 2],
    pub round: u32,
    end_declarer: Option<usize>,
    first: usize,
    pub log: Vec<String>,
    pub actions_count: usize,
    pub game_over: bool,
    max_rounds: u32,
    safety: usize,
}

impl SpectatorRetaim {
    pub fn new(decks: [usize; 2], deck_codes: [&str; 2], max_rounds: u32) -> Result<Self, String> {
        let mut sides = [DuelSide::new_raw(decks[0])?, DuelSide::new_raw(decks[1])?];
        let fresh = std::env::var("RETAIM_BRIDGE_REUSE").ok().as_deref() != Some("1");
        let mut bridges = if fresh {
            [
                RetaimLease::acquire_fresh_v9(0, deck_codes[0])?,
                RetaimLease::acquire_fresh_v9(1, deck_codes[1])?,
            ]
        } else {
            [
                RetaimLease::acquire_v9(0, deck_codes[0])?,
                RetaimLease::acquire_v9(1, deck_codes[1])?,
            ]
        };
        let mut log = vec![format!("V9 SPECTATOR — P0 deck {} vs P1 deck {}", decks[0], decks[1])];
        init_two_v9_sides(&mut sides, &mut bridges, &mut log, true)?;
        for s in &mut sides {
            s.client.set_log_enabled(true);
            s.client.set_history_enabled(false);
        }
        let mut slf = Self {
            sides,
            bridges,
            current: 0,
            winner: None,
            ended: [false, false],
            round: 1,
            end_declarer: None,
            first: 0,
            log,
            actions_count: 0,
            game_over: false,
            max_rounds: max_rounds.max(1),
            safety: 0,
        };
        slf.sync_both();
        Ok(slf)
    }

    pub fn new_v9_default(max_rounds: u32) -> Result<Self, String> {
        Self::new([24, 23], [V9_DECK24_CODE, V9_DECK23_CODE], max_rounds)
    }

    pub fn state(&self, seat: usize) -> &crate::engine::State { self.sides[seat].client.state() }
    pub fn auras(&self, seat: usize) -> &[Option<String>] { &self.sides[seat].auras }
    pub fn client(&self, seat: usize) -> &Client { &self.sides[seat].client }

    fn sync_both(&mut self) {
        let (a, b) = self.sides.split_at_mut(1);
        ensure_own_active(&mut a[0]); ensure_own_active(&mut b[0]);
        sync_enemy(&mut a[0], &b[0]);
        sync_enemy(&mut b[0], &a[0]);
        sync_enemy_summons(&mut a[0], &b[0]);
        sync_enemy_summons(&mut b[0], &a[0]);
        let s0 = a[0].client.state().player_supports.clone();
        let s1 = b[0].client.state().player_supports.clone();
        a[0].client.game_mut().state.enemy_supports = s1;
        b[0].client.game_mut().state.enemy_supports = s0;
    }

    fn observe_all(&mut self, action: Option<(usize, &RetaimAction)>) {
        let action_json: Option<serde_json::Value> = action.map(|(who, act)| match act {
            RetaimAction::Play { hand_index, name, card_def, .. } => serde_json::json!({
                "actor": who, "kind": "play", "index": hand_index, "card_def": card_def, "name": name
            }),
            RetaimAction::Skill { skill_index, skill_def, name } => serde_json::json!({
                "actor": who, "kind": "skill", "index": skill_index, "skill_def": skill_def, "name": name
            }),
            RetaimAction::Switch { char_index, char_def } => serde_json::json!({
                "actor": who, "kind": "switch", "index": char_index, "char_def": char_def
            }),
            RetaimAction::Tune { hand_index, .. } => serde_json::json!({
                "actor": who, "kind": "tune", "index": hand_index
            }),
            RetaimAction::End => serde_json::json!({ "actor": who, "kind": "end" }),
        });
        for seat in 0..2 {
            let mut stj = state_json(
                [&self.sides[0].client, &self.sides[1].client],
                [self.sides[0].auras.as_slice(), self.sides[1].auras.as_slice()],
                self.ended, self.round, self.current, self.winner, seat,
            );
            if let (Some(obj), Some(aj)) = (stj.as_object_mut(), action_json.as_ref()) {
                obj.insert("observe_action".into(), aj.clone());
            }
            let _ = self.bridges[seat].observe(&stj);
        }
    }

    fn apply_seat_action(&mut self, who: usize, act: &RetaimAction) -> Result<(), String> {
        if matches!(act, RetaimAction::End) {
            self.ended[who] = true;
            if self.end_declarer.is_none() { self.end_declarer = Some(who); }
            self.sides[who].declared_end = true;
            self.log.push(format!("[R{}] P{} dichiara fine turno", self.round, who));
            if !self.ended[1 - who] { self.current = 1 - who; }
            self.sync_both();
            self.observe_all(Some((who, act)));
            return Ok(());
        }
        let round = self.round;
        let mut option_pick: Option<usize> = None;
        if let RetaimAction::Play { hand_index, name, .. } = act {
            if name == "Lost Legacies in the Sand" {
                let outcome = self.sides[who].client.play_hand_interactive(*hand_index);
                if let Ok(crate::client::PlayOutcome::ChooseOption { prompt, options, .. }) = outcome {
                    self.sides[who].client.cancel_choice();
                    let labels: Vec<String> = options.iter().map(|o| format!("{} — {}: {}", o.label, o.title, o.description)).collect();
                    let stj = state_json(
                        [&self.sides[0].client, &self.sides[1].client],
                        [self.sides[0].auras.as_slice(), self.sides[1].auras.as_slice()],
                        self.ended, self.round, who, None, who,
                    );
                    if let Ok(pick) = self.bridges[who].decide_choice_prompt(&stj, &prompt, &labels) {
                        option_pick = Some(pick.min(options.len().saturating_sub(1)));
                    }
                } else {
                    self.sides[who].client.cancel_choice();
                }
            }
        }
        let (actor, opp) = if who == 0 {
            let (a, b) = self.sides.split_at_mut(1); (&mut a[0], &mut b[0])
        } else {
            let (a, b) = self.sides.split_at_mut(1); (&mut b[0], &mut a[0])
        };
        ensure_own_active(actor); sync_enemy(actor, opp); sync_enemy_summons(actor, opp);
        let own_before = own_summon_uids(actor);
        let before = actor.client.state().enemy.hp;
        actor.client.game_mut().state.pending_damage.clear();
        actor.client.game_mut().state.pending_piercing.clear();
        actor.client.game_mut().state.pending_lowest.clear();
        actor.client.game_mut().state.pending_swirl.clear();
        actor.client.game_mut().state.pending_conductive.clear();
        actor.client.game_mut().state.pending_enemy_hand_bottom = 0;
        actor.client.game_mut().state.dice_gained_action = 0;
        opp.client.game_mut().state.dice_gained_action = 0;
        actor.client.game_mut().state.flags.last_action_was_skill = false;
        actor.client.game_mut().state.flags.last_skill_elemental_damage = false;
        let actor_hp_before: Vec<i32> = actor.client.state().characters.iter().map(|c| c.hp).collect();
        let (desc, result, played_card, pass_turn) = execute_action_with_option(&mut actor.client, act, option_pick)?;
        self.actions_count += 1;
        self.log.push(format!("[R{}] P{}: {} — {}", round, who, desc, result));
        resolve_pending_enemy_hand_bottom(actor, opp, true, &mut self.log);
        if propagate(actor, opp, before, true, &mut self.log) { self.winner = Some(who); self.game_over = true; return Ok(()); }
        drain_conductive(actor, opp, true, &mut self.log);
        reconcile_enemy_summons(actor, opp, true, &mut self.log);
        notify_own_new_summons(actor, opp, &own_before);
        if let Some(card) = played_card { trigger_zeitlind(actor, opp, &card, true, &mut self.log); }
        if actor.client.state().flags.last_action_was_skill && actor.client.state().flags.last_skill_elemental_damage {
            opp.client.game_mut().trigger_parametric_progress(1);
        }
        notify_opponent_gambler_for_self_kos(actor, opp, &actor_hp_before, true, &mut self.log);
        process_rather_lose_chains(actor, opp, true, &mut self.log);
        ensure_own_active(actor);
        if !actor.alive() { self.winner = Some(1 - who); self.game_over = true; return Ok(()); }
        if !opp.alive() { self.winner = Some(who); self.game_over = true; return Ok(()); }
        if pass_turn && !self.ended[1 - who] { self.current = 1 - who; }
        self.sync_both();
        self.observe_all(Some((who, act)));
        Ok(())
    }

    fn finish_round(&mut self) -> Result<(), String> {
        let next_first = self.end_declarer.unwrap_or(self.first);
        let order: [usize; 2] = if next_first == 0 { [0, 1] } else { [1, 0] };
        self.log.push(format!("── Fine round {} — End Phase ──", self.round));
        for &s in &order {
            let ai = s;
            let win = {
                let (a, b) = self.sides.split_at_mut(1);
                let (actor, opp) = if ai == 0 { (&mut a[0], &mut b[0]) } else { (&mut b[0], &mut a[0]) };
                resolve_side_end(actor, opp, ai, true, &mut self.log)
            };
            if let Some(w) = win { self.winner = Some(w); self.game_over = true; return Ok(()); }
            let (a, b) = self.sides.split_at_mut(1);
            let (s_side, o_side) = if s == 0 { (&mut a[0], &mut b[0]) } else { (&mut b[0], &mut a[0]) };
            ensure_own_active(s_side);
            sync_enemy(o_side, s_side);
        }
        if !self.sides[0].alive() { self.winner = Some(1); self.game_over = true; return Ok(()); }
        if !self.sides[1].alive() { self.winner = Some(0); self.game_over = true; return Ok(()); }
        for &s in &order {
            let ai = s;
            let (a, b) = self.sides.split_at_mut(1);
            let (actor, opp) = if ai == 0 { (&mut a[0], &mut b[0]) } else { (&mut b[0], &mut a[0]) };
            begin_next_round(actor, opp, true, &mut self.log);
            ensure_own_active(actor);
            sync_enemy(opp, actor);
        }
        self.sides[0].declared_end = false; self.sides[1].declared_end = false;
        self.sides[0].zeitlind_used = 0; self.sides[1].zeitlind_used = 0;
        self.first = next_first;
        self.current = self.first;
        self.ended = [false, false];
        self.end_declarer = None;
        self.round = self.sides[0].client.state().round.max(self.sides[1].client.state().round);
        self.log.push(format!("── Round {} — turno P{} ──", self.round, self.current));
        if self.round > self.max_rounds { self.winner = None; self.game_over = true; }
        self.sync_both();
        self.observe_all(None);
        Ok(())
    }

    /// Advance exactly one visible bot action (or End declaration). Automatic round transitions
    /// (switching turn after an end declaration, End Phase, next round setup) are folded in.
    pub fn step_one(&mut self) -> Result<bool, String> {
        loop {
            if self.game_over || self.winner.is_some() { return Ok(false); }
            self.safety += 1;
            if self.safety > 50000 { self.game_over = true; return Err("troppi step spettatore".into()); }
            self.sync_both();
            if !self.sides[0].alive() { self.winner = Some(1); self.game_over = true; return Ok(true); }
            if !self.sides[1].alive() { self.winner = Some(0); self.game_over = true; return Ok(true); }
            if self.ended[0] && self.ended[1] {
                self.finish_round()?;
                if self.game_over || self.winner.is_some() { return Ok(true); }
                continue;
            }
            if self.ended[self.current] {
                self.current = 1 - self.current;
                continue;
            }
            let who = self.current;
            let round = self.round;
            let acts = legal_actions(&self.sides[who].client);
            if acts.is_empty() {
                self.ended[who] = true;
                if self.end_declarer.is_none() { self.end_declarer = Some(who); }
                self.sides[who].declared_end = true;
                self.log.push(format!("[R{}] P{} dichiara fine turno", round, who));
                if !self.ended[1 - who] { self.current = 1 - who; }
                self.sync_both();
                return Ok(true);
            }
            let acts_json: Vec<serde_json::Value> = acts.iter().map(|a| a.to_json()).collect();
            let stj = state_json(
                [&self.sides[0].client, &self.sides[1].client],
                [self.sides[0].auras.as_slice(), self.sides[1].auras.as_slice()],
                self.ended, round, who, None, who,
            );
            let chosen = match self.bridges[who].decide(&stj, &acts_json) {
                Ok(i) => i.min(acts.len() - 1),
                Err(e) => {
                    let msg = format!("[R{}] Errore bridge v9 P{}: {e}", round, who);
                    self.log.push(msg.clone());
                    self.game_over = true;
                    return Err(msg);
                }
            };
            let act = acts[chosen].clone();
            self.apply_seat_action(who, &act)?;
            return Ok(true);
        }
    }
}

#[derive(Clone, Debug)]
pub struct BridgeBenchResult {
    pub games: usize,
    pub p0_wins: usize,
    pub p1_wins: usize,
    pub draws: usize,
    pub errors: usize,
    pub avg_rounds: f64,
    pub elapsed_ms: f64,
}

/// Batch benchmark of the local Python bridge v9 vs v9, parallel games.
pub fn simulate_v9_bridge_games(games: usize, jobs: usize, max_rounds: u32) -> Result<BridgeBenchResult, String> {
    simulate_v9_bridge_games_opts(games, jobs, max_rounds, [24, 23], [V9_DECK24_CODE, V9_DECK23_CODE])
}

pub fn simulate_v9_bridge_games_opts(games: usize, jobs: usize, max_rounds: u32, decks: [usize; 2], codes: [&'static str; 2]) -> Result<BridgeBenchResult, String> {
    use std::sync::Mutex;
    let start = std::time::Instant::now();
    let jobs = jobs.max(1).min(games.max(1));
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<Result<(Option<usize>, u32), String>>>> = Mutex::new((0..games).map(|_| None).collect());
    {
        let next_ref = &next;
        let results_ref = &results;
        std::thread::scope(|scope| {
            for _ in 0..jobs {
                scope.spawn(move || {
                    loop {
                        let g = next_ref.fetch_add(1, Ordering::Relaxed);
                        if g >= games { break; }
                        let res = (|| -> Result<(Option<usize>, u32), String> {
                            let mut sess = SpectatorRetaim::new(decks, codes, max_rounds)?;
                            let mut guard = 0usize;
                            while !sess.game_over && sess.winner.is_none() {
                                guard += 1;
                                if guard > 20000 { return Err("troppi step".into()); }
                                if !sess.step_one()? { break; }
                            }
                            Ok((sess.winner, sess.round))
                        })();
                        let mut slots = results_ref.lock().unwrap_or_else(|e| e.into_inner());
                        slots[g] = Some(res);
                    }
                });
            }
        });
    }
    let mut p0_wins = 0usize; let mut p1_wins = 0usize; let mut draws = 0usize; let mut errors = 0usize; let mut rounds_sum = 0u64; let mut shown_err = 0usize;
    let mut slots = results.into_inner().unwrap_or_else(|e| e.into_inner());
    for slot in slots.iter_mut() {
        match slot.take() {
            Some(Ok((Some(0), r))) => { p0_wins += 1; rounds_sum += r as u64; }
            Some(Ok((Some(1), r))) => { p1_wins += 1; rounds_sum += r as u64; }
            Some(Ok((None, r))) => { draws += 1; rounds_sum += r as u64; }
            Some(Ok((Some(_), _))) => { errors += 1; }
            Some(Err(e)) => { errors += 1; if shown_err < 5 { shown_err += 1; eprintln!("bridge bench game err: {e}"); } }
            None => { errors += 1; }
        }
    }
    let n = (p0_wins + p1_wins + draws).max(1) as f64;
    Ok(BridgeBenchResult {
        games, p0_wins, p1_wins, draws, errors,
        avg_rounds: rounds_sum as f64 / n,
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
    })
}

pub fn simulate_duel(programs: [&PolicyProgram; 2], decks: [usize; 2], games: usize, max_rounds: u32, trace: bool) -> Result<DuelSimResult, String> {
    let start = std::time::Instant::now();
    let mut wins = [0usize; 2];
    let mut wins_by_first = [[0usize; 2]; 2];
    let mut draws_by_first = [0usize; 2];
    let mut draws = 0usize;
    let mut failures = 0usize;
    let mut rounds_sum = 0u64;
    let mut hp_sum = [0i64; 2];
    let mut first_result: Option<DuelRun> = None;
    let mut last_result: Option<DuelRun> = None;
    for g in 0..games {
        let want_trace = trace && (g == 0 || g + 1 == games);
        let first_idx = g % 2;
        let opts = DuelOptions { max_rounds, trace: want_trace, first: first_idx };
        match run_duel_game(programs, decks, &opts) {
            Ok(run) => {
                match run.winner {
                    Some(0) => { wins[0] += 1; wins_by_first[first_idx][0] += 1; }
                    Some(1) => { wins[1] += 1; wins_by_first[first_idx][1] += 1; }
                    _ => { draws += 1; draws_by_first[first_idx] += 1; }
                }
                rounds_sum += run.rounds as u64;
                hp_sum[0] += run.hp[0] as i64; hp_sum[1] += run.hp[1] as i64;
                if g == 0 { first_result = Some(run.clone()); }
                last_result = Some(run);
            }
            Err(e) => { failures += 1; if failures <= 3 { eprintln!("duel game {g} errore: {e}"); } }
        }
    }
    let n = games.max(1) as f64;
    Ok(DuelSimResult {
        games, wins, wins_by_first, draws_by_first, draws, failures,
        avg_rounds: rounds_sum as f64 / n,
        avg_hp: [hp_sum[0] as f64 / n, hp_sum[1] as f64 / n],
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
        first_result, last_result,
    })
}

/// Batch policy-vs-Retaim simulations using `jobs` worker threads. Each thread keeps/reuses a
/// pooled Python bridge + `retaim-ai bot` worker (the pool spawns at most one worker per concurrent
/// thread, never per game), so thousands of games reuse the same persistent processes.
pub fn simulate_duel_vs_retaim_jobs(
    programs: [&PolicyProgram; 2],
    decks: [usize; 2],
    games: usize,
    max_rounds: u32,
    trace: bool,
    bot_seat: usize,
    jobs: usize,
) -> Result<DuelSimResult, String> {
    let start = std::time::Instant::now();
    if games == 0 {
        return Ok(DuelSimResult {
            games: 0, wins: [0, 0], wins_by_first: [[0, 0], [0, 0]], draws_by_first: [0, 0],
            draws: 0, failures: 0, avg_rounds: 0.0, avg_hp: [0.0, 0.0], elapsed_ms: 0.0,
            first_result: None, last_result: None,
        });
    }
    let jobs = jobs.max(1).min(games);
    let next = AtomicUsize::new(0);
    let results: std::sync::Mutex<Vec<Option<Result<DuelRun, String>>>> =
        std::sync::Mutex::new((0..games).map(|_| None).collect());
    {
        let next_ref = &next;
        let results_ref = &results;
        std::thread::scope(|scope| {
            for _ in 0..jobs {
                scope.spawn(move || {
                    loop {
                        let g = next_ref.fetch_add(1, Ordering::Relaxed);
                        if g >= games { break; }
                        let want_trace = trace && (g == 0 || g + 1 == games);
                        let opts = DuelOptions { max_rounds, trace: want_trace, first: g % 2 };
                        let r = run_duel_vs_retaim(programs, decks, &opts, bot_seat);
                        let mut slots = results_ref.lock().unwrap_or_else(|e| e.into_inner());
                        slots[g] = Some(r);
                    }
                });
            }
        });
    }
    let mut wins = [0usize; 2];
    let mut wins_by_first = [[0usize; 2]; 2];
    let mut draws_by_first = [0usize; 2];
    let mut draws = 0usize;
    let mut failures = 0usize;
    let mut rounds_sum = 0u64;
    let mut hp_sum = [0i64; 2];
    let mut first_result: Option<DuelRun> = None;
    let mut last_result: Option<DuelRun> = None;
    let mut slots = results.into_inner().unwrap_or_else(|e| e.into_inner());
    for g in 0..games {
        let first_idx = g % 2;
        match slots[g].take() {
            Some(Ok(run)) => {
                match run.winner {
                    Some(0) => { wins[0] += 1; wins_by_first[first_idx][0] += 1; }
                    Some(1) => { wins[1] += 1; wins_by_first[first_idx][1] += 1; }
                    _ => { draws += 1; draws_by_first[first_idx] += 1; }
                }
                rounds_sum += run.rounds as u64;
                hp_sum[0] += run.hp[0] as i64; hp_sum[1] += run.hp[1] as i64;
                if g == 0 { first_result = Some(run.clone()); }
                if g + 1 == games { last_result = Some(run); }
            }
            Some(Err(e)) => { failures += 1; if failures <= 3 { eprintln!("duel Retaim game {g} errore: {e}"); } }
            None => { failures += 1; if failures <= 3 { eprintln!("duel Retaim game {g}: risultato mancante"); } }
        }
    }
    let n = games.max(1) as f64;
    Ok(DuelSimResult {
        games, wins, wins_by_first, draws_by_first, draws, failures,
        avg_rounds: rounds_sum as f64 / n,
        avg_hp: [hp_sum[0] as f64 / n, hp_sum[1] as f64 / n],
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
        first_result, last_result,
    })
}

/// Single-worker wrapper for backwards compatibility.
pub fn simulate_duel_vs_retaim(
    programs: [&PolicyProgram; 2],
    decks: [usize; 2],
    games: usize,
    max_rounds: u32,
    trace: bool,
    bot_seat: usize,
) -> Result<DuelSimResult, String> {
    simulate_duel_vs_retaim_jobs(programs, decks, games, max_rounds, trace, bot_seat, 1)
}

/// Deterministic self-tests for cross-side duel rules (Zeitlind, Rather Lose, shields/piercing/Lotus/Swirl,
/// summon mirroring, Conductive, Gambler single trigger). Called by `--self-test`.
pub fn duel_mechanics_self_tests() -> Vec<(String, bool)> {
    use crate::engine::{DmgSource, Summon};
    use crate::policy::{PolicyProgram, Stage, TargetSel};
    let empty_prog = PolicyProgram {
        name: "duel-test".into(), deck_query: None, max_rounds: 10, max_actions_per_turn: 10,
        reset_flags_each_round: false, initial_state: "inizio".into(), mulligan_keep_ids: None, mulligan_keep_rules: vec![], start_active: TargetSel::Index(0),
        flag_names: vec![], stages: vec![Stage { name: "s".into(), rules: vec![] }], start_stage: 0,
    };
    let mut out: Vec<(String, bool)> = vec![];
    let mut check = |name: &str, ok: bool| out.push((name.to_string(), ok));
    let mk = |deck_idx: usize| DuelSide::new(&empty_prog, deck_idx).unwrap();

    // 1) Zeitlind checks the owner's initial deck, 2 uses per copy per round, consumes usage even at full HP.
    {
        let mut a = mk(19); // Varka side owns Zeitlind
        let b = mk(8); // Linnea side plays cards
        a.client.game_mut().state.player_supports.clear();
        a.client.game_mut().state.characters.iter_mut().for_each(|c| c.hp = c.max_hp);
        let vi = a.client.state().characters.iter().position(|c| c.name == "Varka").unwrap();
        a.client.game_mut().state.characters[vi].hp = 5;
        a.client.game_mut().state.player_supports.push(crate::engine::Support { id: "322035".into(), name: "Zeitlind".into(), usage: None, max_usage: None, discount_available: true, clues: 0 });
        let mut log = vec![];
        trigger_zeitlind(&b, &mut a, "Master Adventurer", false, &mut log);
        let h1 = a.client.state().characters[vi].hp;
        trigger_zeitlind(&b, &mut a, "Master Adventurer", false, &mut log);
        let h2 = a.client.state().characters[vi].hp;
        trigger_zeitlind(&b, &mut a, "Master Adventurer", false, &mut log);
        let h3 = a.client.state().characters[vi].hp;
        let zclue = |side: &DuelSide| side.client.state().player_supports.iter().find(|s| s.name == "Zeitlind").map(|s| s.clues).unwrap_or(0);
        let uses_cap = zclue(&a) == 2;
        // card in owner's initial deck (Strategize) never triggers Zeitlind, even at full HP
        a.client.game_mut().state.player_supports.iter_mut().for_each(|s| s.clues = 0);
        a.client.game_mut().state.characters[vi].hp = a.client.state().characters[vi].max_hp;
        let full_before = zclue(&a);
        trigger_zeitlind(&b, &mut a, "Strategize", false, &mut log);
        let in_deck_no = zclue(&a) == full_before;
        trigger_zeitlind(&b, &mut a, "Master Adventurer", false, &mut log);
        let full_consumed = zclue(&a) == 1;
        check("Duel Zeitlind: owner initial deck condition, heal most injured, cap copies*2, usage consumed at full HP",
            h1 == 6 && h2 == 7 && h3 == 7 && uses_cap && in_deck_no && full_consumed);
    }

    // 2) I'd Rather Lose Money Myself: Omni before owner declared end, Shield after; usage 3 per card.
    {
        let mut a = mk(19);
        let b = mk(8);
        let mut log = vec![];
        a.client.game_mut().state.dice.clear();
        a.client.game_mut().state.flags.rather_lose_uses = 3;
        a.client.game_mut().state.player_shield = 0;
        a.declared_end = false;
        trigger_rather_lose(&b, &mut a, 2, false, &mut log);
        let omni2 = a.client.state().dice.iter().filter(|d| *d == "Omni").count() == 2 && a.client.state().flags.rather_lose_uses == 1;
        a.declared_end = true;
        trigger_rather_lose(&b, &mut a, 2, false, &mut log);
        let shield1 = a.client.state().player_shield == 1 && a.client.state().flags.rather_lose_uses == 0 && a.client.state().dice.len() == 2;
        check("Duel Rather Lose: creates Omni before end, Shield after end, clamps to remaining uses",
            omni2 && shield1);
    }

    // 3) propagate: shields vs Piercing, Lotus before shield, lowest-HP Piercing, Swirl standby, Revelry on incoming damage.
    {
        let mut a = mk(19);
        let mut b = mk(8);
        let mut log = vec![];
        let active = b.client.state().active;
        // normal hit vs shield
        b.client.game_mut().state.player_shield = 2;
        b.client.game_mut().state.characters[active].hp = 10;
        b.client.game_mut().state.characters[active].statuses.clear();
        a.client.game_mut().state.pending_damage = vec![3];
        a.client.game_mut().state.pending_piercing = vec![false];
        a.client.game_mut().state.pending_lowest = vec![false];
        a.client.game_mut().state.pending_swirl.clear();
        propagate(&mut a, &mut b, 10, false, &mut log);
        let shield_hit = b.client.state().characters[active].hp == 9 && b.client.state().player_shield == 0;
        // Lotus reduces 5 -> 2, then shield 2 absorbs all -> HP unchanged, both consumed
        b.client.game_mut().state.player_shield = 2;
        b.client.game_mut().state.characters[active].hp = 9;
        b.client.game_mut().state.characters[active].statuses.insert("lotus_crisp".into(), 1);
        a.client.game_mut().state.pending_damage = vec![5];
        a.client.game_mut().state.pending_piercing = vec![false];
        a.client.game_mut().state.pending_lowest = vec![false];
        propagate(&mut a, &mut b, 9, false, &mut log);
        let lotus_order = b.client.state().characters[active].hp == 9 && b.client.state().player_shield == 0
            && !b.client.state().characters[active].statuses.contains_key("lotus_crisp");
        // Piercing lowest-HP ignores active shield and KOs lowest standby
        b.client.game_mut().state.player_shield = 2;
        b.client.game_mut().state.characters[active].hp = 9;
        let low_idx = (0..b.client.state().characters.len()).find(|&i| i != active).unwrap();
        for i in 0..b.client.state().characters.len() {
            let hp = if i == low_idx { 2 } else { 10 };
            b.client.game_mut().state.characters[i].hp = hp;
        }
        let active_before = b.client.state().active;
        a.client.game_mut().state.pending_damage = vec![3];
        a.client.game_mut().state.pending_piercing = vec![true];
        a.client.game_mut().state.pending_lowest = vec![true];
        propagate(&mut a, &mut b, 10, false, &mut log);
        let lowest_ko = b.client.state().characters[low_idx].hp == 0
            && b.client.state().characters[active_before].hp == 10
            && b.client.state().player_shield == 2;
        // Swirl standby 1 elemental to all chars except original target
        b.client.game_mut().state.player_shield = 0;
        for i in 0..b.client.state().characters.len() { b.client.game_mut().state.characters[i].hp = 10; }
        let act = b.client.state().active;
        a.client.game_mut().state.pending_damage = vec![2];
        a.client.game_mut().state.pending_piercing = vec![false];
        a.client.game_mut().state.pending_lowest = vec![false];
        a.client.game_mut().state.pending_swirl = vec![("Hydro".into(), 1)];
        propagate(&mut a, &mut b, 10, false, &mut log);
        let swirl_ok = b.client.state().characters[act].hp == 8
            && (0..b.client.state().characters.len()).filter(|&i| i != act).all(|i| b.client.state().characters[i].hp == 9);
        // Incoming damage on active Furina stacks Universal Revelry even if reduced to 0 by Lotus
        let fi = b.client.state().characters.iter().position(|c| c.name == "Furina").unwrap();
        b.client.game_mut().state.active = fi;
        b.client.game_mut().state.characters[fi].hp = 10;
        b.client.game_mut().state.characters[fi].statuses.insert("lotus_crisp".into(), 1);
        b.client.game_mut().state.flags.revelry_duration = 2;
        b.client.game_mut().state.flags.revelry_stacks = 0;
        a.client.game_mut().state.pending_damage = vec![2];
        a.client.game_mut().state.pending_piercing = vec![false];
        a.client.game_mut().state.pending_lowest = vec![false];
        propagate(&mut a, &mut b, 10, false, &mut log);
        let revelry_ok = b.client.state().flags.revelry_stacks == 1 && b.client.state().characters[fi].hp == 10;
        check("Duel damage pipeline: shield, Lotus-before-shield, Piercing lowest HP ignores shield, Swirl standby, Revelry on 0-dmg event",
            shield_hit && lotus_order && lowest_ko && swirl_ok && revelry_ok);
    }

    // 4) Summon mirroring: capture reduces opponent's real summon; actor-created enemy Toy Guard becomes opponent's own Toy Guard.
    {
        let mut a = mk(19);
        let mut b = mk(8);
        let mut log = vec![];
        b.client.game_mut().state.player_summons.clear();
        b.client.game_mut().state.player_summons.push(Summon { uid: 100, kind: "thundercloud".into(), name: "Thundercloud".into(), usage: 2, ferocity: 0, extra_dmg: 2, dmg_stacks: 0 });
        sync_enemy_summons(&mut a, &b);
        let mirror_tagged = a.client.state().enemy_summons.len() == 1 && (a.client.state().enemy_summons[0].uid & MIRROR_UID_BIT) != 0;
        a.client.game_mut().state.enemy_summons[0].usage = 1;
        reconcile_enemy_summons(&mut a, &mut b, false, &mut log);
        let reduced = b.client.state().player_summons.len() == 1 && b.client.state().player_summons[0].usage == 1 && b.client.state().player_summons[0].uid == 100;
        a.client.game_mut().state.enemy_summons.push(Summon { uid: 777, kind: "enemy_toy".into(), name: "Toy Guard".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        reconcile_enemy_summons(&mut a, &mut b, false, &mut log);
        let transferred = b.client.state().player_summons.iter().any(|s| s.kind == "toyguard" && s.usage == 2)
            && b.client.state().player_summons.iter().all(|s| s.kind != "enemy_toy")
            && a.client.state().enemy_summons.iter().any(|s| s.kind == "toyguard" && (s.uid & MIRROR_UID_BIT) != 0);
        // remove mirrored Thundercloud (as Capture would)
        a.client.game_mut().state.enemy_summons.retain(|s| s.kind != "thundercloud");
        reconcile_enemy_summons(&mut a, &mut b, false, &mut log);
        let removed = b.client.state().player_summons.len() == 1 && b.client.state().player_summons[0].kind == "toyguard";
        check("Duel summon sync: mirror uids, capture usage writeback, enemy Toy Guard -> own toyguard, removal sync",
            mirror_tagged && reduced && transferred && removed);
    }

    // 5) Conductive request applies random hand cards on the opponent.
    {
        let mut a = mk(19);
        let mut b = mk(8);
        let mut log = vec![];
        b.client.game_mut().state.hand.clear();
        for _ in 0..4 {
            b.client.game_mut().state.hand.push(crate::engine::CardInst { id: "332004".into(), cr: 0, emp: 0, cond: 0 });
        }
        a.client.game_mut().state.pending_conductive = vec![1, 3];
        drain_conductive(&mut a, &mut b, false, &mut log);
        let cond_cards = b.client.state().hand.iter().filter(|e| e.cond > 0).count();
        let layers: i32 = b.client.state().hand.iter().map(|e| e.cond).sum();
        check("Duel Conductive drain: 1+3 layers distributed across hand cards", cond_cards >= 1 && layers == 4);
    }

    // 6) Gambler's Earrings triggers once in duel on KO (engine KO reward suppressed in duel_mode).
    {
        let mut a = mk(19);
        let mut b = mk(8);
        let mut log = vec![];
        let vi = a.client.state().characters.iter().position(|c| c.name == "Varka").unwrap();
        a.client.game_mut().state.active = vi;
        a.client.game_mut().state.characters[vi].equipment.artifact = Some("312004".into());
        a.client.game_mut().state.characters[vi].statuses.remove("gambler_uses");
        a.client.game_mut().state.dice.clear();
        let bi = b.client.state().active;
        b.client.game_mut().state.characters[bi].hp = 1;
        b.client.game_mut().state.player_shield = 0;
        b.client.game_mut().state.characters[bi].statuses.clear();
        for i in 0..b.client.state().characters.len() { if i != bi { b.client.game_mut().state.characters[i].hp = b.client.state().characters[i].max_hp; } }
        a.client.game_mut().state.enemy.hp = 1;
        a.client.game_mut().state.enemy.aura = None;
        a.client.game_mut().state.pending_damage.clear();
        a.client.game_mut().state.pending_piercing.clear();
        a.client.game_mut().state.pending_lowest.clear();
        let _ = a.client.game_mut().damage_enemy(1, "Physical", DmgSource::Character { char_idx: vi, normal: true }, crate::engine::DamageOpts::character(true));
        let no_engine_reward = a.client.state().dice.is_empty() && a.client.state().characters[vi].statuses.get("gambler_uses").copied().unwrap_or(0) == 0;
        propagate(&mut a, &mut b, 1, false, &mut log);
        let one_reward = a.client.state().dice.iter().filter(|d| *d == "Omni").count() == 2
            && a.client.state().characters[vi].statuses.get("gambler_uses").copied().unwrap_or(0) == 1
            && b.client.state().characters[bi].hp == 0;
        check("Duel Gambler's Earrings: single +2 Omni trigger on KO (no engine double reward)", no_engine_reward && one_reward);
    }

    out
}
