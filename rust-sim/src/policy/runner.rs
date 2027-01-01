use super::*;
use crate::client::{Client, PlayOutcome};
use crate::engine::Phase;

pub struct GameRun {
    pub damage: i32,
    pub ma_r1: bool,
    pub actions: usize,
    pub trace: Vec<String>,
}

fn resolve_character(client: &Client, sel: &TargetSel, default_active: bool) -> Option<usize> {
    let st = client.state();
    match sel {
        TargetSel::Best => {
            if default_active { Some(st.active) }
            else { (0..st.characters.len()).find(|&i| i != st.active).or(Some(st.active)) }
        }
        TargetSel::Active => Some(st.active),
        TargetSel::Index(i) => if *i < st.characters.len() { Some(*i) } else { None },
        TargetSel::Name(n) => st.characters.iter().position(|c| c.name.to_lowercase().contains(&n.to_lowercase())),
    }
}

fn metric(client: &Client, m: &Metric) -> i32 {
    let st = client.state();
    match m {
        Metric::Round => st.round as i32,
        Metric::HandSize => st.hand.len() as i32,
        Metric::DeckSize => st.deck.len() as i32,
        Metric::DiscardSize => st.discard.len() as i32,
        Metric::TotalDice => st.dice.len() as i32,
        Metric::DiceElement(el) => st.dice.iter().filter(|d| d.eq_ignore_ascii_case(el)).count() as i32,
        Metric::SummonCount => st.player_summons.len() as i32,
        Metric::SummonUsage(q) => st.player_summons.iter().find(|s| s.name.to_lowercase().contains(&q.to_lowercase()) || s.kind.to_lowercase().contains(&q.to_lowercase())).map(|s| s.usage).unwrap_or(0),
        Metric::HandCount(id) => st.hand.iter().filter(|e| &e.id == id).count() as i32,
        Metric::LinneaTalentsFound => {
            let is_ma = |id: &str| client.data().card(id).map(|c| c.name == "Master Adventurer").unwrap_or(false);
            let in_hand = st.hand.iter().filter(|e| is_ma(&e.id)).count() as i32;
            let in_discard = st.discard.iter().filter(|e| is_ma(&e.id)).count() as i32;
            let equipped: i32 = st.characters.iter().map(|c| c.equipment.talent.iter().filter(|id| is_ma(id)).count() as i32).sum();
            in_hand + in_discard + equipped.max(st.ma_equip_events)
        },
        Metric::EnemySummonCount => st.enemy_summons.len() as i32,
        Metric::SupportCount => st.player_supports.len() as i32,
        Metric::EnemySupportCount => st.enemy_supports.len() as i32,
        Metric::ActiveEnergy => st.characters.get(st.active).map(|c| c.energy).unwrap_or(0),
        Metric::ActiveHp => st.characters.get(st.active).map(|c| c.hp).unwrap_or(0),
        Metric::EnemyHp => st.enemy.hp,
        Metric::FightingSpirit => st.characters.iter().find(|c| c.name == "Mavuika").map(|c| c.fighting_spirit).unwrap_or(0),
        Metric::BoarOmni => st.flags.boar_omni_gained,
        Metric::ActiveDice => {
            let el = st.characters.get(st.active).map(|c| c.element.as_str()).unwrap_or("");
            st.dice.iter().filter(|d| *d == "Omni" || d.eq_ignore_ascii_case(el)).count() as i32
        }
        Metric::CharHp(q) => st.characters.iter().find(|c| c.name.to_lowercase().contains(&q.to_lowercase())).map(|c| c.hp.max(0)).unwrap_or(0),
        Metric::CharEnergy(q) => st.characters.iter().find(|c| c.name.to_lowercase().contains(&q.to_lowercase())).map(|c| c.energy).unwrap_or(0),
        Metric::AllyTotalHp => st.characters.iter().filter(|c| c.hp > 0).map(|c| c.hp).sum(),
        Metric::AllyLowestHp => st.characters.iter().filter(|c| c.hp > 0).map(|c| c.hp).min().unwrap_or(0),
        Metric::AllyAlive => st.characters.iter().filter(|c| c.hp > 0).count() as i32,
        Metric::EnemyTotalHp => if st.enemy_team_hp.is_empty() { st.enemy.hp } else { st.enemy_team_hp.iter().filter(|h| **h > 0).sum() },
        Metric::EnemyLowestHp => if st.enemy_team_hp.is_empty() { st.enemy.hp } else { st.enemy_team_hp.iter().filter(|h| **h > 0).copied().min().unwrap_or(0) },
        Metric::EnemyAlive => if st.enemy_team_hp.is_empty() { if st.enemy.hp > 0 { 1 } else { 0 } } else { st.enemy_team_hp.iter().filter(|h| **h > 0).count() as i32 },
    }
}

fn ma_equipped(client: &Client) -> bool {
    let data = client.data();
    client.state().characters.iter().any(|c| c.name == "Linnea" && c.equipment.talent.iter().any(|id| data.card(id).map(|x| x.name == "Master Adventurer").unwrap_or(false)))
}

fn has_free_switch(client: &Client) -> bool {
    let st = client.state();
    let solar = st.characters.iter().any(|c| c.equipment.artifact.as_deref().map(|id| client.data().card(id).map(|c| c.name == "Solar Isotoma").unwrap_or(false)).unwrap_or(false));
    st.free_switch > 0 || st.efficient_switch > 0 || solar
}

fn can_switch_now(client: &Client) -> bool {
    if client.prepared_skill_name().is_some() { return false; }
    let st = client.state();
    (0..st.characters.len()).any(|i| i != st.active && st.characters[i].hp > 0)
        && (has_free_switch(client) || !st.dice.is_empty())
}

fn leaves_switch_for_linnea(client: &Client, cost_dice: i32) -> bool {
    let st = client.state();
    let active_linnea = st.characters.get(st.active).map(|c| c.name == "Linnea").unwrap_or(false);
    if !active_linnea { return true; }
    if !can_switch_now(client) { return true; }
    if has_free_switch(client) { return true; }
    (st.dice.len() as i32) - cost_dice >= 1
}

fn eval_expr(client: &Client, expr: &Expr) -> i32 {
    match expr {
        Expr::Const(n) => *n,
        Expr::Metric(m) => metric(client, m),
        Expr::Add(a, b) => eval_expr(client, a) + eval_expr(client, b),
        Expr::Sub(a, b) => eval_expr(client, a) - eval_expr(client, b),
    }
}


fn simulate_fierce_damage(client: &Client, friendly_on_fierce: bool) -> i32 {
    let mut g = client.game().clone();
    g.set_log_enabled(false);
    let hp0 = 999_999i32;
    g.state.enemy.hp = hp0;
    g.state.enemy.max_hp = hp0.max(g.state.enemy.max_hp);
    g.state.enemy_team_hp.clear();
    if friendly_on_fierce {
        let Some(uid) = g.state.player_summons.iter().find(|s| s.kind == "fierce" && s.usage > 0).map(|s| s.uid) else { return 0; };
        if let Some(s) = g.state.player_summons.iter_mut().find(|s| s.uid == uid) { s.usage += 1; }
        let mut res = vec![];
        g.trigger_summon_uid(uid, &mut res);
    } else {
        if g.state.player_summons.len() >= 4 { return 0; }
        let uid = g.add_summon("fierce", "Fierce Companion", 1);
        if uid == 0 { return 0; }
        let _ = g.resolve_end_phase_effects();
    }
    hp0 - g.state.enemy.hp
}


fn normal_attack_lethal(client: &Client) -> bool {
    let st = client.state();
    if st.phase != Phase::Action || st.enemy.hp <= 0 { return false; }
    let Some(ch) = st.characters.get(st.active) else { return false; };
    let Some(card) = client.data().card(&ch.id) else { return false; };
    let Some((idx, _)) = card.skills.iter().enumerate().find(|(_, sk)| sk.kind.contains("Normal Attack")) else { return false; };
    if !client.can_use_skill_index(idx) { return false; }
    let mut g = client.game().clone();
    g.set_log_enabled(false);
    let hp0 = 999_999i32;
    g.state.enemy.hp = hp0;
    g.state.enemy.max_hp = hp0.max(g.state.enemy.max_hp);
    g.state.enemy_team_hp.clear();
    if g.use_skill(idx).is_err() { return false; }
    let dmg = hp0 - g.state.enemy.hp;
    dmg >= st.enemy.hp
}

fn eval_cond(client: &Client, cond: &Cond, flags: &[bool], state: &str) -> bool {
    match cond {
        Cond::True => true,
        Cond::False => false,
        Cond::Not(c) => !eval_cond(client, c, flags, state),
        Cond::And(a, b) => eval_cond(client, a, flags, state) && eval_cond(client, b, flags, state),
        Cond::Or(a, b) => eval_cond(client, a, flags, state) || eval_cond(client, b, flags, state),
        Cond::StateEq(v) => state == v,
        Cond::Cmp(m, op, rhs) => {
            let lhs = metric(client, m);
            let rhs = eval_expr(client, rhs);
            match op { CmpOp::Lt => lhs < rhs, CmpOp::Le => lhs <= rhs, CmpOp::Gt => lhs > rhs, CmpOp::Ge => lhs >= rhs, CmpOp::Eq => lhs == rhs, CmpOp::Ne => lhs != rhs }
        }
        Cond::Pred(p) => match p {
            Pred::HandHas(id) => client.state().hand.iter().any(|e| &e.id == id),
            Pred::CanPlay(id) => client.state().hand.iter().enumerate().any(|(i, e)| &e.id == id && client.can_play_hand_index(i)),
            Pred::CanPlayKeepSwitch(id) => client.state().hand.iter().enumerate().any(|(i, e)| {
                if &e.id != id || !client.can_play_hand_index(i) { return false; }
                let Some(card) = client.data().card(&e.id) else { return false; };
                let cost = if card.is_action() { client.game().effective_cost(card, e) } else { card.cost.clone() };
                let need = crate::engine::Game::cost_dice_total(&cost);
                leaves_switch_for_linnea(client, need)
            }),
            Pred::CanSkill(q) => {
                let st = client.state(); let Some(ch) = st.characters.get(st.active) else { return false; };
                let Some(card) = client.data().card(&ch.id) else { return false; };
                card.skills.iter().enumerate().any(|(i, s)| s.name.to_lowercase().contains(&q.to_lowercase()) && client.can_use_skill_index(i))
            }
            Pred::CanSkillKeepSwitch(q) => {
                let st = client.state(); let Some(ch) = st.characters.get(st.active) else { return false; };
                let Some(card) = client.data().card(&ch.id) else { return false; };
                card.skills.iter().enumerate().any(|(i, s)| {
                    if !s.name.to_lowercase().contains(&q.to_lowercase()) || !client.can_use_skill_index(i) { return false; }
                    let ctx = client.game().compute_skill_cost(s, card);
                    let need = crate::engine::Game::cost_dice_total(&ctx.cost);
                    leaves_switch_for_linnea(client, need)
                })
            }
            Pred::CanSkillFor(ch, q) => client.can_use_skill_for_character(ch, q),
            Pred::CanSwitchCastTuned(ch, q) => client.can_switch_and_cast_tuned(ch, q),
            Pred::ActiveIs(n) => client.state().characters.get(client.state().active).map(|c| c.name.to_lowercase().contains(&n.to_lowercase())).unwrap_or(false),
            Pred::MaEquipped => ma_equipped(client),
            Pred::MaDiscountAvailable => ma_equipped(client) && !client.state().ma_discount_used,
            Pred::HasSummon(q) => client.state().player_summons.iter().any(|s| match q { Some(x) => s.name.to_lowercase().contains(&x.to_lowercase()) || s.kind.to_lowercase().contains(&x.to_lowercase()), None => true }),
            Pred::EnemyHasSummon(q) => client.state().enemy_summons.iter().any(|s| match q { Some(x) => s.name.to_lowercase().contains(&x.to_lowercase()) || s.kind.to_lowercase().contains(&x.to_lowercase()), None => true }),
            Pred::HasSupport(q) => client.state().player_supports.iter().any(|s| s.name.to_lowercase().contains(&q.to_lowercase())),
            Pred::CanTune => client.prepared_skill_name().is_none() && !client.state().hand.is_empty() && !client.state().dice.is_empty() && client.state().phase == Phase::Action,
            Pred::CanTuneUseful => {
                if client.prepared_skill_name().is_some() { return false; }
                let st = client.state();
                if st.hand.is_empty() || st.dice.is_empty() || st.phase != Phase::Action { return false; }
                let active_el = st.characters.get(st.active).map(|c| c.element.clone()).unwrap_or_default();
                st.dice.iter().any(|d| d != "Omni" && !d.eq_ignore_ascii_case(&active_el))
            }
            Pred::ArcaneUsed => client.state().arcane_used,
            Pred::LinneaHasRings => {
                let st = client.state();
                st.characters.iter().any(|c| c.name == "Linnea" && c.equipment.artifact.as_deref().and_then(|id| client.data().card(id)).map(|x| x.name == "Flowing Rings").unwrap_or(false))
            }
            Pred::LinneaHasArtifact => {
                let st = client.state();
                st.characters.iter().any(|c| c.name == "Linnea" && c.equipment.artifact.is_some())
            }
            Pred::AnyArtifactEquipped => client.state().characters.iter().any(|c| c.equipment.artifact.is_some()),
            Pred::AnyWeaponEquipped => client.state().characters.iter().any(|c| c.equipment.weapon.is_some()),
            Pred::ShadowEquipped => client.state().characters.iter().any(|c| c.equipment.artifact.as_ref().and_then(|id| client.data().card(id)).map(|cd| cd.name == "Shadow of the Sand King").unwrap_or(false)),
            Pred::HasArtifact(q) => {
                let st = client.state();
                st.characters.get(st.active).and_then(|c| c.equipment.artifact.as_ref()).and_then(|id| client.data().card(id)).map(|cd| cd.name.to_lowercase().contains(&q.to_lowercase())).unwrap_or(false)
            }
            Pred::ActiveStatus(q) => {
                let st = client.state();
                st.characters.get(st.active).map(|c| c.statuses.keys().any(|k| k.to_lowercase().contains(&q.to_lowercase()) && c.statuses.get(k).copied().unwrap_or(0) > 0)).unwrap_or(false)
            }
            Pred::HpGe(a, b) => {
                let hp = |q: &str| client.state().characters.iter().find(|c| c.name.to_lowercase().contains(&q.to_lowercase())).map(|c| c.hp.max(0)).unwrap_or(0);
                let ha = hp(a); ha > 0 && ha >= hp(b)
            }
            Pred::HpGeActive(a) => {
                let st = client.state();
                let ha = st.characters.iter().find(|c| c.name.to_lowercase().contains(&a.to_lowercase())).map(|c| c.hp.max(0)).unwrap_or(0);
                let act = st.characters.get(st.active).map(|c| c.hp.max(0)).unwrap_or(0);
                ha > 0 && ha >= act
            }
            Pred::HandHasCr => client.state().hand.iter().any(|e| e.cr > 0),
            Pred::HandHasEmp => client.state().hand.iter().any(|e| e.emp > 0),
            Pred::HandHasCostly => client.state().hand.iter().any(|e| client.effective_cost_parts(e).iter().filter(|p| p.count > 0 && p.kind != "energy" && p.kind != "arcane" && p.kind != "special_energy").map(|p| p.count).sum::<i32>() >= 1),
            Pred::LyneyHasGladiator => {
                let st = client.state();
                st.characters.iter().any(|c| c.name == "Lyney" && c.equipment.artifact.as_deref().and_then(|id| client.data().card(id)).map(|x| x.name == "Gladiator's Triumphus").unwrap_or(false))
            }
            Pred::DiceSameOffColor => {
                let st = client.state();
                ["Cryo","Pyro","Electro","Anemo","Dendro"].iter().any(|el| st.dice.iter().filter(|d| d.eq_ignore_ascii_case(el)).count() >= 3)
            }
            Pred::CanSwitch => can_switch_now(client),
            Pred::FreeSwitch => has_free_switch(client),
            Pred::LyresongDiscount => client.state().flags.lyresong_discount > 0,
            Pred::EnemyAura(el) => client.state().enemy.aura.as_deref().map(|a| a.to_lowercase().contains(&el.to_lowercase())).unwrap_or(false),
            Pred::FellSummonLethal => {
                let hp = client.state().enemy.hp;
                hp > 0 && (1 + client.state().flags.fell_summon_discards.min(4)) > hp
            }
            Pred::FellDamageGe4 => 1 + client.state().flags.fell_summon_discards.min(4) >= 4,
            Pred::FellFriendlyLethal => {
                let st = client.state();
                st.enemy.hp > 0 && st.player_summons.iter().find(|s| s.kind == "fell").map(|s| 1 + s.dmg_stacks > st.enemy.hp).unwrap_or(false)
            }
            Pred::FierceSummonLethal => {
                let st = client.state();
                if st.enemy.hp <= 0 || st.player_summons.len() >= 4 || st.player_summons.iter().any(|s| s.kind == "fierce") { false }
                else { simulate_fierce_damage(client, false) > st.enemy.hp }
            }
            Pred::FierceFriendlyLethal => {
                let st = client.state();
                if st.enemy.hp <= 0 || !st.player_summons.iter().any(|s| s.kind == "fierce" && s.usage > 0) { false }
                else { simulate_fierce_damage(client, true) > st.enemy.hp }
            }
            Pred::NormalAttackLethal => normal_attack_lethal(client),
            Pred::Flag(idx) => flags.get(*idx).copied().unwrap_or(false),
        }
    }
}


const TUNE_PRIORITY: &[&str] = &[
    "gambler's earrings", "countdown to the show: 3", "the legend of vennessa", "a blessing from",
    "ultimate surfing buddy!", "cleaning time", "genius's upgrade technique", "witch's homework",
    "stormterror's lair", "to the moon", "purr-loined treasure flask", "an adventure through the morning mist",
    "chang the ninth", "strategize", "lost legacies in the sand", "seats sacred and secular",
    "skyward harp", "treasure-seeking seelie",
];

const FODDER_PROTECTED: &[&str] = &["Master Adventurer", "Sunyata Flower", "Fell Dragon's Awakening", "Conclusive Ovation", "All Reprisals and Arrears, Mine to Bear", "Vortex Vanquisher", "Lava Blessing: Turnfire", "Elemental Resonance: Enduring Rock", "Elemental Resonance: Woven Stone", "Moonsign: Ascendant Gleam", "Tenacity of the Millelith", "Opera Epiclese", "Elk With Fanged Antlers", "To the Moon", "The Eye of Ibni-Belum", "Seymour", "Moon and Homeland", "Ultimate Surfing Buddy!", "Aedon", "Silver Capybara", "Fierce Companion", "Lumi Unleashes an Impressive Strike!", "Lumi Unleashes a Super-duper Impressive Strike!", "In Every House a Stove", "Flow Convergence", "Narration Footnotes", "Fell Dragon's Awakening", "Heart of Khvarena's Brilliance", "Ultimate Surfing Buddy!", "Silver Capybara", "Fierce Companion", "Friendly Companion", "Lumi Unleashes an Impressive Strike!", "Lumi Unleashes a Super-duper Impressive Strike!", "Witch's Homework", "Stormterror's Lair", "Strategize", "Mystique Soup", "Leave It to Me!", "Moondrift Harmony", "Broken Sea", "Quick Knit", "Song of Days Past", "Tenacity of the Millelith", "Streaming Song", "For None May Take From Us Our Freedom of Song", "The Boar Princess", "Lyresong", "Gladiator's Triumphus", "Flowing Rings", "Shadow of the Sand King", "Heart of Khvarena's Brilliance", "Northern Smoked Chicken", "The Legend of Vennessa", "Strategize", "Zeitlind", "I'd Rather Lose Money Myself..."];

fn is_fodder_protected(name: &str, arcane_used: bool) -> bool {
    if FODDER_PROTECTED.contains(&name) { return true; }
    if name == "Lost Legacies in the Sand" && !arcane_used { return true; }
    false
}

fn choose_tune_card_for_play(client: &Client, exclude_id: &str) -> Option<usize> {
    let st = client.state();
    for q in TUNE_PRIORITY {
        if let Some(i) = st.hand.iter().enumerate().find_map(|(i, e)| {
            if e.id == exclude_id { return None; }
            let card = client.data().card(&e.id)?;
            if is_fodder_protected(&card.name, st.arcane_used) { return None; }
            let name = card.name.to_lowercase();
            if name.contains(q) { Some(i) } else { None }
        }) { return Some(i); }
    }
    // fallback: prima carta scartabile non protetta
    st.hand.iter().enumerate().find_map(|(i, e)| {
        if e.id == exclude_id { return None; }
        let name = client.data().card(&e.id).map(|c| c.name.as_str()).unwrap_or("");
        if is_fodder_protected(name, st.arcane_used) { return None; }
        Some(i)
    })
}

fn worst_die_index(client: &Client) -> usize {
    let st = client.state();
    let active_el = st.characters.get(st.active).map(|c| c.element.clone()).unwrap_or_default();
    let team_els: Vec<String> = st.characters.iter().map(|c| c.element.to_lowercase()).collect();
    if st.dice.is_empty() { return 0; }
    st.dice.iter().position(|d| d != "Omni" && !d.eq_ignore_ascii_case(&active_el) && !team_els.iter().any(|e| d.eq_ignore_ascii_case(e)))
        .or_else(|| st.dice.iter().position(|d| d != "Omni" && !d.eq_ignore_ascii_case(&active_el)))
        .or_else(|| st.dice.iter().position(|d| d != "Omni" && !team_els.iter().any(|e| d.eq_ignore_ascii_case(e))))
        .or_else(|| st.dice.iter().position(|d| d != "Omni"))
        .unwrap_or(0)
}

enum Exec { Done(String), DonePass(String), DoneContinue(String), EndRound, Stage(usize), Stop }

fn exec_action(client: &mut Client, action: &PolicyAction, flags: &mut [bool], state: &mut String) -> Result<Exec, String> {
    match action {
        PolicyAction::Play { card_id, card_query, target } => {
            let indices: Vec<usize> = client.state().hand.iter().enumerate().filter(|(_, e)| &e.id == card_id).map(|(i, _)| i).collect();
            for hi in indices {
                if !client.can_play_hand_index(hi) { continue; }
                let entry = client.state().hand[hi].clone();
                let card_name_now = client.data().card(&entry.id).map(|c| c.name.clone()).unwrap_or_default();
                if card_name_now == "\"A Blessing From 'M'\"" {
                    if let TargetSel::Name(n) = target {
                        let nl = n.to_lowercase();
                        if let Some(si) = client.state().player_summons.iter().position(|s| s.name.to_lowercase().contains(&nl) || s.kind.to_lowercase().contains(&nl)) {
                            match client.play_hand_with_ablessing(hi, si) {
                                Ok(PlayOutcome::Done(m)) => return Ok(Exec::Done(m)),
                                Ok(_) => { client.cancel_choice(); continue; }
                                Err(_) => { client.cancel_choice(); continue; }
                            }
                        }
                    }
                }
                if card_name_now == "Lost Legacies in the Sand" {
                    // Scelta esplicita Opzione B: rimette la mano nel mazzo e ripesca (n+1).
                    match client.play_hand_with_option(hi, 1) {
                        Ok(PlayOutcome::Done(m)) => return Ok(Exec::Done(m)),
                        Ok(_) => { client.cancel_choice(); continue; }
                        Err(_) => { client.cancel_choice(); continue; }
                    }
                }
                if card_name_now == "Friendly Companion" {
                    if let TargetSel::Name(n) = target {
                        let nl = n.to_lowercase();
                        if let Some(si) = client.state().player_summons.iter().position(|s| s.usage > 0 && (s.name.to_lowercase().contains(&nl) || s.kind.to_lowercase().contains(&nl))) {
                            match client.play_hand_with_option(hi, si) {
                                Ok(PlayOutcome::Done(m)) => return Ok(Exec::Done(m)),
                                Ok(_) => { client.cancel_choice(); continue; }
                                Err(_) => { client.cancel_choice(); continue; }
                            }
                        }
                    }
                }
                let is_equip = client.data().card(&entry.id).map(|c| c.is_equip_any()).unwrap_or(false);
                let play_target = if is_equip { None } else {
                    match target {
                        TargetSel::Best | TargetSel::Active => Some(client.state().active),
                        TargetSel::Index(n) => Some(*n),
                        TargetSel::Name(n) => client.state().characters.iter().position(|c| c.name.to_lowercase().contains(&n.to_lowercase())),
                    }
                };
                match client.play_hand_on(hi, play_target) {
                    Ok(PlayOutcome::Done(m)) => return Ok(Exec::Done(m)),
                    Ok(PlayOutcome::ChooseEquip { targets, hand_index, .. }) => {
                        let chosen = match target {
                            TargetSel::Best => targets.iter().find(|t| t.valid).cloned(),
                            TargetSel::Active => targets.iter().find(|t| t.valid && t.index == client.state().active).cloned(),
                            TargetSel::Index(n) => targets.iter().find(|t| t.valid && t.index == *n).cloned(),
                            TargetSel::Name(n) => targets.iter().find(|t| t.valid && t.name.to_lowercase().contains(&n.to_lowercase())).cloned(),
                        };
                        // restore pending equip if different hand index? play_hand set pending_equip to hand_index.
                        let _ = hand_index;
                        if let Some(t) = chosen {
                            match client.confirm_equip(t.index) {
                                Ok(m) => return Ok(Exec::Done(m)),
                                Err(_) => { client.cancel_choice(); continue; }
                            }
                        } else {
                            client.cancel_choice();
                            continue;
                        }
                    }
                    Ok(PlayOutcome::ChooseSummon { .. }) => { client.cancel_choice(); continue; }
                    Ok(PlayOutcome::ChooseOption { .. }) => { client.cancel_choice(); continue; }
                    Err(_) => { client.cancel_choice(); continue; }
                }
            }
            Err(format!("play '{}' fallito", card_query))
        }
        PolicyAction::Skill { query, index } => {
            let st = client.state(); let Some(ch) = st.characters.get(st.active) else { return Err("nessun attivo".into()); };
            let Some(card) = client.data().card(&ch.id).cloned() else { return Err("carta personaggio mancante".into()); };
            let cands: Vec<usize> = if let Some(ix) = index { vec![*ix] } else {
                card.skills.iter().enumerate().filter(|(_, s)| !s.kind.contains("Passive") && s.name.to_lowercase().contains(&query.to_lowercase())).map(|(i, _)| i).collect()
            };
            for si in cands {
                if !client.can_use_skill_index(si) { continue; }
                if let Ok(m) = client.use_skill(si) { return Ok(Exec::Done(m)); }
            }
            Err(format!("skill '{}' fallita", query))
        }
        PolicyAction::Switch { target } => {
            let Some(ci) = resolve_character(client, target, false) else { return Err("personaggio non trovato".into()); };
            if ci == client.state().active { return Err("già attivo".into()); }
            if !eval_cond(client, &Cond::Pred(Pred::CanSwitch), &[], state) { return Err("switch non disponibile".into()); }
            client.switch_now(ci).map(Exec::Done)
        }
        PolicyAction::Tune { card, die } => {
            let st = client.state();
            if st.hand.is_empty() || st.dice.is_empty() { return Err("niente da fare per tuning".into()); }
            let hi = if let Some(q) = card {
                let ql = q.to_lowercase();
                if ql == "lowest" || ql == "lowest_cost" {
                    (0..st.hand.len()).min_by_key(|&i| client.effective_cost_parts(&st.hand[i]).iter().filter(|p| p.kind != "energy" && p.kind != "arcane").map(|p| p.count).sum::<i32>()).unwrap_or(0)
                } else if ql == "fodder" || ql == "fodder_dead" {
                    let dead_only = ql == "fodder_dead";
                    let cand = (0..st.hand.len()).filter(|&i| {
                        let name = client.data().card(&st.hand[i].id).map(|c| c.name.as_str()).unwrap_or("");
                        if is_fodder_protected(name, client.state().arcane_used) { return false; }
                        if dead_only {
                            let generated = !st.starting_deck_names.contains(name);
                            let dead = name == "Seats Sacred and Secular" || (generated && !name.starts_with("Collectible:") && name != "Purr-loined Treasure Flask");
                            if !dead { return false; }
                        }
                        true
                    }).min_by_key(|&i| client.effective_cost_parts(&st.hand[i]).iter().filter(|p| p.kind != "energy" && p.kind != "arcane").map(|p| p.count).sum::<i32>());
                    match cand { Some(i) => i, None => return Err("tuning: nessun fodder disponibile".into()) }
                } else if ql == "highest" || ql == "highest_cost" {
                    (0..st.hand.len()).max_by_key(|&i| client.effective_cost_parts(&st.hand[i]).iter().filter(|p| p.kind != "energy" && p.kind != "arcane").map(|p| p.count).sum::<i32>()).unwrap_or(0)
                } else {
                    st.hand.iter().enumerate().find(|(_, e)| client.data().card(&e.id).map(|c| c.name.to_lowercase().contains(&ql)).unwrap_or(false)).map(|(i, _)| i).ok_or_else(|| format!("tuning: carta '{q}' non in mano"))?
                }
            } else {
                // automatic: prefer lowest cost non-Master Adventurer
                let mut cands: Vec<(usize, i32)> = (0..st.hand.len()).map(|i| {
                    let cost = client.effective_cost_parts(&st.hand[i]).iter().filter(|p| p.kind != "energy" && p.kind != "arcane").map(|p| p.count).sum::<i32>();
                    (i, cost)
                }).collect();
                cands.sort_by_key(|(_, c)| *c);
                let non_ma = st.hand.iter().position(|e| client.data().card(&e.id).map(|c| c.name != "Master Adventurer").unwrap_or(true)).unwrap_or(0);
                cands.first().map(|(i, _)| *i).unwrap_or(non_ma)
            };
            let active_el = st.characters.get(st.active).map(|c| c.element.clone()).unwrap_or_default();
            let team_els: Vec<String> = st.characters.iter().map(|c| c.element.to_lowercase()).collect();
            let di = match die {
                DieSel::Any => 0,
                DieSel::Index(n) => *n.min(&(st.dice.len().saturating_sub(1))),
                DieSel::Element(el) => st.dice.iter().position(|d| d.eq_ignore_ascii_case(el)).ok_or_else(|| format!("tuning: dado {el} non presente"))?,
                DieSel::Worst => st.dice.iter().position(|d| d != "Omni" && !d.eq_ignore_ascii_case(&active_el) && !team_els.iter().any(|e| d.eq_ignore_ascii_case(e)))
                    .or_else(|| st.dice.iter().position(|d| d != "Omni" && !d.eq_ignore_ascii_case(&active_el)))
                    .or_else(|| st.dice.iter().position(|d| d != "Omni" && !team_els.iter().any(|e| d.eq_ignore_ascii_case(e))))
                    .or_else(|| st.dice.iter().position(|d| d != "Omni"))
                    .unwrap_or(0),
            };
            if di >= st.dice.len() { return Err("tuning: indice dado non valido".into()); }
            client.tune_now(hi, di).map(Exec::Done)
        }
        PolicyAction::TryPlay { card_id, card_query, safe } => {
            let st = client.state().clone();
            let Some(card_def) = client.data().card(card_id).cloned() else { return Err(format!("tryPlay: carta '{card_query}' sconosciuta")); };
            // tryPlay e' standard per carte con costo > 0 (Lost Legacies ha costo Arcane 1 -> passa)
            let orig_cost_total: i32 = card_def.cost.iter().map(|p| p.count.max(0)).sum();
            if orig_cost_total <= 0 {
                return Err(format!("tryPlay: '{}' non ha costo > 0", card_query));
            }
            let matching: Vec<usize> = st.hand.iter().enumerate().filter(|(_, e)| &e.id == card_id).map(|(i, _)| i).collect();
            if matching.is_empty() {
                return Err(format!("tryPlay: '{}' non in mano", card_query));
            }
            // costo in dadi della prima copia giocabile (o minimo tra le copie se non giocabile ora)
            let mut target_cost: Option<i32> = None;
            for &hi in &matching {
                if client.can_play_hand_index(hi) {
                    let cost = client.game().effective_cost(&card_def, &st.hand[hi]);
                    target_cost = Some(crate::engine::Game::cost_dice_total(&cost));
                    break;
                }
            }
            let dice_cost = target_cost.unwrap_or_else(|| {
                matching.iter().map(|&hi| {
                    let cost = client.game().effective_cost(&card_def, &st.hand[hi]);
                    crate::engine::Game::cost_dice_total(&cost)
                }).min().unwrap_or(0)
            });
            if *safe && (st.dice.len() as i32 - dice_cost) < 1 {
                return Err(format!("tryPlaySafe: '{}' costerebbe {} dadi, resterebbero 0 (dadi {})", card_query, dice_cost, st.dice.len()));
            }
            let can_tune_useful = |cl: &Client| -> bool {
                let s = cl.state();
                if cl.prepared_skill_name().is_some() || s.hand.is_empty() || s.dice.is_empty() || s.phase != Phase::Action { return false; }
                let active_el = s.characters.get(s.active).map(|c| c.element.clone()).unwrap_or_default();
                s.dice.iter().any(|d| d != "Omni" && !d.eq_ignore_ascii_case(&active_el))
            };
            // 1) Moonsign: se presente, prima tuning di Purr (se c'e' ed e' possibile), altrimenti gioca Moonsign
            let moonsign_id = client.data().card_id_by_name("Moonsign: Ascendant Gleam");
            if let Some(mid) = moonsign_id {
                if mid != *card_id && st.hand.iter().any(|e| e.id == mid) && client.can_play_hand_index(st.hand.iter().position(|e| e.id == mid).unwrap_or(0)) {
                    let purr_id = client.data().card_id_by_name("Purr-loined Treasure Flask");
                    if let Some(pid) = purr_id {
                        if st.hand.iter().any(|e| e.id == pid) && can_tune_useful(client) {
                            let sub = PolicyAction::Tune { card: Some("Purr-loined Treasure Flask".into()), die: DieSel::Worst };
                            match exec_action(client, &sub, flags, state) {
                                Ok(Exec::Done(m)) | Ok(Exec::DonePass(m)) | Ok(Exec::DoneContinue(m)) => return Ok(Exec::DoneContinue(m)),
                                _ => {}
                            }
                        }
                    }
                    let sub = PolicyAction::Play { card_id: mid.clone(), card_query: "Moonsign: Ascendant Gleam".into(), target: TargetSel::Best };
                    match exec_action(client, &sub, flags, state) {
                        Ok(Exec::Done(m)) | Ok(Exec::DonePass(m)) | Ok(Exec::DoneContinue(m)) => return Ok(Exec::DoneContinue(m)),
                        _ => {}
                    }
                }
            }
            // 2) dopo Moonsign: se una carta e' stata portata a costo 0 dadi, se safe giocala
            if st.dice.len() >= 1 {
                let mut zero_pick: Option<(usize, String)> = None;
                if let Some(st2) = Some(client.state()) {
                    for (hi, e) in st2.hand.iter().enumerate() {
                        let Some(cd) = client.data().card(&e.id) else { continue; };
                        let orig_dice: i32 = cd.cost.iter().filter(|p| p.kind != "energy" && p.kind != "arcane" && p.kind != "special_energy").map(|p| p.count.max(0)).sum();
                        if orig_dice <= 0 { continue; }
                        let eff = client.game().effective_cost(cd, e);
                        if crate::engine::Game::cost_dice_total(&eff) == 0 && client.can_play_hand_index(hi) && cd.name != "Master Adventurer" {
                            zero_pick = Some((hi, cd.name.clone()));
                            break;
                        }
                    }
                }
                if let Some((hi, nm)) = zero_pick {
                    let _ = hi;
                    let cid = client.data().card_id_by_name(&nm).unwrap_or_default();
                    let sub = PolicyAction::Play { card_id: cid, card_query: nm.clone(), target: TargetSel::Best };
                    let pass = client.data().card_id_by_name(&nm).and_then(|id| client.data().card(&id)).map(|c| c.tags.iter().any(|t| t == "Combat Action")).unwrap_or(false);
                    match exec_action(client, &sub, flags, state) {
                        Ok(Exec::Done(m)) => return Ok(if pass { Exec::DonePass(m) } else { Exec::DoneContinue(m) }),
                        Ok(Exec::DonePass(m)) => return Ok(Exec::DonePass(m)),
                        Ok(Exec::DoneContinue(m)) => return Ok(Exec::DoneContinue(m)),
                        _ => {}
                    }
                }
            }
            // 3) gioca carta target
            let pass = card_def.tags.iter().any(|t| t == "Combat Action");
            let sub = PolicyAction::Play { card_id: card_id.clone(), card_query: card_query.clone(), target: TargetSel::Best };
            match exec_action(client, &sub, flags, state) {
                Ok(Exec::Done(m)) => Ok(if pass { Exec::DonePass(m) } else { Exec::Done(m) }),
                Ok(Exec::DonePass(m)) => Ok(Exec::DonePass(m)),
                Ok(Exec::DoneContinue(m)) => Ok(Exec::DoneContinue(m)),
                other => other,
            }
        }
        PolicyAction::PlayCardTune { card_id, card_query, target } => {
            let st = client.state().clone();
            let Some(card_def) = client.data().card(card_id).cloned() else { return Err(format!("playCardTune: carta '{card_query}' sconosciuta")); };
            let matching: Vec<usize> = st.hand.iter().enumerate().filter(|(_, e)| &e.id == card_id).map(|(i, _)| i).collect();
            if matching.is_empty() { return Err(format!("playCardTune: '{}' non in mano", card_query)); }
            let pass = card_def.tags.iter().any(|t| t == "Combat Action");
            if let Some(&_hi) = matching.iter().find(|&&hi| client.can_play_hand_index(hi)) {
                let sub = PolicyAction::Play { card_id: card_id.clone(), card_query: card_query.clone(), target: target.clone() };
                return match exec_action(client, &sub, flags, state) {
                    Ok(Exec::Done(m)) => Ok(if pass { Exec::DonePass(m) } else { Exec::Done(m) }),
                    Ok(Exec::DonePass(m)) => Ok(Exec::DonePass(m)),
                    Ok(Exec::DoneContinue(m)) => Ok(Exec::DoneContinue(m)),
                    other => other,
                };
            }
            // non giocabile: controlla se serve tuning per il costo "same"
            let hi0 = matching[0];
            let cost = client.game().effective_cost(&card_def, &st.hand[hi0]);
            let cost_dice = crate::engine::Game::cost_dice_total(&cost);
            if (st.dice.len() as i32) < cost_dice {
                return Err(format!("playCardTune: pochi dadi per '{}' (servono {}, hai {})", card_query, cost_dice, st.dice.len()));
            }
            let same_need: i32 = cost.iter().filter(|p| p.kind == "same").map(|p| p.count.max(0)).sum();
            if same_need <= 0 {
                return Err(format!("playCardTune: '{}' non richiede tuning same", card_query));
            }
            let active_el = st.characters.get(st.active).map(|c| c.element.clone()).unwrap_or_default();
            let active_group = st.dice.iter().filter(|d| d.eq_ignore_ascii_case(&active_el) || *d == "Omni").count() as i32;
            let max_group = ["Cryo", "Hydro", "Pyro", "Electro", "Anemo", "Geo", "Dendro"].iter()
                .map(|el| st.dice.iter().filter(|d| d.eq_ignore_ascii_case(el) || *d == "Omni").count() as i32)
                .max().unwrap_or(0);
            // se un gruppo same-color basta già, il problema è un altro (non si risolve col tuning)
            if max_group >= same_need { return Err(format!("playCardTune: '{}' non giocabile per altri motivi", card_query)); }
            let missing = same_need - active_group;
            if missing <= 0 { return Err(format!("playCardTune: '{}' non migliorabile col tuning", card_query)); }
            let _ = missing;
            let Some(thi) = choose_tune_card_for_play(client, card_id) else {
                return Err(format!("playCardTune: nessuna carta da scartare per tuning '{}'", card_query));
            };
            let di = worst_die_index(client);
            if di >= client.state().dice.len() { return Err("playCardTune: nessun dado da tunare".into()); }
            let m = client.tune_now(thi, di).map_err(|e| format!("playCardTune tuning fallito: {e}"))?;
            Ok(Exec::DoneContinue(format!("Tuning per {card_query}: {m}")))
        }
        PolicyAction::EndRound => {
            if std::env::var("GI_TCG_END_HAND").is_ok() {
                let st = client.state();
                let active = st.characters.get(st.active).map(|c| c.name.as_str()).unwrap_or("?");
                let hand: Vec<String> = st.hand.iter().map(|e| client.data().card(&e.id).map(|c| c.name.clone()).unwrap_or_else(|| e.id.clone())).collect();
                eprintln!("ENDROUND r{} hand={} dice={} active={} cards=[{}]", st.round, st.hand.len(), st.dice.len(), active, hand.join(","));
            }
            Ok(Exec::EndRound)
        }
        PolicyAction::Goto(si) => Ok(Exec::Stage(*si)),
        PolicyAction::SetFlag(idx, val) => { if let Some(f) = flags.get_mut(*idx) { *f = *val; } Ok(Exec::Done(format!("flag {}", if *val { "set" } else { "clear" }))) }
        PolicyAction::SetState(v) => { *state = v.clone(); Ok(Exec::Done(format!("state {}", v))) }
        PolicyAction::Stop => Ok(Exec::Stop),
    }
}

#[derive(Clone, Debug)]
pub struct PolicyStep {
    pub action: String,
    pub result: String,
    pub stage_name: String,
    pub round: u32,
    pub is_end_round: bool,
    pub done: bool,
}

/// Interactive single-step policy runner used by the desktop GUI assistant.
#[derive(Clone, Debug)]
pub struct PolicyRuntime {
    pub stage: usize,
    pub state: String,
    pub flags: Vec<bool>,
    pub actions_this_turn: usize,
    pub last_round: u32,
    pub done: bool,
}

fn mulligan_discard_indices(program: &PolicyProgram, client: &Client, state: &str) -> Vec<usize> {
    let st = client.state();
    let discard: Vec<usize> = if !program.mulligan_keep_rules.is_empty() {
        let keeps: Vec<&str> = program.mulligan_keep_rules.iter()
            .filter(|(_, cond)| eval_cond(client, cond, &[], state))
            .map(|(id, _)| id.as_str())
            .collect();
        st.hand.iter().enumerate().filter(|(_, e)| !keeps.iter().any(|k| *k == e.id)).map(|(i, _)| i).collect()
    } else if let Some(keep_ids) = &program.mulligan_keep_ids {
        st.hand.iter().enumerate().filter(|(_, e)| {
            let arcane = client.data().card(&e.id).map(|c| c.is_arcane()).unwrap_or(false);
            !arcane && !keep_ids.contains(&e.id)
        }).map(|(i, _)| i).collect()
    } else {
        vec![]
    };
    if std::env::var("GI_TCG_MULLIGAN_DEBUG").is_ok() {
        let hand: Vec<String> = st.hand.iter().map(|e| client.data().card(&e.id).map(|c| c.name.clone()).unwrap_or_else(|| e.id.clone())).collect();
        let kept: Vec<String> = st.hand.iter().enumerate().filter(|(i, _)| !discard.contains(i)).map(|(_, e)| client.data().card(&e.id).map(|c| c.name.clone()).unwrap_or_else(|| e.id.clone())).collect();
        let disc: Vec<String> = discard.iter().filter_map(|&i| st.hand.get(i)).map(|e| client.data().card(&e.id).map(|c| c.name.clone()).unwrap_or_else(|| e.id.clone())).collect();
        eprintln!("MULLIGAN state={} hand=[{}] keep=[{}] discard=[{}]", state, hand.join(", "), kept.join(", "), disc.join(", "));
    }
    discard
}

fn describe_action(program: &PolicyProgram, stage: usize, rule: &Rule, client: &Client) -> String {
    match &rule.action {
        PolicyAction::Play { card_id, target, .. } | PolicyAction::PlayCardTune { card_id, target, .. } => {
            let name = client.data().card(card_id).map(|c| c.name.clone()).unwrap_or_else(|| card_id.clone());
            let tgt = match target {
                TargetSel::Active => client.state().characters.get(client.state().active).map(|c| c.name.clone()),
                TargetSel::Name(n) => Some(n.clone()),
                TargetSel::Index(i) => client.state().characters.get(*i).map(|c| c.name.clone()),
                TargetSel::Best => None,
            };
            match tgt { Some(t) => format!("Gioca {name} su {t}"), None => format!("Gioca {name}") }
        }
        PolicyAction::Skill { query, index } => match index {
            Some(i) => {
                let n = client.state().characters.get(client.state().active)
                    .and_then(|c| client.data().card(&c.id))
                    .and_then(|c| c.skills.get(*i))
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| query.clone());
                format!("Usa skill: {n}")
            }
            None => format!("Usa skill: {query}"),
        },
        PolicyAction::Switch { target } => {
            let n = match target {
                TargetSel::Name(n) => n.clone(),
                TargetSel::Index(i) => client.state().characters.get(*i).map(|c| c.name.clone()).unwrap_or_default(),
                TargetSel::Active => client.state().characters.get(client.state().active).map(|c| c.name.clone()).unwrap_or_default(),
                TargetSel::Best => "altro personaggio".into(),
            };
            format!("Cambia in {n}")
        }
        PolicyAction::Tune { card, die } => {
            let c = card.as_ref().map(|c| format!(" su {c}")).unwrap_or_default();
            format!("Elemental Tuning{c} ({die:?})")
        }
        PolicyAction::TryPlay { card_query, safe, .. } => format!("tryPlay{} {card_query}", if *safe { "Safe" } else { "" }),
        PolicyAction::EndRound => "Dichiara fine round".into(),
        PolicyAction::Stop => "Stop policy".into(),
        PolicyAction::Goto(_) | PolicyAction::SetFlag(_, _) | PolicyAction::SetState(_) => format!("[{}]", program.stages[stage].name),
    }
}

impl PolicyRuntime {
    pub fn new(program: &PolicyProgram) -> Self {
        PolicyRuntime {
            stage: program.start_stage,
            state: program.initial_state.clone(),
            flags: vec![false; program.flag_names.len()],
            actions_this_turn: 0,
            last_round: 0,
            done: false,
        }
    }

    /// Human-readable preview of the next action the policy would execute.
    pub fn preview(&self, program: &PolicyProgram, client: &Client) -> String {
        if self.done { return "Policy completata (nessuna azione)".into(); }
        let st = client.state();
        match st.phase {
            Phase::Mulligan => {
                let n = mulligan_discard_indices(program, client, &self.state).len();
                if n == 0 { "Mulligan: tieni tutte".into() } else { format!("Mulligan: scambia {n} carte") }
            }
            Phase::Choose => {
                let target = resolve_character(client, &program.start_active, true).unwrap_or(0);
                let name = st.characters.get(target).map(|c| c.name.clone()).unwrap_or_default();
                if st.active != target { format!("Scegli attivo: {name}") } else { "Inizia partita".into() }
            }
            Phase::Action => {
                if st.round > program.max_rounds { return "Policy completata (round massimi raggiunti)".into(); }
                if self.actions_this_turn >= program.max_actions_per_turn { return "Fine round (limite azioni)".into(); }
                let mut stage = self.stage;
                let mut flags = self.flags.clone();
                let mut state = self.state.clone();
                for _ in 0..200 {
                    let mut changed = false;
                    let rules_len = program.stages.get(stage).map(|s| s.rules.len()).unwrap_or(0);
                    for ri in 0..rules_len {
                        let rule = &program.stages[stage].rules[ri];
                        if !eval_cond(client, &rule.cond, &flags, &state) { continue; }
                        match &rule.action {
                            PolicyAction::Goto(si) => { stage = *si; changed = true; break; }
                            PolicyAction::SetFlag(idx, val) => {
                                if let Some(f) = flags.get_mut(*idx) { *f = *val; }
                                if let Some(g) = rule.goto { stage = g; }
                                changed = true; break;
                            }
                            PolicyAction::SetState(v) => {
                                state = v.clone();
                                if let Some(g) = rule.goto { stage = g; }
                                changed = true; break;
                            }
                            PolicyAction::Stop => return "Stop policy".into(),
                            _ => return describe_action(program, stage, rule, client),
                        }
                    }
                    if !changed { break; }
                }
                "Nessuna regola eseguibile → fine round".into()
            }
            Phase::GameOver => "Partita terminata".into(),
        }
    }

    /// Execute exactly one visible game action (mulligan, start, card/skill/switch/tune or end round).
    pub fn step(&mut self, program: &PolicyProgram, client: &mut Client) -> Result<PolicyStep, String> {
        if self.done { return Err("Policy completata: nessuna azione successiva".into()); }
        let phase = client.state().phase;
        match phase {
            Phase::Mulligan => {
                let discard = mulligan_discard_indices(program, client, &self.state);
                let msg = client.confirm_mulligan(&discard)?;
                let stage_name = program.stages.get(self.stage).map(|s| s.name.clone()).unwrap_or_default();
                return Ok(PolicyStep {
                    action: if discard.is_empty() { "Mulligan: tieni tutte".into() } else { format!("Mulligan: scambia {} carte", discard.len()) },
                    result: msg, stage_name, round: client.state().round, is_end_round: false, done: false,
                });
            }
            Phase::Choose => {
                let target = resolve_character(client, &program.start_active, true).unwrap_or(0);
                let name = client.state().characters.get(target).map(|c| c.name.clone()).unwrap_or_default();
                let stage_name = program.stages.get(self.stage).map(|s| s.name.clone()).unwrap_or_default();
                if client.state().active != target {
                    let msg = client.choose_initial_active(target)?;
                    return Ok(PolicyStep { action: format!("Scegli attivo: {name}"), result: msg, stage_name, round: client.state().round, is_end_round: false, done: false });
                }
                let msg = client.start_game()?;
                return Ok(PolicyStep { action: "Inizia partita".into(), result: msg, stage_name, round: client.state().round, is_end_round: false, done: false });
            }
            Phase::GameOver => return Err("Partita terminata".into()),
            Phase::Action => {}
        }
        if client.state().round > program.max_rounds {
            self.done = true;
            return Err("Policy completata: round massimi raggiunti".into());
        }
        let round = client.state().round;
        if round != self.last_round { self.last_round = round; self.actions_this_turn = 0; if program.reset_flags_each_round { self.flags.fill(false); } }
        let stage_name = program.stages.get(self.stage).map(|s| s.name.clone()).unwrap_or_default();
        if self.actions_this_turn >= program.max_actions_per_turn {
            let msg = client.end_round()?;
            self.actions_this_turn = 0;
            if client.state().round > program.max_rounds { self.done = true; }
            return Ok(PolicyStep {
                action: "Dichiara fine round (limite azioni)".into(), result: msg, stage_name,
                round: client.state().round, is_end_round: true, done: self.done,
            });
        }
        let mut last_err: Option<String> = None;
        for _ in 0..500 {
            let mut progressed = false;
            let rules_len = program.stages.get(self.stage).map(|s| s.rules.len()).unwrap_or(0);
            for ri in 0..rules_len {
                let rule = program.stages[self.stage].rules[ri].clone();
                if !eval_cond(client, &rule.cond, &self.flags, &self.state) { continue; }
                match &rule.action {
                    PolicyAction::Goto(si) => { self.stage = *si; progressed = true; break; }
                    PolicyAction::SetFlag(idx, val) => {
                        if let Some(f) = self.flags.get_mut(*idx) { *f = *val; }
                        if let Some(g) = rule.goto { self.stage = g; }
                        progressed = true; break;
                    }
                    PolicyAction::SetState(v) => {
                        self.state = v.clone();
                        if let Some(g) = rule.goto { self.stage = g; }
                        progressed = true; break;
                    }
                    _ => {}
                }
                let label = describe_action(program, self.stage, &rule, client);
                let stage_now = program.stages.get(self.stage).map(|s| s.name.clone()).unwrap_or_default();
                match exec_action(client, &rule.action, &mut self.flags, &mut self.state) {
                    Ok(Exec::Done(m)) | Ok(Exec::DonePass(m)) => {
                        self.actions_this_turn += 1;
                        if let Some(g) = rule.goto { self.stage = g; }
                        return Ok(PolicyStep {
                            action: label, result: m, stage_name: stage_now,
                            round: client.state().round, is_end_round: false, done: self.done,
                        });
                    }
                    Ok(Exec::DoneContinue(m)) => {
                        self.actions_this_turn += 1;
                        return Ok(PolicyStep {
                            action: label, result: m, stage_name: stage_now,
                            round: client.state().round, is_end_round: false, done: self.done,
                        });
                    }
                    Ok(Exec::EndRound) => {
                        self.actions_this_turn += 1;
                        let msg = client.end_round()?;
                        self.actions_this_turn = 0;
                        if client.state().round > program.max_rounds { self.done = true; }
                        return Ok(PolicyStep {
                            action: label, result: msg, stage_name: stage_now,
                            round: client.state().round, is_end_round: true, done: self.done,
                        });
                    }
                    Ok(Exec::Stage(ns)) => { self.stage = ns; progressed = true; break; }
                    Ok(Exec::Stop) => {
                        self.done = true;
                        return Ok(PolicyStep {
                            action: "Stop policy".into(), result: String::new(), stage_name: stage_now,
                            round: client.state().round, is_end_round: false, done: true,
                        });
                    }
                    Err(e) => { last_err = Some(e); continue; }
                }
            }
            if !progressed { break; }
        }
        let _ = last_err;
        // Same fallback as the full policy runner: if no rule executes, end the round.
        let msg = client.end_round()?;
        self.actions_this_turn = 0;
        if client.state().round > program.max_rounds { self.done = true; }
        Ok(PolicyStep {
            action: "Nessuna regola → fine round".into(), result: msg,
            stage_name: program.stages.get(self.stage).map(|s| s.name.clone()).unwrap_or_default(),
            round: client.state().round, is_end_round: true, done: self.done,
        })
    }
}

pub fn run_policy_game(program: &PolicyProgram, client: &mut Client, trace: bool) -> Result<GameRun, String> {
    client.clear_choices();
    // 1. mulligan
    let discard = mulligan_discard_indices(program, client, &program.initial_state);
    let _ = client.confirm_mulligan(&discard);
    // 2. initial active
    let active = resolve_character(client, &program.start_active, true).unwrap_or(0);
    let _ = client.choose_initial_active(active);
    // 3. start
    client.start_game().map_err(|e| format!("start fallito: {e}"))?;
    let mut flags = vec![false; program.flag_names.len()];
    let mut state = program.initial_state.clone();
    let mut stage = program.start_stage;
    let mut trace_lines = vec![];
    let mut total_actions = 0usize;
    let mut ma_r1 = false;
    let mut last_round_seen = client.state().round;
    'outer: while client.state().phase == Phase::Action && client.state().round <= program.max_rounds {
        let round = client.state().round;
        if program.reset_flags_each_round && round != last_round_seen {
            flags.fill(false);
            last_round_seen = round;
        }
        let mut turn_actions = 0usize;
        loop {
            if client.state().phase != Phase::Action { break; }
            if client.state().round != round { continue 'outer; }
            if turn_actions >= program.max_actions_per_turn {
                let _ = client.end_round();
                continue 'outer;
            }
            if round == 1 && ma_equipped(client) { ma_r1 = true; }
            let rules_len = program.stages[stage].rules.len();
            let mut succeeded = false;
            for ri in 0..rules_len {
                let rule = program.stages[stage].rules[ri].clone();
                if !eval_cond(client, &rule.cond, &flags, &state) { continue; }
                match exec_action(client, &rule.action, &mut flags, &mut state) {
                    Ok(Exec::Done(m)) | Ok(Exec::DonePass(m)) => {
                        total_actions += 1; turn_actions += 1; succeeded = true;
                        if trace { trace_lines.push(format!("[R{} {}:r{}] OK {}", round, program.stages[stage].name, rule.line, m)); }
                        if let Some(g) = rule.goto { stage = g; }
                        break;
                    }
                    Ok(Exec::DoneContinue(m)) => {
                        total_actions += 1; turn_actions += 1; succeeded = true;
                        if trace { trace_lines.push(format!("[R{} {}:r{}] OK {}", round, program.stages[stage].name, rule.line, m)); }
                        break;
                    }
                    Ok(Exec::EndRound) => {
                        total_actions += 1;
                        if trace {
                            let st = client.state();
                            let hand: Vec<String> = st.hand.iter().filter_map(|e| client.data().card(&e.id).map(|c| c.name.clone())).collect();
                            let summons: Vec<String> = st.player_summons.iter().map(|s| format!("{}(u{},F{})", s.name, s.usage, s.ferocity)).collect();
                            let supports: Vec<String> = st.player_supports.iter().map(|s| s.name.clone()).collect();
                            trace_lines.push(format!("[R{} {}:r{}] END ROUND dice={:?} hand=[{}] summons=[{}] supports=[{}] energy={} aura={:?} dmg={}", round, program.stages[stage].name, rule.line, st.dice, hand.join(", "), summons.join(", "), supports.join(", "), st.characters.get(st.active).map(|c| c.energy).unwrap_or(0), st.enemy.aura, st.total_damage));
                        }
                        let _ = client.end_round();
                        continue 'outer;
                    }
                    Ok(Exec::Stage(ns)) => {
                        total_actions += 1; turn_actions += 1; succeeded = true;
                        if trace { trace_lines.push(format!("[R{} {}:r{}] GOTO {}", round, program.stages[stage].name, rule.line, program.stages[ns].name)); }
                        stage = ns;
                        break;
                    }
                    Ok(Exec::Stop) => {
                        if trace { trace_lines.push(format!("[R{} {}:r{}] STOP", round, program.stages[stage].name, rule.line)); }
                        break 'outer;
                    }
                    Err(e) => {
                        if trace { trace_lines.push(format!("[R{} {}:r{}] FAIL {} ({})", round, program.stages[stage].name, rule.line, e, rule.action.action_debug())); }
                    }
                }
            }
            if !succeeded {
                if trace { trace_lines.push(format!("[R{} {}] nessuna regola eseguibile → end round", round, program.stages[stage].name)); }
                let _ = client.end_round();
                continue 'outer;
            }
            if round == 1 && ma_equipped(client) { ma_r1 = true; }
        }
        last_round_seen = round;
    }
    let _ = last_round_seen;
    if trace { trace_lines.push(format!("Fine: round {}, dummy {}/{} HP, danno {}", client.state().round, client.state().enemy.hp, client.state().enemy.max_hp, client.state().total_damage)); }
    Ok(GameRun { damage: client.state().total_damage, ma_r1, actions: total_actions, trace: trace_lines })
}

impl PolicyAction {
    fn action_debug(&self) -> String {
        match self {
            PolicyAction::Play { card_query, .. } => format!("play {}", card_query),
            PolicyAction::PlayCardTune { card_query, .. } => format!("playCardTune {}", card_query),
            PolicyAction::Skill { query, index } => format!("skill {} {:?}", query, index),
            PolicyAction::Switch { .. } => "switch".into(),
            PolicyAction::Tune { .. } => "tune".into(),
            PolicyAction::TryPlay { card_query, safe, .. } => format!("tryPlay{}{}", if *safe { "Safe" } else { "" }, card_query),
            PolicyAction::EndRound => "end_round".into(),
            PolicyAction::Goto(i) => format!("goto {i}"),
            PolicyAction::SetFlag(i, v) => format!("flag {i}={v}"),
            PolicyAction::SetState(v) => format!("state {v}"),
            PolicyAction::Stop => "stop".into(),
        }
    }
}


#[derive(Clone, Debug)]
pub enum DuelStepResult {
    Action { desc: String, result: String, played_card: Option<String>, pass_turn: bool, observe: Option<serde_json::Value> },
    EndRound,
    Stop,
}

fn policy_observe_meta(client: &Client, st_before: &crate::engine::State, action: &PolicyAction) -> Option<serde_json::Value> {
    match action {
        PolicyAction::Play { card_id, .. } | PolicyAction::PlayCardTune { card_id, .. } => {
            let name = client.data().card(card_id).map(|c| c.name.clone()).unwrap_or_else(|| card_id.clone());
            let hi = st_before.hand.iter().position(|e| &e.id == card_id).unwrap_or(0);
            let def = crate::retaim::parse_def_id(card_id, &name);
            Some(serde_json::json!({"kind":"play","index":hi,"card_def":def,"name":name}))
        }
        PolicyAction::Skill { query, index } => {
            let st = st_before;
            let ch = st.characters.get(st.active)?;
            let card = client.data().card(&ch.id)?;
            let cands: Vec<usize> = if let Some(ix) = index { vec![*ix] } else {
                card.skills.iter().enumerate().filter(|(_, s)| !s.kind.contains("Passive") && s.name.to_lowercase().contains(&query.to_lowercase())).map(|(i, _)| i).collect()
            };
            let si = cands.into_iter().find(|&i| {
                // approximate before-state eligibility: skill not passive
                card.skills.get(i).map(|s| !s.kind.contains("Passive")).unwrap_or(false)
            }).unwrap_or(0);
            let sid = {
                let mut ids = crate::retaim::skill_ids_for_pub(&ch.id);
                if ch.id == "1211" {
                    let ousia = ch.statuses.get("pneuma").copied().unwrap_or(0) > 0;
                    ids = if ousia { vec![12121, 12122, 12113] } else { vec![12111, 12112, 12113] };
                }
                let mut ni = 0usize; let mut out = 0u32;
                for (i, sk) in card.skills.iter().enumerate() {
                    if sk.kind.contains("Passive") { continue; }
                    if i == si { out = ids.get(ni).copied().unwrap_or(0); break; }
                    ni += 1;
                }
                out
            };
            let name = card.skills.get(si).map(|s| s.name.clone()).unwrap_or_else(|| query.clone());
            Some(serde_json::json!({"kind":"skill","index":si,"skill_def":sid,"name":name}))
        }
        PolicyAction::Switch { .. } => Some(serde_json::json!({"kind":"switch"})),
        PolicyAction::Tune { .. } => Some(serde_json::json!({"kind":"tune"})),
        _ => None,
    }
}

/// Initialize a Client for a policy game (mulligan + active + start) without running the round loop.
pub fn prepare_policy_client(program: &PolicyProgram, client: &mut Client) -> Result<(), String> {
    client.clear_choices();
    let discard = mulligan_discard_indices(program, client, &program.initial_state);
    let _ = client.confirm_mulligan(&discard);
    let active = resolve_character(client, &program.start_active, true).unwrap_or(0);
    client.choose_initial_active(active).map_err(|e| format!("choose active: {e}"))?;
    client.start_game().map_err(|e| format!("start: {e}"))?;
    Ok(())
}

/// Execute one policy action for duel/bot battles. Unlike PolicyRuntime::step, this never resolves End Phase:
/// it returns EndRound when the policy has no executable action or explicitly ends.
pub fn duel_policy_step(program: &PolicyProgram, runtime: &mut PolicyRuntime, client: &mut Client, trace: bool) -> DuelStepResult {
    if runtime.done { return DuelStepResult::Stop; }
    if client.state().phase != Phase::Action { return DuelStepResult::EndRound; }
    let round = client.state().round;
    if round != runtime.last_round {
        runtime.last_round = round;
        runtime.actions_this_turn = 0;
        if program.reset_flags_each_round { runtime.flags.fill(false); }
    }
    if runtime.actions_this_turn >= program.max_actions_per_turn {
        return DuelStepResult::EndRound;
    }
    let mut last_err: Option<String> = None;
    for _ in 0..300 {
        let mut progressed = false;
        let rules_len = program.stages.get(runtime.stage).map(|s| s.rules.len()).unwrap_or(0);
        for ri in 0..rules_len {
            let rule = match program.stages.get(runtime.stage).and_then(|s| s.rules.get(ri)) {
                Some(r) => r.clone(),
                None => continue,
            };
            if !eval_cond(client, &rule.cond, &runtime.flags, &runtime.state) { continue; }
            match &rule.action {
                PolicyAction::Goto(si) => {
                    runtime.stage = *si;
                    progressed = true;
                    break;
                }
                PolicyAction::SetFlag(idx, val) => {
                    if let Some(f) = runtime.flags.get_mut(*idx) { *f = *val; }
                    if let Some(g) = rule.goto { runtime.stage = g; }
                    progressed = true;
                    break;
                }
                PolicyAction::SetState(v) => {
                    runtime.state = v.clone();
                    if let Some(g) = rule.goto { runtime.stage = g; }
                    progressed = true;
                    break;
                }
                PolicyAction::Stop => {
                    runtime.done = true;
                    return DuelStepResult::Stop;
                }
                _ => {}
            }
            let stage_now = program.stages.get(runtime.stage).map(|s| s.name.clone()).unwrap_or_default();
            let label = describe_action(program, runtime.stage, &rule, client);
            // Official action types: Skills and switches are Combat Actions; card plays are Combat Actions only when the card has the Combat Action tag; Elemental Tuning and other card plays are Fast Actions.
            let pass_turn = match &rule.action {
                PolicyAction::Play { card_id, .. } | PolicyAction::PlayCardTune { card_id, .. } => client.data().card(card_id).map(|c| c.tags.iter().any(|t| t == "Combat Action")).unwrap_or(false),
                PolicyAction::Skill { .. } => true,
                PolicyAction::Switch { .. } => client.state().agile_switch <= 0 && !client.state().player_supports.iter().any(|s| s.name == "Katheryne"),
                PolicyAction::Tune { .. } | PolicyAction::TryPlay { .. } => false,
                _ => false,
            };
            let st_before = client.state().clone();
            match exec_action(client, &rule.action, &mut runtime.flags, &mut runtime.state) {
                Ok(Exec::Done(m)) => {
                    runtime.actions_this_turn += 1;
                    if let Some(g) = rule.goto { runtime.stage = g; }
                    let played_card = match &rule.action {
                        PolicyAction::Play { card_id, .. } | PolicyAction::PlayCardTune { card_id, .. } => client.data().card(card_id).map(|c| c.name.clone()),
                        PolicyAction::TryPlay { card_query, .. } => Some(card_query.clone()),
                        _ => None,
                    };
                    let observe = policy_observe_meta(client, &st_before, &rule.action);
                    if trace { eprintln!("[DUEL R{round} {}:r{}] OK {} — {}", stage_now, rule.line, label, m); }
                    return DuelStepResult::Action { desc: label, result: m, played_card, pass_turn, observe };
                }
                Ok(Exec::DonePass(m)) => {
                    runtime.actions_this_turn += 1;
                    if let Some(g) = rule.goto { runtime.stage = g; }
                    let played_card = match &rule.action {
                        PolicyAction::TryPlay { card_query, .. } => Some(card_query.clone()),
                        _ => None,
                    };
                    let observe = policy_observe_meta(client, &st_before, &rule.action);
                    if trace { eprintln!("[DUEL R{round} {}:r{}] OK {} — {}", stage_now, rule.line, label, m); }
                    return DuelStepResult::Action { desc: label, result: m, played_card, pass_turn: true, observe };
                }
                Ok(Exec::DoneContinue(m)) => {
                    runtime.actions_this_turn += 1;
                    let desc = match &rule.action {
                        PolicyAction::PlayCardTune { card_query, .. } => format!("Elemental Tuning per {card_query}"),
                        _ => label,
                    };
                    let observe = policy_observe_meta(client, &st_before, &rule.action);
                    if trace { eprintln!("[DUEL R{round} {}:r{}] OK {} — {}", stage_now, rule.line, desc, m); }
                    return DuelStepResult::Action { desc, result: m, played_card: None, pass_turn: false, observe };
                }
                Ok(Exec::EndRound) => {
                    runtime.actions_this_turn += 1;
                    if trace { eprintln!("[DUEL R{round} {}:r{}] END {}", stage_now, rule.line, label); }
                    return DuelStepResult::EndRound;
                }
                Ok(Exec::Stage(ns)) => {
                    runtime.stage = ns;
                    progressed = true;
                    break;
                }
                Ok(Exec::Stop) => {
                    runtime.done = true;
                    return DuelStepResult::Stop;
                }
                Err(e) => { last_err = Some(e); continue; }
            }
        }
        if !progressed { break; }
    }
    if trace { if let Some(e) = last_err { eprintln!("[DUEL R{round}] nessuna azione: {e}"); } }
    DuelStepResult::EndRound
}

pub struct PolicySimResult {
    pub games: usize,
    pub mean: f64,
    pub median: i32,
    pub p10: i32,
    pub p90: i32,
    pub max: i32,
    pub ma_r1_rate: f64,
    pub avg_actions: f64,
    pub failures: usize,
    pub elapsed_ms: f64,
    pub last_trace: Vec<String>,
    pub first_trace: Vec<String>,
}

pub fn simulate_policy(program: &PolicyProgram, deck_idx: usize, games: usize, trace: bool) -> Result<PolicySimResult, String> {
    let start = std::time::Instant::now();
    let mut damage = Vec::with_capacity(games);
    let mut ma_count = 0usize; let mut actions_sum = 0usize; let mut failures = 0usize;
    let mut first_trace = vec![]; let mut last_trace = vec![];
    for g in 0..games {
        let mut client = Client::new(deck_idx)?;
        client.set_history_enabled(false);
        client.set_log_enabled(false);
        let want_trace = trace && (g == 0 || g + 1 == games);
        match run_policy_game(program, &mut client, want_trace) {
            Ok(run) => {
                damage.push(run.damage); actions_sum += run.actions; if run.ma_r1 { ma_count += 1; }
                if want_trace { if g == 0 { first_trace = run.trace.clone(); } last_trace = run.trace; }
            }
            Err(e) => { failures += 1; if failures <= 3 { eprintln!("policy game {g} errore: {e}"); } }
        }
    }
    damage.sort();
    let n = damage.len().max(1);
    let mean = damage.iter().sum::<i32>() as f64 / n as f64;
    Ok(PolicySimResult {
        games, mean,
        median: damage.get(damage.len() / 2).copied().unwrap_or(0),
        p10: damage.get(damage.len() / 10).copied().unwrap_or(0),
        p90: damage.get(damage.len() * 9 / 10).copied().unwrap_or(0),
        max: damage.last().copied().unwrap_or(0),
        ma_r1_rate: 100.0 * ma_count as f64 / n as f64,
        avg_actions: actions_sum as f64 / n as f64,
        failures,
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
        last_trace, first_trace,
    })
}


/// Unit test mirati della policy v0 con stati/carte/dadi costruiti a mano.
pub fn run_policy_unit_tests() {
    use crate::engine::{CardInst, Phase, Summon};
    let policy_path = concat!(env!("CARGO_MANIFEST_DIR"), "/policies/linnea_furina_jahoda_livemeta096_v0.policy");
    let src = std::fs::read_to_string(policy_path).expect("policy v0 non trovata");
    let data = crate::model::load_cached_data();
    let deck_idx = data.decks.iter().position(|d| d.name.to_lowercase().contains("livemeta-096")).unwrap_or(0);
    let program = super::compile_policy(&src, &data).expect("compile policy v0");
    let mut pass = 0usize;
    let mut fail = 0usize;
    macro_rules! check {
        ($name:expr, $ok:expr) => {{
            if $ok { pass += 1; println!("PASS: {}", $name); }
            else { fail += 1; println!("FAIL: {}", $name); }
        }};
    }
    macro_rules! check_actions {
        ($name:expr, $acts:expr, $expected:expr) => {{
            let exp: Vec<&str> = $expected;
            let got: Vec<&str> = $acts.iter().map(|s| s.as_str()).collect();
            let ok = got == exp;
            if ok { pass += 1; println!("PASS: {}", $name); }
            else { fail += 1; println!("FAIL: {} — atteso {:?}, ottenuto {:?}", $name, exp, got); }
        }};
    }

    let find_id = |name: &str| -> String {
        data.cards.values().find(|c| c.name == name).map(|c| c.id.clone())
            .unwrap_or_else(|| panic!("carta non trovata: {name}"))
    };
    let hand_ids = |names: &[&str]| -> Vec<String> { names.iter().map(|n| find_id(n)).collect() };

    // ---------- mulligan ----------
    let mulligan_client = |hand: &[&str]| -> Client {
        let mut c = Client::new(deck_idx).unwrap();
        c.set_log_enabled(false);
        let ids = hand_ids(hand);
        c.game_mut().state.hand = ids.into_iter().map(|id| CardInst { id, cr: 0, emp: 0, cond: 0 }).collect();
        c
    };
    let kept_names = |c: &Client, disc: &[usize]| -> Vec<String> {
        c.state().hand.iter().enumerate().filter(|(i, _)| !disc.contains(i))
            .filter_map(|(_, e)| c.data().card(&e.id).map(|cd| cd.name.clone())).collect()
    };
    let same_set = |mut a: Vec<String>, b: &[&str]| -> bool {
        a.sort();
        let mut bb: Vec<String> = b.iter().map(|x| x.to_string()).collect();
        bb.sort();
        a == bb
    };
    {
        let c = mulligan_client(&["Master Adventurer", "Genius's Upgrade Technique", "Cleaning Time", "Strategize"]);
        let disc = mulligan_discard_indices(&program, &c, "muilang");
        let kept = kept_names(&c, &disc);
        check!("mulligan ramo A tiene MA+Genius+Cleaning", same_set(kept, &["Master Adventurer", "Genius's Upgrade Technique", "Cleaning Time"]));
    }
    {
        let c = mulligan_client(&["Strategize", "Genius's Upgrade Technique", "Cleaning Time", "Lost Legacies in the Sand"]);
        let disc = mulligan_discard_indices(&program, &c, "muilang");
        let kept = kept_names(&c, &disc);
        check!("mulligan ramo B NON tiene Genius/Cleaning", same_set(kept, &["Strategize", "Lost Legacies in the Sand"]));
    }
    {
        let c = mulligan_client(&["Witch's Homework", "Genius's Upgrade Technique", "Cleaning Time"]);
        let disc = mulligan_discard_indices(&program, &c, "muilang");
        let kept = kept_names(&c, &disc);
        check!("mulligan Witch attiva ramo A e tiene Genius/Cleaning", same_set(kept, &["Witch's Homework", "Genius's Upgrade Technique", "Cleaning Time"]));
    }
    {
        let c = mulligan_client(&["Lost Legacies in the Sand", "Cleaning Time"]);
        let disc = mulligan_discard_indices(&program, &c, "muilang");
        let kept = kept_names(&c, &disc);
        check!("mulligan tiene sempre Lost Legacies", same_set(kept, &["Lost Legacies in the Sand"]));
    }

    // ---------- setup helper per action phase ----------
    let make_case_prog = |prog: &PolicyProgram, stage: &str, state: &str, active_name: &str, dice: &[&str], hand: &[&str],
                     ma_equipped: bool, salon: bool, energy: i32, discount_used: bool, enemy_toy: bool| -> (Client, PolicyRuntime) {
        let mut c = Client::new(deck_idx).unwrap();
        c.set_log_enabled(false);
        let _ = c.confirm_mulligan(&[]);
        let li = c.state().characters.iter().position(|ch| ch.name == "Linnea").unwrap();
        let _ = c.choose_initial_active(li);
        let _ = c.start_game();
        let ids = hand_ids(hand);
        let ma_id = find_id("Master Adventurer");
        let g = c.game_mut();
        let st = &mut g.state;
        st.phase = Phase::Action;
        st.round = 1;
        st.dice = dice.iter().map(|d| d.to_string()).collect();
        st.hand = ids.into_iter().map(|id| CardInst { id, cr: 0, emp: 0, cond: 0 }).collect();
        st.player_summons.clear();
        st.enemy_summons.clear();
        st.player_supports.clear();
        st.enemy_supports.clear();
        st.player_effects.clear();
        st.enemy_effects.clear();
        st.enemy.hp = 100;
        st.enemy.max_hp = 100;
        st.enemy.aura = None;
        st.enemy.shield = 0;
        st.enemy_team_hp.clear();
        st.pending_damage.clear();
        st.free_switch = 0;
        st.agile_switch = 0;
        st.efficient_switch = 0;
        st.arcane_used = false;
        st.ma_discount_used = discount_used;
        st.total_damage = 0;
        st.next_uid = 1000;
        for ch in &mut st.characters {
            ch.hp = ch.max_hp;
            ch.energy = 0;
            ch.statuses.clear();
            ch.equipment = Default::default();
            ch.carapace = 0;
            ch.nightsoul = 0;
            ch.fighting_spirit = 0;
        }
        let active_idx = st.characters.iter().position(|ch| ch.name == active_name).unwrap();
        st.active = active_idx;
        st.characters[active_idx].energy = energy;
        if ma_equipped {
            let linnea_idx = st.characters.iter().position(|ch| ch.name == "Linnea").unwrap();
            st.characters[linnea_idx].equipment.talent.push(ma_id);
        }
        if salon {
            let uid = st.next_uid; st.next_uid += 1;
            st.player_summons.push(Summon { uid, kind: "salon".into(), name: "Salon Members".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        }
        if enemy_toy {
            let uid = st.next_uid; st.next_uid += 1;
            st.enemy_summons.push(Summon { uid, kind: "toy_guard".into(), name: "Toy Guard".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        }
        let mut rt = PolicyRuntime::new(prog);
        rt.state = state.to_string();
        rt.stage = prog.stage_index(stage).unwrap_or_else(|| panic!("stage non trovato: {stage}"));
        rt.last_round = 1;
        rt.actions_this_turn = 0;
        rt.flags.fill(false);
        if let Some(fi) = prog.flag_index("firstRound") {
            rt.flags[fi] = true; // gli unit test partono dal round 1
        }
        (c, rt)
    };
    let make_case = |stage: &str, state: &str, active_name: &str, dice: &[&str], hand: &[&str],
                     ma_equipped: bool, salon: bool, energy: i32, discount_used: bool, enemy_toy: bool| -> (Client, PolicyRuntime) {
        make_case_prog(&program, stage, state, active_name, dice, hand, ma_equipped, salon, energy, discount_used, enemy_toy)
    };
    let run_turn_with = |prog: &PolicyProgram, c: &mut Client, rt: &mut PolicyRuntime| -> (Vec<String>, bool) {
        let mut acts = Vec::new();
        let mut ended = false;
        for _ in 0..120 {
            match duel_policy_step(prog, rt, c, false) {
                DuelStepResult::Action { desc, .. } => acts.push(desc),
                DuelStepResult::EndRound => { ended = true; break; }
                DuelStepResult::Stop => break,
            }
        }
        (acts, ended)
    };
    let run_turn = |c: &mut Client, rt: &mut PolicyRuntime| -> (Vec<String>, bool) {
        run_turn_with(&program, c, rt)
    };

    // ---------- play_no_MA ----------
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &["Geo", "Geo", "Geo"], &[], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check_actions!("play_no_MA 3 dadi: skill Linnea poi switch Furina + cleanup Lumi", acts, vec!["Usa skill: Countermeasure: Lumi's Battle Cry!", "Cambia in Furina", "Gioca Lumi Unleashes an Impressive Strike!"]);
        check!("play_no_MA 3 dadi: finisce il turno su Furina", ended && c.state().characters[c.state().active].name == "Furina" && c.state().dice.is_empty());
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &["Hydro", "Hydro", "Hydro", "Hydro"], &[], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check_actions!("play_no_MA 4 dadi: switch Furina + Salon", acts, vec!["Cambia in Furina", "Usa skill: Salon Solitaire"]);
        check!("play_no_MA 4 dadi: Salon evocato", ended && c.state().player_summons.iter().any(|s| s.kind == "salon"));
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &["Hydro", "Hydro", "Hydro", "Hydro", "Hydro"], &[], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check_actions!("play_no_MA 5 dadi: switch Furina, Salon, switch Jahoda", acts, vec!["Cambia in Furina", "Usa skill: Salon Solitaire", "Cambia in Jahoda"]);
        check!("play_no_MA 5 dadi: finisce su Jahoda con Salon", ended && c.state().characters[c.state().active].name == "Jahoda" && c.state().player_summons.iter().any(|s| s.kind == "salon"));
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &["Geo", "Geo", "Hydro", "Hydro", "Hydro", "Hydro"], &[], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check_actions!("play_no_MA 6 dadi: skill Linnea, switch Furina, Salon + cleanup Lumi", acts, vec!["Usa skill: Countermeasure: Lumi's Battle Cry!", "Cambia in Furina", "Usa skill: Salon Solitaire", "Gioca Lumi Unleashes an Impressive Strike!"]);
        check!("play_no_MA 6 dadi: turno chiuso", ended && c.state().dice.is_empty());
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &["Cryo", "Cryo"], &[], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check_actions!("play_no_MA 2 dadi: switch Jahoda poi Furina", acts, vec!["Cambia in Jahoda", "Cambia in Furina"]);
        check!("play_no_MA 2 dadi: finisce su Furina", ended && c.state().characters[c.state().active].name == "Furina");
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &["Cryo", "Cryo", "Cryo"], &["Cleaning Time", "Cleaning Time", "Cleaning Time"], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let tunings = acts.iter().filter(|a| a.starts_with("Elemental Tuning")).count();
        check!("play_no_MA tuning: 2 tuning prima della skill", tunings == 2 && acts.get(2).map(|x| x.as_str()) == Some("Usa skill: Countermeasure: Lumi's Battle Cry!"));
        check!("play_no_MA tuning: finisce il turno", ended && c.state().dice.is_empty());
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Furina", &["Cryo", "Cryo", "Cryo"], &["Cleaning Time", "Cleaning Time", "Cleaning Time", "Cleaning Time"], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let tunings = acts.iter().filter(|a| a.starts_with("Elemental Tuning")).count();
        check!("canTune generico Furina: 3 tuning poi Salon", tunings == 3 && acts.get(3).map(|x| x.as_str()) == Some("Usa skill: Salon Solitaire"));
        check!("canTune generico Furina: Salon evocato", ended && c.state().player_summons.iter().any(|s| s.kind == "salon"));
    }

    // ---------- play_MA ----------
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Geo", "Geo"], &["Master Adventurer"], false, true, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check_actions!("play_MA senza talento: equipaggia MA, gioca Silver, poi Capture", acts, vec!["Gioca Master Adventurer su Linnea", "Gioca Silver Capybara", "Usa skill: Capture Protocol"]);
        let linnea_has_ma = c.state().characters.iter().any(|ch| ch.name == "Linnea" && ch.equipment.talent.iter().any(|id| c.data().card(id).map(|cd| cd.name == "Master Adventurer").unwrap_or(false)));
        check!("play_MA senza talento: MA equipaggiato e turno chiuso", ended && linnea_has_ma && !c.state().hand.iter().any(|e| c.data().card(&e.id).map(|cd| cd.name == "Master Adventurer").unwrap_or(false)));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Geo", "Geo", "Geo"], &[], true, true, 2, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check_actions!("play_MA con talento: burst poi Capture 1 dado + cleanup Lumi", acts, vec!["Usa skill: Memo: Survival Guide in Extreme Conditions", "Usa skill: Capture Protocol", "Gioca Lumi Unleashes an Impressive Strike!"]);
        check!("play_MA burst: energia consumata e dadi finiti", ended && c.state().characters.iter().find(|ch| ch.name == "Linnea").map(|ch| ch.energy) == Some(1) && c.state().dice.is_empty());
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Geo"], &[], true, true, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check_actions!("play_MA attacco 1 dado (sconto MA) poi switch tank", acts, vec!["Usa skill: Capture Protocol", "Cambia in Furina"]);
        check!("play_MA attacco 1 dado: sconto consumato", ended && c.state().ma_discount_used);
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Geo", "Geo", "Geo"], &[], true, true, 0, true, true);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA 4 dadi + summon nemico: attacca (Capture Protocol)", acts.first().map(|x| x.as_str()) == Some("Usa skill: Capture Protocol") && ended);
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Geo", "Geo", "Geo"], &[], true, true, 0, true, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA 4 dadi senza summon: Capture Protocol a costo pieno", acts.first().map(|x| x.as_str()) == Some("Usa skill: Capture Protocol") && ended);
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Hydro", "Hydro", "Hydro", "Hydro", "Hydro"], &[], true, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check_actions!("play_MA 5 dadi senza Salon: switch Furina, Salon, switch Jahoda", acts, vec!["Cambia in Furina", "Usa skill: Salon Solitaire", "Cambia in Jahoda"]);
        check!("play_MA 5 dadi: finisce su Jahoda", ended && c.state().characters[c.state().active].name == "Jahoda");
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Geo", "Hydro", "Hydro", "Hydro", "Hydro"], &[], true, false, 0, true, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check_actions!("play_MA 6 dadi senza Salon: Capture, switch Jahoda -> Furina", acts, vec!["Usa skill: Capture Protocol", "Cambia in Jahoda", "Cambia in Furina"]);
        check!("play_MA 6 dadi: Capture eseguita", ended && acts.iter().any(|a| a == "Usa skill: Capture Protocol"));
    }

    // ---------- cleanup Lumi in main ----------
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &[], &["Lumi Unleashes an Impressive Strike!", "Lumi Unleashes a Super-duper Impressive Strike!"], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check_actions!("main cleanup: Super Lumi ha priorità su Lumi normale", acts, vec!["Gioca Lumi Unleashes an Impressive Strike!"]);
        check!("main cleanup: evoca Lumi Super e non Standard", ended && c.state().player_summons.iter().any(|s| s.kind == "lumi_super") && !c.state().player_summons.iter().any(|s| s.kind == "lumi_standard"));
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &[], &["Lumi Unleashes a Super-duper Impressive Strike!"], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check_actions!("main cleanup: solo Lumi normale a fine turno", acts, vec!["Gioca Lumi Unleashes a Super-duper Impressive Strike!"]);
        check!("main cleanup: Lumi Standard + 3 danno", ended && c.state().player_summons.iter().any(|s| s.kind == "lumi_standard") && c.state().enemy.hp == 97);
    }


    // ================= EXTRA COVERAGE =================
    let fillers = ["Ultimate Surfing Buddy!", "Chang the Ninth", "Treasure-Seeking Seelie", "Seats Sacred and Secular", "Collectible: Floating Dendro Fungus"];
    let compile_variant = |call: &str| -> PolicyProgram {
        let mut v = src.trim_end().to_string();
        if v.ends_with('}') { v.pop(); }
        v.push_str(&format!("\n  stage _test_call {{\n    {}\n  }}\n}}\n", call));
        super::compile_policy(&v, &data).expect("compile variant policy")
    };
    let run_call = |call: &str, active_name: &str, dice: &[&str], hand: &[&str], ma_equipped: bool, salon: bool, energy: i32, discount_used: bool, enemy_toy: bool| -> (Vec<String>, bool, Client, PolicyRuntime) {
        let prog = compile_variant(call);
        let (mut c, mut rt) = make_case_prog(&prog, "_test_call", "test", active_name, dice, hand, ma_equipped, salon, energy, discount_used, enemy_toy);
        let (acts, ended) = run_turn_with(&prog, &mut c, &mut rt);
        (acts, ended, c, rt)
    };

    // --- mulligan: ogni carta del ramo A / B ---
    let branch_a_cards = ["Master Adventurer", "Witch's Homework", "Chang the Ninth", "The Legend of Vennessa", "Narration Footnotes", "\"A Blessing From 'M'\"", "Moonsign: Ascendant Gleam"];
    for card in branch_a_cards {
        let (hand, expected): (Vec<&str>, Vec<&str>) = if card == "Master Adventurer" {
            (vec!["Master Adventurer", "Witch's Homework"], vec!["Master Adventurer", "Witch's Homework"])
        } else if card == "Genius's Upgrade Technique" || card == "Cleaning Time" {
            (vec!["Master Adventurer", "Genius's Upgrade Technique", "Cleaning Time"], vec!["Master Adventurer", "Genius's Upgrade Technique", "Cleaning Time"])
        } else {
            (vec!["Master Adventurer", card], vec!["Master Adventurer", card])
        };
        let c = mulligan_client(&hand);
        let disc = mulligan_discard_indices(&program, &c, "muilang");
        let kept = kept_names(&c, &disc);
        check!(&format!("mulligan ramo A tiene {card}"), same_set(kept, &expected));
    }
    for card in ["The Narzissenkreuz Adventure", "Strategize", "Countdown to the Show: 3"] {
        let c = mulligan_client(&[card, "Cleaning Time"]);
        let disc = mulligan_discard_indices(&program, &c, "muilang");
        let kept = kept_names(&c, &disc);
        check!(&format!("mulligan ramo B tiene {card}"), same_set(kept, &[card]));
    }

    // --- main dispatch / stage prendiMA ---
    {
        let (mut c, mut rt) = make_case("main", "muilang", "Linnea", &[], &[], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("main stato muilang -> inizio -> play_no_MA -> end", ended && rt.state == "play_no_MA" && rt.stage == program.stage_index("main").unwrap());
        let _ = acts;
    }
    {
        let (mut c, mut rt) = make_case("main", "inizio", "Linnea", &[], &[], false, false, 0, false, false);
        let (_, ended) = run_turn(&mut c, &mut rt);
        check!("main stato inizio -> prendiMA -> play_no_MA", ended && rt.state == "play_no_MA");
    }
    {
        let (mut c, mut rt) = make_case("main", "play_MA", "Linnea", &[], &[], false, false, 0, false, false);
        let (_, ended) = run_turn(&mut c, &mut rt);
        check!("main stato play_MA -> goto play_MA -> end", ended && rt.state == "play_MA");
    }
    {
        let (mut c, mut rt) = make_case("main", "play_no_MA", "Linnea", &[], &[], false, false, 0, false, false);
        let (_, ended) = run_turn(&mut c, &mut rt);
        check!("main stato play_no_MA -> goto play_no_MA -> end", ended && rt.state == "play_no_MA");
    }
    {
        let (mut c, mut rt) = make_case("main", "stato_boh", "Linnea", &[], &[], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("main stato sconosciuto -> fallback fine_turno", ended && acts.is_empty() && rt.state == "stato_boh");
    }
    {
        let (mut c, mut rt) = make_case("prendiMA", "play_MA", "Linnea", &[], &[], false, false, 0, false, false);
        let (_, ended) = run_turn(&mut c, &mut rt);
        check!("stage prendiMA: goto play_MA se stato play_MA", ended && rt.state == "play_MA");
    }
    {
        let (mut c, mut rt) = make_case("prendiMA", "inizio", "Linnea", &[], &[], false, false, 0, false, false);
        let (_, ended) = run_turn(&mut c, &mut rt);
        check!("stage prendiMA: senza MA passa a play_no_MA", ended && rt.state == "play_no_MA");
    }
    {
        let (mut c, mut rt) = make_case("prendiMA", "inizio", "Linnea", &["Geo", "Geo"], &["Master Adventurer"], false, false, 0, false, false);
        let (_, ended) = run_turn(&mut c, &mut rt);
        check!("prendiMA: MA in mano cambia stato in play_MA", ended && rt.state == "play_MA");
    }

    // --- prendiMA: ogni carta di ricerca e priorità ---
    {
        let (mut c, mut rt) = make_case("prendiMA", "inizio", "Linnea", &["Geo", "Geo"], &["Witch's Homework"], false, false, 0, false, false);
        let (acts, _) = run_turn(&mut c, &mut rt);
        check!("prendiMA: Witch's Homework", acts.first().map(|x| x.as_str()) == Some("tryPlaySafe Witch's Homework"));
    }
    {
        let (mut c, mut rt) = make_case("prendiMA", "inizio", "Linnea", &["Geo", "Geo"], &["Strategize"], false, false, 0, false, false);
        let (acts, _) = run_turn(&mut c, &mut rt);
        check!("prendiMA: Strategize", acts.first().map(|x| x.as_str()) == Some("tryPlaySafe Strategize"));
    }
    {
        let (mut c, mut rt) = make_case("prendiMA", "inizio", "Linnea", &["Geo", "Geo"], &["The Narzissenkreuz Adventure"], false, false, 0, false, false);
        let (acts, _) = run_turn(&mut c, &mut rt);
        check!("prendiMA: Narzissenkreuz", acts.first().map(|x| x.as_str()) == Some("tryPlaySafe The Narzissenkreuz Adventure"));
    }
    {
        let (mut c, mut rt) = make_case("prendiMA", "inizio", "Linnea", &["Geo", "Geo", "Geo", "Geo"], &["Countdown to the Show: 3"], false, false, 0, false, false);
        let (acts, _) = run_turn(&mut c, &mut rt);
        check!("prendiMA: Countdown", acts.first().map(|x| x.as_str()) == Some("tryPlaySafe Countdown to the Show: 3"));
    }
    {
        let (mut c, mut rt) = make_case("prendiMA", "inizio", "Linnea", &["Geo", "Geo", "Geo"], &["Countdown to the Show: 3"], false, false, 0, false, false);
        let (acts, _) = run_turn(&mut c, &mut rt);
        check!("prendiMA: Countdown via tryPlaySafe non parte se lascia 0 dadi", !acts.iter().any(|a| a == "tryPlaySafe Countdown to the Show: 3"));
    }
    {
        let (mut c, mut rt) = make_case("prendiMA", "inizio", "Linnea", &["Cryo"], &["Lost Legacies in the Sand"], false, false, 0, false, false);
        let (acts, _) = run_turn(&mut c, &mut rt);
        check!("prendiMA: Lost Legacies con 1 dado", acts.first().map(|x| x.as_str()) == Some("tryPlay Lost Legacies in the Sand"));
    }
    {
        let (mut c, mut rt) = make_case("prendiMA", "inizio", "Linnea", &[], &["Lost Legacies in the Sand"], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("prendiMA: Lost Legacies si gioca anche con 0 dadi (costo Arcane)", ended && acts.iter().any(|a| a.contains("Lost Legacies")));
    }
    {
        let (mut c, mut rt) = make_case("prendiMA", "inizio", "Linnea", &["Geo", "Geo"], &["Witch's Homework", "Strategize"], false, false, 0, false, false);
        let (acts, _) = run_turn(&mut c, &mut rt);
        check!("prendiMA: priorità Witch > Strategize", acts.first().map(|x| x.as_str()) == Some("tryPlaySafe Witch's Homework"));
    }
    {
        let (mut c, mut rt) = make_case("prendiMA", "inizio", "Linnea", &["Geo", "Geo"], &["Strategize", "The Narzissenkreuz Adventure"], false, false, 0, false, false);
        let (acts, _) = run_turn(&mut c, &mut rt);
        check!("prendiMA: priorità Strategize > Narzissenkreuz", acts.first().map(|x| x.as_str()) == Some("tryPlaySafe Strategize"));
    }
    {
        let (mut c, mut rt) = make_case("prendiMA", "inizio", "Linnea", &["Geo", "Geo"], &["The Narzissenkreuz Adventure", "Countdown to the Show: 3"], false, false, 0, false, false);
        let (acts, _) = run_turn(&mut c, &mut rt);
        check!("prendiMA: priorità Narzissenkreuz > Countdown", acts.first().map(|x| x.as_str()) == Some("tryPlaySafe The Narzissenkreuz Adventure"));
    }
    {
        let (mut c, mut rt) = make_case("prendiMA", "inizio", "Linnea", &["Geo", "Geo", "Geo", "Geo"], &["Countdown to the Show: 3", "Lost Legacies in the Sand"], false, false, 0, false, false);
        let (acts, _) = run_turn(&mut c, &mut rt);
        check!("prendiMA: priorità Countdown > Lost", acts.first().map(|x| x.as_str()) == Some("tryPlaySafe Countdown to the Show: 3"));
    }
    {
        let (mut c, mut rt) = make_case("prendiMA", "inizio", "Linnea", &["Geo"], &["Witch's Homework"], false, false, 0, false, false);
        let (acts, _) = run_turn(&mut c, &mut rt);
        let kept = c.state().hand.iter().any(|e| c.data().card(&e.id).map(|cd| cd.name == "Witch's Homework").unwrap_or(false));
        check!("prendiMA: tryPlaySafe Witch non gioca se lascia 0 dadi", !acts.iter().any(|a| a.contains("Witch's Homework")) && kept);
    }

    // --- doTune: fodder protetto (non tunna carte chiave) ---
    let tune_cards = [
        ("Gambler's Earrings", true),
        ("Countdown to the Show: 3", true),
        ("The Legend of Vennessa", false),
        ("\"A Blessing From 'M'\"", true),
        ("Ultimate Surfing Buddy!", false),
        ("Cleaning Time", true),
        ("Genius's Upgrade Technique", true),
        ("Witch's Homework", false),
        ("Stormterror's Lair", false),
        ("To the Moon", false),
        ("Purr-loined Treasure Flask", true),
        ("\"An Adventure Through the Morning Mist\"", true),
        ("Chang the Ninth", true),
        ("Strategize", false),
        ("Lost Legacies in the Sand", false),
        ("Seats Sacred and Secular", true),
        ("Skyward Harp", true),
        ("Treasure-Seeking Seelie", true),
        ("Collectible: Floating Dendro Fungus", true),
    ];
    for (hand_name, can_tune) in tune_cards {
        let (acts, ended, _, _) = run_call("call doTune()", "Linnea", &["Cryo", "Cryo", "Cryo"], &[hand_name, hand_name, hand_name], false, false, 0, false, false);
        let tuned = acts.iter().any(|a| a.starts_with("Elemental Tuning"));
        check!(&format!("doTune fodder {hand_name} (atteso tunable={can_tune})"), ended && tuned == can_tune);
    }
    {
        let (acts, _, _, _) = run_call("call doTune()", "Linnea", &["Cryo", "Cryo", "Cryo"], &["Chang the Ninth", "Countdown to the Show: 3", "Ultimate Surfing Buddy!"], false, false, 0, false, false);
        check!("doTune protegge Ultimate e tunna un fodder", acts.first().map(|a| a.starts_with("Elemental Tuning") && !a.contains("Ultimate Surfing Buddy!")).unwrap_or(false));
    }
    {
        let (acts, ended, _, _) = run_call("call canTune(1)", "Linnea", &["Cryo", "Cryo"], &["Chang the Ninth"], false, false, 0, false, false);
        check!("canTune: hand_size <= dadi_necessari NON tunna", ended && acts.is_empty());
    }
    {
        let (acts, ended, _, _) = run_call("call canTune(1)", "Linnea", &["Geo", "Geo"], &["Chang the Ninth", "Strategize"], false, false, 0, false, false);
        check!("canTune: can_tune_useful false NON tunna", ended && acts.is_empty());
    }
    {
        let (acts, _, _, _) = run_call("call canTune(1)", "Linnea", &["Cryo", "Cryo"], &["Chang the Ninth", "Strategize"], false, false, 0, false, false);
        check!("canTune: vero -> chiama doTune", acts.first().map(|a| a.starts_with("Elemental Tuning")).unwrap_or(false));
    }

    // --- can_skill Jahoda ---
    {
        let (acts, ended, _, _) = run_call("call can_skill()", "Jahoda", &["Anemo", "Anemo", "Anemo"], &[], false, false, 0, false, false);
        check!("can_skill Jahoda: usa Savvy Strategy", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Savvy Strategy: Splitting the Spoils"));
    }
    {
        let (acts, ended, _, _) = run_call("call can_skill()", "Jahoda", &["Cryo", "Cryo", "Cryo"], &fillers, false, false, 0, false, false);
        let tunings = acts.iter().filter(|a| a.starts_with("Elemental Tuning")).count();
        check!("can_skill Jahoda: tuning poi Savvy Strategy", ended && tunings == 3 && acts.get(3).map(|x| x.as_str()) == Some("Usa skill: Savvy Strategy: Splitting the Spoils"));
    }

    // --- can_burst: tutte le branch ---
    {
        let (acts, ended, _, _) = run_call("call can_burst()", "Linnea", &["Cryo", "Cryo", "Cryo", "Cryo"], &fillers, false, false, 2, false, false);
        let tunings = acts.iter().filter(|a| a.starts_with("Elemental Tuning")).count();
        check!("can_burst Linnea: tuning poi Memo", ended && tunings == 3 && acts.get(3).map(|x| x.as_str()) == Some("Usa skill: Memo: Survival Guide in Extreme Conditions"));
    }
    {
        let (acts, ended, _, _) = run_call("call can_burst()", "Furina", &["Hydro", "Hydro", "Hydro", "Hydro"], &[], false, false, 2, false, false);
        check!("can_burst Furina: Let the People Rejoice", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Let the People Rejoice"));
    }
    {
        let (acts, ended, _, _) = run_call("call can_burst()", "Furina", &["Cryo", "Cryo", "Cryo", "Cryo"], &fillers, false, false, 2, false, false);
        let tunings = acts.iter().filter(|a| a.starts_with("Elemental Tuning")).count();
        check!("can_burst Furina: tuning poi Let the People Rejoice", ended && tunings == 4 && acts.get(4).map(|x| x.as_str()) == Some("Usa skill: Let the People Rejoice"));
    }
    {
        let (acts, ended, _, _) = run_call("call can_burst()", "Jahoda", &["Anemo", "Anemo", "Anemo"], &[], false, false, 2, false, false);
        check!("can_burst Jahoda: Hidden Aces", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Hidden Aces: Seven Tools of the Hunter"));
    }
    {
        let (acts, ended, _, _) = run_call("call can_burst()", "Jahoda", &["Cryo", "Cryo", "Cryo"], &fillers, false, false, 2, false, false);
        let tunings = acts.iter().filter(|a| a.starts_with("Elemental Tuning")).count();
        check!("can_burst Jahoda: tuning poi Hidden Aces", ended && tunings == 3 && acts.get(3).map(|x| x.as_str()) == Some("Usa skill: Hidden Aces: Seven Tools of the Hunter"));
    }
    for ch in ["Linnea", "Furina", "Jahoda"] {
        let dice: Vec<&str> = match ch { "Linnea" => vec!["Geo"; 4], "Furina" => vec!["Hydro"; 4], _ => vec!["Anemo"; 3] };
        let (acts, ended, _, _) = run_call("call can_burst()", ch, &dice, &[], false, false, 1, false, false);
        check!(&format!("can_burst {ch}: energia < 2 NON burst"), ended && acts.is_empty());
    }

    // --- use_attack: tutte le branch ---
    {
        let (acts, ended, _, _) = run_call("call use_attack()", "Furina", &["Hydro", "Hydro", "Hydro"], &[], false, false, 0, false, false);
        check!("use_attack non-Linnea: nessuna azione", ended && acts.is_empty());
    }
    {
        let (acts, ended, _, _) = run_call("call use_attack()", "Linnea", &["Cryo", "Cryo"], &["Master Adventurer", "Chang the Ninth"], false, false, 0, false, false);
        let ok = acts.len() >= 2 && acts[0].starts_with("Elemental Tuning") && acts[1] == "Gioca Master Adventurer su Linnea";
        check!("use_attack senza talento: tuning Geo poi equip MA", ended && ok);
    }
    {
        let (acts, ended, _, _) = run_call("call use_attack()", "Linnea", &["Geo", "Geo", "Geo"], &[], false, false, 0, false, false);
        check!("use_attack senza talento e senza MA: Capture Protocol", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Capture Protocol"));
    }
    {
        let (acts, ended, _, _) = run_call("call use_attack()", "Linnea", &["Cryo", "Cryo", "Cryo", "Cryo"], &["Chang the Ninth", "Strategize"], false, false, 0, false, false);
        let ok = acts.len() >= 2 && acts[0].starts_with("Elemental Tuning") && acts[1] == "Usa skill: Capture Protocol";
        check!("use_attack senza talento: tuning poi Capture Protocol", ended && ok);
    }
    {
        let (acts, ended, _, _) = run_call("call use_attack()", "Linnea", &["Cryo", "Cryo"], &["Chang the Ninth", "Strategize"], true, false, 0, false, false);
        let ok = acts.len() >= 2 && acts[0].starts_with("Elemental Tuning") && acts[1] == "Usa skill: Capture Protocol";
        check!("use_attack talento+sconto: tuning poi Capture", ended && ok);
    }
    {
        let (acts, ended, _, _) = run_call("call use_attack()", "Linnea", &["Geo", "Geo"], &[], true, false, 0, false, false);
        check!("use_attack talento+sconto: Capture diretto", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Capture Protocol"));
    }
    {
        let (acts, ended, _, _) = run_call("call use_attack()", "Linnea", &["Cryo", "Cryo", "Cryo", "Cryo"], &["Chang the Ninth", "Strategize"], true, false, 0, true, false);
        let ok = acts.len() >= 2 && acts[0].starts_with("Elemental Tuning") && acts[1] == "Usa skill: Capture Protocol";
        check!("use_attack talento senza sconto: tuning poi Capture", ended && ok);
    }
    {
        let (acts, ended, _, _) = run_call("call use_attack()", "Linnea", &["Geo", "Geo", "Geo"], &[], true, false, 0, true, false);
        check!("use_attack talento senza sconto: Capture diretto", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Capture Protocol"));
    }

    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Cryo", "Cryo", "Cryo", "Cryo", "Cryo"], &["Master Adventurer", "Chang the Ninth"], false, false, 0, false, false);
        c.game_mut().state.deck.clear();
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = acts.iter().any(|a| a.starts_with("Elemental Tuning")) && acts.iter().any(|a| a == "Gioca Master Adventurer su Linnea");
        check!("play_MA 5 dadi off-color + fodder: tuning Geo poi equip MA", ended && ok);
    }
    // --- Lumi: limiti summon / can_play false ---
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &[], &["Lumi Unleashes an Impressive Strike!"], false, false, 0, false, false);
        {
            let st = &mut c.game_mut().state;
            for i in 0..4 {
                st.player_summons.push(Summon { uid: 2000 + i, kind: "silver".into(), name: "Silver Capybara".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
            }
        }
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("Lumi unleash: summon_count >= 4 blocca il play", ended && acts.is_empty());
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &[], &["Lumi Unleashes an Impressive Strike!"], false, false, 0, false, false);
        {
            let st = &mut c.game_mut().state;
            st.player_summons.push(Summon { uid: 2000, kind: "lumi_super".into(), name: "Lumi: Super Power Form".into(), usage: 1, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        }
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("Lumi unleash: Lumi già in campo blocca il play", ended && acts.is_empty());
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &[], &["Lumi Unleashes a Super-duper Impressive Strike!"], false, false, 0, false, false);
        {
            let st = &mut c.game_mut().state;
            st.player_summons.push(Summon { uid: 2000, kind: "lumi_super".into(), name: "Lumi: Super Power Form".into(), usage: 1, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        }
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("Lumi normale: Lumi già in campo blocca il play", ended && acts.is_empty());
    }

    // --- play_no_MA: branch extra ---
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Furina", &["Geo"], &["Master Adventurer"], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_no_MA: prendiMA trova MA e passa a play_MA", ended && rt.state == "play_MA" && acts.is_empty());
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Furina", &["Hydro", "Hydro", "Hydro", "Hydro"], &[], false, true, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_no_MA Salon attivo: Furina/Jahoda -> switch Linnea", ended && acts.first().map(|x| x.as_str()) == Some("Cambia in Linnea"));
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &["Geo", "Geo", "Geo", "Geo"], &[], false, true, 2, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = acts.first().map(|x| x.as_str()) == Some("Usa skill: Memo: Survival Guide in Extreme Conditions") && acts.iter().any(|a| a == "Cambia in Furina") && acts.iter().any(|a| a.starts_with("Gioca Lumi Unleashes an Impressive Strike!"));
        check!("play_no_MA Salon attivo: burst Linnea, tank switch, cleanup Lumi", ended && ok);
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &["Geo", "Geo", "Geo"], &[], false, true, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = acts.first().map(|x| x.as_str()) == Some("Usa skill: Countermeasure: Lumi's Battle Cry!") && acts.iter().any(|a| a == "Cambia in Furina");
        check!("play_no_MA Salon attivo: skill Linnea (senza burst)", ended && ok);
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &["Cryo", "Cryo"], &[], false, true, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_no_MA Salon attivo 2 dadi: tank switch Furina/Jahoda", ended && acts.len() == 2 && acts[0] == "Cambia in Furina" && acts[1] == "Cambia in Jahoda");
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &["Cryo"], &[], false, true, 0, false, false);
        {
            let st = &mut c.game_mut().state;
            let furina = st.characters.iter().position(|ch| ch.name == "Furina").unwrap();
            st.characters[furina].hp = 0;
        }
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_no_MA Salon attivo: Furina morta -> tank Jahoda", ended && acts.first().map(|x| x.as_str()) == Some("Cambia in Jahoda"));
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Furina", &["Hydro", "Hydro", "Hydro"], &[], false, true, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_no_MA Salon attivo Furina 3 dadi: Soloist senza switch Linnea", ended && acts == vec!["Usa skill: Soloist's Solicitation"]);
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Jahoda", &["Cryo"], &[], false, true, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_no_MA Salon attivo Jahoda 1 dado: switch Furina", ended && acts.first().map(|x| x.as_str()) == Some("Cambia in Furina"));
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Linnea", &["Cryo"], &[], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_no_MA 1 dado senza Salon: switch Furina", ended && acts == vec!["Cambia in Furina"]);
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Jahoda", &["Cryo", "Cryo"], &[], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_no_MA senza Salon Jahoda: switch Furina", ended && acts == vec!["Cambia in Furina"]);
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Furina", &["Cryo", "Cryo"], &[], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_no_MA senza Salon Furina 2 dadi: nessuna azione", ended && acts.is_empty());
    }

    // --- play_MA: branch extra ---
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Geo", "Hydro", "Hydro", "Hydro", "Hydro"], &["Master Adventurer"], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = acts.first().map(|x| x.as_str()) == Some("Gioca Master Adventurer su Linnea") && acts.iter().any(|a| a == "Cambia in Furina") && acts.iter().any(|a| a == "Usa skill: Salon Solitaire");
        check!("play_MA 6 dadi senza talento: equip MA poi Furina Salon", ended && ok);
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Hydro", "Hydro", "Hydro", "Hydro", "Hydro"], &["Master Adventurer"], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA 5 dadi senza talento: NON equip MA, va su Furina", ended && acts.first().map(|x| x.as_str()) == Some("Cambia in Furina"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Geo"], &["Master Adventurer"], false, true, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let linnea_has_ma = c.state().characters.iter().any(|ch| ch.name == "Linnea" && ch.equipment.talent.iter().any(|id| c.data().card(id).map(|cd| cd.name == "Master Adventurer").unwrap_or(false)));
        check!("play_MA senza talento 2 dadi con Salon: equip MA", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Master Adventurer su Linnea") && linnea_has_ma);
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Geo", "Geo", "Hydro", "Hydro", "Hydro", "Hydro"], &[], true, false, 2, true, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = acts.first().map(|x| x.as_str()) == Some("Usa skill: Memo: Survival Guide in Extreme Conditions") && acts.iter().any(|a| a == "Cambia in Furina") && acts.iter().any(|a| a == "Usa skill: Salon Solitaire");
        check!("play_MA 7 dadi senza Salon: burst Linnea poi Furina Salon", ended && ok);
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Geo", "Hydro", "Hydro", "Hydro", "Hydro"], &[], true, false, 2, true, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA 6 dadi senza Salon: Capture Protocol", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Capture Protocol"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Hydro", "Hydro", "Hydro", "Hydro", "Hydro"], &[], true, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA 6 dadi senza Salon: attacco 1 dado consentito", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Capture Protocol"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Hydro", "Hydro", "Hydro", "Hydro", "Hydro"], &[], true, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA 5 dadi senza Salon: attacco 1 dado NON consentito", ended && acts.first().map(|x| x.as_str()) == Some("Cambia in Furina"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Geo", "Geo", "Geo", "Geo", "Geo", "Geo"], &[], true, false, 0, true, true);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA 7 dadi senza Salon + summon: attacco consentito", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Capture Protocol"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Geo", "Geo", "Geo", "Geo", "Geo"], &[], true, false, 0, true, true);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA 6 dadi senza Salon + summon: Capture Protocol", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Capture Protocol"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Cryo"], &[], true, false, 0, true, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA 1 dado senza Salon: switch Furina", ended && acts.first().map(|x| x.as_str()) == Some("Cambia in Furina"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Cryo", "Cryo"], &[], true, false, 0, true, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = acts.len() >= 2 && acts[0] == "Cambia in Jahoda" && acts[1] == "Cambia in Furina";
        check!("play_MA 2 dadi senza Salon: switch Jahoda -> switch Furina", ended && ok);
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Jahoda", &["Cryo", "Cryo"], &[], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA senza Salon Jahoda: switch Furina", ended && acts.first().map(|x| x.as_str()) == Some("Cambia in Furina"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Furina", &["Cryo", "Cryo"], &[], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA senza Salon Furina 2 dadi: nessuna azione", ended && acts.is_empty());
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Furina", &["Geo", "Geo", "Geo", "Geo"], &[], true, true, 0, true, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA Salon attivo Furina 4 dadi: switch Linnea", ended && acts.first().map(|x| x.as_str()) == Some("Cambia in Linnea"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Furina", &["Geo", "Geo", "Geo", "Geo"], &[], true, true, 0, true, false);
        {
            let st = &mut c.game_mut().state;
            let li = st.characters.iter().position(|ch| ch.name == "Linnea").unwrap();
            st.characters[li].hp = 0;
        }
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA Salon attivo: Linnea morta NON switch Linnea", ended && !acts.iter().any(|a| a == "Cambia in Linnea"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Cryo"], &[], true, true, 0, true, false);
        {
            let st = &mut c.game_mut().state;
            let furina = st.characters.iter().position(|ch| ch.name == "Furina").unwrap();
            st.characters[furina].hp = 0;
        }
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA Salon attivo: Furina morta -> tank Jahoda", ended && acts.first().map(|x| x.as_str()) == Some("Cambia in Jahoda"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Furina", &["Cryo", "Cryo", "Cryo"], &[], false, true, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA Salon attivo Furina 3 dadi: nessuno switch", ended && acts.is_empty());
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Jahoda", &["Cryo"], &[], false, true, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA Salon attivo Jahoda 1 dado: switch Furina", ended && acts.first().map(|x| x.as_str()) == Some("Cambia in Furina"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Cryo", "Cryo"], &["Gambler's Earrings", "Gambler's Earrings"], true, true, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = acts.len() >= 2 && acts[0].starts_with("Elemental Tuning") && acts[1] == "Usa skill: Capture Protocol";
        check!("play_MA attacco 1 dado senza Geo: tuning poi Capture", ended && ok);
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Cryo", "Cryo", "Cryo", "Cryo"], &["Gambler's Earrings", "Gambler's Earrings"], true, true, 0, true, true);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = acts.len() >= 2 && acts[0].starts_with("Elemental Tuning") && acts[1] == "Usa skill: Capture Protocol";
        check!("play_MA attacco summon senza Geo: tuning poi Capture", ended && ok);
    }


    // --- scenari completi: X dadi, Linnea attiva, con/senza MA, Salon sì/no, 0..6 dadi ---
    let final_active = |c: &Client| c.state().characters.get(c.state().active).map(|ch| ch.name.clone()).unwrap_or_default();
    let scenario = |with_ma: bool, salon_active: bool, x: usize| -> (Vec<String>, bool, String, usize, bool) {
        let dice_vec: Vec<String> = if x == 0 {
            vec![]
        } else if salon_active {
            vec!["Geo".to_string(); x]
        } else {
            match x {
                1 | 2 => vec!["Cryo".to_string(); x],
                3 => vec!["Geo".to_string(); 3],
                4 | 5 => vec!["Hydro".to_string(); x],
                6 => vec!["Geo".into(), "Geo".into(), "Hydro".into(), "Hydro".into(), "Hydro".into(), "Hydro".into()],
                _ => vec!["Geo".to_string(); x],
            }
        };
        let dice_refs: Vec<&str> = dice_vec.iter().map(|d| d.as_str()).collect();
        let (stage, state) = if with_ma { ("play_MA", "play_MA") } else { ("play_no_MA", "play_no_MA") };
        let (mut c, mut rt) = make_case(stage, state, "Linnea", &dice_refs, &[], with_ma, salon_active, 0, true, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let switched = acts.iter().any(|a| a.starts_with("Cambia in"));
        (acts, ended, final_active(&c), c.state().dice.len(), switched)
    };
    let exp_no_ma_no_salon = ["Linnea", "Furina", "Furina", "Furina", "Furina", "Jahoda", "Furina"];
    let exp_no_ma_salon = ["Linnea", "Furina", "Jahoda", "Furina", "Jahoda", "Furina", "Jahoda"];
    let exp_ma_no_salon = ["Linnea", "Furina", "Furina", "Linnea", "Furina", "Jahoda", "Furina"];
    let exp_ma_salon = ["Linnea", "Furina", "Jahoda", "Linnea", "Furina", "Jahoda", "Linnea"];
    for x in 0..=6usize {
        for (with_ma, salon_active, expected) in [
            (false, false, exp_no_ma_no_salon[x]),
            (false, true, exp_no_ma_salon[x]),
            (true, false, exp_ma_no_salon[x]),
            (true, true, exp_ma_salon[x]),
        ] {
            let (acts, ended, active, dice_left, switched) = scenario(with_ma, salon_active, x);
            let ok = ended && active == expected && (dice_left == 0 || (with_ma && !salon_active && x == 6 && dice_left == 1)) && (x == 0 || switched || acts.iter().any(|a| a == "Usa skill: Capture Protocol"));
            if !ok {
                println!("  scenario debug: with_ma={with_ma} salon={salon_active} x={x} ended={ended} active={active} (exp {expected}) dice_left={dice_left} acts={acts:?}");
            }
            check!(&format!("scenario X={x} {} Salon={} -> {expected}", if with_ma { "con MA" } else { "senza MA" }, if salon_active { "attivo" } else { "non attivo" }), ok);
        }
    }


    // ================= PLAY CARD / PLAYCARDTUNE =================
    let run_call_setup = |call: &str, active_name: &str, dice: &[&str], hand: &[&str], ma_equipped: bool, salon: bool, energy: i32, discount_used: bool, enemy_toy: bool, setup: &dyn Fn(&mut Client)| -> (Vec<String>, bool, Client, PolicyRuntime) {
        let prog = compile_variant(call);
        let (mut c, mut rt) = make_case_prog(&prog, "_test_call", "test", active_name, dice, hand, ma_equipped, salon, energy, discount_used, enemy_toy);
        setup(&mut c);
        let (acts, ended) = run_turn_with(&prog, &mut c, &mut rt);
        (acts, ended, c, rt)
    };
    let clear_deck = |c: &mut Client| { c.game_mut().state.deck.clear(); };
    let no_setup = |_c: &mut Client| {};

    // playCardTune: carte playable / tuning / no tuning possibile
    {
        let (acts, ended, _, _) = run_call_setup("playCardTune \"Strategize\"", "Linnea", &["Geo", "Geo"], &["Strategize"], false, false, 0, false, false, &clear_deck);
        check!("playCardTune: carta già giocabile", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Strategize"));
    }
    {
        let (acts, ended, c, _) = run_call_setup("playCardTune \"Countdown to the Show: 3\"", "Linnea", &["Cryo", "Cryo", "Geo"], &["Countdown to the Show: 3", "Cleaning Time", "Cleaning Time"], false, false, 0, false, false, &clear_deck);
        let tunings = acts.iter().filter(|a| a.starts_with("Elemental Tuning") || a.starts_with("Tuning per")).count();
        let played = acts.iter().position(|a| a == "Gioca Countdown to the Show: 3");
        check!("playCardTune Countdown: 2 tuning poi gioca (dadi 2 off-color)", ended && tunings == 2 && played == Some(2) && c.state().dice.iter().all(|d| d == "Omni"));
    }
    {
        let (acts, ended, c, _) = run_call_setup("playCardTune \"Countdown to the Show: 3\"", "Linnea", &["Cryo", "Cryo", "Geo"], &["Countdown to the Show: 3"], false, false, 0, false, false, &clear_deck);
        let kept = c.state().hand.iter().any(|e| c.data().card(&e.id).map(|cd| cd.name == "Countdown to the Show: 3").unwrap_or(false));
        check!("playCardTune Countdown: NON scarta la carta target se non ha altre carte", ended && acts.is_empty() && kept);
    }
    {
        let (acts, ended, _, _) = run_call_setup("playCardTune \"Countdown to the Show: 3\"", "Linnea", &["Geo", "Geo"], &["Countdown to the Show: 3", "Cleaning Time"], false, false, 0, false, false, &clear_deck);
        check!("playCardTune Countdown: pochi dadi totali -> nessun tuning", ended && acts.is_empty());
    }
    {
        let (acts, ended, _, _) = run_call_setup("playCardTune \"Master Adventurer\"", "Linnea", &["Cryo", "Cryo"], &["Master Adventurer"], false, false, 0, false, false, &clear_deck);
        check!("playCardTune: carta senza costo same non tunna", ended && acts.is_empty());
    }
    {
        let (acts, ended, c, _) = run_call_setup("playCardTune \"A Blessing From\" on \"Toy Guard\"", "Linnea", &[], &["\"A Blessing From 'M'\""], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            let st = &mut cl.game_mut().state;
            st.player_summons.push(Summon { uid: 1, kind: "toyguard".into(), name: "Toy Guard".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        });
        let ok = acts.first().map(|a| a.contains("A Blessing From") && a.ends_with("su Toy Guard")).unwrap_or(false);
        check!("playCardTune: A Blessing target Toy Guard", ended && ok && !c.state().player_summons.iter().any(|s| s.kind == "toyguard") && c.state().dice.len() == 2);
    }

    // playCardMA: Narration Footnotes / Toy Guard
    {
        let (acts, ended, c, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["Narration Footnotes"], false, false, 0, false, false, &clear_deck);
        check!("playCardMA: Narration gioca se nemico non ha Toy", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Narration Footnotes") && c.state().player_summons.iter().any(|s| s.kind == "toyguard") && c.state().enemy_summons.iter().any(|s| s.kind == "enemy_toy"));
    }
    {
        let (acts, ended, c, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["Narration Footnotes"], false, false, 0, false, true, &clear_deck);
        let kept = c.state().hand.iter().any(|e| c.data().card(&e.id).map(|cd| cd.name == "Narration Footnotes").unwrap_or(false));
        check!("playCardMA: Narration NON gioca se nemico ha già Toy", ended && acts.is_empty() && kept);
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["Narration Footnotes"], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            let st = &mut cl.game_mut().state;
            st.player_summons.push(Summon { uid: 1, kind: "toyguard".into(), name: "Toy Guard".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        });
        check!("playCardMA: Narration NON gioca se abbiamo già Toy", ended && acts.is_empty());
    }

    // playCard: singole carte
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["Strategize"], false, false, 0, false, false, &clear_deck);
        check!("playCard: Strategize", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Strategize"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["Chang the Ninth"], false, false, 0, false, false, &clear_deck);
        check!("playCard: Chang the Ninth", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Chang the Ninth"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["Genius's Upgrade Technique"], false, false, 0, false, false, &clear_deck);
        check!("playCard: Genius's Upgrade Technique", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Genius's Upgrade Technique"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["Moonsign: Ascendant Gleam"], false, false, 0, false, false, &clear_deck);
        check!("playCard: Moonsign Ascendant Gleam", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Moonsign: Ascendant Gleam"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["The Narzissenkreuz Adventure"], false, false, 0, false, false, &clear_deck);
        check!("playCard: Narzissenkreuz Adventure", ended && acts.first().map(|x| x.as_str()) == Some("Gioca The Narzissenkreuz Adventure"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Hydro", "Hydro", "Hydro", "Hydro", "Hydro"], &["Treasure-Seeking Seelie"], false, false, 0, false, false, &clear_deck);
        check!("playCard: Seelie anche con 5 dadi", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Treasure-Seeking Seelie"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Hydro", "Hydro", "Hydro", "Hydro", "Hydro", "Hydro"], &["Treasure-Seeking Seelie"], false, false, 0, false, false, &clear_deck);
        check!("playCard: Seelie con 6 dadi", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Treasure-Seeking Seelie"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["Cleaning Time"], false, false, 0, false, false, &clear_deck);
        check!("playCard: Cleaning NON senza status in mano", ended && acts.is_empty());
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["Cleaning Time"], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            cl.game_mut().state.hand[0].cr = 1;
        });
        check!("playCard: Cleaning con CR in mano", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Cleaning Time"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["Cleaning Time"], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            cl.game_mut().state.hand[0].emp = 1;
        });
        check!("playCard: Cleaning con Empowerment in mano", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Cleaning Time"));
    }

    // Vennessa + Countdown: Venessa prima, poi Countdown
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo", "Geo", "Geo", "Geo", "Geo"], &["The Legend of Vennessa", "Countdown to the Show: 3"], false, false, 0, false, false, &clear_deck);
        check_actions!("playCard: combo Vennessa -> Countdown", acts, vec!["Gioca The Legend of Vennessa", "Gioca Countdown to the Show: 3"]);
        check!("playCard: combo Vennessa -> Countdown finisce turno", ended);
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Cryo", "Cryo", "Geo"], &["Countdown to the Show: 3", "Cleaning Time", "Cleaning Time"], false, false, 0, false, false, &clear_deck);
        let tunings = acts.iter().filter(|a| a.starts_with("Elemental Tuning") || a.starts_with("Tuning per")).count();
        let played = acts.iter().position(|a| a == "Gioca Countdown to the Show: 3");
        check!("playCard: Countdown con tuning automatico", ended && tunings == 2 && played == Some(2));
    }

    // A Blessing + Toy / 2 Silver Capybara
    {
        let (acts, ended, c, _) = run_call_setup("call playCard()", "Linnea", &[], &["Narration Footnotes", "\"A Blessing From 'M'\""], false, false, 0, false, false, &clear_deck);
        let ok = acts.len() == 2
            && acts[0] == "Gioca Narration Footnotes"
            && acts[1].contains("A Blessing From")
            && acts[1].ends_with("su Toy Guard");
        check!("playCard: sinergia Narration -> A Blessing su Toy Guard", ended && ok && c.state().dice.len() == 2);
    }
    {
        let (acts, ended, c, _) = run_call_setup("call playCard()", "Linnea", &[], &["\"A Blessing From 'M'\"", "Silver Capybara", "Silver Capybara"], false, false, 0, false, false, &clear_deck);
        let ok = acts.len() == 3
            && acts[0] == "Gioca Silver Capybara"
            && acts[1].contains("A Blessing From")
            && acts[1].ends_with("su Silver Capybara")
            && acts[2] == "Gioca Silver Capybara";
        check!("playCard: sinergia 2 Silver Capybara + A Blessing", ended && ok && c.state().player_summons.iter().any(|s| s.kind == "silver") && c.state().dice.len() == 2);
    }
    {
        let (acts, ended, c, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo", "Geo"], &["Fierce Companion", "Friendly Companion"], false, false, 0, false, false, &clear_deck);
        let ok = acts.len() >= 2 && acts[0] == "Gioca Fierce Companion" && acts[1] == "Gioca Friendly Companion";
        check!("playCard: sinergia Fierce -> Friendly", ended && ok && c.state().player_summons.iter().any(|s| s.kind == "fierce"));
    }


    // ================= LETHAL / ORDER / ULTIMATE SURFING =================
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo", "Geo"], &["Fell Dragon's Awakening", "Friendly Companion"], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            let st = &mut cl.game_mut().state;
            st.enemy.hp = 4;
            st.flags.fell_summon_discards = 4;
        });
        let ok = acts.len() >= 2 && acts[0] == "Gioca Fell Dragon's Awakening" && acts[1].contains("Friendly Companion") && acts[1].ends_with("su Fell");
        if !ok { println!("DEBUG lethal Fell+Friendly: ended={ended} acts={acts:?}"); }
        check!("lethal Fell+Friendly: summona Fell poi Friendly su Fell", ended && ok);
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["Fell Dragon's Awakening", "Friendly Companion"], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            let st = &mut cl.game_mut().state;
            st.enemy.hp = 5; // danno Fell = 5, NON > 5
            st.flags.fell_summon_discards = 4;
        });
        check!("lethal Fell: danno == vita nemico NON summona Fell", ended && !acts.iter().any(|a| a.contains("Fell Dragon")));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Cryo", "Cryo"], &["Fierce Companion", "Friendly Companion"], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            let st = &mut cl.game_mut().state;
            st.enemy.hp = 2;
            st.player_summons.push(Summon { uid: 1, kind: "toyguard".into(), name: "Toy Guard".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        });
        let ok = acts.len() >= 2 && acts[0] == "Gioca Fierce Companion" && acts[1].contains("Friendly Companion") && acts[1].ends_with("su Fierce");
        check!("lethal Fierce+Friendly: summona Fierce poi Friendly su Fierce", ended && ok);
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Cryo", "Cryo"], &["Fierce Companion", "Friendly Companion"], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            let st = &mut cl.game_mut().state;
            st.enemy.hp = 10;
            st.player_summons.push(Summon { uid: 1, kind: "toyguard".into(), name: "Toy Guard".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        });
        let friendly_targeted = acts.iter().any(|a| a.contains("Friendly Companion") && a.ends_with("su Fierce"));
        check!("lethal Fierce: non lethal NON usa Friendly targettato su Fierce", ended && !friendly_targeted);
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Geo", "Geo"], &["Narration Footnotes", "Master Adventurer"], false, false, 0, false, false);
        c.game_mut().state.deck.clear();
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = acts.len() >= 2 && acts[0] == "Gioca Narration Footnotes" && acts[1] == "Gioca Master Adventurer su Linnea";
        // dopo MA, la Capture gratuita sul Toy Guard nemico deve creare Friendly Companion
        if !ok { println!("DEBUG Narration->MA acts={acts:?} ended={ended}"); }
        check!("ordine: Narration prima di MA e Capture su Toy nemico", ended && ok);
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Geo", "Geo", "Geo"], &["Narration Footnotes", "Master Adventurer"], false, false, 0, false, false);
        c.game_mut().state.deck.clear();
        let (_, _) = run_turn(&mut c, &mut rt);
        let generated = c.state().hand.iter().any(|e| c.data().card(&e.id).map(|cd| cd.name == "Friendly Companion" || cd.name == "Silver Capybara" || cd.name == "Fierce Companion").unwrap_or(false));
        let silver_on_field = c.state().player_summons.iter().any(|s| s.kind == "silver");
        check!("sinergia Narration->MA: Capture genera token da summon nemico", generated || silver_on_field);
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Furina", &[], &["Ultimate Surfing Buddy!"], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            let st = &mut cl.game_mut().state;
            st.round = 1;
            st.player_summons.push(Summon { uid: 1, kind: "toyguard".into(), name: "Toy Guard".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
            st.enemy_summons.push(Summon { uid: 2, kind: "enemy_toy".into(), name: "Toy Guard".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        });
        check!("Ultimate Surfing Buddy: non Linnea + round 1 + 2 summon", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Ultimate Surfing Buddy!"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &[], &["Ultimate Surfing Buddy!"], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            let st = &mut cl.game_mut().state;
            st.player_summons.push(Summon { uid: 1, kind: "toyguard".into(), name: "Toy Guard".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
            st.enemy_summons.push(Summon { uid: 2, kind: "enemy_toy".into(), name: "Toy Guard".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        });
        check!("Ultimate Surfing Buddy: NON si gioca se attivo Linnea", ended && acts.is_empty());
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Furina", &[], &["Ultimate Surfing Buddy!"], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            let st = &mut cl.game_mut().state;
            st.round = 4;
            st.player_summons.push(Summon { uid: 1, kind: "toyguard".into(), name: "Toy Guard".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
            st.enemy_summons.push(Summon { uid: 2, kind: "enemy_toy".into(), name: "Toy Guard".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        });
        check!("Ultimate Surfing Buddy: NON si gioca dopo round 3", ended && acts.is_empty());
    }


    // ================= NORMAL ATTACK LETHAL (FURINA / JAHODA) =================
    {
        let (acts, ended, c, _) = run_call_setup("call playCard()", "Furina", &["Hydro", "Hydro", "Hydro"], &[], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            cl.game_mut().state.enemy.hp = 2;
        });
        check!("normal_attack_lethal Furina: Soloist letale a 2 HP", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Soloist's Solicitation") && c.state().enemy.hp <= 0);
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Furina", &["Hydro", "Hydro", "Hydro"], &[], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            cl.game_mut().state.enemy.hp = 3;
        });
        check!("normal_attack_lethal Furina: 3 HP NON è letale", ended && acts.is_empty());
    }
    {
        let (acts, ended, c, _) = run_call_setup("call playCard()", "Jahoda", &["Anemo", "Anemo", "Anemo"], &[], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            cl.game_mut().state.enemy.hp = 2;
        });
        check!("normal_attack_lethal Jahoda: Strike letale a 2 HP", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Strike While the Arrow's Hot") && c.state().enemy.hp <= 0);
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Jahoda", &["Anemo", "Anemo", "Anemo"], &[], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            cl.game_mut().state.enemy.hp = 3;
        });
        check!("normal_attack_lethal Jahoda: 3 HP NON è letale", ended && acts.is_empty());
    }


    // ================= firstRound / smartSwitch =================
    {
        let (mut c, mut rt) = make_case("main", "muilang", "Linnea", &[], &[], false, false, 0, false, false);
        rt.flags.fill(false);
        let (_, ended) = run_turn(&mut c, &mut rt);
        let fi = program.flag_index("firstRound").unwrap();
        check!("main: imposta flag firstRound nel round 1", ended && rt.flags.get(fi).copied().unwrap_or(false));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Furina", &["Geo", "Geo", "Geo"], &[], false, false, 0, false, false);
        rt.flags[program.flag_index("firstRound").unwrap()] = false;
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("smartSwitch R2: Furina -> Linnea se Linnea puo' usare Countermeasure", ended && acts.first().map(|x| x.as_str()) == Some("Cambia in Linnea"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Cryo", "Cryo"], &[], false, true, 0, false, false);
        {
            let st = &mut c.game_mut().state;
            let fu = st.characters.iter().position(|ch| ch.name == "Furina").unwrap();
            st.characters[fu].hp = 1;
        }
        rt.flags[program.flag_index("firstRound").unwrap()] = false;
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("smartSwitch R2: Linnea sana e Furina bassa NON switcha", ended && !acts.iter().any(|a| a.starts_with("Cambia in")));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Linnea", &["Cryo", "Cryo"], &[], false, true, 0, false, false);
        {
            let st = &mut c.game_mut().state;
            let li = st.characters.iter().position(|ch| ch.name == "Linnea").unwrap();
            st.characters[li].hp = 5;
        }
        rt.flags[program.flag_index("firstRound").unwrap()] = false;
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("smartSwitch R2: Linnea bassa -> tank switch Furina", ended && acts.iter().any(|a| a == "Cambia in Furina"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Jahoda", &["Cryo", "Cryo", "Cryo"], &[], false, false, 0, false, false);
        rt.flags[program.flag_index("firstRound").unwrap()] = false;
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = acts.len() >= 2 && acts[0] == "Cambia in Furina" && acts[1] == "Cambia in Linnea";
        check!("smartSwitch R2: Jahoda -> Furina -> Linnea e poi stop", ended && ok);
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Jahoda", &["Anemo", "Anemo", "Anemo"], &[], false, false, 0, false, false);
        rt.flags[program.flag_index("firstRound").unwrap()] = false;
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("smartSwitch R2: Jahoda ruota comunque a Furina", ended && acts.first().map(|x| x.as_str()) == Some("Cambia in Furina"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Furina", &["Cryo"], &[], false, false, 0, false, false);
        rt.flags[program.flag_index("firstRound").unwrap()] = false;
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("smartSwitch R2: Furina con 1 dado non switcha Linnea", ended && !acts.iter().any(|a| a == "Cambia in Linnea"));
    }


    // ================= OVERFLOW / CLEANUP / SMARTSWITCH LINNEA DEAD =================
    {
        let (mut c, mut rt) = make_case("play_no_MA", "test", "Linnea", &["Geo", "Geo"], &["Strategize"; 10], false, false, 0, false, false);
        c.game_mut().state.deck.clear();
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("overflow Strategize: mano 10 NON gioca (draw 2)", ended && !acts.iter().any(|a| a.contains("Strategize")));
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "test", "Linnea", &["Geo", "Geo"], &["Strategize"; 9], false, false, 0, false, false);
        c.game_mut().state.deck.clear();
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("overflow Strategize: mano 9 gioca (arriva a 10)", ended && acts.first().map(|a| a.contains("Strategize")).unwrap_or(false));
    }
    {
        let (acts, ended, c, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo", "Geo", "Geo"], &["Countdown to the Show: 3"; 8], false, false, 0, false, false, &clear_deck);
        check!("overflow Countdown: mano 8 NON gioca (draw 4)", ended && acts.is_empty() && c.state().hand.len() == 8);
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo", "Geo", "Geo"], &["Countdown to the Show: 3"; 7], false, false, 0, false, false, &clear_deck);
        check!("overflow Countdown: mano 7 gioca (arriva a 10)", ended && acts.first().map(|a| a.starts_with("Gioca") && a.contains("Countdown")).unwrap_or(false));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call prendiMA()", "Linnea", &["Geo", "Geo"], &["Strategize"; 10], false, false, 0, false, false, &clear_deck);
        check!("overflow prendiMA: Strategize mano 10 NON parte", ended && acts.is_empty());
    }
    {
        let (acts, ended, _, _) = run_call_setup("call prendiMA()", "Linnea", &["Geo", "Geo"], &["Countdown to the Show: 3"; 8], false, false, 0, false, false, &clear_deck);
        check!("overflow prendiMA: Countdown mano 7+ NON parte", ended && !acts.iter().any(|a| a.contains("Countdown")));
    }
    {
        let (mut c, mut rt) = make_case("main", "boh", "Linnea", &["Cryo"], &["Collectible: Floating Dendro Fungus"; 9], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let tuned = acts.iter().any(|a| a.starts_with("Elemental Tuning"));
        check!("fine round: mano 9 -> tuning per evitare overflow", ended && tuned && c.state().hand.len() <= 8);
    }
    {
        let (mut c, mut rt) = make_case("main", "boh", "Linnea", &["Cryo"], &["Collectible: Floating Dendro Fungus"; 8], false, false, 0, false, false);
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("fine round: mano 8 -> nessun tuning overflow", ended && acts.is_empty() && c.state().hand.len() == 8);
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Furina", &["Cryo", "Cryo"], &[], false, false, 0, false, false);
        {
            let st = &mut c.game_mut().state;
            let li = st.characters.iter().position(|ch| ch.name == "Linnea").unwrap();
            st.characters[li].hp = 0;
        }
        rt.flags[program.flag_index("firstRound").unwrap()] = false;
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("smartSwitch: non si attiva se Linnea e' morta", ended && acts.is_empty());
    }


    // ================= ENDGAME (LINNEA MORTA) =================
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Furina", &["Hydro", "Hydro", "Hydro"], &[], false, false, 0, false, false);
        {
            let st = &mut c.game_mut().state;
            let li = st.characters.iter().position(|ch| ch.name == "Linnea").unwrap();
            st.characters[li].hp = 0;
        }
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = rt.state == "endgame" && acts.iter().any(|a| a == "Usa skill: Soloist's Solicitation");
        check!("endgame: Linnea morta -> stato endgame + attacco Furina", ended && ok);
    }
    {
        let (mut c, mut rt) = make_case("play_no_MA", "play_no_MA", "Jahoda", &["Anemo", "Cryo", "Cryo"], &[], false, false, 0, false, false);
        {
            let st = &mut c.game_mut().state;
            let li = st.characters.iter().position(|ch| ch.name == "Linnea").unwrap();
            st.characters[li].hp = 0;
        }
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = rt.state == "endgame" && acts.iter().any(|a| a == "Usa skill: Strike While the Arrow's Hot");
        check!("endgame: Linnea morta -> stato endgame + attacco Jahoda", ended && ok);
    }
    {
        let (mut c, mut rt) = make_case("endgame", "endgame", "Furina", &["Hydro", "Hydro", "Hydro", "Hydro"], &["Strategize"], false, false, 0, false, false);
        c.game_mut().state.deck.clear();
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = acts.iter().any(|a| a == "Gioca Strategize") && acts.iter().any(|a| a == "Usa skill: Soloist's Solicitation");
        check!("endgame: playCard (Strategize) + attacco Furina", ended && ok);
    }
    {
        let (mut c, mut rt) = make_case("main", "endgame", "Furina", &["Hydro", "Hydro", "Hydro"], &[], false, false, 0, false, false);
        {
            let st = &mut c.game_mut().state;
            let li = st.characters.iter().position(|ch| ch.name == "Linnea").unwrap();
            st.characters[li].hp = 0;
        }
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = rt.state == "endgame" && acts.iter().any(|a| a == "Usa skill: Soloist's Solicitation");
        check!("main: dispatch a endgame con Linnea morta", ended && ok);
    }


    // ================= OLD POLICY CARD FEATURES =================
    {
        let (acts, ended, c, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["Master Adventurer"], true, false, 0, true, false, &clear_deck);
        let linnea_has_ma = c.state().characters.iter().any(|ch| ch.name == "Linnea" && ch.equipment.talent.iter().any(|id| c.data().card(id).map(|cd| cd.name == "Master Adventurer").unwrap_or(false)));
        check!("playCard: secondo MA refresha discount ed equip", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Master Adventurer su Linnea") && linnea_has_ma && !c.state().ma_discount_used);
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["Witch's Homework"], true, false, 0, true, false, &clear_deck);
        check!("playCard: Witch cerca talenti finché non ne ha 2", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Witch's Homework"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo", "Geo", "Geo"], &["Witch's Homework", "Master Adventurer"], false, false, 0, false, false, &clear_deck);
        check_actions!("playCard: prima MA se in mano, poi Witch con 1 talento trovato", acts, vec!["Gioca Master Adventurer su Linnea", "Gioca Witch's Homework", "Gioca Silver Capybara"]);
        check!("playCard: MA poi Witch finisce turno", ended);
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo"], &["Witch's Homework", "Master Adventurer"], true, false, 0, false, false, &clear_deck);
        check!("playCard: Witch NON giocata con 2 talenti trovati (equipaggiato + mano)", ended && !acts.iter().any(|a| a.contains("Witch's Homework")));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call use_attack()", "Linnea", &["Geo", "Geo", "Geo"], &["Master Adventurer"], true, false, 0, true, false, &clear_deck);
        check!("use_attack: attacco non a 1 dado + MA in mano -> gioca MA", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Master Adventurer su Linnea"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo", "Geo"], &["Fell Dragon's Awakening"], true, false, 0, true, false, &|cl: &mut Client| {
            clear_deck(cl);
            cl.game_mut().state.flags.fell_summon_discards = 3;
        });
        check!("playCard: Fell Dragon non-letale con 4 danni", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Fell Dragon's Awakening"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo", "Geo"], &["Fell Dragon's Awakening"], true, false, 0, true, false, &|cl: &mut Client| {
            clear_deck(cl);
            cl.game_mut().state.flags.fell_summon_discards = 2;
        });
        check!("playCard: Fell Dragon non-letale NON giocato con <4 danni", ended && !acts.iter().any(|a| a.contains("Fell Dragon")));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &[], &["\"A Blessing From 'M'\"", "Cleaning Time", "Cleaning Time", "Cleaning Time", "Cleaning Time", "Cleaning Time", "Cleaning Time", "Cleaning Time", "Cleaning Time"], true, false, 0, true, false, &|cl: &mut Client| {
            clear_deck(cl);
            cl.game_mut().state.player_summons.push(Summon { uid: 1, kind: "salon".into(), name: "Salon Members".into(), usage: 2, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
        });
        let ok = acts.first().map(|a| a.starts_with("Gioca") && a.contains("A Blessing From")).unwrap_or(false);
        check!("playCard: A Blessing overflow mano >=9 su summon", ended && ok);
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo", "Geo", "Geo", "Geo"], &["Purr-loined Treasure Flask"], true, false, 0, true, false, &clear_deck);
        check!("playCard: Purr con >=5 dadi", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Purr-loined Treasure Flask"));
    }

    // ================= LETHAL FAST-PATH / ENDGAME SKILLS =================
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo", "Geo"], &[], false, false, 2, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            cl.game_mut().state.enemy.hp = 3;
        });
        check!("lethal fast-path: Memo burst a <=3 HP", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Memo: Survival Guide in Extreme Conditions"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo", "Geo"], &["Lumi Unleashes a Super-duper Impressive Strike!"], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            cl.game_mut().state.enemy.hp = 3;
        });
        check!("lethal fast-path: Lumi Super-duper a <=3 HP", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Lumi Unleashes a Super-duper Impressive Strike!"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo", "Geo"], &["Lumi Unleashes an Impressive Strike!"], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            cl.game_mut().state.enemy.hp = 3;
        });
        let ok = acts.first().map(|x| x.as_str()) == Some("Usa skill: Countermeasure: Lumi's Battle Cry!") && acts.iter().any(|a| a == "Gioca Lumi Unleashes a Super-duper Impressive Strike!");
        check!("lethal fast-path: Countermeasure upgrade poi Lumi Super-duper", ended && ok);
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Linnea", &["Geo", "Geo", "Geo", "Geo"], &["Purr-loined Treasure Flask"], false, false, 0, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            cl.game_mut().state.enemy.hp = 3;
        });
        check!("lethal fast-path: Purr a <=3 HP", ended && acts.first().map(|x| x.as_str()) == Some("Gioca Purr-loined Treasure Flask"));
    }
    {
        let (acts, ended, _, _) = run_call_setup("call playCard()", "Jahoda", &["Anemo", "Anemo", "Anemo"], &[], false, false, 2, false, false, &|cl: &mut Client| {
            clear_deck(cl);
            cl.game_mut().state.enemy.hp = 3;
        });
        check!("lethal fast-path: Jahoda Hidden Aces a <=3 HP", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Hidden Aces: Seven Tools of the Hunter"));
    }
    {
        let (mut c, mut rt) = make_case("endgame", "endgame", "Furina", &["Hydro", "Hydro", "Hydro", "Hydro"], &[], false, false, 2, false, false);
        {
            let st = &mut c.game_mut().state;
            let li = st.characters.iter().position(|ch| ch.name == "Linnea").unwrap();
            st.characters[li].hp = 0;
        }
        c.game_mut().state.deck.clear();
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("endgame: Furina burst Let the People Rejoice", ended && acts.iter().any(|a| a == "Usa skill: Let the People Rejoice"));
    }
    {
        let (mut c, mut rt) = make_case("endgame", "endgame", "Jahoda", &["Anemo", "Anemo", "Anemo"], &[], false, false, 2, false, false);
        {
            let st = &mut c.game_mut().state;
            let li = st.characters.iter().position(|ch| ch.name == "Linnea").unwrap();
            st.characters[li].hp = 0;
        }
        c.game_mut().state.deck.clear();
        let (acts, ended) = run_turn(&mut c, &mut rt);
        let ok = acts.iter().any(|a| a == "Usa skill: Hidden Aces: Seven Tools of the Hunter");
        check!("endgame: Jahoda Hidden Aces", ended && ok);
    }

    {
        let (mut c, mut rt) = make_case("endgame", "endgame", "Jahoda", &["Anemo", "Anemo", "Anemo"], &[], false, false, 0, false, false);
        {
            let st = &mut c.game_mut().state;
            let li = st.characters.iter().position(|ch| ch.name == "Linnea").unwrap();
            st.characters[li].hp = 0;
        }
        c.game_mut().state.deck.clear();
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("endgame: Jahoda Savvy Strategy prima di Strike", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Savvy Strategy: Splitting the Spoils"));
    }

    // ================= FURINA ACTIVE CHAIN =================
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Furina", &["Hydro", "Hydro", "Hydro", "Hydro"], &[], false, false, 2, false, false);
        c.game_mut().state.deck.clear();
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA Furina attiva: burst Let the People Rejoice prima di Salon", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Let the People Rejoice"));
    }
    {
        let (mut c, mut rt) = make_case("play_MA", "play_MA", "Furina", &["Hydro", "Cryo", "Cryo"], &[], false, false, 0, false, false);
        c.game_mut().state.deck.clear();
        let (acts, ended) = run_turn(&mut c, &mut rt);
        check!("play_MA Furina attiva senza Salon: fallback Soloist se non può tunare a Salon", ended && acts.first().map(|x| x.as_str()) == Some("Usa skill: Soloist's Solicitation"));
    }

    println!("\nPolicy unit tests: {} passati, {} falliti", pass, fail);
    if fail > 0 { std::process::exit(1); }
}
