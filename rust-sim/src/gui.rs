use crate::client::{CharacterClick, Client, EquipTargetInfo, PlayOutcome};
use crate::engine::*;
use crate::model::*;
use crate::policy::runner::PolicyRuntime;
use crate::policy::{compile_policy, PolicyProgram};
use eframe::egui::{self, Align2, Color32, FontId, Id, Pos2, Rect, RichText, Sense, Shape, Stroke, TextureHandle, TextureOptions, Vec2};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

pub fn run_gui(args: &[String]) -> Result<(), eframe::Error> {
    let initial_replay = args.windows(2)
        .find(|w| w[0] == "--replay-log" || w[0] == "--log")
        .map(|w| w[1].clone());
    let start_pvp = args.iter().any(|a| a == "--pvp-retaim" || a == "--start-pvp");
    let start_spectate = args.iter().any(|a| a == "--spectate-v9" || a == "--v9-spectate");
    let pvp_deck = args.windows(2).find(|w| w[0] == "--pvp-deck").and_then(|w| w[1].parse::<usize>().ok());
    let pvp_bot_deck = args.windows(2).find(|w| w[0] == "--pvp-bot-deck").and_then(|w| w[1].parse::<usize>().ok()).unwrap_or(20);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 780.0])
            .with_min_inner_size([1050.0, 640.0])
            .with_title("Genius Invokation TCG — Dummy Simulator"),
        ..Default::default()
    };
    eframe::run_native("Genius Invokation TCG — Dummy Simulator", options, Box::new(|cc| {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        Ok(Box::new(App::new(initial_replay, start_pvp, pvp_deck, pvp_bot_deck, start_spectate)))
    }))
}

#[derive(Debug)]
enum Act {
    Load(usize), ToggleMulligan(usize), ConfirmMulligan(Vec<usize>), ChooseActive(usize), ConfirmSwitch, Start,
    Roll, AddDie(String), RemoveLastDie, CycleDie(usize, i32), RemoveDie(usize), SelectHand(usize),
    Play(usize), Equip(usize), Discard(usize), StartTuning(usize), Tune(usize, usize),
    Ablessing(usize), CardOption(usize),
    Draw(usize), AddCard(String), Skill(usize), EndRound, Undo, Reset, Damage(i32),
    SetEnemyHp(i32), HealActive(i32), EnergyActive(i32), CloseModal,
    AiStep, AiSelect(usize), AiFeedback(usize, i8), AiSaveNote, AiAddStateNote, AiCopyFeedback, AiSaveJson, AiClearFeedback,
}

#[derive(Clone)]
struct PolicyEntry { file: String, program: PolicyProgram }

struct AiRecord {
    n: usize,
    round: u32,
    stage: String,
    action: String,
    result: String,
    feedback: Option<i8>,
    note: String,
    before: String,
    after: String,
    history_depth_after: usize,
    epoch: u64,
    before_rt: PolicyRuntime,
}

struct AssistantState {
    policy_file: String,
    program: PolicyProgram,
    rt: PolicyRuntime,
    records: Vec<AiRecord>,
    selected: Option<usize>,
    note_input: String,
}

fn load_policies(data: &Data) -> Vec<PolicyEntry> {
    let mut paths: Vec<PathBuf> = vec![];
    let dirs = [PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("policies"), PathBuf::from("policies")];
    let mut seen = HashSet::new();
    for dir in dirs {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.extension().and_then(|s| s.to_str()) != Some("policy") { continue; }
                let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
                if seen.insert(fname) { paths.push(p); }
            }
        }
    }
    paths.sort();
    let mut out = vec![];
    for p in paths {
        let Ok(src) = std::fs::read_to_string(&p) else { continue; };
        if let Ok(program) = compile_policy(&src, data) {
            let file = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
            out.push(PolicyEntry { file, program });
        }
    }
    out
}

fn find_policy_for_deck<'a>(policies: &'a [PolicyEntry], deck_name: &str) -> Option<&'a PolicyEntry> {
    if let Some(p) = policies.iter().find(|p| p.program.name.eq_ignore_ascii_case(deck_name)) { return Some(p); }
    let dl = deck_name.to_lowercase();
    policies.iter().filter_map(|p| {
        p.program.deck_query.as_ref().and_then(|q| {
            let ql = q.to_lowercase();
            if dl.contains(&ql) { Some((p, ql.len())) } else { None }
        })
    }).max_by_key(|(_, len)| *len).map(|(p, _)| p)
}

fn state_summary(client: &Client) -> String {
    let st = client.state();
    let hand = st.hand.iter().map(|e| client.data().card(&e.id).map(|c| c.name.clone()).unwrap_or_else(|| e.id.clone())).collect::<Vec<_>>().join(", ");
    let summons = st.player_summons.iter().map(|s| format!("{}(u{})", s.name, s.usage)).collect::<Vec<_>>().join(", ");
    let supports = st.player_supports.iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", ");
    let active = st.characters.get(st.active).map(|c| c.name.clone()).unwrap_or_default();
    format!("R{} | Dummy {}/{} | Attivo {} | Dadi [{}] | Mano [{}] | Summon [{}] | Supporti [{}]",
        st.round, st.enemy.hp, st.enemy.max_hp, active, st.dice.join(", "), hand, summons, supports)
}

fn build_feedback_text(a: &AssistantState, deck: &str) -> String {
    let mut out = String::new();
    out.push_str("Genshin TCG Simulator (Rust GUI) — Feedback AI\n");
    out.push_str(&format!("Deck: {deck}\n"));
    out.push_str(&format!("Policy: {} ({})\n", a.program.name, a.policy_file));
    out.push_str(&format!("Azioni/note registrate: {}\n\n", a.records.len()));
    for r in &a.records {
        let vote = match r.feedback { Some(1) => "👍", Some(-1) => "👎", _ => "—" };
        out.push_str(&format!("#{} [R{}] {} — {}\n", r.n, r.round, r.action, vote));
        if !r.stage.is_empty() { out.push_str(&format!("  Stage: {}\n", r.stage)); }
        if !r.result.is_empty() { out.push_str(&format!("  Risultato: {}\n", r.result)); }
        if !r.note.is_empty() { out.push_str(&format!("  Nota: {}\n", r.note)); }
        out.push_str(&format!("  Stato prima: {}\n", r.before));
        out.push_str(&format!("  Stato dopo:  {}\n\n", r.after));
    }
    out
}

fn build_feedback_json(a: &AssistantState, deck: &str) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let history: Vec<serde_json::Value> = a.records.iter().map(|r| {
        let fb = match r.feedback { Some(1) => Some("up"), Some(-1) => Some("down"), _ => None };
        serde_json::json!({
            "n": r.n, "round": r.round, "stage": r.stage, "action": r.action, "result": r.result,
            "feedback": fb, "note": r.note, "before": r.before, "after": r.after,
        })
    }).collect();
    serde_json::to_string_pretty(&serde_json::json!({
        "deck": deck, "policy": a.program.name, "file": a.policy_file, "exported_unix": now, "history": history,
    })).unwrap_or_else(|_| "{}".into())
}

struct App {
    client: Client,
    selected_hand: Option<usize>, mulligan_sel: HashSet<usize>,
    switch_menu: bool,
    add_query: String, toast: String, dmg_input: i32, hp_input: i32,
    textures: HashMap<String, Option<TextureHandle>>,
    show_tools: bool, show_log: bool, show_decks: bool, show_ai: bool,
    policies: Vec<PolicyEntry>,
    assistant: Option<AssistantState>,
    game_epoch: u64,
    pending_copy: Option<String>,
    replay_mode: bool,
    replay: crate::replay_state::ReplayState,
    pvp: Option<crate::duel::PvpRetaim>,
    pvp_pending: Option<(String, bool)>,
    pvp_prestart: bool,
    pvp_deck: usize,
    pvp_bot_deck: usize,
    spectator: Option<crate::duel::SpectatorRetaim>,
    spectator_auto: bool,
    spectator_delay_ms: u64,
    spectator_next_step: f64,
    spectator_error: Option<String>,
    spectator_policy_idx: usize,
    spectator_last_policy: Option<String>,
    spectator_last_action: Option<String>,
    spectator_prev_client: Option<Client>,
}

impl App {
    fn new(initial_replay: Option<String>, start_pvp: bool, pvp_deck: Option<usize>, pvp_bot_deck: usize, start_spectate: bool) -> Self {
        let mut client = Client::new(0).expect("data");
        if let Some(i) = pvp_deck {
            let _ = client.load_deck(i);
        } else if let Some(i) = client.data().decks.iter().position(|d| d.name.contains("Furina + Illuga")) {
            let _ = client.load_deck(i);
        }
        let policies = load_policies(client.data());
        let replay = crate::replay_state::ReplayState::new(initial_replay.clone());
        let replay_mode = initial_replay.is_some();
        let mut app = App { client, selected_hand: None, mulligan_sel: HashSet::new(), switch_menu: false,
            add_query: String::new(), toast: "Fai mulligan, scegli il personaggio attivo e premi Inizia partita.".into(),
            dmg_input: 1, hp_input: 100, textures: HashMap::new(), show_tools: false, show_log: false, show_decks: false,
            show_ai: true, policies, assistant: None, game_epoch: 1, pending_copy: None, replay_mode, replay,
            pvp: None, pvp_pending: None, pvp_prestart: false, pvp_deck: pvp_deck.unwrap_or(20), pvp_bot_deck,
            spectator: None, spectator_auto: false, spectator_delay_ms: 600, spectator_next_step: 0.0,
            spectator_error: None, spectator_policy_idx: 0, spectator_last_policy: None, spectator_last_action: None,
            spectator_prev_client: None };
        app.init_assistant();
        if start_spectate {
            app.start_spectator();
        } else if start_pvp {
            if let Err(e) = app.begin_pvp_prestart() { app.toast = format!("⚠ PvP Retaim: {e}"); }
        }
        app
    }

    fn default_spectator_policy_idx(&self) -> usize {
        self.policies.iter().position(|p| p.file.contains("vs_lyney_illuga"))
            .or_else(|| self.policies.iter().position(|p| p.file == "linnea_furina_jahoda_livemeta096.policy"))
            .or_else(|| self.policies.iter().position(|p| p.program.name.to_lowercase().contains("livemeta-096")))
            .unwrap_or(0)
    }

    fn start_spectator(&mut self) {
        // Preserve the user's current board client (only once when entering spectator mode).
        if self.spectator_prev_client.is_none() {
            self.spectator_prev_client = Some(self.client.clone());
        }
        self.spectator = None; // release any previous spectator bridges back to the pool before reusing them
        self.pvp = None;
        self.pvp_prestart = false;
        self.pvp_pending = None;
        self.switch_menu = false;
        self.selected_hand = None;
        self.mulligan_sel.clear();
        self.show_ai = false;
        self.show_tools = false;
        self.show_decks = false;
        self.show_log = false;
        match crate::duel::SpectatorRetaim::new_v9_default(15) {
            Ok(sess) => {
                // Show deck23 (P1) on the big main board as the bottom player; deck24 is mirrored on top.
                self.client = sess.client(1).clone();
                self.spectator = Some(sess);
                self.spectator_policy_idx = self.default_spectator_policy_idx();
                self.spectator_auto = false;
                self.spectator_delay_ms = 600;
                self.spectator_next_step = 0.0;
                self.spectator_error = None;
                self.spectator_last_policy = None;
                self.spectator_last_action = None;
                self.toast = "Spettatore v9: deck24 (P0, sopra) vs deck23 (P1, sotto)".into();
            }
            Err(e) => {
                self.spectator = None;
                if let Some(prev) = self.spectator_prev_client.take() { self.client = prev; }
                self.toast = format!("⚠ Spettatore v9: {e}");
            }
        }
    }

    fn stop_spectator(&mut self) {
        self.spectator = None;
        if let Some(prev) = self.spectator_prev_client.take() {
            self.client = prev;
        }
        self.spectator_error = None;
        self.spectator_last_policy = None;
        self.spectator_last_action = None;
        self.toast = "Modalità spettatore v9 terminata".into();
    }

    fn spectator_tick(&mut self, ctx: &egui::Context) {
        if self.spectator.is_none() { return; }
        let now = ctx.input(|i| i.time);
        let (game_over, winner) = { let s = self.spectator.as_ref().unwrap(); (s.game_over, s.winner) };
        if self.spectator_auto && !game_over && winner.is_none() {
            if self.spectator_next_step <= 0.0 { self.spectator_next_step = now; }
            if now >= self.spectator_next_step {
                self.spectator_next_step = now + self.spectator_delay_ms.max(30) as f64 / 1000.0;
                self.step_spectator_once();
            }
            let after_over = self.spectator.as_ref().map(|s| s.game_over || s.winner.is_some()).unwrap_or(true);
            if self.spectator_auto && !after_over {
                let wait_ms = (((self.spectator_next_step - ctx.input(|i| i.time)) * 1000.0).clamp(10.0, 250.0)) as u64;
                ctx.request_repaint_after(std::time::Duration::from_millis(wait_ms));
            }
        }
    }

    fn show_spectator_window(&mut self, ctx: &egui::Context) {
        let Some(sess) = self.spectator.as_ref() else { return; };
        let (round, current, ended, winner, game_over, actions_count) =
            (sess.round, sess.current, sess.ended, sess.winner, sess.game_over, sess.actions_count);
        let (p1_dice, p1_hand, p1_hp) = (
            sess.state(1).dice.len(), sess.state(1).hand.len(),
            sess.state(1).characters.iter().filter(|c| c.hp > 0).map(|c| c.hp).sum::<i32>(),
        );
        let log_lines: Vec<String> = {
            let start = sess.log.len().saturating_sub(200);
            sess.log[start..].to_vec()
        };
        let policy_preview = self.spectator_preview();
        let selected_text = self.policies.get(self.spectator_policy_idx)
            .map(|p| format!("{} — {}", p.file, p.program.name))
            .unwrap_or_else(|| "Nessuna policy".into());
        let eligible: Vec<(usize, String)> = {
            let mut v: Vec<(usize, String)> = self.policies.iter().enumerate().filter(|(_, p)| {
                p.program.deck_query.as_deref().map(|q| q.to_lowercase().contains("livemeta-096")).unwrap_or(false)
                    || p.program.name.to_lowercase().contains("livemeta-096")
            }).map(|(i, p)| (i, format!("{} — {}", p.file, p.program.name))).collect();
            if v.is_empty() {
                v = self.policies.iter().enumerate().map(|(i, p)| (i, format!("{} — {}", p.file, p.program.name))).collect();
            }
            if !v.iter().any(|(i, _)| *i == self.spectator_policy_idx) {
                if let Some(p) = self.policies.get(self.spectator_policy_idx) {
                    v.insert(0, (self.spectator_policy_idx, format!("{} — {}", p.file, p.program.name)));
                }
            }
            v
        };
        let last_policy = self.spectator_last_policy.clone();
        let last_action = self.spectator_last_action.clone();
        let err_msg = self.spectator_error.clone();
        let auto = self.spectator_auto;
        let mut delay_edit = self.spectator_delay_ms;
        let mut sel_idx = self.spectator_policy_idx;
        let mut want_exit = false;
        let mut want_toggle_auto = false;
        let mut want_step = false;
        let mut want_restart = false;

        egui::Window::new("👁 V9 SPECTATOR — deck24 (P0) vs deck23 (P1)")
            .collapsible(false)
            .resizable(false)
            .default_width(380.0)
            .default_pos(Pos2::new(12.0, 46.0))
            .show(ctx, |ui| {
                let status_txt = if let Some(w) = winner {
                    format!("🏆 Vince P{} ({}) · Round {} · {} azioni", w, if w == 0 { "deck24" } else { "deck23" }, round, actions_count)
                } else if game_over {
                    format!("Pareggio / limite round · Round {} · {} azioni", round, actions_count)
                } else {
                    format!("Round {} · turno P{} ({}) · {} azioni", round, current, if current == 0 { "deck24 v9" } else { "deck23 v9" }, actions_count)
                };
                ui.label(RichText::new(status_txt).strong().size(12.5).color(Color32::from_rgb(240, 232, 205)));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("← Simulatore").clicked() { want_exit = true; }
                    if ui.button(if auto { "⏸ Pausa" } else { "▶ Auto" }).clicked() { want_toggle_auto = true; }
                    if ui.add_enabled(!game_over && winner.is_none(), egui::Button::new("⏭ Passo")).clicked() { want_step = true; }
                    if ui.button("↻ Nuova partita").clicked() { want_restart = true; }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Ritardo").size(10.0).color(Color32::from_gray(180)));
                    ui.add(egui::Slider::new(&mut delay_edit, 50..=2000).suffix(" ms"));
                });
                ui.separator();
                ui.label(RichText::new("🤖 COSA FAREBBE LA POLICY").strong().size(13.0).color(Color32::from_rgb(255, 225, 150)));
                ui.label(RichText::new("Deck23 (P1) · stesso stato della partita").size(10.0).color(Color32::from_gray(175)));
                egui::ComboBox::from_id_source("spectator_policy_combo")
                    .width(ui.available_width())
                    .selected_text(RichText::new(trunc(&selected_text, 52)).size(10.5))
                    .show_ui(ui, |ui| {
                        for (i, label) in &eligible {
                            ui.selectable_value(&mut sel_idx, *i, RichText::new(label).size(10.5));
                        }
                    });
                let rec_text = if game_over {
                    match winner {
                        Some(0) => "Partita finita — vince P0 deck24".to_string(),
                        Some(1) => "Partita finita — vince P1 deck23".to_string(),
                        _ => "Partita finita — pareggio / limite round".to_string(),
                    }
                } else { policy_preview.clone() };
                let turn_note = if game_over {
                    "Partita terminata".to_string()
                } else if current == 1 && !ended[1] {
                    "ORA — è il turno di deck23".to_string()
                } else if ended[1] {
                    "Deck23 ha già chiuso il turno — anteprima prossimo turno".to_string()
                } else {
                    "Turno P0 — anteprima sulla board attuale di deck23".to_string()
                };
                egui::Frame::none()
                    .fill(Color32::from_rgb(28, 36, 56))
                    .stroke(Stroke::new(1.4, Color32::from_rgb(110, 132, 190)))
                    .rounding(8.0)
                    .inner_margin(egui::Margin::same(7.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(RichText::new(turn_note).size(9.5).color(Color32::from_gray(175)));
                        ui.label(RichText::new(rec_text).strong().size(14.5).color(Color32::from_rgb(255, 225, 150)));
                        ui.label(RichText::new(format!("Dadi P1: {} · Mano P1: {} · Team HP P1: {}", p1_dice, p1_hand, p1_hp))
                            .size(9.5).color(Color32::from_gray(185)));
                    });
                if last_policy.is_some() || last_action.is_some() {
                    ui.add_space(3.0);
                    ui.label(RichText::new("Ultima decisione di deck23 (v9)").strong().size(10.5).color(Color32::from_rgb(170, 215, 255)));
                    if let Some(la) = &last_action {
                        ui.label(RichText::new(format!("v9 ha fatto: {}", trunc(la, 170))).size(9.6).color(Color32::from_rgb(225, 232, 245)));
                    }
                    if let Some(lp) = &last_policy {
                        ui.label(RichText::new(format!("la policy avrebbe fatto: {}", trunc(lp, 150))).size(9.8).strong().color(Color32::from_rgb(255, 220, 140)));
                    }
                }
                if let Some(err) = &err_msg {
                    ui.colored_label(Color32::from_rgb(255, 125, 125), format!("⚠ {err}"));
                }
                ui.separator();
                ui.label(RichText::new("📜 Log battaglia").strong().size(10.8).color(Color32::from_rgb(210, 225, 255)));
                egui::ScrollArea::vertical().id_salt("spectator_log_scroll").max_height(150.0).auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
                    for l in &log_lines {
                        let color = if l.starts_with("──") {
                            Color32::from_rgb(186, 166, 128)
                        } else if l.contains("] P0:") {
                            Color32::from_rgb(225, 190, 245)
                        } else if l.contains("] P1:") {
                            Color32::from_rgb(175, 220, 255)
                        } else {
                            Color32::from_gray(185)
                        };
                        ui.label(RichText::new(trunc(l, 130)).size(9.3).color(color));
                    }
                });
            });

        self.spectator_delay_ms = delay_edit;
        if sel_idx != self.spectator_policy_idx { self.spectator_policy_idx = sel_idx; }
        if want_exit { self.stop_spectator(); return; }
        if want_restart { self.start_spectator(); return; }
        if want_toggle_auto {
            self.spectator_auto = !self.spectator_auto;
            self.spectator_next_step = 0.0;
            ctx.request_repaint();
        }
        if want_step && !game_over && winner.is_none() {
            self.spectator_auto = false;
            self.step_spectator_once();
            self.spectator_next_step = ctx.input(|i| i.time) + self.spectator_delay_ms.max(30) as f64 / 1000.0;
            ctx.request_repaint();
        }
    }

    fn spectator_preview(&self) -> String {
        let Some(sess) = self.spectator.as_ref() else { return String::new(); };
        if sess.game_over || sess.winner.is_some() { return "Partita terminata".into(); }
        let Some(p) = self.policies.get(self.spectator_policy_idx).or_else(|| self.policies.first()) else {
            return "Nessuna policy caricata".into();
        };
        let rt = PolicyRuntime::new(&p.program);
        rt.preview(&p.program, sess.client(1))
    }

    fn step_spectator_once(&mut self) {
        let Some(sess) = self.spectator.as_ref() else { return; };
        if sess.game_over || sess.winner.is_some() { self.spectator_auto = false; return; }
        let p1_action_turn = sess.current == 1 && !sess.ended[1];
        let pred_before = if p1_action_turn { Some(self.spectator_preview()) } else { None };
        let res = self.spectator.as_mut().unwrap().step_one();
        match res {
            Ok(changed) => {
                if changed {
                    if let Some(pred) = pred_before {
                        let last = self.spectator.as_ref().and_then(|s| s.log.last().cloned());
                        self.spectator_last_policy = Some(pred);
                        self.spectator_last_action = last;
                    }
                    if let Some(s) = self.spectator.as_ref() {
                        if s.game_over || s.winner.is_some() { self.spectator_auto = false; }
                    }
                }
            }
            Err(e) => {
                self.spectator_error = Some(e);
                self.spectator_auto = false;
            }
        }
        if let Some(s) = self.spectator.as_ref() {
            // Keep the big main board showing the live deck23 (P1) state as the bottom player.
            self.client = s.client(1).clone();
            if let Some(last) = s.log.last() { self.toast = trunc(last, 84); }
        }
    }

    fn begin_pvp_prestart(&mut self) -> Result<(), String> {
        let deck = self.pvp_deck;
        self.pvp = None;
        self.pvp_pending = None;
        self.client.load_deck(deck)?;
        self.game_epoch += 1;
        self.init_assistant();
        self.pvp_prestart = true;
        self.selected_hand = None;
        self.mulligan_sel.clear();
        self.switch_menu = false;
        self.show_decks = false;
        self.show_tools = false;
        self.show_ai = false;
        self.toast = "PvP Retaim: fai il mulligan, scegli l'attivo e premi Inizia partita".into();
        Ok(())
    }

    fn stop_pvp_mode(&mut self) {
        self.pvp = None;
        self.pvp_prestart = false;
        self.pvp_pending = None;
        self.switch_menu = false;
        self.selected_hand = None;
        let idx = self.client.deck_idx();
        let _ = self.client.load_deck(idx);
        self.game_epoch += 1;
        self.init_assistant();
        self.toast = "Modalità PvP Retaim terminata".into();
    }

    fn pvp_refresh_advice(&mut self) {
        if let Some(s) = self.pvp.as_mut() {
            let _ = s.refresh_advice(&mut self.client);
        }
    }

    fn pvp_prepare(&mut self) {
        if let Some(s) = self.pvp.as_mut() {
            s.with_human(&mut self.client, |s| s.prepare_human_action());
        }
    }

    fn pvp_finish(&mut self, desc: String, result: String, played: Option<String>, pass_turn: bool) {
        let mut msg: Option<String> = None;
        if let Some(s) = self.pvp.as_mut() {
            let mut err: Option<String> = None;
            s.with_human(&mut self.client, |s| {
                if let Err(e) = s.finish_prepared_human_action(desc, result, played, pass_turn) { err = Some(e); }
            });
            if let Some(e) = err { self.toast = format!("⚠ {e}"); return; }
            msg = s.log.last().cloned();
        }
        if let Some(m) = msg { self.toast = m; }
        self.pvp_refresh_advice();
    }
    fn pvp_human_end(&mut self) -> Result<String, String> {
        let mut res: Result<(), String> = Ok(());
        let mut msg: Option<String> = None;
        if let Some(s) = self.pvp.as_mut() {
            s.with_human(&mut self.client, |s| { res = s.human_declare_end(); });
            msg = s.log.last().cloned();
        }
        self.pvp_refresh_advice();
        res.map(|_| msg.unwrap_or_else(|| "Fine turno".into()))
    }
    fn init_assistant(&mut self) {
        let deck_name = self.client.deck_name().to_string();
        let found = find_policy_for_deck(&self.policies, &deck_name).cloned();
        self.assistant = found.map(|entry| {
            let rt = PolicyRuntime::new(&entry.program);
            AssistantState { policy_file: entry.file, program: entry.program, rt, records: Vec::new(), selected: None, note_input: String::new() }
        });
    }
    fn ai_step(&mut self) -> Result<String, String> {
        let before = state_summary(&self.client);
        let before_depth = self.client.history_len();
        let before_round = self.client.state().round;
        let epoch = self.game_epoch;
        let Some(a) = self.assistant.as_mut() else { return Err("Nessuna policy AI per questo deck".into()); };
        let before_rt = a.rt.clone();
        let step = {
            let AssistantState { program, rt, .. } = a;
            rt.step(program, &mut self.client)?
        };
        let after = state_summary(&self.client);
        let depth_after = self.client.history_len();
        let n = a.records.len() + 1;
        a.records.push(AiRecord {
            n, round: before_round, stage: step.stage_name.clone(), action: step.action.clone(), result: step.result.clone(),
            feedback: None, note: String::new(), before, after, history_depth_after: depth_after, epoch, before_rt,
        });
        a.selected = Some(a.records.len() - 1);
        a.note_input.clear();
        Ok(format!("AI: {} — {}", step.action, trunc(&step.result, 140)))
    }
    fn undo_with_ai(&mut self) -> Result<String, String> {
        let depth_before = self.client.history_len();
        let r = self.client.undo();
        if r.is_ok() {
            let epoch = self.game_epoch;
            if let Some(a) = self.assistant.as_mut() {
                let matches = a.records.last().map(|rec| rec.epoch == epoch && rec.history_depth_after == depth_before).unwrap_or(false);
                if matches {
                    if let Some(rec) = a.records.pop() {
                        a.rt = rec.before_rt;
                        a.selected = a.records.len().checked_sub(1);
                        a.note_input = a.selected.and_then(|i| a.records.get(i)).map(|r| r.note.clone()).unwrap_or_default();
                    }
                }
            }
        }
        r
    }
    fn texture_for(&mut self, ctx: &egui::Context, card: &CardDef) -> Option<TextureHandle> {
        let key = card.id.clone();
        if let Some(t) = self.textures.get(&key) { return t.clone(); }
        let mut candidates = vec![];
        if !card.slug.is_empty() {
            candidates.push(format!("{}/../simulator/images/{}.png", env!("CARGO_MANIFEST_DIR"), card.slug));
            candidates.push(format!("{}/images/{}.png", env!("CARGO_MANIFEST_DIR"), card.slug));
        }
        let mut loaded = None;
        for p in candidates {
            if let Ok(img) = image::open(&p) {
                let rgba = img.to_rgba8();
                let color = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
                loaded = Some(ctx.load_texture(format!("card_{}_{}", card.id, card.slug), color, TextureOptions::LINEAR));
                break;
            }
        }
        self.textures.insert(key, loaded.clone()); loaded
    }
    /// The GUI performs no battle logic: it only forwards user actions to Client.
    fn apply(&mut self, act: Act) {
        let spect_on = self.spectator.is_some();
        if spect_on {
            self.toast = "Modalità spettatore: usa i controlli della finestra V9 SPECTATOR".into();
            return;
        }
        let pvp_on = self.pvp.is_some();
        let pvp_locked = pvp_on || self.pvp_prestart;
        if pvp_locked {
            match &act {
                Act::Load(_) |
                Act::Roll | Act::AddDie(_) | Act::RemoveLastDie | Act::CycleDie(_, _) | Act::RemoveDie(_) |
                Act::Discard(_) | Act::Draw(_) | Act::AddCard(_) | Act::Undo |
                Act::Damage(_) | Act::SetEnemyHp(_) | Act::HealActive(_) | Act::EnergyActive(_) |
                Act::AiStep | Act::AiSelect(_) | Act::AiFeedback(_, _) | Act::AiSaveNote | Act::AiAddStateNote |
                Act::AiCopyFeedback | Act::AiSaveJson | Act::AiClearFeedback => {
                    self.toast = "Azione non disponibile in PvP vs Retaim".into();
                    return;
                }
                _ => {}
            }
        }
        if pvp_on {
            match &act {
                Act::ToggleMulligan(_) | Act::ConfirmMulligan(_) | Act::ChooseActive(_) | Act::Start => {
                    self.toast = "Fase mulligan già completata".into();
                    return;
                }
                _ => {}
            }
        }
        if self.pvp_prestart {
            match &act {
                Act::Play(_) | Act::Equip(_) | Act::Ablessing(_) | Act::StartTuning(_) | Act::Tune(_, _) |
                Act::Skill(_) | Act::ConfirmSwitch | Act::EndRound => {
                    self.toast = "Completa prima mulligan e scelta attivo".into();
                    return;
                }
                _ => {}
            }
        }
        let res: Result<String, String> = match act {
            Act::Load(i) => { self.selected_hand = None; self.mulligan_sel.clear(); self.switch_menu = false; self.show_decks = false; let r = self.client.load_deck(i); if r.is_ok() { self.game_epoch += 1; self.init_assistant(); } r }
            Act::ToggleMulligan(i) => { if self.mulligan_sel.contains(&i) { self.mulligan_sel.remove(&i); } else { self.mulligan_sel.insert(i); } Ok(String::new()) }
            Act::ConfirmMulligan(v) => { let r = self.client.confirm_mulligan(&v); self.mulligan_sel.clear(); self.selected_hand = None; r }
            Act::ChooseActive(i) => { self.switch_menu = false; self.client.choose_initial_active(i) }
            Act::ConfirmSwitch => {
                if pvp_on {
                    let pass = self.client.state().agile_switch <= 0 && !self.client.state().player_supports.iter().any(|s| s.name == "Katheryne");
                    self.pvp_prepare();
                    let r = self.client.confirm_switch();
                    self.switch_menu = false;
                    if r.is_ok() { self.pvp_finish("Switch".into(), r.clone().unwrap_or_default(), None, pass); }
                    r
                } else { let r = self.client.confirm_switch(); self.switch_menu = false; r }
            }
            Act::Start => {
                if self.pvp_prestart {
                    let r = self.client.start_game();
                    if r.is_ok() {
                        let hd = self.client.deck_idx();
                        match crate::duel::PvpRetaim::new_adopted(hd, self.pvp_bot_deck, 1, 15, &mut self.client) {
                            Ok(sess) => {
                                self.pvp = Some(sess);
                                self.pvp_prestart = false;
                                self.pvp_pending = None;
                                self.show_tools = false;
                                self.show_decks = false;
                                self.show_ai = false;
                                self.toast = "PvP vs Retaim v7 avviato — tocca a te (P0)".into();
                                self.pvp_refresh_advice();
                            }
                            Err(e) => { self.toast = format!("⚠ PvP Retaim: {e}"); }
                        }
                    }
                    r
                } else { self.client.start_game() }
            }
            Act::Roll => self.client.roll_dice(8),
            Act::AddDie(el) => self.client.add_die(&el),
            Act::RemoveLastDie => self.client.remove_last_die(),
            Act::CycleDie(i, d) => self.client.cycle_die(i, d),
            Act::RemoveDie(i) => self.client.remove_die(i),
            Act::SelectHand(i) => { self.selected_hand = if self.selected_hand == Some(i) { None } else { Some(i) }; Ok(String::new()) }
            Act::Play(i) => {
                let pvp_card = if pvp_on {
                    self.client.state().hand.get(i).and_then(|e| self.client.data().card(&e.id).map(|c| (c.name.clone(), c.tags.iter().any(|t| t == "Combat Action"))))
                } else { None };
                if pvp_on { self.pvp_prepare(); }
                let outcome = self.client.play_hand_interactive(i);
                if pvp_on {
                    match &outcome {
                        Ok(PlayOutcome::Done(m)) => {
                            if let Some((name, pass)) = pvp_card { self.pvp_finish(format!("Gioca {name}"), m.clone(), Some(name), pass); }
                        }
                        Ok(PlayOutcome::ChooseEquip { card_name, .. }) | Ok(PlayOutcome::ChooseSummon { card_name, .. }) | Ok(PlayOutcome::ChooseOption { card_name, .. }) => {
                            if let Some((_, pass)) = pvp_card { self.pvp_pending = Some((card_name.clone(), pass)); }
                        }
                        _ => {}
                    }
                    self.pvp_refresh_advice();
                }
                match outcome {
                    Ok(PlayOutcome::Done(m)) => Ok(m),
                    Ok(PlayOutcome::ChooseEquip { .. }) => Ok(self.client.last_message().to_string()),
                    Ok(PlayOutcome::ChooseSummon { .. }) => Ok(self.client.last_message().to_string()),
                    Ok(PlayOutcome::ChooseOption { .. }) => Ok(self.client.last_message().to_string()),
                    Err(e) => Err(e),
                }
            }
            Act::Equip(t) => {
                if pvp_on {
                    self.pvp_prepare();
                    let r = self.client.confirm_equip(t);
                    if r.is_ok() {
                        self.selected_hand = None;
                        if let Some((name, pass)) = self.pvp_pending.take() {
                            self.pvp_finish(format!("Equip {name}"), r.clone().unwrap_or_default(), Some(name), pass);
                        }
                    }
                    r
                } else { let r = self.client.confirm_equip(t); if r.is_ok() { self.selected_hand = None; } r }
            }
            Act::Ablessing(i) => {
                if pvp_on {
                    self.pvp_prepare();
                    let r = self.client.confirm_ablessing(i);
                    if r.is_ok() {
                        self.selected_hand = None;
                        if let Some((name, pass)) = self.pvp_pending.take() {
                            self.pvp_finish(format!("A Blessing {name}"), r.clone().unwrap_or_default(), Some(name), pass);
                        }
                    }
                    r
                } else { let r = self.client.confirm_ablessing(i); if r.is_ok() { self.selected_hand = None; } r }
            }
            Act::CardOption(i) => {
                let label = self.client.pending_option().and_then(|p| p.options.get(i).map(|o| o.label.clone())).unwrap_or_default();
                if pvp_on {
                    self.pvp_prepare();
                    let r = self.client.confirm_option(i);
                    if r.is_ok() {
                        self.selected_hand = None;
                        if let Some((name, pass)) = self.pvp_pending.take() {
                            self.pvp_finish(format!("Gioca {name} ({label})"), r.clone().unwrap_or_default(), Some(name), pass);
                        }
                    }
                    r
                } else {
                    let r = self.client.confirm_option(i);
                    if r.is_ok() { self.selected_hand = None; }
                    r
                }
            }
            Act::Discard(i) => { let r = self.client.discard_hand(i); if r.is_ok() { self.selected_hand = None; } r }
            Act::StartTuning(i) => {
                let r = self.client.request_tuning(i).map(|_| String::new());
                if pvp_on && r.is_ok() { self.pvp_refresh_advice(); }
                r
            }
            Act::Tune(h, d) => {
                if pvp_on {
                    self.pvp_prepare();
                    let r = if self.client.pending_tuning().is_some() { self.client.confirm_tuning(d) } else { self.client.tune_now(h, d) };
                    self.selected_hand = None;
                    if r.is_ok() { self.pvp_finish("Tuning".into(), r.clone().unwrap_or_default(), None, false); }
                    r
                } else {
                    let r = if self.client.pending_tuning().is_some() { self.client.confirm_tuning(d) } else { self.client.tune_now(h, d) };
                    self.selected_hand = None; r
                }
            }
            Act::Draw(n) => self.client.draw(n),
            Act::AddCard(q) => { let r = self.client.add_card_to_hand(&q); if r.is_ok() { self.add_query.clear(); } r }
            Act::Skill(i) => {
                if pvp_on {
                    let name = self.client.state().characters.get(self.client.state().active)
                        .and_then(|ch| self.client.data().card(&ch.id).and_then(|c| c.skills.get(i).map(|s| s.name.clone())))
                        .unwrap_or_else(|| format!("skill {i}"));
                    self.pvp_prepare();
                    let r = self.client.use_skill(i);
                    if r.is_ok() { self.pvp_finish(format!("Usa {name}"), r.clone().unwrap_or_default(), None, true); }
                    r
                } else { self.client.use_skill(i) }
            }
            Act::EndRound => {
                if pvp_on { self.pvp_human_end() } else { self.client.end_round() }
            }
            Act::Undo => { self.switch_menu = false; self.selected_hand = None; self.undo_with_ai() }
            Act::Reset => {
                if pvp_on || self.pvp_prestart {
                    self.pvp = None;
                    self.pvp_prestart = false;
                    self.pvp_pending = None;
                    let r = self.begin_pvp_prestart();
                    if r.is_ok() { Ok("Nuova partita PvP: fai mulligan".into()) } else { r.map(|_| String::new()) }
                } else {
                    self.selected_hand = None; self.mulligan_sel.clear(); self.switch_menu = false;
                    let r = self.client.reset(); if r.is_ok() { self.game_epoch += 1; self.init_assistant(); } r
                }
            }
            Act::Damage(n) => self.client.manual_damage(n),
            Act::SetEnemyHp(hp) => self.client.set_enemy_hp(hp),
            Act::HealActive(n) => self.client.heal_active(n),
            Act::EnergyActive(n) => self.client.energy_active(n),
            Act::CloseModal => {
                self.client.cancel_choice(); self.switch_menu = false;
                if pvp_on { self.pvp_pending = None; self.pvp_refresh_advice(); }
                Ok(String::new())
            }
            Act::AiStep => self.ai_step(),
            Act::AiSelect(i) => {
                if let Some(a) = self.assistant.as_mut() {
                    if i < a.records.len() { a.selected = Some(i); a.note_input = a.records[i].note.clone(); }
                }
                Ok(String::new())
            }
            Act::AiFeedback(i, dir) => {
                if let Some(a) = self.assistant.as_mut() {
                    if let Some(r) = a.records.get_mut(i) {
                        r.feedback = if r.feedback == Some(dir) { None } else { Some(dir) };
                        a.selected = Some(i);
                        a.note_input = r.note.clone();
                    }
                }
                Ok(String::new())
            }
            Act::AiSaveNote => {
                let mut msg = Ok(String::new());
                if let Some(a) = self.assistant.as_mut() {
                    if let Some(i) = a.selected {
                        if let Some(r) = a.records.get_mut(i) {
                            r.note = a.note_input.trim().to_string();
                            msg = Ok("Feedback salvato".into());
                        }
                    } else { msg = Err("Seleziona un'azione AI".into()); }
                }
                msg
            }
            Act::AiAddStateNote => {
                let note = self.assistant.as_ref().map(|a| a.note_input.trim().to_string()).unwrap_or_default();
                if note.is_empty() {
                    Err("Scrivi prima una nota nel campo feedback".into())
                } else {
                    let snap = state_summary(&self.client);
                    let epoch = self.game_epoch;
                    let depth = self.client.history_len();
                    let round = self.client.state().round;
                    if let Some(a) = self.assistant.as_mut() {
                        let n = a.records.len() + 1;
                        let before_rt = a.rt.clone();
                        let stage = a.program.stages.get(a.rt.stage).map(|s| s.name.clone()).unwrap_or_default();
                        a.records.push(AiRecord {
                            n, round, stage, action: "Nota manuale sullo stato attuale".into(), result: String::new(),
                            feedback: None, note, before: snap.clone(), after: snap, history_depth_after: depth, epoch, before_rt,
                        });
                        a.selected = Some(a.records.len() - 1);
                        a.note_input.clear();
                        Ok("Nota aggiunta al feedback".into())
                    } else { Err("Nessuna policy AI per questo deck".into()) }
                }
            }
            Act::AiCopyFeedback => {
                if let Some(a) = &self.assistant {
                    self.pending_copy = Some(build_feedback_text(a, self.client.deck_name()));
                    Ok("Feedback copiato negli appunti".into())
                } else { Err("Nessuna policy AI per questo deck".into()) }
            }
            Act::AiSaveJson => {
                if let Some(a) = &self.assistant {
                    let path = std::env::current_dir().unwrap_or_default().join("ai_feedback.json");
                    match std::fs::write(&path, build_feedback_json(a, self.client.deck_name())) {
                        Ok(_) => Ok(format!("Feedback salvato in {}", path.display())),
                        Err(e) => Err(format!("Salvataggio fallito: {e}")),
                    }
                } else { Err("Nessuna policy AI per questo deck".into()) }
            }
            Act::AiClearFeedback => {
                if let Some(a) = self.assistant.as_mut() { a.records.clear(); a.selected = None; a.note_input.clear(); }
                Ok("Feedback AI cancellato".into())
            }
        };
        match res { Ok(m) => if !m.is_empty() { self.toast = m; }, Err(e) => self.toast = format!("⚠ {e}") }
    }

    // ==================== REPLAY LOG (integrato nel simulatore) ====================
    fn show_replay(&mut self, ctx: &egui::Context) {
        use crate::replay;
        self.replay.boot();
        // Drag & drop gameLog JSON
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if let Some(p) = dropped.first() { let _ = self.replay.load_path(&p.to_string_lossy()); }
        if !ctx.wants_keyboard_input() {
            let (left, right, err, worst) = ctx.input(|i| (
                i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::E), i.key_pressed(egui::Key::M),
            ));
            if left { self.replay.go_delta(-1); }
            if right { self.replay.go_delta(1); }
            if err { self.replay.next_mistake(); }
            if worst { self.replay.jump_worst(); }
        }
        if self.replay.auto_play {
            if let Some(data) = self.replay.data.clone() {
                let now = ctx.input(|i| i.time);
                if now >= self.replay.auto_next {
                    self.replay.auto_next = now + 1.1;
                    if self.replay.step_pos + 1 < data.steps.len() { self.replay.step_pos += 1; } else { self.replay.auto_play = false; }
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
            }
        }

        let data = self.replay.data.clone();
        let mut back = false;
        let mut load_now: Option<String> = None;
        let mut open_browser = false;
        let mut nav: Option<i64> = None;
        let mut toggle_auto = false;
        let mut jump_raw: Option<usize> = None;
        let reveal = self.replay.reveal_opponent;
        let cur_index = self.replay.step_index();

        // Top bar replay (integrata nella finestra del simulatore)
        egui::TopBottomPanel::top("replay_top").frame(egui::Frame::none().fill(Color32::from_rgb(31, 38, 55)).inner_margin(egui::Margin::same(9.0))).show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("← Simulatore").clicked() { back = true; }
                ui.label(RichText::new("🎬 REPLAY LOG").strong().size(15.0).color(Color32::from_rgb(232, 218, 190)));
                if let Some(d) = &data {
                    let p0 = d.meta.players.iter().find(|p| p.who == 0).map(|p| p.name.clone()).unwrap_or_else(|| "P0".into());
                    let p1 = d.meta.players.iter().find(|p| p.who == 1).map(|p| p.name.clone()).unwrap_or_else(|| "P1".into());
                    ui.separator();
                    ui.label(RichText::new(format!("{p0} vs {p1}")).color(Color32::from_rgb(238, 242, 255)));
                    if let Some(sec) = d.meta.duration_seconds { ui.label(RichText::new(format!("{}m {:02}s", sec / 60, sec % 60)).size(11.0).color(Color32::from_gray(165))); }
                    if d.coach_summary.is_some() { ui.label(RichText::new("annotato ✅").size(11.0).color(Color32::from_rgb(120, 235, 160))); }
                }
                if ui.button("📂 Sfoglia…").clicked() { open_browser = true; }
                ui.label("File:");
                ui.add(egui::TextEdit::singleline(&mut self.replay.path_input).desired_width(360.0).hint_text("gameLog.json…"));
                if ui.button("Apri").clicked() { load_now = Some(self.replay.path_input.clone()); }
                if ui.checkbox(&mut self.replay.reveal_opponent, "Mostra mano avversario").changed() {}
                if let Some(e) = &self.replay.error { ui.colored_label(Color32::from_rgb(255, 120, 120), format!("⚠ {e}")); }
            });
            if let Some(d) = &data {
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("◀").clicked() { nav = Some(-1); }
                    if ui.button(if self.replay.auto_play { "⏸" } else { "▶ Auto" }).clicked() { toggle_auto = true; }
                    if ui.button("▶").clicked() { nav = Some(1); }
                    ui.separator();
                    if let Some(step) = d.steps.get(self.replay.step_pos) {
                        ui.label(RichText::new(if step.round == 0 { "Setup".into() } else { format!("Round {}", step.round) }).strong().color(C_GOLD));
                        let phase_label = match step.phase.as_str() { "roll" => "Roll dadi", "end" => "End Phase", "gameEnd" => "Game End", "action" => "Azione", other => other };
                        ui.label(RichText::new(phase_label).color(Color32::from_gray(175)));
                        ui.label(RichText::new(format!("step {} / {}", step.index, d.steps.len().saturating_sub(1))).size(11.0).color(Color32::from_gray(150)));
                        ui.separator();
                        ui.label(RichText::new(&step.event).strong().color(Color32::from_rgb(245, 238, 220)));
                    }
                    if ui.add_enabled(!d.mistakes.is_empty(), egui::Button::new("💥 Errore più grave")).clicked() {
                        if let Some(m) = d.mistakes.first() { jump_raw = Some(m.index); }
                    }
                    if ui.add_enabled(!d.mistakes.is_empty(), egui::Button::new("⏭ Prossimo errore")).clicked() {
                        if let Some(step) = d.steps.get(self.replay.step_pos) {
                            let mut list: Vec<&crate::replay::Mistake> = d.mistakes.iter().collect();
                            list.sort_by_key(|m| m.index);
                            if let Some(m) = list.iter().find(|m| m.index > step.index).copied().or_else(|| list.first().copied()) { jump_raw = Some(m.index); }
                        }
                    }
                });
            }
        });

        // Barra commento/errori/timeline (dentro la stessa finestra, stile pannello)
        egui::SidePanel::right("replay_side_panel").resizable(true).default_width(330.0).frame(egui::Frame::none().fill(Color32::from_rgb(20, 25, 42)).inner_margin(egui::Margin::same(9.0))).show(ctx, |ui| {
            if let Some(d) = &data {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if let Some(step) = d.steps.get(self.replay.step_pos) {
                        // Coach
                        ui.label(RichText::new("💬 Commento del coach").strong().color(Color32::from_rgb(210, 225, 255)));
                        ui.add_space(3.0);
                        if let Some(rc) = d.round_comments.get(&step.round.to_string()) {
                            ui.label(RichText::new(format!("Round {}: {}", step.round, rc)).size(11.0).color(Color32::from_gray(180)));
                            ui.add_space(3.0);
                        }
                        if let Some(c) = &step.coach {
                            let kind = c.kind.as_deref().unwrap_or("note");
                            let col = match kind { "mistake" => Color32::from_rgb(255, 140, 140), "good" => Color32::from_rgb(120, 235, 170), _ => Color32::from_rgb(150, 200, 255) };
                            ui.label(RichText::new(c.title.as_deref().unwrap_or("Commento")).strong().color(col));
                            if kind == "mistake" { ui.label(RichText::new("●".repeat(c.severity.unwrap_or(1).clamp(1, 3) as usize)).color(Color32::from_rgb(255, 120, 120)).size(9.0)); }
                            ui.label(RichText::new(c.text.as_deref().unwrap_or("")).size(12.0).color(Color32::from_rgb(225, 232, 250)));
                        } else {
                            ui.label(RichText::new("Nessun commento specifico per questo step.").size(11.5).color(Color32::from_gray(150)));
                        }
                        ui.separator();
                        // Note utente
                        let key = self.replay.note_key();
                        let mut note = self.replay.notes.get(&key).cloned().unwrap_or_default();
                        ui.label(RichText::new("✏️ Le tue note per questo step").strong().color(Color32::from_rgb(210, 225, 255)));
                        let resp = ui.add(egui::TextEdit::multiline(&mut note).desired_width(f32::INFINITY).desired_rows(3).hint_text("Scrivi qui la tua nota…"));
                        if resp.changed() {
                            if note.trim().is_empty() { self.replay.notes.remove(&key); } else { self.replay.notes.insert(key.clone(), note); }
                            self.replay.notes_dirty = true;
                            self.replay.save_notes();
                        }
                        ui.separator();
                        // Errori principali
                        ui.label(RichText::new(format!("❌ Punti dove hai sbagliato di più ({})", d.mistakes.len())).strong().color(Color32::from_rgb(255, 200, 200)));
                        if d.mistakes.is_empty() { ui.label(RichText::new("Nessun errore annotato per questo log.").size(11.5).color(Color32::from_gray(150))); }
                        for (mi, m) in d.mistakes.iter().enumerate() {
                            let active = Some(m.index) == cur_index;
                            let bars = "●".repeat(m.severity.clamp(1, 3) as usize);
                            let label = format!("{bars} R{} · step {} — {}", m.round, m.index, m.title);
                            ui.push_id(("mistake_btn", mi), |ui| {
                                let b = egui::Button::new(RichText::new(label).size(11.5).color(if active { Color32::WHITE } else { Color32::from_rgb(255, 215, 215) }))
                                    .fill(if active { Color32::from_rgb(92, 45, 62) } else { Color32::from_rgb(45, 28, 42) });
                                if ui.add(b).clicked() { jump_raw = Some(m.index); }
                            });
                        }
                        ui.separator();
                        // Timeline
                        ui.label(RichText::new("🕒 Timeline").strong().color(Color32::from_rgb(210, 225, 255)));
                        egui::ScrollArea::vertical().id_salt("replay_tl_scroll").max_height(240.0).auto_shrink([false, false]).show(ui, |ui| {
                            let mut last_round = None;
                            for st in &d.steps {
                                if last_round != Some(st.round) {
                                    last_round = Some(st.round);
                                    ui.label(RichText::new(if st.round == 0 { "SETUP".into() } else { format!("ROUND {}", st.round) }).strong().size(10.5).color(Color32::from_rgb(180, 195, 240)));
                                }
                                let active = Some(st.index) == cur_index;
                                let kind = st.coach.as_ref().and_then(|c| c.kind.as_deref()).unwrap_or("");
                                let dotcol = match kind { "mistake" => "🔴", "good" => "🟢", "note" => "🔵", _ => "⚪" };
                                let label = format!("{dotcol} {} — {}", st.index, trunc(&st.event, 44));
                                ui.push_id(("tl_btn", st.index), |ui| {
                                    let b = egui::Button::new(RichText::new(label).size(10.8).color(if active { Color32::WHITE } else { Color32::from_rgb(205, 215, 240) }))
                                        .fill(if active { Color32::from_rgb(40, 58, 105) } else { Color32::TRANSPARENT });
                                    if ui.add(b).clicked() { jump_raw = Some(st.index); }
                                });
                            }
                        });
                    }
                });
            }
        });

        // Board principale: stesso canvas/carte del simulatore
        egui::CentralPanel::default().frame(egui::Frame::none().fill(C_BG)).show(ctx, |ui| {
            let full = ui.max_rect();
            let painter = ui.painter_at(full);
            paint_board(&painter, full);
            if let (Some(d), Some(step)) = (data.clone(), data.as_ref().and_then(|d| d.steps.get(self.replay.step_pos)).cloned()) {
                let engine_data = self.client.data().clone();
                let mut assets: HashMap<String, (Option<CardDef>, Option<TextureHandle>)> = HashMap::new();
                let mut names: Vec<String> = vec![];
                for pl in &step.players {
                    for c in &pl.characters { names.push(c.name.clone()); names.push(c.name.clone()); for e in &c.equipment { names.push(e.clone()); } }
                    for h in &pl.hand { names.push(h.clone()); }
                    for s in &pl.summons { names.push(s.name.clone()); }
                    for s in &pl.supports { names.push(s.name.clone()); }
                }
                names.sort(); names.dedup();
                for name in names {
                    let cd = engine_data.card_by_name(&name).cloned();
                    let tex = cd.as_ref().and_then(|c| self.texture_for(ctx, c));
                    assets.insert(name, (cd, tex));
                }
                let inner = full.shrink2(Vec2::new(26.0, 16.0));
                let mid = inner.center().y;
                let top_area = Rect::from_min_max(inner.min, Pos2::new(inner.right(), mid - 6.0));
                let bot_area = Rect::from_min_max(Pos2::new(inner.left(), mid + 6.0), inner.max);
                let opp_name = d.meta.players.iter().find(|p| p.who == 1).map(|p| p.name.clone()).unwrap_or_else(|| "Avversario".into());
                let me_name = d.meta.players.iter().find(|p| p.who == 0).map(|p| p.name.clone()).unwrap_or_else(|| "Io".into());
                paint_replay_side(&painter, &assets, &step.players[1], &opp_name, top_area, false, reveal);
                paint_replay_side(&painter, &assets, &step.players[0], &me_name, bot_area, true, true);
                // step changes strip overlaid bottom? small
                if !step.changes.is_empty() {
                    let mut y = bot_area.bottom() - 12.0;
                    let _ = &mut y;
                }
            } else {
                painter.text(full.center(), Align2::CENTER_CENTER, "Nessun gameLog caricato — usa 📂 Sfoglia… oppure trascina un file JSON nella finestra", FontId::proportional(16.0), C_CREAM);
            }
        });

        // File browser
        if self.replay.show_browser {
            let mut open = true;
            let dir = self.replay.browser_dir.clone();
            let entries = self.replay.browser_entries.clone();
            let mut nav_dir: Option<PathBuf> = None;
            let mut pick: Option<PathBuf> = None;
            egui::Window::new("📂 Apri gameLog JSON").open(&mut open).collapsible(false).resizable(true).default_width(680.0).show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("⬆ Cartella superiore").clicked() { if let Some(p) = dir.parent() { nav_dir = Some(p.to_path_buf()); } }
                    ui.label(RichText::new(dir.to_string_lossy().to_string()).size(11.0).color(Color32::from_gray(165)));
                });
                ui.separator();
                egui::ScrollArea::vertical().max_height(420.0).auto_shrink([false, false]).show(ui, |ui| {
                    for (i, e) in entries.iter().enumerate() {
                        ui.push_id(("rb", i), |ui| {
                            let label = if e.is_dir { format!("📁  {}/", e.name) } else { format!("📄  {}", e.name) };
                            if ui.add(egui::Button::new(RichText::new(label).color(if e.is_dir { C_GOLD } else { C_CREAM }).size(13.0)).fill(Color32::TRANSPARENT)).clicked() {
                                if e.is_dir { nav_dir = Some(e.path.clone()); } else { pick = Some(e.path.clone()); }
                            }
                        });
                    }
                    if entries.is_empty() { ui.label("Nessuna cartella o .json qui."); }
                });
                ui.separator();
                ui.label(RichText::new("Puoi anche trascinare un file JSON nella finestra.").size(11.0).color(Color32::from_gray(150)));
            });
            if !open { self.replay.show_browser = false; }
            if let Some(p) = nav_dir { self.replay.browser_entries(&p); }
            if let Some(p) = pick { if self.replay.load_path(&p.to_string_lossy()) { self.replay.show_browser = false; } }
        } else if open_browser {
            self.replay.show_browser = true;
            let d = if self.replay.path_input.trim().is_empty() { crate::replay_state::default_browser_dir() } else { PathBuf::from(&self.replay.path_input).parent().map(|p| p.to_path_buf()).unwrap_or_else(crate::replay_state::default_browser_dir) };
            self.replay.browser_entries(&d);
        }

        if let Some(raw) = jump_raw { self.replay.go_step_index(raw); }
        if let Some(d) = nav { self.replay.go_delta(d); }
        if toggle_auto { self.replay.auto_play = !self.replay.auto_play; if self.replay.auto_play { self.replay.auto_next = ctx.input(|i| i.time) + 0.2; } }
        if let Some(p) = load_now { let _ = self.replay.load_path(&p); }
        self.replay.save_notes();
        if back { self.replay_mode = false; }
    }
}

fn elem_color(el: &str) -> Color32 {
    match el {
        "Cryo" => Color32::from_rgb(105, 200, 230), "Hydro" => Color32::from_rgb(65, 140, 240),
        "Pyro" => Color32::from_rgb(240, 95, 60), "Electro" => Color32::from_rgb(180, 110, 245),
        "Anemo" => Color32::from_rgb(90, 220, 190), "Geo" => Color32::from_rgb(235, 180, 70),
        "Dendro" => Color32::from_rgb(135, 205, 80), "Omni" => Color32::from_rgb(240, 230, 190),
        _ => Color32::from_gray(130),
    }
}
fn text_on(c: Color32) -> Color32 { if c.r() as u32 + c.g() as u32 + c.b() as u32 > 420 { Color32::from_rgb(20, 20, 20) } else { Color32::from_rgb(252, 252, 252) } }
fn trunc(s: &str, max: usize) -> String { if s.chars().count() > max { s.chars().take(max).collect::<String>() + "…" } else { s.to_string() } }

const C_BG: Color32 = Color32::from_rgb(36, 27, 20);
const C_BOARD: Color32 = Color32::from_rgb(46, 84, 78);
const C_GOLD: Color32 = Color32::from_rgb(186, 166, 128);
const C_GOLD_DARK: Color32 = Color32::from_rgb(94, 78, 54);
const C_CREAM: Color32 = Color32::from_rgb(232, 218, 190);
const C_CREAM_DARK: Color32 = Color32::from_rgb(196, 180, 148);
const C_BROWN_TEXT: Color32 = Color32::from_rgb(54, 40, 26);
const C_NAVY: Color32 = Color32::from_rgb(31, 38, 55);

fn hex_outline(c: Pos2, r: f32) -> Vec<Pos2> { (0..6).map(|i| { let a = std::f32::consts::PI / 3.0 * i as f32; Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()) }).collect() }

fn paint_board(painter: &egui::Painter, full: Rect) {
    painter.rect_filled(full, 0.0, C_BG);
    let board = Rect::from_min_max(full.min + Vec2::new(38.0, 34.0), full.max - Vec2::new(38.0, 26.0));
    painter.rect_filled(board.expand(9.0), 50.0, Color32::from_rgb(24, 18, 14));
    painter.rect_filled(board, 46.0, C_BOARD);
    painter.rect_stroke(board, 46.0, Stroke::new(4.0, C_GOLD));
    painter.rect_stroke(board.shrink(7.0), 40.0, Stroke::new(1.3, Color32::from_rgba_unmultiplied(220, 205, 170, 110)));
    let clip = board.shrink(12.0);
    let hp = painter.with_clip_rect(clip);
    let r = 42.0f32; let dx = r * 1.732; let dy = r * 1.5;
    let (mut row, mut y) = (0, clip.top() - r);
    while y < clip.bottom() + r {
        let mut x = clip.left() - dx + if row % 2 == 0 { 0.0 } else { dx * 0.5 };
        while x < clip.right() + dx {
            hp.add(Shape::closed_line(hex_outline(Pos2::new(x, y), r - 2.0), Stroke::new(1.0, Color32::from_rgba_unmultiplied(210, 235, 220, 14))));
            x += dx;
        }
        y += dy; row += 1;
    }
    let c = board.center();
    hp.circle_stroke(c, 92.0, Stroke::new(2.0, Color32::from_rgba_unmultiplied(210, 235, 220, 18)));
    hp.circle_stroke(c, 68.0, Stroke::new(1.2, Color32::from_rgba_unmultiplied(210, 235, 220, 15)));
    for i in 0..6 {
        let a = std::f32::consts::PI / 3.0 * i as f32 + std::f32::consts::PI / 6.0;
        hp.line_segment([Pos2::new(c.x + 68.0 * a.cos(), c.y + 68.0 * a.sin()), Pos2::new(c.x + 92.0 * a.cos(), c.y + 92.0 * a.sin())], Stroke::new(2.0, Color32::from_rgba_unmultiplied(210, 235, 220, 16)));
    }
    let top_bar = Rect::from_center_size(Pos2::new(c.x, full.top() + 15.0), Vec2::new(220.0, 20.0));
    painter.rect_filled(top_bar, 5.0, Color32::from_rgb(54, 43, 31));
    painter.rect_stroke(top_bar, 5.0, Stroke::new(1.4, C_GOLD));
    painter.circle_filled(top_bar.center(), 4.0, C_GOLD);
    let bot_bar = Rect::from_center_size(Pos2::new(c.x, full.bottom() - 13.0), Vec2::new(140.0, 16.0));
    painter.rect_filled(bot_bar, 4.0, Color32::from_rgb(48, 38, 28));
    painter.rect_stroke(bot_bar, 4.0, Stroke::new(1.2, C_GOLD));
    for (x, dir) in [(full.left() + 65.0, 1.0), (full.right() - 65.0, -1.0)] {
        let y = c.y;
        painter.circle_filled(Pos2::new(x, y), 18.0, Color32::from_rgb(34, 27, 20));
        painter.circle_stroke(Pos2::new(x, y), 18.0, Stroke::new(2.0, C_GOLD));
        let tri = vec![Pos2::new(x - 6.0 * dir, y - 8.0), Pos2::new(x + 7.0 * dir, y), Pos2::new(x - 6.0 * dir, y + 8.0)];
        painter.add(Shape::convex_polygon(tri, C_GOLD, Stroke::NONE));
    }
}

fn draw_die(painter: &egui::Painter, rect: Rect, el: &str) {
    let c = rect.center(); let r = rect.width().min(rect.height()) * 0.48;
    let pts = vec![Pos2::new(c.x, c.y - r), Pos2::new(c.x + r * 0.82, c.y - r * 0.25), Pos2::new(c.x + r * 0.82, c.y + r * 0.25), Pos2::new(c.x, c.y + r), Pos2::new(c.x - r * 0.82, c.y + r * 0.25), Pos2::new(c.x - r * 0.82, c.y - r * 0.25)];
    let col = elem_color(el);
    painter.add(Shape::convex_polygon(pts.iter().map(|p| *p + Vec2::new(0.0, 2.5)).collect(), Color32::from_rgba_unmultiplied(0, 0, 0, 110), Stroke::NONE));
    painter.add(Shape::convex_polygon(pts.clone(), col, Stroke::new(1.6, Color32::from_rgb(245, 240, 225))));
    let inner: Vec<Pos2> = pts.iter().map(|p| c + (*p - c) * 0.72).collect();
    painter.add(Shape::convex_polygon(inner, Color32::from_rgba_unmultiplied(255, 255, 255, 32), Stroke::new(1.0, Color32::from_rgba_unmultiplied(20, 20, 20, 90))));
    painter.text(c, Align2::CENTER_CENTER, elem_icon(el), FontId::proportional(r * 0.78), text_on(col));
}

fn cost_icon_color(kind: &str) -> (Color32, String) {
    match kind {
        "unaligned" => (Color32::from_rgb(205, 205, 210), "◇".into()),
        "same" => (Color32::from_rgb(246, 232, 200), "◆".into()),
        "energy" => (Color32::from_rgb(170, 110, 235), "⚡".into()),
        "arcane" => (Color32::from_rgb(230, 190, 90), "✦".into()),
        "omni" => (Color32::from_rgb(240, 230, 190), "✳".into()),
        el => { let cap = capitalize(el); let c = elem_color(&cap); (c, elem_icon(&cap).to_string()) }
    }
}

/// Draws one coloured die badge per cost type, with the number of dice inside
/// (e.g. 1 Geo + 2 Unaligned => yellow gem "1" + grey gem "2").
fn draw_cost_icons(painter: &egui::Painter, start: Pos2, cost: &[CostPart], size: f32, _max_icons: usize) -> f32 {
    let mut groups: Vec<(String, i32)> = vec![];
    for p in cost {
        if p.count <= 0 { continue; }
        let kind = if ["energy", "arcane", "unaligned", "same", "omni"].contains(&p.kind.as_str()) { p.kind.clone() } else { "element".to_string() };
        if let Some(g) = groups.iter_mut().find(|(k, _)| *k == kind) { g.1 += p.count; } else { groups.push((kind, p.count)); }
    }
    if groups.is_empty() { return 0.0; }
    let mut x = start.x;
    let y = start.y;
    for (kind, count) in groups {
        let (col, _) = match kind.as_str() {
            "unaligned" => (Color32::from_rgb(186, 190, 198), String::new()),
            "same" => (Color32::from_rgb(244, 232, 205), String::new()),
            "energy" => (Color32::from_rgb(170, 110, 235), String::new()),
            "arcane" => (Color32::from_rgb(230, 190, 90), String::new()),
            "omni" => (Color32::from_rgb(240, 230, 190), String::new()),
            _ => (elem_color(&first_elem_of_kind(cost, &kind)), String::new()),
        };
        let c = Pos2::new(x + size, y + size);
        let r = size;
        let pts = vec![Pos2::new(c.x, c.y - r), Pos2::new(c.x + r * 0.86, c.y), Pos2::new(c.x, c.y + r), Pos2::new(c.x - r * 0.86, c.y)];
        painter.add(Shape::convex_polygon(pts.iter().map(|p| *p + Vec2::new(0.0, 1.5)).collect(), Color32::from_rgba_unmultiplied(0, 0, 0, 120), Stroke::NONE));
        painter.add(Shape::convex_polygon(pts, col, Stroke::new(1.4, Color32::from_rgb(92, 78, 56))));
        painter.text(c, Align2::CENTER_CENTER, format!("{}", count), FontId::proportional((r * 1.36).max(13.0)), if kind == "element" || kind == "unaligned" || kind == "same" || kind == "omni" { Color32::from_rgb(30, 26, 22) } else { text_on(col) });
        x += size * 1.88;
    }
    x - start.x
}

fn first_elem_of_kind(cost: &[CostPart], _kind: &str) -> String {
    for p in cost {
        if p.count > 0 && !["energy", "arcane", "unaligned", "same", "omni"].contains(&p.kind.as_str()) {
            return capitalize(&p.kind);
        }
    }
    "Omni".to_string()
}

#[allow(clippy::too_many_arguments)]
fn paint_card(painter: &egui::Painter, rect: Rect, tex: Option<&TextureHandle>, card: Option<&CardDef>, border: Color32, border_w: f32, dim: bool, cost: Option<&[CostPart]>, hp: Option<(i32, i32)>, badges: &str, name_bar: bool) {
    painter.rect_filled(rect.expand(2.0), 9.0, Color32::from_rgba_unmultiplied(10, 10, 12, 185));
    painter.rect_filled(rect, 7.0, Color32::from_rgb(32, 36, 45));
    if let Some(t) = tex {
        let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
        painter.image(t.id(), rect.shrink(1.5), uv, if dim { Color32::from_white_alpha(120) } else { Color32::WHITE });
    } else if let Some(c) = card {
        painter.rect_filled(rect.shrink(4.0), 5.0, Color32::from_rgb(48, 55, 68));
        let col = elem_color(c.element.as_deref().unwrap_or("Omni"));
        painter.text(Pos2::new(rect.center().x, rect.top() + rect.height() * 0.28), Align2::CENTER_CENTER, trunc(&c.name, 16), FontId::proportional((rect.width() * 0.105).clamp(11.0, 18.0)), col);
        painter.text(Pos2::new(rect.center().x, rect.top() + rect.height() * 0.48), Align2::CENTER_CENTER, trunc(&c.effect, 72), FontId::proportional((rect.width() * 0.065).clamp(8.0, 11.5)), Color32::from_gray(210));
    }
    painter.rect_stroke(rect, 7.0, Stroke::new(border_w, border));
    if dim { painter.rect_filled(rect, 7.0, Color32::from_black_alpha(90)); }
    if let Some(cost) = cost {
        if !cost.is_empty() {
            let size = (rect.width() * 0.112).clamp(15.0, 22.0);
            draw_cost_icons(painter, Pos2::new(rect.left() + 4.0, rect.top() + 4.0), cost, size, 4);
        }
    }
    if let Some((hp, max_hp)) = hp {
        let c = Pos2::new(rect.left() + 15.0, rect.top() + 15.0);
        let r = (rect.width() * 0.17).clamp(14.0, 23.0);
        let pts = vec![Pos2::new(c.x, c.y - r * 1.15), Pos2::new(c.x + r * 0.9, c.y - r * 0.1), Pos2::new(c.x + r * 0.6, c.y + r * 0.65), Pos2::new(c.x, c.y + r), Pos2::new(c.x - r * 0.6, c.y + r * 0.65), Pos2::new(c.x - r * 0.9, c.y - r * 0.1)];
        let fill = if hp <= 0 { Color32::from_rgb(110, 80, 80) } else { Color32::from_rgb(240, 232, 212) };
        painter.add(Shape::convex_polygon(pts, fill, Stroke::new(2.0, Color32::from_rgb(112, 96, 70))));
        painter.text(c, Align2::CENTER_CENTER, format!("{}", hp), FontId::proportional(r * 0.95), C_BROWN_TEXT);
        let _ = max_hp;
    }
    if !badges.is_empty() {
        let bw = (badges.chars().count() as f32 * 6.0 + 12.0).min(rect.width() - 8.0);
        let r = Rect::from_min_size(Pos2::new(rect.right() - bw - 3.0, rect.top() + 4.0), Vec2::new(bw, 16.0));
        painter.rect_filled(r, 7.0, Color32::from_rgba_unmultiplied(22, 36, 68, 235));
        painter.text(r.center(), Align2::CENTER_CENTER, badges, FontId::proportional(8.8), Color32::from_rgb(200, 228, 255));
    }
    if name_bar {
        if let Some(c) = card {
            let bar = Rect::from_min_max(Pos2::new(rect.left() + 3.0, rect.bottom() - 19.0), Pos2::new(rect.right() - 3.0, rect.bottom() - 3.0));
            painter.rect_filled(bar, 4.0, Color32::from_black_alpha(175));
            painter.text(bar.center(), Align2::CENTER_CENTER, trunc(&c.name, (rect.width() / 7.2) as usize), FontId::proportional(9.6), Color32::from_rgb(248, 242, 220));
        }
    }
}

fn pill(ui: &mut egui::Ui, rect: Rect, text: &str, fill: Color32, text_col: Color32, enabled: bool, font_size: f32) -> bool {
    let resp = ui.interact(rect, Id::new(("pill", text, rect.left().to_bits(), rect.top().to_bits())), Sense::click());
    let p = ui.painter();
    let f = if enabled { fill } else { Color32::from_rgb(95, 88, 78) };
    let radius = rect.height() * 0.5;
    p.rect_filled(rect, radius, f);
    p.rect_stroke(rect, radius, Stroke::new(1.6, Color32::from_rgb(118, 101, 74)));
    p.rect_stroke(rect.shrink(3.0), radius - 2.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 245, 220, 55)));
    p.text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(font_size), text_col);
    if resp.hovered() && enabled { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp.clicked() && enabled
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.replay_mode {
            self.show_replay(ctx);
            return;
        }
        let spect_on = self.spectator.is_some();
        if spect_on { self.spectator_tick(ctx); }
        let mut acts: Vec<Act> = vec![];
        if !spect_on
            && !ctx.wants_keyboard_input()
            && self.client.pending_equip().is_none()
            && self.client.pending_switch().is_none()
            && self.client.pending_tuning().is_none()
            && self.client.pending_ablessing().is_none()
            && self.client.pending_option().is_none()
        {
            let (right, left, undo_cmd) = ctx.input(|i| (
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowLeft),
                i.modifiers.command && i.key_pressed(egui::Key::Z),
            ));
            if right { acts.push(Act::AiStep); }
            if left || undo_cmd { acts.push(Act::Undo); }
        }
        let st = self.client.state().clone();
        let pvp_on = self.pvp.is_some();
        let pvp_opp = self.pvp.as_ref().map(|p| (p.state(1).clone(), p.auras(1).to_vec()));
        let spect_opp = if spect_on {
            self.spectator.as_ref().map(|s| (s.state(0).clone(), s.auras(0).to_vec()))
        } else { None };
        let full = ctx.screen_rect();

        egui::CentralPanel::default().frame(egui::Frame::none().fill(C_BG)).show(ctx, |ui| {
            ui.set_min_size(full.size());
            let full_r = ui.max_rect();
            let painter = ui.painter_at(full_r);
            paint_board(&painter, full_r);
            let board = Rect::from_min_max(full_r.min + Vec2::new(38.0, 34.0), full_r.max - Vec2::new(38.0, 26.0));
            // content area excludes the always-on dice panel at right
            let dice_rect = Rect::from_min_size(Pos2::new(board.right() - 158.0, board.top() + 62.0), Vec2::new(142.0, (board.height() - 160.0).max(360.0)));
            let content_left = board.left() + 108.0;
            let content_right = dice_rect.left() - 14.0;
            let content_cx = (content_left + content_right) * 0.5;

            // ============ TOP BAR ============
            let deck_rect = Rect::from_min_size(Pos2::new(full_r.left() + 74.0, full_r.top() + 3.0), Vec2::new(238.0, 26.0));
            let deck_label = format!("DECK: {}", trunc(self.client.data().decks.get(self.client.deck_idx()).map(|d| d.name.as_str()).unwrap_or("—"), 27));
            if pill(ui, deck_rect, &deck_label, Color32::from_rgb(33, 52, 78), Color32::from_rgb(210, 225, 245), true, 11.0) { self.show_decks = !self.show_decks; }
            // Replay / Game Review (official gameLog JSON, Rust egui view)
            let replay_rect = Rect::from_min_size(Pos2::new(full_r.left() + 320.0, full_r.top() + 3.0), Vec2::new(126.0, 27.0));
            if pill(ui, replay_rect, "🎬 REPLAY LOG", Color32::from_rgb(34, 46, 82), Color32::from_rgb(214, 226, 255), !spect_on, 9.8) {
                self.replay_mode = true;
            }
            // PvP locale vs Retaim v7 nella stessa GUI (board, carte, dadi)
            let pvp_rect = Rect::from_min_size(Pos2::new(full_r.left() + 454.0, full_r.top() + 3.0), Vec2::new(146.0, 27.0));
            let pvp_active = pvp_on || self.pvp_prestart;
            let pvp_label = if pvp_active { "⚔️ PVP RETAIM ON" } else { "⚔️ PVP RETAIM" };
            let pvp_fill = if pvp_active { Color32::from_rgb(62, 108, 72) } else { Color32::from_rgb(72, 42, 52) };
            if pill(ui, pvp_rect, pvp_label, pvp_fill, Color32::from_rgb(255, 235, 225), !spect_on, 9.8) {
                if pvp_active { self.stop_pvp_mode(); }
                else if let Err(e) = self.begin_pvp_prestart() { self.toast = format!("⚠ PvP Retaim: {e}"); }
            }
            // Spettatore v9: deck24 (P0) vs deck23 (P1) con anteprima policy deck23
            let spect_rect = Rect::from_min_size(Pos2::new(full_r.left() + 608.0, full_r.top() + 3.0), Vec2::new(140.0, 27.0));
            let spect_label = if spect_on { "👁 V9 SPECT ON" } else { "👁 V9 SPECT" };
            let spect_fill = if spect_on { Color32::from_rgb(52, 108, 96) } else { Color32::from_rgb(38, 58, 92) };
            if pill(ui, spect_rect, spect_label, spect_fill, Color32::from_rgb(205, 232, 255), true, 9.8) {
                if spect_on { self.stop_spectator(); } else { self.start_spectator(); }
                ctx.request_repaint();
            }
            // AI assistant toggle (left of Switch button)
            let ai_rect = Rect::from_min_size(Pos2::new(full_r.right() - 600.0, full_r.top() + 3.0), Vec2::new(170.0, 27.0));
            let ai_label = if self.assistant.is_some() {
                format!("🤖 AI {}", if self.show_ai { "ON" } else { "OFF" })
            } else { "🤖 AI n/d".to_string() };
            if pill(ui, ai_rect, &ai_label, Color32::from_rgb(58, 44, 78), Color32::from_rgb(235, 220, 255), self.assistant.is_some() && !spect_on, 11.0) {
                self.show_ai = !self.show_ai;
            }
            // Switch button top-right (next to badge/icons)
            let switch_rect = Rect::from_min_size(Pos2::new(full_r.right() - 420.0, full_r.top() + 3.0), Vec2::new(150.0, 27.0));
            let sw_enabled = st.phase == Phase::Action && !spect_on;
            if pill(ui, switch_rect, "⇄ CAMBIA ATTIVO", Color32::from_rgb(42, 60, 84), Color32::from_rgb(220, 235, 250), sw_enabled, 11.0) {
                self.client.cancel_choice(); self.switch_menu = true;
            }
            let badge_rect = Rect::from_min_size(Pos2::new(full_r.right() - 264.0, full_r.top() + 4.0), Vec2::new(120.0, 25.0));
            let badge = if st.phase == Phase::Action { format!("ROUND {}", st.round) } else { "TU PER PRIMO".to_string() };
            painter.rect_filled(badge_rect, 12.0, C_CREAM);
            painter.rect_stroke(badge_rect, 12.0, Stroke::new(1.4, C_GOLD_DARK));
            painter.text(badge_rect.center(), Align2::CENTER_CENTER, badge, FontId::proportional(11.5), C_BROWN_TEXT);
            let mut icon_x = full_r.right() - 136.0;
            for (ch, id) in [("↶", "undo"), ("⟳", "reset"), ("≡", "log"), ("⚙", "tools")] {
                let r = Rect::from_center_size(Pos2::new(icon_x, full_r.top() + 16.0), Vec2::new(26.0, 26.0));
                let resp = ui.interact(r, Id::new(("icon", id)), Sense::click());
                let hovered = resp.hovered();
                painter.circle_filled(r.center(), 12.5, if hovered { Color32::from_rgb(60, 48, 34) } else { C_CREAM });
                painter.circle_stroke(r.center(), 12.5, Stroke::new(1.4, C_GOLD_DARK));
                painter.text(r.center(), Align2::CENTER_CENTER, ch, FontId::proportional(14.0), if hovered { Color32::from_rgb(248, 236, 208) } else { C_BROWN_TEXT });
                if resp.clicked() {
                    match id { "undo" => acts.push(Act::Undo), "reset" => acts.push(Act::Reset), "log" => self.show_log = !self.show_log, "tools" => self.show_tools = !self.show_tools, _ => {} }
                }
                icon_x += 32.0;
            }

            // ============ LEFT DECOR PANELS + CLOCK ============
            let left_x = full_r.left() + 6.0;
            let lp_w = 96.0;
            let top_panel = Rect::from_min_size(Pos2::new(left_x, board.top() + 86.0), Vec2::new(lp_w, 86.0));
            painter.rect_filled(top_panel, 6.0, C_NAVY);
            painter.rect_stroke(top_panel, 6.0, Stroke::new(2.0, C_GOLD));
            let ec = top_panel.center();
            painter.circle_stroke(ec, 23.0, Stroke::new(2.0, Color32::from_rgb(142, 122, 82)));
            painter.line_segment([ec + Vec2::new(-18.0, 0.0), ec + Vec2::new(18.0, 0.0)], Stroke::new(2.0, Color32::from_rgb(142, 122, 82)));
            painter.line_segment([ec + Vec2::new(0.0, -18.0), ec + Vec2::new(0.0, 18.0)], Stroke::new(2.0, Color32::from_rgb(142, 122, 82)));
            let clock_c = Pos2::new(left_x + 48.0, board.center().y);
            painter.circle_filled(clock_c, 29.0, Color32::from_rgb(58, 45, 32));
            painter.circle_stroke(clock_c, 29.0, Stroke::new(2.5, C_GOLD));
            painter.circle_stroke(clock_c, 22.0, Stroke::new(1.0, Color32::from_rgb(120, 102, 74)));
            painter.text(clock_c, Align2::CENTER_CENTER, format!("T{}", st.round), FontId::proportional(15.0), C_CREAM);
            let bot_panel = Rect::from_min_size(Pos2::new(left_x, board.bottom() - 190.0), Vec2::new(lp_w, 86.0));
            painter.rect_filled(bot_panel, 6.0, C_NAVY);
            painter.rect_stroke(bot_panel, 6.0, Stroke::new(2.0, C_GOLD));
            let bc = bot_panel.center();
            painter.circle_stroke(bc, 21.0, Stroke::new(2.0, Color32::from_rgb(142, 122, 82)));
            painter.text(bc, Align2::CENTER_CENTER, format!("{}/{}", st.hand.len(), st.deck.len()), FontId::proportional(13.0), Color32::from_rgb(190, 180, 155));
            let orange_rect = Rect::from_center_size(Pos2::new(left_x + 54.0, board.bottom() - 118.0), Vec2::new(40.0, 24.0));
            painter.rect_filled(orange_rect, 8.0, Color32::from_rgb(220, 135, 55));
            painter.rect_stroke(orange_rect, 8.0, Stroke::new(1.5, Color32::from_rgb(250, 210, 150)));
            painter.text(orange_rect.center(), Align2::CENTER_CENTER, format!("{}", st.total_damage), FontId::proportional(13.0), Color32::from_rgb(40, 25, 10));

            // ============ ALWAYS-ON DICE PANEL (RIGHT, VISUAL DICE) ============
            painter.rect_filled(dice_rect, 10.0, Color32::from_rgba_unmultiplied(18, 22, 30, 225));
            painter.rect_stroke(dice_rect, 10.0, Stroke::new(1.6, C_GOLD));
            painter.text(Pos2::new(dice_rect.center().x, dice_rect.top() + 16.0), Align2::CENTER_CENTER, format!("DADI ({})", st.dice.len()), FontId::proportional(13.5), C_CREAM);
            painter.text(Pos2::new(dice_rect.center().x, dice_rect.top() + 32.0), Align2::CENTER_CENTER, "click avanti · destro indietro", FontId::proportional(8.8), Color32::from_gray(160));
            if st.dice.is_empty() {
                painter.text(Pos2::new(dice_rect.center().x, dice_rect.top() + 80.0), Align2::CENTER_CENTER, "Nessun dado", FontId::proportional(11.5), Color32::from_gray(150));
            } else {
                let die_size = 48.0f32; let gap = 8.0f32;
                let cols = 2;
                let grid_w = cols as f32 * die_size + (cols - 1) as f32 * gap;
                let gx0 = dice_rect.center().x - grid_w * 0.5;
                let max_rows = ((dice_rect.height() - 120.0) / (die_size + gap)).floor().max(1.0) as usize;
                for (idx, d) in st.dice.iter().enumerate().take(cols * max_rows) {
                    let col = idx % cols; let row = idx / cols;
                    let r = Rect::from_min_size(Pos2::new(gx0 + col as f32 * (die_size + gap), dice_rect.top() + 48.0 + row as f32 * (die_size + gap)), Vec2::new(die_size, die_size));
                    draw_die(&painter, r, d);
                    let resp = ui.interact(r, Id::new(("dice_gem", idx)), Sense::click());
                    resp.clone().on_hover_ui(|ui| { ui.label(format!("{} — click: avanti · tasto destro: indietro", d)); });
                    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                    if resp.clicked() { acts.push(Act::CycleDie(idx, 1)); }
                    if resp.secondary_clicked() { acts.push(Act::CycleDie(idx, -1)); }
                    let xr = Rect::from_min_size(Pos2::new(r.right() - 10.0, r.top() - 3.0), Vec2::new(16.0, 16.0));
                    if pill(ui, xr, "✕", Color32::from_rgb(86, 42, 42), Color32::from_rgb(255, 225, 220), true, 9.5) { acts.push(Act::RemoveDie(idx)); }
                }
                if st.dice.len() > cols * max_rows {
                    painter.text(Pos2::new(dice_rect.center().x, dice_rect.bottom() - 76.0), Align2::CENTER_CENTER, format!("+{} dadi", st.dice.len() - cols * max_rows), FontId::proportional(10.0), Color32::from_gray(190));
                }
            }
            if st.phase == Phase::Action {
                let by = dice_rect.bottom() - 68.0;
                if pill(ui, Rect::from_min_size(Pos2::new(dice_rect.left() + 8.0, by), Vec2::new(124.0, 25.0)), "🎲 Tira 8", C_CREAM, C_BROWN_TEXT, true, 11.5) { acts.push(Act::Roll); }
                if pill(ui, Rect::from_min_size(Pos2::new(dice_rect.left() + 8.0, by + 30.0), Vec2::new(60.0, 23.0)), "＋ Omni", C_CREAM_DARK, C_BROWN_TEXT, true, 9.8) { acts.push(Act::AddDie("Omni".into())); }
                if pill(ui, Rect::from_min_size(Pos2::new(dice_rect.left() + 72.0, by + 30.0), Vec2::new(60.0, 23.0)), "－ ultimo", C_CREAM_DARK, C_BROWN_TEXT, true, 9.8) { acts.push(Act::RemoveLastDie); }
            }

            // ============ ENEMY FIELD (RIGHT TOP): SUMMON + SUPPORT ============
            let enemy_zone = Rect::from_min_size(Pos2::new(dice_rect.left() - 258.0, board.top() + 60.0), Vec2::new(244.0, 172.0));
            painter.rect_filled(enemy_zone, 10.0, Color32::from_rgba_unmultiplied(36, 24, 27, 190));
            painter.rect_stroke(enemy_zone, 10.0, Stroke::new(1.4, Color32::from_rgb(125, 74, 82)));
            painter.text(Pos2::new(enemy_zone.center().x, enemy_zone.top() + 14.0), Align2::CENTER_CENTER, "CAMPO NEMICO", FontId::proportional(11.5), Color32::from_rgb(245, 175, 170));
            painter.text(Pos2::new(enemy_zone.left() + 44.0, enemy_zone.top() + 32.0), Align2::CENTER_CENTER, "SUMMON", FontId::proportional(8.8), Color32::from_gray(160));
            painter.text(Pos2::new(enemy_zone.right() - 45.0, enemy_zone.top() + 32.0), Align2::CENTER_CENTER, "SUPPORT", FontId::proportional(8.8), Color32::from_gray(160));
            let mut ey = enemy_zone.top() + 40.0;
            for s in &st.enemy_summons {
                let r = Rect::from_min_size(Pos2::new(enemy_zone.left() + 10.0, ey), Vec2::new(136.0, 34.0));
                painter.rect_filled(r, 6.0, Color32::from_rgb(62, 38, 44));
                painter.rect_stroke(r, 6.0, Stroke::new(1.1, Color32::from_rgb(145, 88, 98)));
                painter.text(Pos2::new(r.left() + 7.0, r.top() + 10.0), Align2::LEFT_CENTER, trunc(&s.name, 18), FontId::proportional(10.5), Color32::from_rgb(255, 215, 210));
                painter.text(Pos2::new(r.left() + 7.0, r.top() + 24.0), Align2::LEFT_CENTER, format!("usage {} · {}", s.usage, s.kind), FontId::proportional(8.8), Color32::from_gray(175));
                ey += 38.0;
            }
            let mut ey2 = enemy_zone.top() + 40.0;
            for s in &st.enemy_supports {
                let r = Rect::from_min_size(Pos2::new(enemy_zone.right() - 94.0, ey2), Vec2::new(84.0, 34.0));
                painter.rect_filled(r, 6.0, Color32::from_rgb(45, 48, 68));
                painter.rect_stroke(r, 6.0, Stroke::new(1.0, Color32::from_rgb(105, 115, 160)));
                painter.text(r.center(), Align2::CENTER_CENTER, trunc(&s.name, 12), FontId::proportional(9.0), Color32::from_rgb(205, 215, 245));
                ey2 += 38.0;
            }
            if st.enemy_summons.is_empty() && st.enemy_supports.is_empty() {
                painter.text(Pos2::new(enemy_zone.center().x, enemy_zone.top() + 80.0), Align2::CENTER_CENTER, "— vuoto —", FontId::proportional(10.0), Color32::from_gray(120));
            }

            // ============ PLAYER FIELD (LEFT BOTTOM): SUPPORT + SUMMON ============
            let player_zone = Rect::from_min_size(Pos2::new(board.left() + 108.0, board.bottom() - 300.0), Vec2::new(238.0, 186.0));
            painter.rect_filled(player_zone, 10.0, Color32::from_rgba_unmultiplied(20, 36, 42, 205));
            painter.rect_stroke(player_zone, 10.0, Stroke::new(1.4, Color32::from_rgb(98, 132, 140)));
            painter.text(Pos2::new(player_zone.center().x, player_zone.top() + 14.0), Align2::CENTER_CENTER, "MIO CAMPO", FontId::proportional(11.5), Color32::from_rgb(170, 225, 230));
            painter.text(Pos2::new(player_zone.left() + 62.0, player_zone.top() + 32.0), Align2::CENTER_CENTER, "SUPPORT", FontId::proportional(8.8), Color32::from_gray(160));
            painter.text(Pos2::new(player_zone.right() - 64.0, player_zone.top() + 32.0), Align2::CENTER_CENTER, "SUMMON", FontId::proportional(8.8), Color32::from_gray(160));
            // supports: small card image or tile
            let mut sy = player_zone.top() + 40.0;
            for s in &st.player_supports {
                let r = Rect::from_min_size(Pos2::new(player_zone.left() + 8.0, sy), Vec2::new(116.0, 40.0));
                let card = self.client.data().card(&s.id).cloned();
                let tex = card.as_ref().and_then(|cd| self.texture_for(ctx, cd));
                painter.rect_filled(r, 6.0, Color32::from_rgb(28, 42, 66));
                if let Some(t) = tex.as_ref() {
                    let img_r = Rect::from_min_size(Pos2::new(r.left() + 2.0, r.top() + 2.0), Vec2::new(32.0, 36.0));
                    let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                    painter.image(t.id(), img_r, uv, Color32::WHITE);
                }
                painter.rect_stroke(r, 6.0, Stroke::new(1.2, Color32::from_rgb(115, 145, 205)));
                let tx = if tex.is_some() { r.left() + 39.0 } else { r.left() + 7.0 };
                painter.text(Pos2::new(tx, r.top() + 13.0), Align2::LEFT_CENTER, trunc(&s.name, if tex.is_some() { 13 } else { 19 }), FontId::proportional(9.8), Color32::from_rgb(215, 232, 255));
                if let Some(u) = s.usage { painter.text(Pos2::new(tx, r.top() + 28.0), Align2::LEFT_CENTER, format!("usage {}", u), FontId::proportional(8.8), Color32::from_gray(175)); }
                let resp = ui.interact(r, Id::new(("sup_tile", s.id.clone(), sy.to_bits())), Sense::click());
                if let Some(cd) = card.clone() { resp.on_hover_ui(|ui| { ui.set_max_width(320.0); ui.label(RichText::new(&cd.name).strong()); ui.label(RichText::new(&cd.type_line).size(10.5)); ui.separator(); ui.label(RichText::new(&cd.effect).size(11.5)); }); }
                sy += 44.0;
                if sy > player_zone.bottom() - 44.0 { break; }
            }
            let mut my = player_zone.top() + 40.0;
            for s in &st.player_summons {
                let r = Rect::from_min_size(Pos2::new(player_zone.right() - 114.0, my), Vec2::new(106.0, 38.0));
                painter.rect_filled(r, 6.0, Color32::from_rgb(28, 56, 64));
                painter.rect_stroke(r, 6.0, Stroke::new(1.2, Color32::from_rgb(85, 145, 165)));
                painter.text(Pos2::new(r.left() + 7.0, r.top() + 12.0), Align2::LEFT_CENTER, trunc(&s.name, 17), FontId::proportional(9.8), Color32::from_rgb(200, 238, 255));
                let mut t = format!("u{}", s.usage);
                if s.ferocity > 0 { t.push_str(&format!(" · Fer {}", s.ferocity)); }
                if s.extra_dmg > 0 { t.push_str(&format!(" · +{}", s.extra_dmg)); }
                if s.dmg_stacks > 0 { t.push_str(&format!(" · +{}E", s.dmg_stacks)); }
                painter.text(Pos2::new(r.left() + 7.0, r.top() + 27.0), Align2::LEFT_CENTER, t, FontId::proportional(8.8), Color32::from_gray(175));
                my += 42.0;
                if my > player_zone.bottom() - 42.0 { break; }
            }
            // effects line at bottom inside zone
            if !st.player_effects.is_empty() {
                let names = st.player_effects.iter().map(|e| format!("{} u{}", e.name, e.usage)).collect::<Vec<_>>().join(" · ");
                painter.text(Pos2::new(player_zone.left() + 8.0, player_zone.bottom() - 8.0), Align2::LEFT_CENTER, trunc(&names, 40), FontId::proportional(8.5), Color32::from_rgb(225, 205, 250));
            }
            if st.player_supports.is_empty() && st.player_summons.is_empty() {
                painter.text(Pos2::new(player_zone.center().x, player_zone.top() + 84.0), Align2::CENTER_CENTER, "— vuoto —", FontId::proportional(10.0), Color32::from_gray(120));
            }

            // ============ ENEMY PANEL (TOP CENTER) ============
            if pvp_on || spect_on {
                let opp_view = if spect_on { spect_opp.as_ref() } else { pvp_opp.as_ref() };
                if let Some((ost, oauras)) = opp_view {
                    let team_hp: i32 = ost.characters.iter().filter(|c| c.hp > 0).map(|c| c.hp).sum();
                    let opp_panel = Rect::from_center_size(Pos2::new(content_cx, board.top() + 132.0), Vec2::new(410.0, 178.0));
                    painter.rect_filled(opp_panel, 12.0, Color32::from_rgba_unmultiplied(34, 22, 24, 225));
                    painter.rect_stroke(opp_panel, 12.0, Stroke::new(2.0, Color32::from_rgb(138, 74, 74)));
                    let opp_title = if spect_on {
                        format!("V9 DECK24 (P0) · Dadi {} · Mano {} · Team {} HP", ost.dice.len(), ost.hand.len(), team_hp)
                    } else {
                        format!("RETAIM v7 · Dadi {} · Mano {} · Team {} HP", ost.dice.len(), ost.hand.len(), team_hp)
                    };
                    painter.text(Pos2::new(opp_panel.center().x, opp_panel.top() + 14.0), Align2::CENTER_CENTER,
                        opp_title, FontId::proportional(11.0), Color32::from_rgb(245, 175, 165));
                    let n = ost.characters.len().min(3);
                    let cw = 116.0f32; let ch = 136.0f32; let gap = 10.0f32;
                    let total = n as f32 * cw + n.saturating_sub(1) as f32 * gap;
                    let x0 = opp_panel.center().x - total * 0.5;
                    let y0 = opp_panel.top() + 28.0;
                    for (i, c) in ost.characters.iter().take(3).enumerate() {
                        let card = self.client.data().card(&c.id).cloned();
                        let tex = card.as_ref().and_then(|cd| self.texture_for(ctx, cd));
                        let active = i == ost.active;
                        let rect = Rect::from_min_size(Pos2::new(x0 + i as f32 * (cw + gap), y0), Vec2::new(cw, ch));
                        let aura = oauras.get(i).and_then(|a| a.as_deref()).unwrap_or("");
                        let badges = format!("⚡{}/{} {}", c.energy, c.max_energy, if aura.is_empty() { String::new() } else { format!("· {aura}") });
                        paint_card(&painter, rect, tex.as_ref(), card.as_ref(),
                            if active { Color32::from_rgb(255, 215, 120) } else { Color32::from_rgb(150, 110, 110) },
                            if active { 3.0 } else { 2.0 }, c.hp <= 0, None, Some((c.hp.max(0), c.max_hp)), &badges, true);
                        if active {
                            painter.text(Pos2::new(rect.center().x, rect.top() - 7.0), Align2::CENTER_CENTER, "ATTIVO", FontId::proportional(9.0), Color32::from_rgb(255, 225, 150));
                        }
                    }
                }
            } else {

            let dummy_rect = Rect::from_center_size(Pos2::new(content_cx, board.top() + 124.0), Vec2::new(286.0, 142.0));
            painter.rect_filled(dummy_rect, 12.0, Color32::from_rgba_unmultiplied(34, 22, 24, 225));
            painter.rect_stroke(dummy_rect, 12.0, Stroke::new(2.0, Color32::from_rgb(138, 74, 74)));
            let dc = dummy_rect.center();
            let team_hp: i32 = st.enemy_team_hp.iter().filter(|h| **h > 0).sum();
            let dummy_title = if pvp_on { format!("RETAIM v7 — {} · Team {} HP", st.enemy.name, team_hp) } else { "DUMMY NEMICO".to_string() };
            painter.text(Pos2::new(dc.x, dummy_rect.top() + 20.0), Align2::CENTER_CENTER, dummy_title, FontId::proportional(if pvp_on { 11.0 } else { 13.5 }), Color32::from_rgb(245, 175, 165));
            painter.text(Pos2::new(dc.x, dummy_rect.top() + 48.0), Align2::CENTER_CENTER, if pvp_on { "🤖" } else { "👹" }, FontId::proportional(30.0), Color32::from_rgb(240, 180, 160));
            let hp_bar = Rect::from_min_size(Pos2::new(dummy_rect.left() + 22.0, dummy_rect.top() + 78.0), Vec2::new(dummy_rect.width() - 44.0, 17.0));
            painter.rect_filled(hp_bar, 9.0, Color32::from_rgb(60, 34, 36));
            let ratio = (st.enemy.hp as f32 / st.enemy.max_hp.max(1) as f32).clamp(0.0, 1.0);
            if ratio > 0.0 { painter.rect_filled(Rect::from_min_size(hp_bar.min, Vec2::new((hp_bar.width() * ratio).max(8.0), hp_bar.height())), 9.0, Color32::from_rgb(188, 58, 60)); }
            painter.rect_stroke(hp_bar, 9.0, Stroke::new(1.2, Color32::from_rgb(220, 170, 130)));
            painter.text(hp_bar.center(), Align2::CENTER_CENTER, format!("{}/{} HP", st.enemy.hp, st.enemy.max_hp), FontId::proportional(11.0), Color32::WHITE);
            let mut tx = dummy_rect.left() + 20.0;
            painter.text(Pos2::new(tx, dummy_rect.bottom() - 18.0), Align2::LEFT_CENTER, "Aura:", FontId::proportional(10.5), Color32::from_gray(190));
            tx += 36.0;
            if let Some(a) = &st.enemy.aura {
                let r = Rect::from_min_size(Pos2::new(tx, dummy_rect.bottom() - 28.0), Vec2::new(58.0, 20.0));
                painter.rect_filled(r, 8.0, elem_color(a));
                painter.text(r.center(), Align2::CENTER_CENTER, a, FontId::proportional(10.0), text_on(elem_color(a)));
                tx += 66.0;
            } else { tx += 20.0; }
            painter.text(Pos2::new(tx + 42.0, dummy_rect.bottom() - 18.0), Align2::CENTER_CENTER, format!("Shield {}", st.enemy.shield), FontId::proportional(10.0), Color32::from_gray(190));
            if st.enemy.hp <= 0 { painter.text(Pos2::new(dc.x, dummy_rect.top() - 4.0), Align2::CENTER_CENTER, if pvp_on { "🏆 RETAIM SCONFITTO!" } else { "🏆 DUMMY SCONFITTO!" }, FontId::proportional(14.0), Color32::from_rgb(150, 240, 150)); }
            }
            // ============ PLAYER CHARACTERS (BOTTOM ROW) ============
            let char_w = 106.0f32; let char_h = 160.0f32; let gap = 26.0f32;
            let chars_total = st.characters.len() as f32 * char_w + (st.characters.len().saturating_sub(1)) as f32 * gap;
            let chars_y = board.bottom() - 152.0 - char_h + 6.0;
            let chars_x0 = content_cx - chars_total * 0.5 - 24.0;
            let equip_pending: Option<(usize, String, Vec<EquipTargetInfo>)> = self.client.pending_equip().and_then(|hi| {
                let entry = self.client.state().hand.get(hi)?;
                let card = self.client.game().card_inst(entry)?.clone();
                let targets = self.client.equip_targets_for_card(&card);
                Some((hi, card.name.clone(), targets))
            });
            for (i, c) in st.characters.iter().enumerate() {
                let card = self.client.data().card(&c.id).cloned();
                let tex = card.as_ref().and_then(|cd| self.texture_for(ctx, cd));
                let base = Rect::from_min_size(Pos2::new(chars_x0 + i as f32 * (char_w + gap), chars_y), Vec2::new(char_w, char_h));
                let is_active = i == st.active;
                let hovered = ui.rect_contains_pointer(base);
                let rect = if hovered || is_active { base.translate(Vec2::new(0.0, if is_active { -8.0 } else { -4.0 })) } else { base };
                let equip_target = equip_pending.as_ref().and_then(|(_, _, ts)| ts.iter().find(|t| t.index == i));
                let border = if let Some(t) = equip_target {
                    if t.valid { Color32::from_rgb(110, 235, 255) } else { Color32::from_rgb(190, 95, 95) }
                } else if is_active { Color32::from_rgb(255, 228, 150) } else { Color32::from_rgb(150, 138, 112) };
                if is_active && equip_target.is_none() { painter.rect_filled(rect.expand(5.0), 11.0, Color32::from_rgba_unmultiplied(255, 220, 130, 35)); }
                if let Some(t) = equip_target { if t.valid { painter.rect_filled(rect.expand(5.0), 11.0, Color32::from_rgba_unmultiplied(110, 235, 255, 40)); } }
                let badge_txt = if let Some(t) = equip_target { if t.valid { "EQUIPAGGIA QUI" } else { "NON VALIDO" } } else if is_active { "ATTIVO" } else { "" };
                paint_card(&painter, rect, tex.as_ref(), card.as_ref(), border, if equip_target.is_some() || is_active { 3.0 } else { 1.6 }, c.hp <= 0, None, Some((c.hp, c.max_hp)), badge_txt, true);
                for e in 0..c.max_energy {
                    let pc = Pos2::new(rect.right() - 12.0 - e as f32 * 12.0, rect.top() + 14.0);
                    painter.circle_filled(pc, 4.6, if e < c.energy { Color32::from_rgb(255, 215, 95) } else { Color32::from_rgb(38, 36, 34) });
                    painter.circle_stroke(pc, 4.6, Stroke::new(1.0, Color32::from_rgb(160, 140, 95)));
                }
                if c.carapace > 0 { painter.text(Pos2::new(rect.left() + 2.0, rect.bottom() + 13.0), Align2::LEFT_CENTER, format!("🛡 Carapace {}", c.carapace), FontId::proportional(10.5), Color32::from_rgb(255, 225, 160)); }
                let resp = ui.interact(rect, Id::new(("char_card", i)), Sense::click());
                if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                let resp = resp.on_hover_ui(|ui| {
                    ui.set_max_width(350.0);
                    if let Some(cd) = &card {
                        ui.label(RichText::new(&cd.name).strong().color(elem_color(&c.element)));
                        ui.label(RichText::new(format!("HP {}/{} · Energy {}/{} · {}", c.hp, c.max_hp, c.energy, c.max_energy, cd.type_line)).size(11.0));
                        ui.separator();
                        for sk in &cd.skills { ui.label(RichText::new(format!("• {} [{} · {}]\n{}", sk.name, sk.kind, sk.cost_text, sk.effect)).size(10.5)); }
                    }
                });
                if resp.clicked() && st.phase != Phase::Mulligan && !spect_on {
                    if let Some((_, ref equip_name, ref targets)) = equip_pending {
                        if let Some(t) = targets.iter().find(|t| t.index == i) {
                            if t.valid {
                                match self.client.confirm_equip(t.index) {
                                    Ok(m) => { self.toast = m; self.selected_hand = None; }
                                    Err(e) => self.toast = format!("⚠ {e}"),
                                }
                            } else {
                                self.toast = format!("Non puoi equipaggiare {equip_name} su {}: {}", t.name, t.reason);
                            }
                        }
                    } else if i != st.active {
                        match self.client.click_character(i) {
                            CharacterClick::Chosen(m) => self.toast = m,
                            CharacterClick::ConfirmSwitch { .. } => { self.switch_menu = false; }
                            CharacterClick::Active => self.toast = "Già attivo".into(),
                            CharacterClick::NotAllowed => {}
                        }
                    }
                }
                let mut extras = vec![];
                if let Some(w) = &c.equipment.weapon { if let Some(cd) = self.client.data().card(w) { extras.push(format!("W:{}", trunc(&cd.name, 13))); } }
                if let Some(a) = &c.equipment.artifact { if let Some(cd) = self.client.data().card(a) { extras.push(format!("A:{}", trunc(&cd.name, 13))); } }
                for t in &c.equipment.talent { if let Some(cd) = self.client.data().card(t) { extras.push(format!("T:{}", trunc(&cd.name, 13))); } }
                let mut sy = rect.bottom() + 26.0;
                for ex in extras { painter.text(Pos2::new(rect.left() + 2.0, sy), Align2::LEFT_CENTER, ex, FontId::proportional(8.8), Color32::from_rgb(185, 220, 250)); sy += 11.0; }
            }

            // ============ SKILLS ============
            if st.phase == Phase::Action {
                if let Some(card) = self.client.data().card(&st.characters[st.active].id).cloned() {
                    let sx = chars_x0 + chars_total + 20.0;
                    let mut sy = chars_y + 2.0;
                    for (i, sk) in card.skills.iter().enumerate() {
                        if sk.kind.contains("Passive") { continue; }
                        let r = Rect::from_min_size(Pos2::new(sx, sy), Vec2::new(212.0, 38.0));
                        let eff_ctx = self.client.game().compute_skill_cost(sk, &card);
                        let eff_cost = eff_ctx.cost.clone();
                        let eff_text = if eff_cost.is_empty() { "0".to_string() } else { cost_text(&eff_cost) };
                        let resp = ui.interact(r, Id::new(("skill_btn", i)), Sense::click());
                        let fill = if resp.hovered() { Color32::from_rgb(58, 78, 96) } else { Color32::from_rgb(40, 58, 72) };
                        painter.rect_filled(r, 8.0, fill);
                        painter.rect_stroke(r, 8.0, Stroke::new(1.3, C_GOLD));
                        let cost_w = draw_cost_icons(&painter, Pos2::new(r.left() + 5.0, r.top() + 5.0), &eff_cost, 14.5, 5);
                        let tx = r.left() + 8.0 + cost_w.min(96.0);
                        painter.text(Pos2::new(tx, r.top() + 12.0), Align2::LEFT_CENTER, trunc(&sk.name, 22), FontId::proportional(10.2), Color32::from_rgb(225, 238, 250));
                        painter.text(Pos2::new(r.left() + 6.0, r.top() + 28.0), Align2::LEFT_CENTER, format!("{} · {}", sk.kind, eff_text), FontId::proportional(8.5), Color32::from_gray(175));
                        let resp = resp.on_hover_ui(|ui| {
                            ui.set_max_width(360.0);
                            ui.label(RichText::new(format!("{} — {}", sk.name, sk.kind)).strong());
                            ui.label(RichText::new(format!("Costo attuale: {} (base: {})", eff_text, sk.cost_text)).size(11.0));
                            ui.separator();
                            ui.label(RichText::new(&sk.effect).size(12.0));
                        });
                        if resp.clicked() { acts.push(Act::Skill(i)); }
                        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                        sy += 43.0;
                    }
                }
            }

            // ============ HAND (BOTTOM, OVERLAPPING) ============
            let hand = &st.hand;
            let selected = self.selected_hand;
            let n = hand.len();
            if n > 0 && st.phase != Phase::Mulligan {
                let w_card = 108.0f32; let h_card = 162.0f32;
                let avail = (content_cx - content_left) * 2.0 - 20.0;
                let spacing = if n > 1 { ((avail - w_card) / (n - 1) as f32).clamp(44.0, 118.0) } else { 0.0 };
                let x0 = content_cx - (w_card + spacing * (n - 1) as f32) * 0.5;
                let base_y = board.bottom() - 150.0;
                let mp = ui.ctx().input(|i| i.pointer.hover_pos());
                let mut hovered = None;
                if let Some(mp) = mp {
                    for i in 0..n {
                        let lift_top = if selected == Some(i) { 16.0 } else { 0.0 };
                        if Rect::from_min_size(Pos2::new(x0 + i as f32 * spacing, base_y - lift_top), Vec2::new(w_card, h_card)).contains(mp) { hovered = Some(i); }
                    }
                }
                for pass in 0..2 {
                    for i in 0..n {
                        let is_hov = hovered == Some(i);
                        if (pass == 0 && is_hov) || (pass == 1 && !is_hov) { continue; }
                        let e = &hand[i];
                        let card = match self.client.game().card_inst(e) { Some(c) => c.clone(), None => continue };
                        let tex = self.texture_for(ctx, &card);
                        let cost = if card.is_action() { self.client.game().effective_cost(&card, e) } else { card.cost.clone() };
                        let lift = if is_hov { 26.0 } else if selected == Some(i) { 16.0 } else { 0.0 };
                        let rect = Rect::from_min_size(Pos2::new(x0 + i as f32 * spacing, base_y - lift), Vec2::new(w_card, h_card));
                        let border = if selected == Some(i) { Color32::from_rgb(255, 225, 130) } else if is_hov { Color32::from_rgb(245, 235, 205) } else { Color32::from_rgb(142, 128, 102) };
                        let badge = format!("{}{}", if e.cr > 0 { format!("CR{} ", e.cr) } else { String::new() }, if e.emp > 0 { format!("E{}", e.emp) } else { String::new() });
                        paint_card(&painter, rect, tex.as_ref(), Some(&card), border, if selected == Some(i) || is_hov { 2.6 } else { 1.5 }, false, Some(&cost), None, &badge, true);
                        let resp = ui.interact(rect, Id::new(("hand_card", i)), Sense::click());
                        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                        let resp = resp.on_hover_ui(|ui| {
                            ui.set_max_width(370.0);
                            ui.label(RichText::new(&card.name).strong().size(14.0).color(Color32::from_rgb(255, 225, 150)));
                            ui.label(RichText::new(format!("{} · costo attuale: {} {}", card.type_line, if cost.is_empty() { "0".into() } else { cost_text(&cost) }, badge)).size(11.0));
                            ui.separator();
                            ui.label(RichText::new(&card.effect).size(12.0));
                        });
                        if resp.clicked() { acts.push(Act::SelectHand(i)); }
                    }
                }
            }

            // ============ BOTTOM STATUS + END TURN ============
            let status_rect = Rect::from_min_size(Pos2::new(board.left() + 26.0, board.bottom() - 42.0), Vec2::new(245.0, 30.0));
            let status_text = match st.phase {
                Phase::Mulligan => "In attesa...".to_string(),
                Phase::Choose => "Scegli il personaggio attivo".to_string(),
                Phase::Action => format!("Round {} · Danno {}", st.round, st.total_damage),
                Phase::GameOver => "Partita terminata".into(),
            };
            painter.rect_filled(status_rect, 15.0, C_CREAM);
            painter.rect_stroke(status_rect, 15.0, Stroke::new(1.5, C_GOLD_DARK));
            painter.text(status_rect.center(), Align2::CENTER_CENTER, trunc(&status_text, 34), FontId::proportional(11.5), C_BROWN_TEXT);
            painter.text(Pos2::new(board.left() + 30.0, board.bottom() - 50.0), Align2::LEFT_BOTTOM, trunc(&self.toast, 84), FontId::proportional(10.5), Color32::from_rgb(235, 225, 195));
            if st.phase == Phase::Action {
                let end_rect = Rect::from_min_size(Pos2::new(dice_rect.left() - 200.0, board.bottom() - 44.0), Vec2::new(190.0, 32.0));
                if pill(ui, end_rect, "FINE TURNO  ▶", C_CREAM, C_BROWN_TEXT, true, 12.5) { acts.push(Act::EndRound); }
            } else if st.phase == Phase::Choose {
                let start_rect = Rect::from_min_size(Pos2::new(content_cx - 130.0, board.bottom() - 50.0), Vec2::new(260.0, 36.0));
                if pill(ui, start_rect, "开始对局  ▶  INIZIA PARTITA", C_CREAM, C_BROWN_TEXT, true, 13.5) { acts.push(Act::Start); }
            }

            // ============ MULLIGAN OVERLAY ============
            if st.phase == Phase::Mulligan {
                painter.rect_filled(full_r, 0.0, Color32::from_rgba_unmultiplied(18, 30, 28, 110));
                painter.text(Pos2::new(full_r.center().x, board.top() + 105.0), Align2::CENTER_CENTER, "SCAMBIA LE CARTE", FontId::proportional(30.0), Color32::from_rgb(246, 244, 236));
                painter.text(Pos2::new(full_r.center().x, board.top() + 136.0), Align2::CENTER_CENTER, "Clicca le carte da rimettere nel deck, poi conferma (o tieni tutte)", FontId::proportional(12.5), Color32::from_rgb(215, 225, 215));
                let n = st.hand.len();
                let cw = 128.0f32; let ch = 198.0f32; let gap = 34.0f32;
                let total = n as f32 * cw + (n.saturating_sub(1)) as f32 * gap;
                let x0 = full_r.center().x - total * 0.5;
                let base_y = board.top() + 200.0;
                let mut hovered = None;
                if let Some(mp) = ctx.input(|i| i.pointer.hover_pos()) {
                    for i in 0..n {
                        let lift = if self.mulligan_sel.contains(&i) { -10.0 } else { 0.0 };
                        if Rect::from_min_size(Pos2::new(x0 + i as f32 * (cw + gap), base_y + lift), Vec2::new(cw, ch)).contains(mp) { hovered = Some(i); }
                    }
                }
                for pass in 0..2 {
                    for i in 0..n {
                        if (pass == 0 && hovered == Some(i)) || (pass == 1 && hovered != Some(i)) { continue; }
                        let e = &st.hand[i];
                        let card = match self.client.game().card_inst(e) { Some(c) => c.clone(), None => continue };
                        let tex = self.texture_for(ctx, &card);
                        let cost = if card.is_action() { self.client.game().effective_cost(&card, e) } else { card.cost.clone() };
                        let chosen = self.mulligan_sel.contains(&i);
                        let lift = if chosen { -12.0 } else if hovered == Some(i) { -6.0 } else { 0.0 };
                        let rect = Rect::from_min_size(Pos2::new(x0 + i as f32 * (cw + gap), base_y + lift), Vec2::new(cw, ch));
                        let border = if chosen { Color32::from_rgb(110, 210, 255) } else { Color32::from_rgb(205, 190, 155) };
                        paint_card(&painter, rect, tex.as_ref(), Some(&card), border, if chosen { 3.0 } else { 2.0 }, false, Some(&cost), None, "", false);
                        if chosen {
                            painter.circle_filled(Pos2::new(rect.left() + 18.0, rect.bottom() - 18.0), 11.0, Color32::from_rgb(80, 170, 235));
                            painter.text(Pos2::new(rect.left() + 18.0, rect.bottom() - 18.0), Align2::CENTER_CENTER, "⇄", FontId::proportional(14.0), Color32::WHITE);
                        }
                        let resp = ui.interact(rect, Id::new(("mull_card", i)), Sense::click());
                        resp.clone().on_hover_ui(|ui| {
                            ui.set_max_width(350.0);
                            ui.label(RichText::new(&card.name).strong().size(14.0).color(Color32::from_rgb(255, 225, 150)));
                            ui.label(RichText::new(format!("{} · costo: {}\n{}", card.type_line, if cost.is_empty() { "0".into() } else { cost_text(&cost) }, card.effect)).size(11.5));
                        });
                        if resp.clicked() { acts.push(Act::ToggleMulligan(i)); }
                    }
                }
                let confirm_rect = Rect::from_center_size(Pos2::new(full_r.center().x, board.bottom() - 80.0), Vec2::new(190.0, 38.0));
                if pill(ui, confirm_rect, "CONFERMA", C_CREAM, C_BROWN_TEXT, true, 15.0) { acts.push(Act::ConfirmMulligan(self.mulligan_sel.iter().cloned().collect())); }
                let keep_rect = Rect::from_center_size(Pos2::new(full_r.center().x, board.bottom() - 36.0), Vec2::new(150.0, 26.0));
                if pill(ui, keep_rect, "TIENI TUTTE", C_CREAM_DARK, C_BROWN_TEXT, true, 11.5) { acts.push(Act::ConfirmMulligan(vec![])); }
            }

            // ============ SELECTED HAND ACTION BAR ============
            if st.phase == Phase::Action {
                if let Some(si) = selected {
                    if let Some(e) = st.hand.get(si).cloned() {
                        if let Some(card) = self.client.game().card_inst(&e).cloned() {
                            let bar = Rect::from_min_size(Pos2::new(board.left() + 18.0, board.bottom() - 122.0), Vec2::new(375.0, 62.0));
                            painter.rect_filled(bar, 10.0, Color32::from_rgba_unmultiplied(18, 20, 26, 240));
                            painter.rect_stroke(bar, 10.0, Stroke::new(1.4, C_GOLD));
                            let cost = self.client.game().effective_cost(&card, &e);
                            let cw = draw_cost_icons(&painter, Pos2::new(bar.left() + 8.0, bar.top() + 3.0), &cost, 13.0, 6);
                            painter.text(Pos2::new(bar.left() + 12.0 + cw.min(120.0), bar.top() + 13.0), Align2::LEFT_CENTER, trunc(&card.name, 26), FontId::proportional(12.0), Color32::from_rgb(255, 225, 150));
                            painter.text(Pos2::new(bar.left() + 10.0, bar.top() + 30.0), Align2::LEFT_CENTER, trunc(&card.effect, 62), FontId::proportional(9.2), Color32::from_gray(190));
                            if pill(ui, Rect::from_min_size(Pos2::new(bar.left() + 8.0, bar.bottom() - 25.0), Vec2::new(76.0, 21.0)), "Gioca", C_CREAM, C_BROWN_TEXT, true, 10.5) { acts.push(Act::Play(si)); }
                            if pill(ui, Rect::from_min_size(Pos2::new(bar.left() + 90.0, bar.bottom() - 25.0), Vec2::new(76.0, 21.0)), "Tuning", C_CREAM_DARK, C_BROWN_TEXT, true, 10.5) { acts.push(Act::StartTuning(si)); }
                            if pill(ui, Rect::from_min_size(Pos2::new(bar.left() + 172.0, bar.bottom() - 25.0), Vec2::new(76.0, 21.0)), "Scarta", Color32::from_rgb(90, 55, 50), Color32::from_rgb(255, 225, 215), true, 10.5) { acts.push(Act::Discard(si)); }
                        }
                    }
                }
            }
        });

        // ================= FLOATING WINDOWS / MODALS =================
        if self.show_decks {
            egui::Window::new("Deck").collapsible(false).resizable(false).default_pos(Pos2::new(70.0, 70.0)).show(ctx, |ui| {
                ui.set_min_width(420.0);
                for (i, d) in self.client.data().decks.iter().enumerate() {
                    let chars = d.characters.iter().filter_map(|id| self.client.data().card(id).map(|c| c.name.clone())).collect::<Vec<_>>().join(" + ");
                    if ui.selectable_label(self.client.deck_idx() == i, format!("{}  ({})", d.name, chars)).clicked() { acts.push(Act::Load(i)); }
                }
                if ui.button("Chiudi").clicked() { self.show_decks = false; }
            });
        }
        if self.show_log {
            egui::Window::new("Log partita").collapsible(false).default_width(430.0).default_pos(Pos2::new(160.0, 100.0)).show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(500.0).stick_to_bottom(true).show(ui, |ui| {
                    for l in self.client.log().iter().rev().take(200).collect::<Vec<_>>().into_iter().rev() { ui.label(RichText::new(format!("[R{}] {}", l.round, l.text)).size(11.5)); }
                });
            });
        }
        if self.show_tools {
            egui::Window::new("Strumenti manuali").collapsible(false).resizable(false).default_pos(Pos2::new(200.0, 120.0)).show(ctx, |ui| {
                ui.set_min_width(320.0);
                ui.horizontal(|ui| {
                    if ui.button("Pesca 1").clicked() { acts.push(Act::Draw(1)); }
                    if ui.button("Pesca 2").clicked() { acts.push(Act::Draw(2)); }
                    if ui.button("Pesca 5").clicked() { acts.push(Act::Draw(5)); }
                });
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.add_query).hint_text("nome carta da aggiungere").desired_width(220.0));
                    if ui.button("＋ Aggiungi").clicked() && !self.add_query.trim().is_empty() { acts.push(Act::AddCard(self.add_query.trim().to_string())); }
                });
                ui.separator();
                ui.horizontal(|ui| { ui.label("Danno dummy"); ui.add(egui::DragValue::new(&mut self.dmg_input).range(0..=100)); if ui.button("Applica").clicked() { acts.push(Act::Damage(self.dmg_input)); } });
                ui.horizontal(|ui| { ui.label("HP dummy"); ui.add(egui::DragValue::new(&mut self.hp_input).range(0..=100)); if ui.button("Imposta").clicked() { acts.push(Act::SetEnemyHp(self.hp_input)); } });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Cura attivo +1").clicked() { acts.push(Act::HealActive(1)); }
                    if ui.button("Energia attivo +1").clicked() { acts.push(Act::EnergyActive(1)); }
                    if ui.button("Energia attivo -1").clicked() { acts.push(Act::EnergyActive(-1)); }
                });
                ui.separator();
                ui.label(RichText::new(format!("Mano {} · Deck {} · Discard {}", self.client.state().hand.len(), self.client.state().deck.len(), self.client.state().discard.len())).size(11.0));
            });
        }
        if self.show_ai {
            let preview = self.assistant.as_ref()
                .map(|a| a.rt.preview(&a.program, &self.client))
                .unwrap_or_else(|| "Nessuna policy AI disponibile per questo deck".into());
            let policy_label = self.assistant.as_ref().map(|a| format!("{} · {}", a.program.name, a.policy_file)).unwrap_or_default();
            let deck_name = self.client.deck_name().to_string();
            let can_undo = self.client.can_undo();
            let can_step = self.assistant.as_ref().map(|a| !a.rt.done).unwrap_or(false);
            egui::Window::new("🤖 Assistente AI — Policy").collapsible(false).resizable(false).default_width(440.0).default_pos(Pos2::new(340.0, 64.0)).show(ctx, |ui| {
                ui.label(RichText::new(format!("Deck: {deck_name}")).strong().size(13.0));
                if self.assistant.is_some() {
                    ui.label(RichText::new(format!("Policy: {policy_label}")).size(10.5).color(Color32::from_gray(180)));
                }
                ui.separator();
                ui.label(RichText::new("Prossima azione suggerita").size(10.5).color(Color32::from_gray(180)));
                ui.label(RichText::new(&preview).strong().size(14.0).color(Color32::from_rgb(255, 225, 150)));
                ui.label(RichText::new("→ esegue 1 azione · ← annulla (anche azioni manuali) · Ctrl/Cmd+Z indietro").size(10.0).color(Color32::from_gray(170)));
                ui.horizontal(|ui| {
                    if ui.add_enabled(can_step, egui::Button::new("▶ Esegui (→)")).clicked() { acts.push(Act::AiStep); }
                    if ui.add_enabled(can_undo, egui::Button::new("↶ Indietro (←)")).clicked() { acts.push(Act::Undo); }
                });
                if let Some(a) = self.assistant.as_mut() {
                    ui.separator();
                    let sel = a.selected.filter(|&i| i < a.records.len());
                    let status = match sel {
                        Some(i) => {
                            let r = &a.records[i];
                            let vote = match r.feedback { Some(1) => "👍 positivo", Some(-1) => "👎 negativo", _ => "nessun voto" };
                            format!("Feedback su #{} · {}", r.n, vote)
                        }
                        None => "Nessuna azione AI registrata".into(),
                    };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(status).size(11.0));
                        if ui.add_enabled(sel.is_some(), egui::Button::new("👍")).clicked() { if let Some(i) = sel { acts.push(Act::AiFeedback(i, 1)); } }
                        if ui.add_enabled(sel.is_some(), egui::Button::new("👎")).clicked() { if let Some(i) = sel { acts.push(Act::AiFeedback(i, -1)); } }
                    });
                    ui.add(egui::TextEdit::multiline(&mut a.note_input)
                        .hint_text("Feedback sull'azione selezionata (es. 'doveva giocare MA prima', 'tunare su...')")
                        .desired_rows(2).desired_width(f32::INFINITY));
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(sel.is_some(), egui::Button::new("💾 Salva nota")).clicked() { acts.push(Act::AiSaveNote); }
                        if ui.button("＋ Nota stato attuale").clicked() { acts.push(Act::AiAddStateNote); }
                        if ui.add_enabled(!a.records.is_empty(), egui::Button::new("📋 Copia feedback")).clicked() { acts.push(Act::AiCopyFeedback); }
                        if ui.add_enabled(!a.records.is_empty(), egui::Button::new("💾 Salva JSON")).clicked() { acts.push(Act::AiSaveJson); }
                        if ui.add_enabled(!a.records.is_empty(), egui::Button::new("🗑 Pulisci")).clicked() { acts.push(Act::AiClearFeedback); }
                    });
                    ui.separator();
                    if a.records.is_empty() {
                        ui.label(RichText::new("Premi → o Esegui per far giocare l'AI: ogni azione sarà votabile e commentabile.").size(10.5).color(Color32::from_gray(160)));
                    } else {
                        let rows: Vec<(usize, String, bool)> = a.records.iter().enumerate().map(|(i, r)| {
                            let fb = match r.feedback { Some(1) => " 👍", Some(-1) => " 👎", _ => "" };
                            let res = if r.result.is_empty() { String::new() } else { format!("\n   → {}", trunc(&r.result, 110)) };
                            let note = if r.note.is_empty() { String::new() } else { format!("\n   📝 {}", trunc(&r.note, 100)) };
                            let label = format!("#{} [R{}] {}{}{}{}", r.n, r.round, r.action, fb, res, note);
                            (i, label, a.selected == Some(i))
                        }).collect();
                        egui::ScrollArea::vertical().max_height(170.0).stick_to_bottom(true).show(ui, |ui| {
                            for (i, label, selected) in rows {
                                if ui.selectable_label(selected, RichText::new(label).size(11.0)).clicked() { acts.push(Act::AiSelect(i)); }
                            }
                        });
                    }
                } else {
                    ui.label(RichText::new("Nessuna policy trovata per questo deck nella cartella policies/.").size(11.0).color(Color32::from_rgb(255, 190, 150)));
                }
                ui.separator();
                if ui.button("Chiudi").clicked() { self.show_ai = false; }
            });
        }
        // Switch menu (top right position) and confirm dialog
        let st2 = self.client.state().clone();
        if self.switch_menu && self.client.pending_switch().is_none() {
            egui::Window::new("⇄ Cambia personaggio attivo").collapsible(false).resizable(false).default_pos(Pos2::new(full.right() - 380.0, full.top() + 46.0)).show(ctx, |ui| {
                let free = st2.free_switch > 0 || st2.agile_switch > 0;
                ui.label(RichText::new(if free { "Prossimo cambio gratuito" } else { "Cambio costa 1 dado qualsiasi" }).size(11.0).color(Color32::from_gray(190)));
                for (i, c) in st2.characters.iter().enumerate() {
                    if i == st2.active { ui.label(RichText::new(format!("{} (attivo)", c.name)).strong()); }
                    else if ui.button(format!("⇄ {}", c.name)).clicked() {
                        let _ = self.client.click_character(i);
                        self.switch_menu = false;
                        if self.pvp.is_some() { self.pvp_refresh_advice(); }
                    }
                }
                if ui.button("Annulla").clicked() { self.switch_menu = false; }
            });
        }
        if let Some(target) = self.client.pending_switch() {
            if let Some(c) = st2.characters.get(target).cloned() {
                let cost_txt = if st2.free_switch > 0 || st2.agile_switch > 0 { "gratis (Changing Shifts / Agile Switch)".to_string() } else { "1 dado qualsiasi".to_string() };
                egui::Window::new("Conferma cambio personaggio").collapsible(false).resizable(false).default_pos(Pos2::new(full.right() - 420.0, full.top() + 60.0)).show(ctx, |ui| {
                    ui.label(RichText::new(format!("Passare a {}?", c.name)).strong().size(15.0));
                    ui.label(format!("Costo: {}", cost_txt));
                    ui.label(RichText::new("Il personaggio attuale diventerà il nuovo attivo.").size(11.0).color(Color32::from_gray(180)));
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(RichText::new("Conferma cambio").strong()).fill(Color32::from_rgb(50, 110, 75))).clicked() { acts.push(Act::ConfirmSwitch); }
                        if ui.button("Annulla").clicked() { acts.push(Act::CloseModal); }
                    });
                });
            }
        }
        // Equip modal
        if let Some(hand_i) = self.client.pending_equip() {
            if let Some(entry) = self.client.state().hand.get(hand_i).cloned() {
                if let Some(card) = self.client.game().card_inst(&entry).cloned() {
                    let targets = self.client.equip_targets_for_card(&card);
                    egui::Window::new(format!("Equipaggia {} su...", card.name)).collapsible(false).resizable(false).default_pos(Pos2::new(full.right() - 400.0, full.top() + 70.0)).show(ctx, |ui| {
                        let tex = self.texture_for(ctx, &card);
                        if let Some(t) = tex.as_ref() {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(120.0, 180.0), Sense::hover());
                            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                            ui.painter().image(t.id(), r, uv, Color32::WHITE);
                        }
                        ui.label(RichText::new(&card.name).strong());
                        ui.label(RichText::new(format!("Costo: {}\n{}", cost_text(&self.client.game().effective_cost(&card, &entry)), card.effect)).size(11.0));
                        ui.label(RichText::new("Oppure clicca direttamente un personaggio sul tabellone (evidenziato in azzurro).").size(10.5).color(Color32::from_rgb(150, 225, 245)));
                        ui.separator();
                        for t in targets {
                            let label = format!("{}{}", t.name, if t.valid { String::new() } else { format!(" — {}", t.reason) });
                            if ui.add_enabled(t.valid, egui::Button::new(label)).clicked() { acts.push(Act::Equip(t.index)); }
                        }
                        if ui.button("Annulla").clicked() { acts.push(Act::CloseModal); }
                    });
                }
            }
        }
        // A Blessing From 'M': choose friendly summon to discard
        if self.client.pending_ablessing().is_some() {
            let summons = st2.player_summons.clone();
            egui::Window::new("A Blessing From 'M' — scegli il summon da scartare").collapsible(false).resizable(false).default_pos(Pos2::new(full.right() - 420.0, full.top() + 90.0)).show(ctx, |ui| {
                ui.label(RichText::new("Quale summon vuoi scartare? I suoi Usage diventano dadi base (max 2).").size(11.0).color(Color32::from_gray(190)));
                ui.separator();
                for (idx, s) in summons.iter().enumerate() {
                    let label = format!("{} — usage {} ({})", s.name, s.usage, s.kind);
                    if ui.button(label).clicked() { acts.push(Act::Ablessing(idx)); }
                }
                if ui.button("Annulla").clicked() { acts.push(Act::CloseModal); }
            });
        }
        // Card option modal (Lost Legacies in the Sand Opzione A/B, Windbound Execution, ...)
        if let Some(pending) = self.client.pending_option() {
            let advice = self.pvp.as_ref().and_then(|p| p.advice.clone());
            egui::Window::new(format!("{} — scegli un'opzione", pending.card_name)).collapsible(false).resizable(false).default_width(430.0).default_pos(Pos2::new(full.right() - 470.0, full.top() + 130.0)).show(ctx, |ui| {
                ui.label(RichText::new(&pending.prompt).strong());
                if self.pvp.is_some() {
                    ui.label(RichText::new(format!("Consiglio dal bot: {}", advice.unwrap_or_else(|| "—".into()))).size(12.0).strong().color(Color32::from_rgb(255, 225, 150)));
                }
                ui.separator();
                for opt in &pending.options {
                    let button = egui::Button::new(RichText::new(format!("{} — {}\n{}", opt.label, opt.title, opt.description)).size(12.0))
                        .min_size(Vec2::new(400.0, 0.0));
                    if ui.add(button).clicked() { acts.push(Act::CardOption(opt.index)); }
                    ui.add_space(4.0);
                }
                if ui.button("Annulla").clicked() { acts.push(Act::CloseModal); }
            });
        }
        // Tuning modal
        if let Some(hand_i) = self.client.pending_tuning() {
            let el = st2.characters[st2.active].element.clone();
            egui::Window::new("Elemental Tuning — scegli il dado").collapsible(false).resizable(false).show(ctx, |ui| {
                if let Some(e) = st2.hand.get(hand_i) {
                    if let Some(c) = self.client.game().card_inst(e) { ui.label(RichText::new(format!("Scarta {} → converti 1 dado in {}", c.name, el)).strong()); }
                }
                ui.horizontal_wrapped(|ui| {
                    for (i, d) in st2.dice.iter().enumerate() {
                        let c = elem_color(d);
                        if ui.add(egui::Button::new(RichText::new(format!("{} {}", elem_icon(d), d)).color(text_on(c))).fill(c)).clicked() { acts.push(Act::Tune(hand_i, i)); }
                    }
                });
                if ui.button("Annulla").clicked() { acts.push(Act::CloseModal); }
            });
        }

        // ================= PVP RETAIM STATUS WINDOW =================
        if let Some(p) = self.pvp.as_ref() {
            let round = p.round;
            let current = p.current;
            let winner = p.winner;
            let game_over = p.game_over;
            let human_turn = p.is_human_turn();
            let last_log = p.log.last().cloned().unwrap_or_default();
            let advice = p.advice.clone().unwrap_or_else(|| "—".into());
            let bot_hist = p.bot_history();
            let mut want_restart = false;
            let mut want_exit = false;
            egui::Window::new("⚔️ PvP — Retaim v7").collapsible(false).resizable(false).default_width(360.0).default_pos(Pos2::new(920.0, 42.0)).show(ctx, |ui| {
                ui.label(RichText::new(format!("Round {} · {}", round, if human_turn { "TU (P0)" } else if game_over { "Fine partita" } else { "Retaim (P1)" })).strong());
                if game_over || winner.is_some() {
                    ui.label(RichText::new(match winner { Some(0) => "🏆 HAI VINTO!", Some(1) => "💀 Hai perso contro Retaim v7", _ => "Pareggio" }).size(18.0));
                } else {
                    ui.label(RichText::new("Usa i bottoni normali della board: carte, dadi, skill, switch, fine turno.").size(10.5));
                }
                ui.label(RichText::new(format!("Consiglio dal bot: {advice}")).size(12.5).strong().color(Color32::from_rgb(255, 225, 150)));
                if !last_log.is_empty() { ui.label(RichText::new(trunc(&last_log, 120)).size(10.0).color(Color32::from_gray(190))); }
                ui.separator();
                ui.label(RichText::new("Cronologia attacchi Retaim").strong().size(11.5));
                egui::ScrollArea::vertical().max_height(150.0).stick_to_bottom(true).show(ui, |ui| {
                    for l in bot_hist.iter().rev().take(30).collect::<Vec<_>>().into_iter().rev() {
                        ui.label(RichText::new(trunc(l, 160)).size(10.0).color(Color32::from_gray(205)));
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("↻ Nuova partita PvP").clicked() { want_restart = true; }
                    if ui.button("Esci PvP").clicked() { want_exit = true; }
                });
            });
            if want_restart { acts.push(Act::Reset); }
            if want_exit { self.stop_pvp_mode(); }
        }

        if self.spectator.is_some() { self.show_spectator_window(ctx); }
        for act in acts { self.apply(act); }
        if let Some(text) = self.pending_copy.take() { ctx.copy_text(text); }
    }
}

#[allow(clippy::too_many_arguments)]
fn replay_card(painter: &egui::Painter, assets: &HashMap<String, (Option<CardDef>, Option<TextureHandle>)>, name: &str, rect: Rect, border: Color32, dim: bool, hp: Option<(i32, i32)>, badges: &str, show_cost: bool) {
    let (cd, tex) = assets.get(name).map(|(c, t)| (c.as_ref(), t.as_ref())).unwrap_or((None, None));
    let cost = if show_cost { cd.map(|c| c.cost.as_slice()) } else { None };
    paint_card(painter, rect, tex, cd, border, if dim { 1.2 } else { 1.8 }, dim, cost, hp, badges, true);
    if cd.is_none() {
        painter.rect_filled(rect.shrink(3.0), 5.0, Color32::from_rgb(38, 42, 56));
        painter.text(rect.center() - Vec2::new(0.0, 6.0), Align2::CENTER_CENTER, trunc(name, 16), FontId::proportional((rect.width() * 0.14).clamp(8.0, 11.0)), Color32::from_rgb(225, 232, 250));
        painter.rect_stroke(rect, 7.0, Stroke::new(1.6, border));
    } else if !badges.is_empty() {
        // paint_card already draws badges
    }
    if cd.is_none() && !badges.is_empty() {
        let bw = (badges.chars().count() as f32 * 6.0 + 10.0).min(rect.width() - 6.0);
        let r = Rect::from_min_size(Pos2::new(rect.right() - bw - 3.0, rect.top() + 4.0), Vec2::new(bw, 15.0));
        painter.rect_filled(r, 6.0, Color32::from_rgba_unmultiplied(22, 36, 68, 230));
        painter.text(r.center(), Align2::CENTER_CENTER, badges, FontId::proportional(8.4), Color32::from_rgb(200, 228, 255));
    }
}

fn paint_replay_side(painter: &egui::Painter, assets: &HashMap<String, (Option<CardDef>, Option<TextureHandle>)>, p: &crate::replay::PlayerState, name: &str, area: Rect, is_me: bool, reveal_hand: bool) {
    painter.rect_filled(area, 12.0, Color32::from_rgba_unmultiplied(15, 21, 38, 215));
    painter.rect_stroke(area, 12.0, Stroke::new(1.4, if is_me { Color32::from_rgb(70, 105, 175) } else { Color32::from_rgb(115, 80, 130) }));
    // Header
    let header = Rect::from_min_size(area.min + Vec2::new(12.0, 6.0), Vec2::new(area.width() - 24.0, 22.0));
    painter.text(Pos2::new(header.left(), header.center().y), Align2::LEFT_CENTER, format!("{} {}", if is_me { "🟦" } else { "🟪" }, name), FontId::proportional(14.5), if is_me { Color32::from_rgb(175, 205, 255) } else { Color32::from_rgb(240, 190, 255) });
    painter.text(Pos2::new(header.left() + 260.0, header.center().y), Align2::LEFT_CENTER, format!("Attivo: {}", p.active.as_deref().unwrap_or("—")), FontId::proportional(11.5), C_GOLD);
    painter.text(Pos2::new(header.left() + 460.0, header.center().y), Align2::LEFT_CENTER, format!("Deck: {} · Mano: {}", p.deck_count, p.hand.len()), FontId::proportional(11.0), Color32::from_gray(170));
    if p.declared_end { painter.text(Pos2::new(header.right(), header.center().y), Align2::RIGHT_CENTER, "FINE TURNO DICHIARATA", FontId::proportional(10.0), Color32::from_gray(160)); }
    // Characters (visual cards)
    let char_w = 88.0f32; let char_h = 120.0f32; let gap = 8.0f32;
    let cy = area.top() + 34.0;
    for (i, c) in p.characters.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(area.left() + 12.0 + i as f32 * (char_w + gap), cy), Vec2::new(char_w, char_h));
        let active = p.active.as_deref() == Some(c.name.as_str());
        let border = if active { Color32::from_rgb(255, 225, 145) } else if !c.alive { Color32::from_rgb(95, 75, 75) } else { Color32::from_rgb(150, 138, 112) };
        if active { painter.rect_filled(r.expand(4.0), 10.0, Color32::from_rgba_unmultiplied(255, 220, 130, 35)); }
        replay_card(painter, assets, &c.name, r, border, !c.alive, Some((c.hp as i32, c.max_hp as i32)), &format!("⚡{}/{}", c.energy, c.max_energy), false);
        // equipment names small
        if !c.equipment.is_empty() {
            let eq = c.equipment.iter().map(|e| trunc(e, 12)).collect::<Vec<_>>().join(" · ");
            painter.text(Pos2::new(r.left(), r.bottom() + 10.0), Align2::LEFT_CENTER, trunc(&eq, 30), FontId::proportional(8.8), Color32::from_rgb(190, 215, 245));
        }
    }
    // Summons & Supports (mini card images) in middle zone
    let zone_x0 = area.left() + 12.0 + 3.0 * (char_w + gap) + 10.0;
    let zone_x1 = area.right() - 188.0;
    let card_w = 52.0f32; let card_h = 72.0f32; let cgap = 6.0f32;
    let max_row = (((zone_x1 - zone_x0) / (card_w + cgap)).floor() as usize).max(1);
    let mut draw_zone = |painter: &egui::Painter, title: &str, items: &[crate::replay::EntityState], y: f32, border: Color32, is_support: bool| {
        painter.text(Pos2::new(zone_x0, y), Align2::LEFT_CENTER, title, FontId::proportional(10.0), Color32::from_gray(185));
        if items.is_empty() {
            painter.text(Pos2::new(zone_x0 + 60.0, y + 18.0), Align2::LEFT_CENTER, "—", FontId::proportional(10.0), Color32::from_gray(120));
            return;
        }
        for (i, s) in items.iter().enumerate() {
            if i >= max_row * 2 { break; }
            let col = i % max_row; let row = i / max_row;
            let r = Rect::from_min_size(Pos2::new(zone_x0 + col as f32 * (card_w + cgap), y + 8.0 + row as f32 * (card_h + 5.0)), Vec2::new(card_w, card_h));
            let mut sub = vec![];
            if let Some(u) = s.usage { sub.push(format!("u{}", u)); }
            if s.ferocity != 0 { sub.push(format!("F{}", s.ferocity)); }
            let _ = is_support;
            replay_card(painter, assets, &s.name, r, border, false, None, &sub.join(" "), false);
        }
    };
    draw_zone(painter, "SUMMON", &p.summons, area.top() + 36.0, Color32::from_rgb(125, 95, 175), false);
    draw_zone(painter, "SUPPORTI", &p.supports, area.top() + 158.0, Color32::from_rgb(70, 145, 150), true);
    // Dice area on right
    let dice_area = Rect::from_min_max(Pos2::new(area.right() - 180.0, area.top() + 32.0), Pos2::new(area.right() - 8.0, area.top() + 160.0));
    painter.rect_filled(dice_area, 8.0, Color32::from_rgba_unmultiplied(10, 15, 30, 160));
    painter.rect_stroke(dice_area, 8.0, Stroke::new(1.0, Color32::from_rgb(60, 72, 110)));
    painter.text(Pos2::new(dice_area.left() + 8.0, dice_area.top() + 10.0), Align2::LEFT_CENTER, format!("DADI ({})", p.dice.len()), FontId::proportional(10.5), Color32::from_gray(185));
    let cols = 6usize; let dsz = 21.0f32; let dgap = 4.0f32;
    for (i, d) in p.dice.iter().enumerate().take(cols * 4) {
        let col = i % cols; let row = i / cols;
        let r = Rect::from_min_size(Pos2::new(dice_area.left() + 8.0 + col as f32 * (dsz + dgap), dice_area.top() + 22.0 + row as f32 * (dsz + dgap)), Vec2::new(dsz, dsz));
        draw_die(painter, r, d);
    }
    // Hand along bottom
    let hy = area.bottom() - 92.0;
    painter.text(Pos2::new(area.left() + 12.0, hy - 10.0), Align2::LEFT_CENTER, format!("MANO ({})", p.hand.len()), FontId::proportional(10.5), Color32::from_gray(185));
    if !is_me && !reveal_hand {
        painter.text(Pos2::new(area.left() + 90.0, hy + 36.0), Align2::LEFT_CENTER, format!("🂠 {} carte nascoste", p.hand.len()), FontId::proportional(12.0), Color32::from_gray(140));
    } else {
        let hw = if is_me { 62.0 } else { 50.0 }; let hh = if is_me { 86.0 } else { 68.0 };
        for (i, h) in p.hand.iter().enumerate().take(10) {
            let r = Rect::from_min_size(Pos2::new(area.left() + 12.0 + i as f32 * (hw + 4.0), area.bottom() - hh - 8.0), Vec2::new(hw, hh));
            replay_card(painter, assets, h, r, Color32::from_rgb(140, 125, 100), false, None, "", is_me);
        }
    }
}
