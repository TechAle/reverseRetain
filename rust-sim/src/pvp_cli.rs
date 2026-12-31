//! Headless interactive PvP against Retaim v7.
//! Same PvpRetaim session/engine as the integrated GUI, exposed as a REPL/script so
//! matches (including A/B card choices, mulligan, active selection, advice and bot log)
//! can be played and automated without a window.
use crate::client::{CardOptionInfo, Client, EquipTargetInfo, PlayOutcome, SummonChoiceInfo};
use crate::duel::PvpRetaim;
use crate::engine::{Phase, State};
use crate::model::*;
use std::io::{self, BufRead, Write};

const BOT_DECK: usize = 20;

#[derive(Clone, Debug)]
struct PendingCtx {
    card_name: String,
    pass_turn: bool,
    kind: PendingKind,
}

#[derive(Clone, Debug)]
enum PendingKind {
    Option(Vec<CardOptionInfo>),
    Equip(Vec<EquipTargetInfo>),
    Summon(Vec<SummonChoiceInfo>),
}

struct HeadlessPvp {
    human: Client,
    pvp: Option<PvpRetaim>,
    deck_idx: usize,
    bot_deck: usize,
    max_rounds: u32,
    pending: Option<PendingCtx>,
    log_seen: usize,
    script_mode: bool,
}

impl HeadlessPvp {
    fn new(deck_idx: usize, bot_deck: usize, max_rounds: u32, script_mode: bool) -> Result<Self, String> {
        let mut human = Client::new(deck_idx)?;
        human.set_log_enabled(true);
        Ok(Self {
            human,
            pvp: None,
            deck_idx,
            bot_deck,
            max_rounds: max_rounds.max(1),
            pending: None,
            log_seen: 0,
            script_mode,
        })
    }

    fn restart(&mut self) -> Result<(), String> {
        self.human = Client::new(self.deck_idx)?;
        self.human.set_log_enabled(true);
        self.pvp = None;
        self.pending = None;
        self.log_seen = 0;
        println!("Nuova partita PvP headless — deck {} vs Retaim v7 deck {} (bot P1), {}.", self.deck_idx, self.bot_deck, self.max_rounds);
        println!("Fase: {}. Usa `mulligan [indici]`, `active <idx>` e `start` per iniziare.", self.human.state().phase.label());
        self.print_state();
        Ok(())
    }

    fn start_game(&mut self) -> Result<(), String> {
        if self.pvp.is_some() {
            return Err("Partita già avviata (usa `restart` per ricominciare)".into());
        }
        if self.human.state().phase == Phase::Mulligan {
            return Err("Fai prima il mulligan: `mulligan` (tieni tutte) oppure `mulligan 1,3` (rimetti in deck gli indici indicati)".into());
        }
        let r = self.human.start_game();
        if let Err(e) = r {
            return Err(e);
        }
        let hd = self.human.deck_idx();
        match PvpRetaim::new_adopted(hd, self.bot_deck, 1, self.max_rounds, &mut self.human) {
            Ok(sess) => {
                self.pvp = Some(sess);
                self.pending = None;
                self.log_seen = 0;
                self.refresh_advice();
                println!("PvP vs Retaim v7 avviato — tocca a te (P0). Comandi: `actions`, `card <idx>`, `skill <idx>`, `switch <idx>`, `tune <hand> <die>`, `end`, `state`, `help`.");
                self.print_after_action();
                Ok(())
            }
            Err(e) => Err(format!("Avvio PvP Retaim: {e}")),
        }
    }

    fn refresh_advice(&mut self) {
        if let Some(p) = self.pvp.as_mut() {
            let _ = p.refresh_advice(&mut self.human);
        }
    }

    fn print_new_log(&mut self) {
        let Some(p) = self.pvp.as_ref() else { return; };
        let start = self.log_seen.min(p.log.len());
        for l in p.log[start..].iter() {
            println!("  {l}");
        }
        self.log_seen = p.log.len();
    }

    fn finish_action(&mut self, desc: String, result: String, played: Option<String>, pass_turn: bool) {
        let Some(p) = self.pvp.as_mut() else { return; };
        let r = p.with_human(&mut self.human, |s| s.finish_prepared_human_action(desc, result, played, pass_turn));
        if let Err(e) = r {
            println!("ERRORE fine azione: {e}");
        }
        self.print_new_log();
        self.refresh_advice();
        self.print_status_line();
    }

    fn play_card(&mut self, hand_idx: usize) -> Result<(), String> {
        if self.pending.is_some() {
            return Err("C'è una scelta in sospeso: risolvila con `option`, `equip`, `summon` oppure `cancel`".into());
        }
        let (name, pass) = match self.human.state().hand.get(hand_idx).and_then(|e| self.human.data().card(&e.id)) {
            Some(c) => (c.name.clone(), c.tags.iter().any(|t| t == "Combat Action")),
            None => return Err("Carta in mano non valida".into()),
        };
        let Some(p) = self.pvp.as_mut() else { return Err("Partita non avviata: usa `start`".into()); };
        p.with_human(&mut self.human, |s| s.prepare_human_action());
        let outcome = self.human.play_hand_interactive(hand_idx);
        match outcome {
            Ok(PlayOutcome::Done(m)) => {
                self.finish_action(format!("Gioca {name}"), m, Some(name), pass);
                Ok(())
            }
            Ok(PlayOutcome::ChooseOption { card_name, prompt, options, .. }) => {
                println!("{}", prompt);
                print_options(&options);
                self.pending = Some(PendingCtx { card_name, pass_turn: pass, kind: PendingKind::Option(options) });
                println!("Scelta in sospeso: usa `option <A|B|indice>` (es. `option A`) oppure `cancel`.");
                Ok(())
            }
            Ok(PlayOutcome::ChooseEquip { card_name, targets, .. }) => {
                println!("Scegli il personaggio su cui equipaggiare {}:", card_name);
                print_equip_targets(&targets);
                self.pending = Some(PendingCtx { card_name, pass_turn: pass, kind: PendingKind::Equip(targets) });
                println!("Scelta in sospeso: usa `equip <indice>` oppure `cancel`.");
                Ok(())
            }
            Ok(PlayOutcome::ChooseSummon { card_name, summons, .. }) => {
                println!("Scegli il summon da scartare per {}:", card_name);
                print_summons(&summons);
                self.pending = Some(PendingCtx { card_name, pass_turn: pass, kind: PendingKind::Summon(summons) });
                println!("Scelta in sospeso: usa `summon <indice>` oppure `cancel`.");
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    fn confirm_option(&mut self, raw: &str) -> Result<(), String> {
        let ctx = self.pending.clone().ok_or("Nessuna scelta opzione in sospeso")?;
        let PendingKind::Option(options) = &ctx.kind else { return Err("La scelta in sospeso non è un'opzione A/B".into()); };
        let idx = parse_option_arg(raw, options)?;
        let label = options.get(idx).map(|o| o.label.clone()).unwrap_or_default();
        let Some(p) = self.pvp.as_mut() else { return Err("Partita non avviata".into()); };
        p.with_human(&mut self.human, |s| s.prepare_human_action());
        let r = self.human.confirm_option(idx);
        match r {
            Ok(m) => {
                self.pending = None;
                self.finish_action(format!("Gioca {} ({label})", ctx.card_name), m, Some(ctx.card_name), ctx.pass_turn);
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    fn confirm_equip(&mut self, raw: &str) -> Result<(), String> {
        let ctx = self.pending.clone().ok_or("Nessuna scelta equip in sospeso")?;
        let target = raw.trim().parse::<usize>().map_err(|_| "Uso: equip <indice>".to_string())?;
        if let PendingKind::Equip(targets) = &ctx.kind {
            if !targets.iter().any(|t| t.index == target) { return Err(format!("Indice equip non valido (validi: {}).", targets.iter().map(|t| t.index.to_string()).collect::<Vec<_>>().join(", "))); }
        } else { return Err("La scelta in sospeso non è un equip".into()); }
        let Some(p) = self.pvp.as_mut() else { return Err("Partita non avviata".into()); };
        p.with_human(&mut self.human, |s| s.prepare_human_action());
        let r = self.human.confirm_equip(target);
        match r {
            Ok(m) => {
                self.pending = None;
                self.finish_action(format!("Equip {}", ctx.card_name), m, Some(ctx.card_name), ctx.pass_turn);
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    fn confirm_summon(&mut self, raw: &str) -> Result<(), String> {
        let ctx = self.pending.clone().ok_or("Nessuna scelta summon in sospeso")?;
        let idx = raw.trim().parse::<usize>().map_err(|_| "Uso: summon <indice>".to_string())?;
        if let PendingKind::Summon(summons) = &ctx.kind {
            if !summons.iter().any(|s| s.index == idx) { return Err(format!("Indice summon non valido (validi: {}).", summons.iter().map(|s| s.index.to_string()).collect::<Vec<_>>().join(", "))); }
        } else { return Err("La scelta in sospeso non è un summon".into()); }
        let Some(p) = self.pvp.as_mut() else { return Err("Partita non avviata".into()); };
        p.with_human(&mut self.human, |s| s.prepare_human_action());
        let r = self.human.confirm_ablessing(idx);
        match r {
            Ok(m) => {
                self.pending = None;
                self.finish_action(format!("A Blessing {}", ctx.card_name), m, Some(ctx.card_name), ctx.pass_turn);
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    fn use_skill(&mut self, skill_idx: usize) -> Result<(), String> {
        if self.pending.is_some() { return Err("C'è una scelta in sospeso: risolvila o `cancel`".into()); }
        let name = self.human.state().characters.get(self.human.state().active)
            .and_then(|ch| self.human.data().card(&ch.id).and_then(|c| c.skills.get(skill_idx).map(|s| s.name.clone())))
            .unwrap_or_else(|| format!("skill {skill_idx}"));
        let Some(p) = self.pvp.as_mut() else { return Err("Partita non avviata: usa `start`".into()); };
        p.with_human(&mut self.human, |s| s.prepare_human_action());
        match self.human.use_skill(skill_idx) {
            Ok(m) => { self.finish_action(format!("Usa {name}"), m, None, true); Ok(()) }
            Err(e) => Err(e),
        }
    }

    fn switch_char(&mut self, char_idx: usize) -> Result<(), String> {
        if self.pending.is_some() { return Err("C'è una scelta in sospeso: risolvila o `cancel`".into()); }
        let name = self.human.state().characters.get(char_idx).map(|c| c.name.clone()).ok_or("Personaggio non valido")?;
        let pass = self.human.state().agile_switch <= 0 && !self.human.state().player_supports.iter().any(|s| s.name == "Katheryne");
        let Some(p) = self.pvp.as_mut() else { return Err("Partita non avviata: usa `start`".into()); };
        p.with_human(&mut self.human, |s| s.prepare_human_action());
        match self.human.switch_now(char_idx) {
            Ok(m) => { self.finish_action(format!("Switch → {name}"), m, None, pass); Ok(()) }
            Err(e) => Err(e),
        }
    }

    fn tune(&mut self, hand_idx: usize, die_idx: Option<usize>) -> Result<(), String> {
        if self.pending.is_some() { return Err("C'è una scelta in sospeso: risolvila o `cancel`".into()); }
        let Some(p) = self.pvp.as_mut() else { return Err("Partita non avviata: usa `start`".into()); };
        let di = die_idx.unwrap_or_else(|| crate::retaim::tune_worst_die_index(&self.human));
        p.with_human(&mut self.human, |s| s.prepare_human_action());
        match self.human.tune_now(hand_idx, di) {
            Ok(m) => { self.finish_action("Tuning".into(), m, None, false); Ok(()) }
            Err(e) => Err(e),
        }
    }

    fn declare_end(&mut self) -> Result<(), String> {
        if self.pending.is_some() { return Err("C'è una scelta in sospeso: risolvila o `cancel`".into()); }
        let Some(p) = self.pvp.as_mut() else { return Err("Partita non avviata: usa `start`".into()); };
        let r = p.with_human(&mut self.human, |s| s.human_declare_end());
        self.print_new_log();
        self.refresh_advice();
        self.print_status_line();
        r
    }

    fn cancel_pending(&mut self) {
        if self.pending.take().is_some() {
            self.human.cancel_choice();
            println!("Scelta annullata.");
        } else {
            println!("Nessuna scelta in sospeso.");
        }
    }

    fn print_status_line(&self) {
        if let Some(p) = self.pvp.as_ref() {
            if p.game_over || p.winner.is_some() {
                match p.winner {
                    Some(0) => println!("🏆 PARTITA FINITA — HAI VINTO! (round {})", p.round),
                    Some(1) => println!("💀 PARTITA FINITA — Retaim v7 ha vinto (round {})", p.round),
                    _ => println!("PARTITA FINITA — pareggio (round {})", p.round),
                }
            } else if p.is_human_turn() {
                println!("Round {} — turno TU (P0).", p.round);
            } else {
                println!("Round {} — turno Retaim (P1).", p.round);
            }
            if let Some(a) = &p.advice {
                println!("Consiglio dal bot: {a}");
            }
        }
    }

    fn print_after_action(&mut self) {
        self.print_new_log();
        self.print_status_line();
    }

    fn print_state(&mut self) {
        if let Some(p) = self.pvp.as_ref() {
            let enemy = p.state(1).clone();
            let human = self.human.state();
            let data = self.human.data();
            println!("\n=== PvP vs Retaim v7 · Round {} · fase: {} · turno: {} ===", p.round, human.phase.label(),
                if p.game_over || p.winner.is_some() { "fine partita".to_string() } else if p.is_human_turn() { "TU (P0)".to_string() } else { "Retaim (P1)".to_string() });
            if p.game_over || p.winner.is_some() {
                println!("Esito: {}", match p.winner { Some(0) => "HAI VINTO", Some(1) => "Retaim v7 vince", _ => "pareggio" });
            }
            println!("--- RETAIM v7 (P1) — {} attivo ---", enemy.characters.get(enemy.active).map(|c| c.name.as_str()).unwrap_or("?"));
            print_team(&enemy, data, Some(enemy.active));
            let e_dice: Vec<String> = enemy.dice.iter().enumerate().map(|(i, d)| format!("{}:{}{}", i, elem_icon(d), d)).collect();
            println!("  Dadi ({}): {}", enemy.dice.len(), if e_dice.is_empty() { "—".into() } else { e_dice.join(" ") });
            println!("  Mano: {} · Deck: {} · Discard: {} · Arcane usata: {}", enemy.hand.len(), enemy.deck.len(), enemy.discard.len(), enemy.arcane_used);
            println!("  Summon: {}", if enemy.player_summons.is_empty() { "—".into() } else { enemy.player_summons.iter().map(|s| format!("{}(u{})", s.name, s.usage)).collect::<Vec<_>>().join(", ") });
            println!("  Support: {}", if enemy.player_supports.is_empty() { "—".into() } else { enemy.player_supports.iter().map(|s| format!("{}{}", s.name, s.usage.map(|u| format!(" (u{u})")).unwrap_or_default())).collect::<Vec<_>>().join(", ") });
            println!("--- TU (P0) — deck [{}] {} ---", self.human.deck_idx(), self.human.deck_name());
            print_human_board(&self.human, human, data);
            if self.human.pending_option().is_some() || self.human.pending_equip().is_some() || self.human.pending_ablessing().is_some() || self.human.pending_switch().is_some() || self.human.pending_tuning().is_some() {
                println!("  ⚠ C'è una scelta in sospeso (vedi `pending`).");
            }
            if let Some(a) = &p.advice { println!("Consiglio dal bot: {a}"); }
            self.print_pending();
            let from = p.log.len().saturating_sub(10);
            if from < p.log.len() {
                println!("Ultimi eventi PvP:");
                for l in &p.log[from..] { println!("  {l}"); }
                self.log_seen = p.log.len();
            }
        } else {
            let human = self.human.state();
            let data = self.human.data();
            println!("\n=== Pre-partita PvP vs Retaim v7 · Round {} · fase: {} ===", human.round, human.phase.label());
            println!("Deck umano: [{}] {} · bot: Retaim v7 deck {} (seat P1)", self.human.deck_idx(), self.human.deck_name(), self.bot_deck);
            println!("--- TU (P0) ---");
            print_human_board(&self.human, human, data);
            if human.phase == Phase::Mulligan {
                println!("Mulligan: `mulligan` per tenere tutto, oppure `mulligan 1,3` per rimettere in deck questi indici poi pescare altrettante carte.");
            } else if human.phase == Phase::Choose {
                println!("Scegli l'attivo con `active <indice>`, poi `start` per iniziare contro Retaim v7.");
            }
        }
    }

    fn print_pending(&self) {
        if let Some(ctx) = &self.pending {
            match &ctx.kind {
                PendingKind::Option(options) => {
                    println!("SCELTA IN SOSPESO — {} (usa `option <A|B|indice>`):", ctx.card_name);
                    print_options(options);
                }
                PendingKind::Equip(targets) => {
                    println!("SCELTA IN SOSPESO — equip {} (usa `equip <indice>`):", ctx.card_name);
                    print_equip_targets(targets);
                }
                PendingKind::Summon(summons) => {
                    println!("SCELTA IN SOSPESO — summon per {} (usa `summon <indice>`):", ctx.card_name);
                    print_summons(summons);
                }
            }
        }
    }

    fn list_actions(&mut self) {
        if self.pending.is_some() {
            println!("Prima risolvi la scelta in sospeso (`option`/`equip`/`summon` o `cancel`).");
            return;
        }
        if self.human.state().phase != Phase::Action {
            println!("Le azioni sono disponibili solo in Action Phase.");
            return;
        }
        let acts = match self.pvp.as_mut() {
            Some(p) => p.with_human(&mut self.human, |s| s.human_legal_actions()),
            None => vec![],
        };
        if acts.is_empty() { println!("Nessuna azione legale (o partita finita)."); return; }
        println!("Azioni legali (usa `act <n>` oppure i comandi diretti):");
        for (i, a) in acts.iter().enumerate() {
            println!("  {:2}. {}", i, a.human_label());
        }
        println!("Suggerimento: per giocare una carta con scelte usa anche `card <handIdx>`; per skill `skill <idx>`; switch `switch <charIdx>`; tuning `tune <hand> <die>`; fine `end`.");
    }

    fn act(&mut self, raw: &str) -> Result<(), String> {
        let n = raw.trim().parse::<usize>().map_err(|_| "Uso: act <indice> (vedi `actions`)".to_string())?;
        let acts = match self.pvp.as_mut() {
            Some(p) => p.with_human(&mut self.human, |s| s.human_legal_actions()),
            None => return Err("Partita non avviata".into()),
        };
        let Some(act) = acts.get(n).cloned() else { return Err(format!("Azione {n} non valida (aziona `actions`)")); };
        match act {
            crate::retaim::RetaimAction::Play { hand_index, .. } => self.play_card(hand_index),
            crate::retaim::RetaimAction::Skill { skill_index, .. } => self.use_skill(skill_index),
            crate::retaim::RetaimAction::Switch { char_index, .. } => self.switch_char(char_index),
            crate::retaim::RetaimAction::Tune { hand_index, .. } => self.tune(hand_index, None),
            crate::retaim::RetaimAction::End => self.declare_end(),
        }
    }

    fn print_log(&self, n: usize) {
        if let Some(p) = self.pvp.as_ref() {
            let from = p.log.len().saturating_sub(n);
            for l in &p.log[from..] { println!("  {l}"); }
        }
    }

    fn handle(&mut self, line: &str) -> bool {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { return true; }
        let mut parts = line.splitn(2, char::is_whitespace);
        let cmd = parts.next().unwrap_or("").to_lowercase();
        let rest = parts.next().unwrap_or("").trim();
        let args: Vec<&str> = rest.split_whitespace().collect();
        let result: Result<String, String> = match cmd.as_str() {
            "help" | "h" | "?" => {
                println!("Comandi PvP headless:");
                println!("  Pre-partita: `mulligan [i,j,..]` · `active <idx>` · `start`");
                println!("  Azioni: `actions`/`a` · `act <n>` · `card <handIdx>` · `skill <idx>` · `switch <charIdx>` · `tune <handIdx> [dieIdx]` · `end`");
                println!("  Scelte: `option <A|B|indice>` · `equip <idx>` · `summon <idx>` · `cancel` · `pending`");
                println!("  Info: `state`/`s` · `advice` · `log [n]` · `history` · `restart`/`new` · `quit`/`q`");
                println!("  Opzioni CLI: --pvp-headless [--pvp-deck <idx>] [--pvp-bot-deck 20] [--pvp-rounds 15] [--script \"...; ...\"]");
                Ok(String::new())
            }
            "state" | "s" | "board" => { self.print_state(); Ok(String::new()) }
            "actions" | "a" => { self.list_actions(); Ok(String::new()) }
            "act" => self.act(rest).map(|_| String::new()),
            "card" | "play" => {
                let Some(h) = args.get(0).and_then(|x| x.parse::<usize>().ok()) else { return self.print_err("Uso: card <handIdx>"); };
                self.play_card(h).map(|_| String::new())
            }
            "skill" => {
                let Some(i) = args.get(0).and_then(|x| x.parse::<usize>().ok()) else { return self.print_err("Uso: skill <skillIdx>"); };
                self.use_skill(i).map(|_| String::new())
            }
            "switch" => {
                let Some(i) = args.get(0).and_then(|x| x.parse::<usize>().ok()) else { return self.print_err("Uso: switch <charIdx>"); };
                if self.pvp.is_none() { self.human.choose_initial_active(i) } else { self.switch_char(i).map(|_| String::new()) }
            }
            "active" => {
                let Some(i) = args.get(0).and_then(|x| x.parse::<usize>().ok()) else { return self.print_err("Uso: active <idx>"); };
                if self.pvp.is_none() && self.human.state().phase == Phase::Choose {
                    self.human.choose_initial_active(i)
                } else if self.pvp.is_some() { self.switch_char(i).map(|_| String::new()) } else { Err("Scegli prima il mulligan / avvia la partita".into()) }
            }
            "mulligan" => {
                if self.pvp.is_some() { return self.print_err("Mulligan già completato (usa `restart` per nuova partita)."); }
                let idx: Vec<usize> = if rest.is_empty() { vec![] } else {
                    rest.split(|ch| ch == ',' || ch == ' ').filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect()
                };
                self.human.confirm_mulligan(&idx)
            }
            "start" => self.start_game().map(|_| String::new()),
            "tune" => {
                let Some(h) = args.get(0).and_then(|x| x.parse::<usize>().ok()) else { return self.print_err("Uso: tune <handIdx> [dieIdx]"); };
                let d = args.get(1).and_then(|x| x.parse::<usize>().ok());
                self.tune(h, d).map(|_| String::new())
            }
            "end" | "endround" | "pass" => self.declare_end().map(|_| String::new()),
            "option" | "opt" | "choose" => self.confirm_option(rest).map(|_| String::new()),
            "equip" => self.confirm_equip(rest).map(|_| String::new()),
            "summon" | "ablessing" => self.confirm_summon(rest).map(|_| String::new()),
            "cancel" => { self.cancel_pending(); Ok(String::new()) }
            "pending" => { self.print_pending(); Ok(String::new()) }
            "advice" => { self.refresh_advice(); if let Some(a) = self.pvp.as_ref().and_then(|p| p.advice.clone()) { println!("Consiglio dal bot: {a}"); } else { println!("Nessun consiglio disponibile ora."); } Ok(String::new()) }
            "log" => { let n = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(20); self.print_log(n); Ok(String::new()) }
            "history" => { self.print_log(usize::MAX / 2); Ok(String::new()) }
            "restart" | "new" => self.restart().map(|_| String::new()),
            "quit" | "exit" | "q" => return false,
            _ => Err(format!("Comando sconosciuto: {cmd} (scrivi `help`)")),
        };
        match result {
            Ok(m) => { if !m.is_empty() { println!("{m}"); } }
            Err(e) => println!("ERRORE: {e}"),
        }
        true
    }

    fn print_err(&self, msg: &str) -> bool {
        println!("ERRORE: {msg}");
        true
    }
}

fn print_options(options: &[CardOptionInfo]) {
    for (i, o) in options.iter().enumerate() {
        let letter = (b'A' + i as u8) as char;
        println!("  [{}] {} — {}: {}", letter, o.label, o.title, o.description);
    }
}

fn print_equip_targets(targets: &[EquipTargetInfo]) {
    for t in targets {
        println!("  {}. {}{}", t.index, t.name, if t.valid { String::new() } else { format!(" (non valido: {})", t.reason) });
    }
}

fn print_summons(summons: &[SummonChoiceInfo]) {
    for s in summons {
        println!("  {}. {} — usage {} ({})", s.index, s.name, s.usage, s.kind);
    }
}

fn parse_option_arg(raw: &str, options: &[CardOptionInfo]) -> Result<usize, String> {
    let t = raw.trim();
    if t.is_empty() { return Err("Uso: option <A|B|indice> (es. option A)".into()); }
    if t.len() == 1 {
        let ch = t.chars().next().unwrap();
        if ch.is_ascii_alphabetic() {
            let idx = (ch.to_ascii_uppercase() as u8 - b'A') as usize;
            if idx < options.len() { return Ok(idx); }
            return Err(format!("Opzione {ch} non valida (disponibili: A..{})", (b'A' + options.len().saturating_sub(1) as u8) as char));
        }
    }
    if let Ok(n) = t.parse::<usize>() {
        if n < options.len() { return Ok(n); }
        if n >= 1 && n <= options.len() { return Ok(n - 1); }
    }
    Err(format!("Opzione non valida: {t} (usa A/B/indice)"))
}

fn print_team(st: &State, data: &Data, active: Option<usize>) {
    for (i, ch) in st.characters.iter().enumerate() {
        let marker = if active == Some(i) || i == st.active { "▶" } else { " " };
        let mut extras = vec![];
        if let Some(w) = &ch.equipment.weapon { extras.push(format!("W:{}", data.card(w).map(|c| c.name.clone()).unwrap_or_default())); }
        if let Some(a) = &ch.equipment.artifact { extras.push(format!("A:{}", data.card(a).map(|c| c.name.clone()).unwrap_or_default())); }
        for t in &ch.equipment.talent { extras.push(format!("T:{}", data.card(t).map(|c| c.name.clone()).unwrap_or_default())); }
        for (k, v) in &ch.statuses { if *v != 0 { extras.push(format!("{k}:{v}")); } }
        println!("  {} {}. {} — HP {}/{} · Energy {}/{} · {}{}", marker, i, ch.name, ch.hp, ch.max_hp, ch.energy, ch.max_energy, ch.element,
            if extras.is_empty() { String::new() } else { format!(" · {}", extras.join(", ")) });
    }
}

fn print_human_board(client: &Client, st: &State, data: &Data) {
    println!("Personaggi:");
    print_team_owned(st, data);
    println!("Dadi ({}): {}", st.dice.len(), if st.dice.is_empty() { "—".into() } else { st.dice.iter().enumerate().map(|(i, d)| format!("{}:{}{}", i, elem_icon(d), d)).collect::<Vec<_>>().join(" ") });
    if let Some(ch) = st.characters.get(st.active) {
        if let Some(card) = data.card(&ch.id) {
            if !card.skills.is_empty() {
                println!("Skill attivo ({}):", ch.name);
                for (i, sk) in card.skills.iter().enumerate() {
                    if sk.kind.contains("Passive") {
                        println!("  {}: {} [{} · passiva]", i, sk.name, sk.kind);
                    } else {
                        let c = client.game().compute_skill_cost(sk, card).cost;
                        let cost = cost_text(&c);
                        println!("  {}: {} [{} · {}]", i, sk.name, sk.kind, if cost.is_empty() { "0".into() } else { cost });
                    }
                }
            }
        }
    }
    println!("Mano ({}):", st.hand.len());
    for (i, e) in st.hand.iter().enumerate() {
        if let Some(card) = data.card(&e.id) {
            let eff_cost = client.effective_cost_text(e);
            let badges = format!("{}{}{}", if e.cr > 0 { format!(" [CR {}]", e.cr) } else { String::new() }, if e.emp > 0 { format!(" [Emp {}]", e.emp) } else { String::new() }, if e.cond > 0 { format!(" [Cond {}]", e.cond) } else { String::new() });
            let avail = if client.can_play_hand_index(i) { "" } else { " (non giocabile ora)" };
            println!("  {}. {}{}{} — costo: {} — {}", i, card.name, badges, avail, if eff_cost.is_empty() { "0".into() } else { eff_cost }, first_line(&card.effect, 100));
        } else { println!("  {}. {}", i, e.id); }
    }
    println!("MIO CAMPO — supporti: {}", if st.player_supports.is_empty() { "—".into() } else { st.player_supports.iter().map(|s| format!("{}{}", s.name, s.usage.map(|u| format!(" (u{u})")).unwrap_or_default())).collect::<Vec<_>>().join(", ") });
    println!("MIO CAMPO — summon: {}", if st.player_summons.is_empty() { "—".into() } else { st.player_summons.iter().map(|s| format!("{}(u{}{}{})", s.name, s.usage, if s.ferocity > 0 { format!(", F{}", s.ferocity) } else { String::new() }, if s.extra_dmg > 0 { format!(", +{}", s.extra_dmg) } else { String::new() })).collect::<Vec<_>>().join(", ") });
    println!("CAMPO NEMICO — summon: {}", if st.enemy_summons.is_empty() { "—".into() } else { st.enemy_summons.iter().map(|s| format!("{}(u{})", s.name, s.usage)).collect::<Vec<_>>().join(", ") });
    println!("CAMPO NEMICO — support: {}", if st.enemy_supports.is_empty() { "—".into() } else { st.enemy_supports.iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", ") });
    println!("Effetti tuoi: {}", if st.player_effects.is_empty() { "—".into() } else { st.player_effects.iter().map(|e| format!("{}(u{})", e.name, e.usage)).collect::<Vec<_>>().join(", ") });
    println!("Deck: {} · Discard: {}{}", st.deck.len(), st.discard.len(), if st.arcane_used { " · Arcane già giocata" } else { "" });
}

fn print_team_owned(st: &State, data: &Data) {
    for (i, ch) in st.characters.iter().enumerate() {
        let marker = if i == st.active { "▶" } else { " " };
        let mut extras: Vec<String> = vec![];
        if let Some(w) = &ch.equipment.weapon { extras.push(format!("W:{}", data.card(w).map(|c| c.name.clone()).unwrap_or_default())); }
        if let Some(a) = &ch.equipment.artifact { extras.push(format!("A:{}", data.card(a).map(|c| c.name.clone()).unwrap_or_default())); }
        for t in &ch.equipment.talent { extras.push(format!("T:{}", data.card(t).map(|c| c.name.clone()).unwrap_or_default())); }
        if ch.carapace > 0 { extras.push(format!("Carapace:{}", ch.carapace)); }
        if ch.nightsoul > 0 { extras.push(format!("Nightsoul:{}", ch.nightsoul)); }
        if ch.fighting_spirit > 0 { extras.push(format!("FS:{}", ch.fighting_spirit)); }
        for (k, v) in &ch.statuses { if *v != 0 { extras.push(format!("{k}:{v}")); } }
        println!("  {} {}. {} — HP {}/{} · Energy {}/{} · {}{}", marker, i, ch.name, ch.hp, ch.max_hp, ch.energy, ch.max_energy, ch.element,
            if extras.is_empty() { String::new() } else { format!(" · {}", extras.join(", ")) });
    }
}

fn first_line(s: &str, max: usize) -> String {
    let l = s.replace('\n', " ");
    if l.chars().count() > max { l.chars().take(max).collect::<String>() + "…" } else { l }
}

fn flag_value(args: &[String], keys: &[&str]) -> Option<String> {
    for (i, a) in args.iter().enumerate() {
        if keys.iter().any(|k| k == a) {
            return args.get(i + 1).cloned();
        }
    }
    None
}

pub fn run(args: &[String]) -> Result<(), String> {
    let deck_idx = flag_value(args, &["--pvp-deck", "--deck", "-d"]).and_then(|v| v.parse::<usize>().ok()).unwrap_or(20);
    let bot_deck = flag_value(args, &["--pvp-bot-deck"]).and_then(|v| v.parse::<usize>().ok()).unwrap_or(BOT_DECK);
    let max_rounds = flag_value(args, &["--pvp-rounds", "--duel-rounds"]).and_then(|v| v.parse::<u32>().ok()).unwrap_or(15);
    let script = flag_value(args, &["--script", "-s"]);
    let script_mode = script.is_some();
    let mut app = HeadlessPvp::new(deck_idx, bot_deck, max_rounds, script_mode)?;
    if let Some(sc) = script {
        for line in sc.split(';') {
            let cmd = line.trim();
            if cmd.is_empty() { continue; }
            if !app.handle(cmd) { break; }
        }
        return Ok(());
    }
    println!("gi-tcg-dummy — PvP headless contro Retaim v7 (Genius Invokation TCG 7.3.50)");
    println!("Deck umano: [{}] {} · bot: Retaim v7 deck {} (P1) · round max {}", deck_idx, app.human.deck_name(), bot_deck, max_rounds);
    println!("Scrivi `help` per i comandi. Inizia con `mulligan` / `active <idx>` / `start`.");
    app.print_state();
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    loop {
        print!("pvp> "); let _ = stdout.flush();
        let mut line = String::new();
        match stdin.lock().read_line(&mut line) { Ok(0) => break, Ok(_) => {}, Err(_) => break }
        if !app.handle(&line) { break; }
    }
    Ok(())
}
