//! Single owner / controller for the Genius Invokation TCG sandbox.
//! Both the headless CLI and the desktop GUI only call methods on `Client`;
//! the GUI contains no battle rules, no deck logic and no dice/card handling.
use crate::engine::*;
use crate::model::*;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct EquipTargetInfo {
    pub index: usize,
    pub name: String,
    pub valid: bool,
    pub reason: String,
    pub current: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SummonChoiceInfo {
    pub index: usize,
    pub name: String,
    pub usage: i32,
    pub kind: String,
}

#[derive(Clone, Debug)]
pub struct CardOptionInfo {
    pub index: usize,
    pub label: String,
    pub value: usize,
    pub title: String,
    pub description: String,
}

#[derive(Clone, Debug)]
pub struct PendingOption {
    pub hand_index: usize,
    pub card_name: String,
    pub prompt: String,
    pub options: Vec<CardOptionInfo>,
    pub default_index: usize,
}

#[derive(Clone, Debug)]
pub enum PlayOutcome {
    Done(String),
    ChooseEquip { hand_index: usize, card_name: String, targets: Vec<EquipTargetInfo> },
    ChooseSummon { hand_index: usize, card_name: String, summons: Vec<SummonChoiceInfo> },
    ChooseOption { hand_index: usize, card_name: String, prompt: String, options: Vec<CardOptionInfo> },
}

#[derive(Clone, Debug)]
pub enum CharacterClick {
    Active,
    Chosen(String),
    ConfirmSwitch { target: usize, name: String, cost: String },
    NotAllowed,
}

#[derive(Clone)]
pub struct Client {
    data: Arc<Data>,
    game: Game,
    deck_idx: usize,
    pending_equip: Option<usize>,
    pending_switch: Option<usize>,
    pending_tuning: Option<usize>,
    pending_ablessing: Option<usize>,
    pending_option: Option<PendingOption>,
    last_message: String,
}

impl Client {
    pub fn new(deck_idx: usize) -> Result<Self, String> {
        let data = load_cached_data();
        let idx = deck_idx.min(data.decks.len().saturating_sub(1));
        let deck = data.decks.get(idx).cloned().ok_or("Nessun deck disponibile")?;
        let game = Game::new(data.clone(), deck);
        Ok(Self { data, game, deck_idx: idx, pending_equip: None, pending_switch: None, pending_tuning: None, pending_ablessing: None, pending_option: None, last_message: String::new() })
    }
    pub fn deck_count(&self) -> usize { self.data.decks.len() }
    pub fn deck_idx(&self) -> usize { self.deck_idx }
    pub fn deck_name(&self) -> &str { &self.game.deck_name }
    pub fn data(&self) -> &Data { &self.data }
    pub fn game(&self) -> &Game { &self.game }
    pub(crate) fn game_mut(&mut self) -> &mut Game { &mut self.game }
    pub fn state(&self) -> &State { &self.game.state }
    pub fn log(&self) -> &[LogEntry] { &self.game.log }
    pub fn can_undo(&self) -> bool { !self.game.history.is_empty() }
    pub fn history_len(&self) -> usize { self.game.history.len() }
    pub fn last_message(&self) -> &str { &self.last_message }
    pub fn pending_equip(&self) -> Option<usize> { self.pending_equip }
    pub fn pending_switch(&self) -> Option<usize> { self.pending_switch }
    pub fn pending_tuning(&self) -> Option<usize> { self.pending_tuning }
    pub fn pending_ablessing(&self) -> Option<usize> { self.pending_ablessing }
    pub fn pending_option(&self) -> Option<PendingOption> { self.pending_option.clone() }
    pub fn deck_def(&self, idx: usize) -> Option<&DeckDef> { self.data.decks.get(idx) }

    fn record(&mut self, r: Result<String, String>) -> Result<String, String> {
        match &r {
            Ok(m) => { if !m.is_empty() { self.last_message = m.clone(); } }
            Err(e) => self.last_message = format!("⚠ {e}"),
        }
        r
    }
    pub fn clear_choices(&mut self) { self.pending_equip = None; self.pending_switch = None; self.pending_tuning = None; self.pending_ablessing = None; self.pending_option = None; }
    pub fn set_history_enabled(&mut self, on: bool) { self.game.set_history_enabled(on); }
    pub fn set_log_enabled(&mut self, on: bool) { self.game.set_log_enabled(on); }

    pub fn load_deck(&mut self, idx: usize) -> Result<String, String> {
        if idx >= self.data.decks.len() { return Err("Deck non valido".into()); }
        let d = self.data.decks[idx].clone();
        self.deck_idx = idx;
        self.game = Game::new(self.data.clone(), d.clone());
        self.clear_choices();
        self.record(Ok(format!("Caricato: {}", d.name)))
    }
    pub fn load_share_code(&mut self, code: &str) -> Result<String, String> {
        let deck = self.data.deck_by_share_code(code, "Deck importato")?;
        self.game = Game::new(self.data.clone(), deck);
        self.clear_choices();
        self.record(Ok("Deck importato".into()))
    }
    pub fn reset(&mut self) -> Result<String, String> {
        self.game.reset(); self.clear_choices();
        self.record(Ok(format!("Deck ricaricato: {}", self.game.deck_name)))
    }
    pub fn undo(&mut self) -> Result<String, String> { self.clear_choices(); let r = self.game.undo(); self.record(r) }

    // ----- preparation / flow -----
    pub fn confirm_mulligan(&mut self, indices: &[usize]) -> Result<String, String> { self.clear_choices(); let r = self.game.confirm_mulligan(indices); self.record(r) }
    pub fn choose_initial_active(&mut self, index: usize) -> Result<String, String> { self.clear_choices(); let r = self.game.choose_active(index); self.record(r) }
    pub fn start_game(&mut self) -> Result<String, String> { self.clear_choices(); let r = self.game.start_game(); self.record(r) }
    pub fn end_round(&mut self) -> Result<String, String> { self.clear_choices(); let r = self.game.end_round(); self.record(r) }

    // ----- characters / switch confirmation -----
    pub fn click_character(&mut self, index: usize) -> CharacterClick {
        let st = &self.game.state;
        if index >= st.characters.len() { return CharacterClick::NotAllowed; }
        if st.phase == Phase::Mulligan { return CharacterClick::NotAllowed; }
        if st.phase == Phase::Choose {
            return match self.choose_initial_active(index) { Ok(m) => CharacterClick::Chosen(m), Err(_) => CharacterClick::NotAllowed };
        }
        if st.phase != Phase::Action { return CharacterClick::NotAllowed; }
        if index == st.active { return CharacterClick::Active; }
        let free = st.free_switch > 0 || st.efficient_switch > 0;
        let cost = if free { "gratis (Changing Shifts / Agile Switch)".to_string() } else { "1 dado qualsiasi".to_string() };
        self.pending_switch = Some(index);
        CharacterClick::ConfirmSwitch { target: index, name: st.characters[index].name.clone(), cost }
    }
    pub fn confirm_switch(&mut self) -> Result<String, String> {
        match self.pending_switch.take() {
            Some(i) => { let r = self.game.choose_active(i); self.record(r) }
            None => Err("Nessuno switch in attesa".into()),
        }
    }
    pub fn switch_now(&mut self, index: usize) -> Result<String, String> { self.clear_choices(); let r = self.game.choose_active(index); self.record(r) }
    pub fn cancel_choice(&mut self) { self.clear_choices(); }

    // ----- cards / equip / tuning -----
    pub fn play_hand(&mut self, hand_index: usize) -> Result<PlayOutcome, String> { self.play_hand_on(hand_index, None) }
    fn card_options_for(&self, card: &CardDef) -> Option<(String, Vec<CardOptionInfo>, usize)> {
        match card.name.as_str() {
            "Lost Legacies in the Sand" => {
                let options = vec![
                    CardOptionInfo {
                        index: 0, label: "Opzione A".into(), value: 0,
                        title: "Mano avversaria".into(),
                        description: "Metti in fondo al mazzo avversario la carta con il costo attuale più alto nella sua mano.".into(),
                    },
                    CardOptionInfo {
                        index: 1, label: "Opzione B".into(), value: 1,
                        title: "Cicla la tua mano".into(),
                        description: "Metti tutte le carte della tua mano in fondo al tuo mazzo, poi pesca lo stesso numero di carte + 1.".into(),
                    },
                ];
                Some(("Scegli una delle due opzioni:".into(), options, 1))
            }
            "Windbound Execution" => {
                let azure = self.game.in_team("Columbina") && self.game.state.enemy.aura.as_deref().map(|a| a.contains("Electro")).unwrap_or(false);
                let options = vec![
                    CardOptionInfo {
                        index: 0, label: "Opzione A".into(), value: 0,
                        title: "Four Winds' Ascension".into(),
                        description: "All'inizio del prossimo round: rimuovi 1 dado, switcha a Varka e prepara Four Winds' Ascension (6 Anemo DMG).".into(),
                    },
                    CardOptionInfo {
                        index: 1, label: "Opzione B".into(), value: 1,
                        title: "Azure Devour".into(),
                        description: "All'inizio del prossimo round: rimuovi 1 dado, switcha a Varka, concedi l'infusione elementale corrispondente e prepara 2 usi di Azure Devour (2 Physical DMG ciascuno, convertiti dall'infusione).".into(),
                    },
                ];
                Some(("Scegli un'opzione:".into(), options, if azure { 1 } else { 0 }))
            }
            "Friendly Companion" => {
                let eligible: Vec<(usize, String, i32, i32)> = self.game.state.player_summons.iter().enumerate()
                    .filter(|(_, s)| s.usage > 0)
                    .map(|(i, s)| {
                        let score = match s.kind.as_str() {
                            "fierce" => 1000,
                            "fell" => 900 + s.dmg_stacks * 80,
                            "salon" => 700,
                            "moondrift" => 600 + s.extra_dmg * 80,
                            "lumi_super" => 650,
                            "lumi_standard" => 600,
                            "piercing_iceridge" => 550,
                            k if k.starts_with("half_tulpa") => 500,
                            "toyguard" | "toy_guard" => 450,
                            "silver" => 10,
                            _ => 300,
                        };
                        (i, s.name.clone(), s.usage, score)
                    }).collect();
                if eligible.is_empty() { return None; }
                let options: Vec<CardOptionInfo> = eligible.iter().enumerate().map(|(pos, (i, name, usage, _))| CardOptionInfo {
                    index: pos,
                    label: format!("Opzione {}", (b'A' + pos as u8) as char),
                    value: *i,
                    title: format!("{name} (usage {usage})"),
                    description: "Aumenta di 1 gli Usage e attiva subito l'effetto End Phase di questo summon.".into(),
                }).collect();
                let best_pos = eligible.iter().enumerate().max_by_key(|(_, (_, _, _, score))| *score).map(|(pos, _)| pos).unwrap_or(0);
                Some(("Scegli il summon da estendere:".into(), options, best_pos))
            }
            "Quick Knit" => {
                let eligible: Vec<(usize, String, i32, i32)> = self.game.state.player_summons.iter().enumerate()
                    .filter(|(_, s)| s.usage > 0)
                    .map(|(i, s)| {
                        let base = match s.kind.as_str() {
                            "fierce" => 100, "fell" => 95, "turbo_twirly" => 65, "lumi_super" => 90,
                            "fell_other" => 85, "guoba" => 80, "pyronado" => 78, "lumi_standard" => 70,
                            "salon" => 60, "moondrift" => 55, "solar" => 50, "oz" => 45,
                            "toyguard" | "toy_guard" => 40, k if k.starts_with("half_tulpa") => 35,
                            "silver" => 0, _ => 30,
                        };
                        let bonus = if s.kind == "silver" { 0 } else { (s.extra_dmg + s.dmg_stacks + s.ferocity) * 5 };
                        let score = base + bonus - s.usage * 2;
                        (i, s.name.clone(), s.usage, score)
                    }).collect();
                if eligible.is_empty() { return None; }
                let options: Vec<CardOptionInfo> = eligible.iter().enumerate().map(|(pos, (i, name, usage, _))| CardOptionInfo {
                    index: pos,
                    label: format!("Opzione {}", (b'A' + pos as u8) as char),
                    value: *i,
                    title: format!("{name} (usage {usage})"),
                    description: "Aumenta di 1 gli Usage di questo summon.".into(),
                }).collect();
                let best_pos = eligible.iter().enumerate().max_by_key(|(_, (_, _, _, score))| *score).map(|(pos, _)| pos).unwrap_or(0);
                Some(("Scegli il summon da potenziare:".into(), options, best_pos))
            }
            _ => None,
        }
    }

    /// GUI variant: asks the user which friendly summon to discard when playing A Blessing From 'M',
    /// and shows explicit option choices for cards like Lost Legacies in the Sand / Windbound Execution.
    pub fn play_hand_replacing_support(&mut self, hand_index: usize, support_index: usize) -> Result<PlayOutcome, String> {
        let r = self.game.play_card_replacing_support(hand_index, None, support_index);
        match r {
            Ok(m) => { self.record(Ok(m.clone()))?; Ok(PlayOutcome::Done(m)) }
            Err(e) => { self.record(Err(e.clone()))?; Err(e) }
        }
    }

    pub fn play_hand_interactive(&mut self, hand_index: usize) -> Result<PlayOutcome, String> {
        if self.game.state.phase == Phase::Action {
            if let Some(entry) = self.game.state.hand.get(hand_index).cloned() {
                if let Some(card) = self.game.card_inst(&entry).cloned() {
                    if card.name == "\"A Blessing From 'M'\"" && !self.game.state.player_summons.is_empty() {
                        if !self.can_play_hand_index(hand_index) { return self.play_hand(hand_index); }
                        let summons = self.game.state.player_summons.iter().enumerate().map(|(i, s)| SummonChoiceInfo {
                            index: i, name: s.name.clone(), usage: s.usage, kind: s.kind.clone(),
                        }).collect();
                        self.clear_choices();
                        self.pending_ablessing = Some(hand_index);
                        self.last_message = format!("Scegli il summon da scartare per {}", card.name);
                        return Ok(PlayOutcome::ChooseSummon { hand_index, card_name: card.name, summons });
                    }
                    if let Some((prompt, options, default_index)) = self.card_options_for(&card) {
                        if !self.can_play_hand_index(hand_index) { return self.play_hand(hand_index); }
                        self.clear_choices();
                        self.pending_option = Some(PendingOption {
                            hand_index,
                            card_name: card.name.clone(),
                            prompt: prompt.clone(),
                            options: options.clone(),
                            default_index,
                        });
                        self.last_message = format!("{}: scegli un'opzione", card.name);
                        return Ok(PlayOutcome::ChooseOption { hand_index, card_name: card.name, prompt, options });
                    }
                }
            }
        }
        self.play_hand(hand_index)
    }

    pub fn confirm_option(&mut self, option_index: usize) -> Result<String, String> {
        let pending = self.pending_option.take().ok_or("Nessuna scelta opzione in attesa")?;
        let Some(opt) = pending.options.get(option_index).cloned() else {
            self.pending_option = Some(pending);
            return Err("Opzione non valida".into());
        };
        let r = self.game.play_card_with_option(pending.hand_index, None, opt.value);
        self.record(r)
    }
    pub fn confirm_ablessing(&mut self, summon_index: usize) -> Result<String, String> {
        let hand_i = self.pending_ablessing.take().ok_or("Nessuna scelta summon in attesa")?;
        if summon_index >= self.game.state.player_summons.len() {
            self.pending_ablessing = Some(hand_i);
            return Err("Summon non valido".into());
        }
        let r = self.game.play_card_with_ablessing(hand_i, None, summon_index);
        self.record(r)
    }
    pub fn play_hand_with_ablessing(&mut self, hand_index: usize, summon_index: usize) -> Result<PlayOutcome, String> {
        let r = self.game.play_card_with_ablessing(hand_index, None, summon_index);
        match r {
            Ok(m) => { self.pending_equip = None; self.record(Ok(m.clone()))?; Ok(PlayOutcome::Done(m)) }
            Err(e) => { self.record(Err(e.clone()))?; Err(e) }
        }
    }
    pub fn play_hand_with_option(&mut self, hand_index: usize, option_index: usize) -> Result<PlayOutcome, String> {
        let r = self.game.play_card_with_option(hand_index, None, option_index);
        match r {
            Ok(m) => { self.pending_equip = None; self.record(Ok(m.clone()))?; Ok(PlayOutcome::Done(m)) }
            Err(e) => { self.record(Err(e.clone()))?; Err(e) }
        }
    }
    pub fn play_hand_on(&mut self, hand_index: usize, target: Option<usize>) -> Result<PlayOutcome, String> {
        let r = self.game.play_card(hand_index, target);
        match r {
            Ok(m) => { self.pending_equip = None; self.record(Ok(m.clone()))?; Ok(PlayOutcome::Done(m)) }
            Err(e) if e.starts_with("Scegli il personaggio") => {
                let entry = self.game.state.hand.get(hand_index).cloned().ok_or("Carta non valida")?;
                let card = self.game.card_inst(&entry).cloned().ok_or("Carta sconosciuta")?;
                let targets = self.equip_targets(&card);
                self.pending_equip = Some(hand_index);
                self.last_message = format!("Scegli il personaggio per equipaggiare {}", card.name);
                Ok(PlayOutcome::ChooseEquip { hand_index, card_name: card.name, targets })
            }
            Err(e) => { self.record(Err(e.clone()))?; Err(e) }
        }
    }
    pub fn equip_targets_for_card(&self, card: &CardDef) -> Vec<EquipTargetInfo> {
        self.equip_targets(card)
    }
    fn equip_targets(&self, card: &CardDef) -> Vec<EquipTargetInfo> {
        let owner = self.game.talent_owner(card);
        let wtype = card.weapon_type();
        let mut out = vec![];
        for (i, ch) in self.game.state.characters.iter().enumerate() {
            let mut valid = true;
            let mut reason = String::new();
            if card.is_weapon() {
                if let Some(w) = &wtype { if !ch.weapon.eq_ignore_ascii_case(w) { valid = false; reason = format!("Richiede arma {w} ({}: {})", ch.name, ch.weapon); } }
            }
            if card.is_talent() {
                if let Some(o) = &owner { if &ch.name != o { valid = false; reason = format!("Talent di {o}"); } }
                if valid && i != self.game.state.active && card.name != "Flow Convergence" { valid = false; reason = "Deve essere il personaggio attivo".into(); }
            }
            let current = if card.is_weapon() { ch.equipment.weapon.as_ref().and_then(|id| self.data.card(id)).map(|c| c.name.clone()) }
                else if card.is_artifact() { ch.equipment.artifact.as_ref().and_then(|id| self.data.card(id)).map(|c| c.name.clone()) }
                else { None };
            out.push(EquipTargetInfo { index: i, name: ch.name.clone(), valid, reason, current });
        }
        out
    }
    pub fn confirm_equip(&mut self, target: usize) -> Result<String, String> {
        let hand_i = self.pending_equip.take().ok_or("Nessuna equip in attesa")?;
        let r = self.game.play_card(hand_i, Some(target));
        self.record(r)
    }
    pub fn discard_hand(&mut self, hand_index: usize) -> Result<String, String> { self.clear_choices(); let r = self.game.remove_from_hand(hand_index); self.record(r) }
    pub fn request_tuning(&mut self, hand_index: usize) -> Result<(), String> {
        if hand_index >= self.game.state.hand.len() { return Err("Carta non valida".into()); }
        if self.game.state.phase != Phase::Action { return Err("Tuning disponibile solo in Action Phase".into()); }
        self.pending_tuning = Some(hand_index); Ok(())
    }
    pub fn confirm_tuning(&mut self, die_index: usize) -> Result<String, String> {
        let h = self.pending_tuning.take().ok_or("Nessun tuning in attesa")?;
        let r = self.game.elemental_tuning(h, die_index); self.record(r)
    }
    pub fn tune_now(&mut self, hand_index: usize, die_index: usize) -> Result<String, String> { self.clear_choices(); let r = self.game.elemental_tuning(hand_index, die_index); self.record(r) }

    // ----- skills -----
    pub fn use_skill(&mut self, skill_index: usize) -> Result<String, String> { self.clear_choices(); let r = self.game.use_skill(skill_index); self.record(r) }

    // ----- dice / hand / deck / manual -----
    pub fn roll_dice(&mut self, n: usize) -> Result<String, String> { let r = self.game.roll_dice(n); self.record(r) }
    pub fn cycle_die(&mut self, i: usize, dir: i32) -> Result<String, String> { let r = self.game.cycle_die(i, dir); self.record(r) }
    pub fn set_die(&mut self, i: usize, el: &str) -> Result<String, String> { let r = self.game.set_die(i, el); self.record(r) }
    pub fn add_die(&mut self, el: &str) -> Result<String, String> { let r = self.game.add_die(el); self.record(r) }
    pub fn remove_die(&mut self, i: usize) -> Result<String, String> { let r = self.game.remove_die(i); self.record(r) }
    pub fn remove_last_die(&mut self) -> Result<String, String> { let n = self.game.state.dice.len(); if n == 0 { Err("Nessun dado".into()) } else { self.remove_die(n - 1) } }
    pub fn draw(&mut self, n: usize) -> Result<String, String> { let r = self.game.draw(n); self.record(r) }
    pub fn add_card_to_hand(&mut self, query: &str) -> Result<String, String> { let r = self.game.add_card_to_hand(query); self.record(r) }
    pub fn manual_damage(&mut self, n: i32) -> Result<String, String> { let r = self.game.manual_damage(n); self.record(r) }
    pub fn set_enemy_hp(&mut self, hp: i32) -> Result<String, String> { let r = self.game.set_enemy_hp(hp); self.record(r) }
    pub fn heal_active(&mut self, n: i32) -> Result<String, String> { let a = self.game.state.active; let r = self.game.heal_character(a, n); self.record(r) }
    pub fn heal_character(&mut self, i: usize, n: i32) -> Result<String, String> { let r = self.game.heal_character(i, n); self.record(r) }
    pub fn add_energy(&mut self, i: usize, n: i32) -> Result<String, String> { let r = self.game.add_energy(i, n); self.record(r) }
    pub fn energy_active(&mut self, n: i32) -> Result<String, String> { let a = self.game.state.active; let r = self.game.add_energy(a, n); self.record(r) }

    // convenience read-only helpers for frontends
    pub fn effective_cost_text(&self, entry: &CardInst) -> String {
        self.game.card_inst(entry).map(|c| if c.is_action() { cost_text(&self.game.effective_cost(c, entry)) } else { c.cost_text.clone() }).unwrap_or_default()
    }
    pub fn can_play_hand_index(&self, idx: usize) -> bool {
        if self.game.prepared_skill_name().is_some() { return false; }
        if self.game.state.phase != Phase::Action { return false; }
        let Some(entry) = self.game.state.hand.get(idx) else { return false; };
        let Some(card) = self.game.card_inst(entry) else { return false; };
        if card.is_arcane() && self.game.state.arcane_used { return false; }
        let cost = if card.is_action() { self.game.effective_cost(card, entry) } else { card.cost.clone() };
        if self.game.check_pay(&cost, self.game.state.active).is_err() { return false; }
        if card.name == "Ultimate Surfing Buddy!" && self.game.state.player_summons.len() + self.game.state.enemy_summons.len() < 2 { return false; }
        if self.game.card_static_legality(card, entry, None).is_err() { return false; }
        if card.is_equip_any() {
            return self.equip_targets(card).iter().any(|t| t.valid);
        }
        true
    }
    pub fn can_switch_and_cast_tuned(&self, char_name: &str, skill_query: &str) -> bool {
        let st = &self.game.state;
        if st.phase != Phase::Action { return false; }
        let ql = char_name.to_lowercase();
        let Some(ci) = st.characters.iter().position(|c| c.name.to_lowercase().contains(&ql)) else { return false; };
        if ci == st.active { return false; }
        let Some(card) = self.data.card(&st.characters[ci].id).cloned() else { return false; };
        let Some(skill) = card.skills.iter().find(|s| !s.kind.contains("Passive") && s.name.to_lowercase().contains(&skill_query.to_lowercase())) else { return false; };
        let free = st.free_switch > 0 || st.efficient_switch > 0;
        if !free && st.dice.is_empty() { return false; }
        let mut dice = st.dice.clone();
        if !free {
            let target_el = st.characters[ci].element.clone();
            let cur_el = st.characters[st.active].element.clone();
            let pos = dice.iter().position(|d| d != "Omni" && d != &target_el && d != &cur_el)
                .or_else(|| dice.iter().position(|d| d != "Omni" && d != &target_el))
                .or_else(|| dice.iter().position(|d| d != "Omni"))
                .unwrap_or(0);
            if pos >= dice.len() { return false; }
            dice.remove(pos);
        }
        let cost = skill.cost.clone();
        let energy = st.characters[ci].energy;
        if Game::payable_with_dice(&cost, &dice, energy) { return true; }
        // Try Elemental Tuning with any hand card after switching: converts one die to the target's element.
        if st.hand.is_empty() { return false; }
        let target_el = st.characters[ci].element.clone();
        for i in 0..dice.len() {
            if dice[i] == target_el || dice[i] == "Omni" { continue; }
            let mut d2 = dice.clone();
            d2[i] = target_el.clone();
            if Game::payable_with_dice(&cost, &d2, energy) { return true; }
        }
        false
    }
    pub fn can_use_skill_for_character(&self, char_name: &str, skill_query: &str) -> bool {
        let ql = char_name.to_lowercase();
        let Some(ci) = self.game.state.characters.iter().position(|c| c.name.to_lowercase().contains(&ql)) else { return false; };
        let card = self.game.state.characters.get(ci).and_then(|c| self.data.card(&c.id)).cloned();
        let Some(card) = card else { return false; };
        for sk in card.skills.iter() {
            if !sk.kind.contains("Passive") && sk.name.to_lowercase().contains(&skill_query.to_lowercase()) {
                if self.game.skill_block_reason(ci, &card, sk).is_some() { continue; }
                let ctx = self.game.compute_skill_cost(sk, &card);
                if self.game.check_pay(&ctx.cost, ci).is_ok() { return true; }
            }
        }
        false
    }
    pub fn prepared_skill_name(&self) -> Option<&'static str> { self.game.prepared_skill_name() }
    pub fn can_use_skill_index(&self, skill_index: usize) -> bool {
        if self.game.state.phase != Phase::Action { return false; }
        if let Some(lock_name) = self.game.prepared_skill_name() {
            let active = self.game.state.active;
            let ok = self.data.card(&self.game.state.characters[active].id)
                .and_then(|c| c.skills.get(skill_index))
                .map(|sk| sk.name == lock_name).unwrap_or(false);
            if !ok { return false; }
        }
        let active = self.game.state.active;
        let Some(ch) = self.game.state.characters.get(active) else { return false; };
        let Some(card) = self.data.card(&ch.id) else { return false; };
        let Some(skill) = card.skills.get(skill_index) else { return false; };
        if skill.kind.contains("Passive") { return false; }
        if self.game.skill_block_reason(active, card, skill).is_some() { return false; }
        let ctx = self.game.compute_skill_cost(skill, card);
        self.game.check_pay(&ctx.cost, active).is_ok()
    }
    pub fn effective_cost_parts(&self, entry: &CardInst) -> Vec<CostPart> {
        self.game.card_inst(entry).map(|c| if c.is_action() { self.game.effective_cost(c, entry) } else { c.cost.clone() }).unwrap_or_default()
    }
}
