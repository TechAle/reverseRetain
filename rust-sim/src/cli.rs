use crate::client::{CharacterClick, Client, PlayOutcome};
use crate::engine::{LogEntry, Phase};
use crate::policy::{compile_policy, runner::{run_policy_game, simulate_policy}, PolicyProgram};
use crate::model::*;
use std::io::{self, BufRead, Write};

fn print_decks(c: &Client) {
    println!("Deck preset:");
    for (i, d) in c.data().decks.iter().enumerate() {
        let chars = d.characters.iter().filter_map(|id| c.data().card(id).map(|x| x.name.clone())).collect::<Vec<_>>().join(" + ");
        println!("  [{}] {} ({})", i, d.name, chars);
    }
}

fn print_state(c: &Client) {
    let g = c.game(); let data = c.data(); let st = &g.state;
    println!("\n=== {} · Round {} · fase: {} ===", g.deck_name, st.round, st.phase.label());
    println!("Dummy: {}/{} HP · aura: {} · shield: {}", st.enemy.hp, st.enemy.max_hp, st.enemy.aura.as_deref().unwrap_or("—"), st.enemy.shield);
    let dice: Vec<String> = st.dice.iter().enumerate().map(|(i, d)| format!("{}:{}{}", i, elem_icon(d), d)).collect();
    println!("Dadi ({}): {}", st.dice.len(), if dice.is_empty() { "—".into() } else { dice.join(" ") });
    println!("Personaggi:");
    for (i, ch) in st.characters.iter().enumerate() {
        let act = if i == st.active { "▶" } else { " " };
        let mut extras = vec![];
        if let Some(w) = &ch.equipment.weapon { extras.push(format!("W:{}", data.card(w).map(|x| x.name.clone()).unwrap_or_default())); }
        if let Some(a) = &ch.equipment.artifact { extras.push(format!("A:{}", data.card(a).map(|x| x.name.clone()).unwrap_or_default())); }
        for t in &ch.equipment.talent { extras.push(format!("T:{}", data.card(t).map(|x| x.name.clone()).unwrap_or_default())); }
        if ch.carapace > 0 { extras.push(format!("Carapace:{}", ch.carapace)); }
        if ch.nightsoul > 0 { extras.push(format!("Nightsoul:{}", ch.nightsoul)); }
        if ch.fighting_spirit > 0 { extras.push(format!("FS:{}", ch.fighting_spirit)); }
        for (k, v) in &ch.statuses { if *v != 0 { extras.push(format!("{k}:{v}")); } }
        println!(" {} {}. {} — HP {}/{} · Energy {}/{}{}", act, i, ch.name, ch.hp, ch.max_hp, ch.energy, ch.max_energy,
            if extras.is_empty() { String::new() } else { format!(" · {}", extras.join(", ")) });
    }
    let active_card = st.characters.get(st.active).and_then(|ch| data.card(&ch.id)).cloned();
    if let Some(card) = active_card {
        if !card.skills.is_empty() {
            println!("Skill attivo:");
            for (i, sk) in card.skills.iter().enumerate() {
                let eff = if sk.kind.contains("Passive") { "—".to_string() } else { cost_text(&g.compute_skill_cost(sk, &card).cost) };
                let eff = if eff.is_empty() { "0".to_string() } else { eff };
                println!("  {}: {} [{} · {}]{}", i, sk.name, sk.kind, eff, if sk.kind.contains("Passive") { " (passiva)" } else { "" });
            }
        }
    }
    println!("Mano ({}):", st.hand.len());
    for (i, e) in st.hand.iter().enumerate() {
        if let Some(card) = data.card(&e.id) {
            let eff_cost = c.effective_cost_text(e);
            let badges = format!("{}{}", if e.cr > 0 { format!(" [CR {}]", e.cr) } else { String::new() }, if e.emp > 0 { format!(" [Emp {}]", e.emp) } else { String::new() });
            println!("  {}. {}{} — costo: {} — {}", i, card.name, badges, if eff_cost.is_empty() { "0".into() } else { eff_cost }, first_line(&card.effect, 100));
        } else { println!("  {}. {}", i, e.id); }
    }
    if st.phase == Phase::Action {
        println!("MIO CAMPO — supporti: {}", if st.player_supports.is_empty() { "—".into() } else { st.player_supports.iter().map(|s| format!("{}{}", s.name, s.usage.map(|u| format!(" (u{u})")).unwrap_or_default())).collect::<Vec<_>>().join(", ") });
        println!("MIO CAMPO — summon: {}", if st.player_summons.is_empty() { "—".into() } else { st.player_summons.iter().map(|s| format!("{}(u{}{}{})", s.name, s.usage, if s.ferocity>0 { format!(", F{}", s.ferocity) } else { String::new() }, if s.extra_dmg>0 { format!(", +{}", s.extra_dmg) } else { String::new() })).collect::<Vec<_>>().join(", ") });
        println!("CAMPO NEMICO — summon: {}", if st.enemy_summons.is_empty() { "—".into() } else { st.enemy_summons.iter().map(|s| format!("{}(u{})", s.name, s.usage)).collect::<Vec<_>>().join(", ") });
        println!("CAMPO NEMICO — support: {}", if st.enemy_supports.is_empty() { "—".into() } else { st.enemy_supports.iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", ") });
        println!("Effetti tuoi: {}", if st.player_effects.is_empty() { "—".into() } else { st.player_effects.iter().map(|e| format!("{}(u{})", e.name, e.usage)).collect::<Vec<_>>().join(", ") });
    }
    println!("Deck: {} · Discard: {}{}", st.deck.len(), st.discard.len(), if st.arcane_used { " · Arcane già giocata" } else { "" });
    if !g.log.is_empty() {
        println!("Ultimi log:");
        let from = g.log.len().saturating_sub(8);
        for l in &g.log[from..] { println!("  [R{}] {}", l.round, l.text); }
    }
}
fn first_line(s: &str, max: usize) -> String { let l = s.replace('\n', " "); if l.chars().count() > max { l.chars().take(max).collect::<String>() + "…" } else { l } }

fn find_deck_index(c: &Client, arg: &str) -> Result<usize, String> {
    let arg = arg.trim();
    if let Ok(idx) = arg.parse::<usize>() { if idx < c.deck_count() { return Ok(idx); } return Err(format!("Deck index {idx} non valido")); }
    c.data().decks.iter().position(|d| d.name.to_lowercase().contains(&arg.to_lowercase())).ok_or_else(|| format!("Deck non trovato: {arg}"))
}

fn execute(c: &mut Client, line: &str) -> bool {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') { return true; }
    let mut parts = line.splitn(2, char::is_whitespace);
    let cmd = parts.next().unwrap_or("").to_lowercase();
    let rest = parts.next().unwrap_or("").trim();
    let args: Vec<&str> = rest.split_whitespace().collect();
    let mut result: Result<String, String> = Ok(String::new());
    match cmd.as_str() {
        "help" | "h" => {
            println!("Comandi:");
            println!("  decks | load <idx|nome|codice68> | state | reset | undo | quit");
            println!("  mulligan [i,j,..] | active <idx> | start");
            println!("  roll [n] | setdie <idx> <Elem> | cycle <idx> [dir] | adddie <Elem> | rmdie <idx>");
            println!("  draw [n] | addcard <nome carta> | discard <idx> | tune <handIdx> <dieIdx>");
            println!("  card <handIdx> [charIdx] | skill <idx> | end");
            println!("  option <A|B|indice> | equip <charIdx> | summon <idx> | cancel  (scelte in sospeso)");
            println!("  dmg <n> | setenemyhp <n> | heal <charIdx> <n> | energy <charIdx> <n> | log [n]");
            println!("Avvio con policy: --policy <file.policy> [--deck <idx>] [--simulate <N>] [--trace]");
        }
        "decks" => print_decks(c),
        "load" => {
            if rest.len() == 68 { result = c.load_share_code(rest); }
            else { result = find_deck_index(c, rest).and_then(|i| c.load_deck(i)); }
        }
        "state" | "s" => print_state(c),
        "reset" => result = c.reset(),
        "undo" => result = c.undo(),
        "mulligan" => {
            let idx: Vec<usize> = if rest.is_empty() { vec![] } else { rest.split(|ch| ch == ',' || ch == ' ').filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect() };
            result = c.confirm_mulligan(&idx);
        }
        "active" | "switch" => {
            let i = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(usize::MAX);
            result = if c.state().phase == Phase::Choose { c.choose_initial_active(i) } else { c.switch_now(i) };
        }
        "start" => result = c.start_game(),
        "roll" => { let n = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(8); result = c.roll_dice(n); }
        "setdie" => { let i = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(usize::MAX); let el = args.get(1).map(|s| capitalize(s)).unwrap_or_default(); result = c.set_die(i, &el); }
        "cycle" => { let i = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(usize::MAX); let d = args.get(1).and_then(|x| x.parse::<i32>().ok()).unwrap_or(1); result = c.cycle_die(i, d); }
        "adddie" => { let el = args.get(0).map(|s| capitalize(s)).unwrap_or_else(|| "Omni".into()); result = c.add_die(&el); }
        "rmdie" => { let i = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(usize::MAX); result = c.remove_die(i); }
        "draw" => { let n = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(1); result = c.draw(n); }
        "addcard" => result = c.add_card_to_hand(rest),
        "discard" => { let i = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(usize::MAX); result = c.discard_hand(i); }
        "tune" => { let h = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(usize::MAX); let d = args.get(1).and_then(|x| x.parse::<usize>().ok()).unwrap_or(usize::MAX); result = c.tune_now(h, d); }
        "card" | "play" => {
            if c.pending_option().is_some() {
                result = Err("Scelta opzione in sospeso: usa `option <A|B|indice>` oppure `cancel`".into());
            } else if c.pending_ablessing().is_some() {
                result = Err("Scelta summon in sospeso: usa `summon <idx>` oppure `cancel`".into());
            } else if c.pending_equip().is_some() {
                result = Err("Scelta equip in sospeso: usa `equip <charIdx>` oppure `cancel`".into());
            } else {
                let h = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(usize::MAX);
                let t = args.get(1).and_then(|x| x.parse::<usize>().ok());
                match c.play_hand_interactive(h) {
                    Ok(PlayOutcome::Done(m)) => result = Ok(m),
                    Ok(PlayOutcome::ChooseSummon { summons, .. }) => {
                        let mut txt = String::from("Scegli il summon da scartare:");
                        for s in &summons { txt.push_str(&format!("\n  {}. {} — usage {} ({})", s.index, s.name, s.usage, s.kind)); }
                        txt.push_str("\nScelta in sospeso: usa `summon <indice>` oppure `cancel`");
                        result = Ok(txt);
                    }
                    Ok(PlayOutcome::ChooseOption { prompt, options, .. }) => {
                        let mut txt = prompt;
                        for (i, o) in options.iter().enumerate() {
                            let letter = (b'A' + i as u8) as char;
                            txt.push_str(&format!("\n  [{}] {} — {}: {}", letter, o.label, o.title, o.description));
                        }
                        txt.push_str("\nScelta in sospeso: usa `option <A|B|indice>` oppure `cancel`");
                        result = Ok(txt);
                    }
                    Ok(PlayOutcome::ChooseEquip { targets, .. }) => {
                        if let Some(t) = t { result = c.confirm_equip(t); }
                        else {
                            let mut txt = format!("Scegli il personaggio (usa `equip <charIdx>` oppure `card {h} <charIdx>`)");
                            for target in targets { txt.push_str(&format!("\n  {}. {}{}", target.index, target.name, if target.valid { String::new() } else { format!(" (non valido: {})", target.reason) })); }
                            result = Ok(txt);
                        }
                    }
                    Err(e) => result = Err(e),
                }
            }
        }
        "option" | "opt" => {
            result = match c.pending_option() {
                None => Err("Nessuna scelta opzione in sospeso".into()),
                Some(p) => {
                    let raw = args.get(0).copied().unwrap_or("");
                    let idx = if raw.len() == 1 && raw.chars().next().map(|ch| ch.is_ascii_alphabetic()).unwrap_or(false) {
                        Some((raw.chars().next().unwrap().to_ascii_uppercase() as u8 - b'A') as usize)
                    } else { raw.parse::<usize>().ok() };
                    match idx {
                        Some(i) if i < p.options.len() => c.confirm_option(i),
                        _ => Err(format!("Uso: option <A|B|indice> (disponibili: A..{})", (b'A' + p.options.len().saturating_sub(1) as u8) as char)),
                    }
                }
            };
        }
        "summon" | "ablessing" => {
            let i = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(usize::MAX);
            result = c.confirm_ablessing(i);
        }
        "equip" => {
            let i = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(usize::MAX);
            result = c.confirm_equip(i);
        }
        "cancel" => { c.cancel_choice(); result = Ok("Scelta annullata".into()); }
        "skill" => { let i = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(usize::MAX); result = c.use_skill(i); }
        "end" => result = c.end_round(),
        "dmg" => { let n = args.get(0).and_then(|x| x.parse::<i32>().ok()).unwrap_or(1); result = c.manual_damage(n); }
        "setenemyhp" => { let n = args.get(0).and_then(|x| x.parse::<i32>().ok()).unwrap_or(100); result = c.set_enemy_hp(n); }
        "heal" => { let i = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(usize::MAX); let n = args.get(1).and_then(|x| x.parse::<i32>().ok()).unwrap_or(1); result = c.heal_character(i, n); }
        "energy" => { let i = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(usize::MAX); let n = args.get(1).and_then(|x| x.parse::<i32>().ok()).unwrap_or(1); result = c.add_energy(i, n); }
        "log" => {
            let n = args.get(0).and_then(|x| x.parse::<usize>().ok()).unwrap_or(20);
            let log = c.log();
            for l in &log[log.len().saturating_sub(n)..] { println!("  [R{}] {}", l.round, l.text); }
        }
        "quit" | "exit" | "q" => return false,
        _ => result = Err(format!("Comando sconosciuto: {cmd} (scrivi help)")),
    }
    match result { Ok(m) => if !m.is_empty() { println!("{}", m); }, Err(e) => println!("ERRORE: {e}") }
    true
}

pub fn run_cli(args: Vec<String>) {
    let mut deck_idx = 0usize;
    let mut script: Option<String> = None;
    let mut list_only = false;
    let mut simulate: Option<usize> = None;
    let mut simulate_all: Option<usize> = None;
    let mut fuzz: Option<usize> = None;
    let mut self_test = false;
    let mut policy_tests = false;
    let mut policy_path: Option<String> = None;
    let mut trace = false;
    let mut deck_explicit = false;
    let mut extract_log: Option<String> = None;
    let mut log_json: Option<String> = None;
    let mut log_md: Option<String> = None;
    let mut log_annotations: Option<String> = None;
    let mut duel_policies: Option<(String, String)> = None;
    let mut duel_deck_a: Option<usize> = None;
    let mut duel_deck_b: Option<usize> = None;
    let mut duel_rounds: u32 = 15;
    let mut retaim_bot_seat: Option<usize> = None;
    let mut jobs: Option<usize> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--deck" | "-d" => { if let Some(v) = args.get(i + 1) { deck_idx = v.parse().unwrap_or(0); deck_explicit = true; i += 1; } }
            "--script" | "-s" => { if let Some(v) = args.get(i + 1) { script = Some(v.clone()); i += 1; } }
            "--policy" | "-p" => { if let Some(v) = args.get(i + 1) { policy_path = Some(v.clone()); i += 1; } }
            "--trace" => trace = true,
            "--list-decks" => list_only = true,
            "--self-test" => self_test = true,
            "--policy-tests" => policy_tests = true,
            "--simulate" => { let n = args.get(i + 1).and_then(|x| x.parse::<usize>().ok()).unwrap_or(100); simulate = Some(n); if args.get(i + 1).and_then(|x| x.parse::<usize>().ok()).is_some() { i += 1; } }
            "--simulate-all" => { let n = args.get(i + 1).and_then(|x| x.parse::<usize>().ok()).unwrap_or(10); simulate_all = Some(n); if args.get(i + 1).and_then(|x| x.parse::<usize>().ok()).is_some() { i += 1; } }
            "--fuzz" => { let n = args.get(i + 1).and_then(|x| x.parse::<usize>().ok()).unwrap_or(500); fuzz = Some(n); if args.get(i + 1).and_then(|x| x.parse::<usize>().ok()).is_some() { i += 1; } }
            "--extract-log" => { if let Some(v) = args.get(i + 1) { extract_log = Some(v.clone()); i += 1; } }
            "--log-json" => { if let Some(v) = args.get(i + 1) { log_json = Some(v.clone()); i += 1; } }
            "--log-md" => { if let Some(v) = args.get(i + 1) { log_md = Some(v.clone()); i += 1; } }
            "--annotations" => { if let Some(v) = args.get(i + 1) { log_annotations = Some(v.clone()); i += 1; } }
            "--duel" => { if let (Some(a), Some(b)) = (args.get(i + 1), args.get(i + 2)) { duel_policies = Some((a.clone(), b.clone())); i += 2; } }
            "--deck-a" => { if let Some(v) = args.get(i + 1) { duel_deck_a = v.parse().ok(); i += 1; } }
            "--deck-b" => { if let Some(v) = args.get(i + 1) { duel_deck_b = v.parse().ok(); i += 1; } }
            "--duel-rounds" => { if let Some(v) = args.get(i + 1) { duel_rounds = v.parse().unwrap_or(8); i += 1; } }
            "--retaim-bot" => { retaim_bot_seat = Some(args.get(i + 1).and_then(|x| x.parse().ok()).unwrap_or(1)); if args.get(i + 1).and_then(|x| x.parse::<usize>().ok()).is_some() { i += 1; } }
            "--jobs" | "--retaim-jobs" => { if let Some(v) = args.get(i + 1) { jobs = Some(v.parse::<usize>().unwrap_or(1).max(1)); i += 1; } }
            _ => {}
        }
        i += 1;
    }
    if list_only { if let Ok(c) = Client::new(deck_idx) { print_decks(&c); } return; }
    if self_test { run_self_tests(); return; }
    if policy_tests { crate::policy::runner::run_policy_unit_tests(); return; }
    if let Some(path) = extract_log {
        match crate::replay::extract_file(&path, log_annotations.as_deref()) {
            Ok(data) => {
                if let Some(out) = &log_json {
                    let text = serde_json::to_string_pretty(&data).unwrap_or_else(|_| "{}".into());
                    if let Err(e) = std::fs::write(out, text) { eprintln!("Errore scrittura {out}: {e}"); return; }
                    eprintln!("OK: dati completi salvati in {out}");
                }
                if let Some(out) = &log_md {
                    if let Err(e) = std::fs::write(out, crate::replay::to_markdown(&data)) { eprintln!("Errore scrittura {out}: {e}"); return; }
                    eprintln!("OK: riepilogo Markdown salvato in {out}");
                }
                if log_json.is_none() && log_md.is_none() {
                    print!("{}", crate::replay::to_markdown(&data));
                } else {
                    eprintln!("Partita: {} vs {} · {} step · errori annotati: {}",
                        data.meta.players.get(0).map(|p| p.name.as_str()).unwrap_or("P0"),
                        data.meta.players.get(1).map(|p| p.name.as_str()).unwrap_or("P1"),
                        data.meta.log_entries, data.mistakes.len());
                }
            }
            Err(e) => eprintln!("Errore estrazione log: {e}"),
        }
        return;
    }
    if let Some((path_a, path_b)) = duel_policies {
        let src_a = match std::fs::read_to_string(&path_a) { Ok(s) => s, Err(e) => { eprintln!("Errore lettura policy {path_a}: {e}"); return; } };
        let src_b = match std::fs::read_to_string(&path_b) { Ok(s) => s, Err(e) => { eprintln!("Errore lettura policy {path_b}: {e}"); return; } };
        let data = crate::model::load_cached_data();
        let prog_a = match compile_policy(&src_a, &data) { Ok(p) => p, Err(e) => { eprintln!("Errore policy {path_a}: {e}"); return; } };
        let prog_b = match compile_policy(&src_b, &data) { Ok(p) => p, Err(e) => { eprintln!("Errore policy {path_b}: {e}"); return; } };
        let base = Client::new(0).unwrap();
        let d_a = duel_deck_a.or_else(|| prog_a.deck_query.as_ref().and_then(|q| find_deck_index(&base, q).ok())).unwrap_or(0);
        let d_b = duel_deck_b.or_else(|| prog_b.deck_query.as_ref().and_then(|q| find_deck_index(&base, q).ok())).unwrap_or(0);
        let games = simulate.unwrap_or(1);
        if let Some(bot_seat) = retaim_bot_seat {
            if games <= 1 {
                match crate::duel::run_duel_vs_retaim([&prog_a, &prog_b], [d_a, d_b], &crate::duel::DuelOptions { max_rounds: duel_rounds, trace: true, first: 0 }, bot_seat) {
                    Ok(run) => {
                        println!("DUEL-RETAIM {} vs {} (bot P{}) — round {} · azioni {} · HP [{}, {}] · vincitore {}", prog_a.name, prog_b.name, bot_seat, run.rounds, run.actions, run.hp[0], run.hp[1], run.winner.map(|w| format!("P{w}")).unwrap_or_else(|| "pareggio".into()));
                        for l in &run.log { println!("{l}"); }
                    }
                    Err(e) => eprintln!("Errore duel Retaim: {e}"),
                }
            } else {
                let jobs = jobs.unwrap_or_else(|| std::thread::available_parallelism().map(|n| n.get().min(4)).unwrap_or(1)).max(1);
                match crate::duel::simulate_duel_vs_retaim_jobs([&prog_a, &prog_b], [d_a, d_b], games, duel_rounds, trace, bot_seat, jobs) {
                    Ok(res) => {
                        println!("DUEL-RETAIM {} (deck {}) vs {} (deck {}) (bot P{}) · {} partite in {:.1} ms · {} worker", prog_a.name, d_a, prog_b.name, d_b, bot_seat, res.games, res.elapsed_ms, jobs);
                        println!("Vittorie: P0 {} ({:.1}%) · P1 {} ({:.1}%) · pareggi {} · errori {}", res.wins[0], 100.0 * res.wins[0] as f64 / res.games.max(1) as f64, res.wins[1], 100.0 * res.wins[1] as f64 / res.games.max(1) as f64, res.draws, res.failures);
                        for fp in 0..2 {
                            let n = res.wins_by_first[fp][0] + res.wins_by_first[fp][1] + res.draws_by_first[fp];
                            let n = n.max(1) as f64;
                            println!("  Primo P{} ({} partite): P0 {:.1}% · P1 {:.1}% · pareggi {}", fp, n as usize, 100.0 * res.wins_by_first[fp][0] as f64 / n, 100.0 * res.wins_by_first[fp][1] as f64 / n, res.draws_by_first[fp]);
                        }
                        println!("Round medi {:.2} · HP finali medi [{:.1}, {:.1}]", res.avg_rounds, res.avg_hp[0], res.avg_hp[1]);
                        if trace {
                            if let Some(r) = &res.first_result { println!("--- DUEL-RETAIM prima partita ---"); for l in &r.log { println!("{l}"); } }
                            if games > 1 { if let Some(r) = &res.last_result { println!("--- DUEL-RETAIM ultima partita ---"); for l in &r.log { println!("{l}"); } } }
                        }
                    }
                    Err(e) => eprintln!("Errore simulazione duel Retaim: {e}"),
                }
            }
        } else if games <= 1 {
            match crate::duel::run_duel_game([&prog_a, &prog_b], [d_a, d_b], &crate::duel::DuelOptions { max_rounds: duel_rounds, trace: true, first: 0 }) {
                Ok(run) => {
                    println!("DUEL {} vs {} — round {} · azioni {} · HP [{}, {}] · vincitore {}", prog_a.name, prog_b.name, run.rounds, run.actions, run.hp[0], run.hp[1], run.winner.map(|w| format!("P{w}")).unwrap_or_else(|| "pareggio".into()));
                    for l in &run.log { println!("{l}"); }
                }
                Err(e) => eprintln!("Errore duel: {e}"),
            }
        } else {
            match crate::duel::simulate_duel([&prog_a, &prog_b], [d_a, d_b], games, duel_rounds, trace) {
                Ok(res) => {
                    println!("DUEL {} (deck {}) vs {} (deck {}) · {} partite in {:.1} ms", prog_a.name, d_a, prog_b.name, d_b, res.games, res.elapsed_ms);
                    println!("Vittorie: P0 {} ({:.1}%) · P1 {} ({:.1}%) · pareggi {} · errori {}", res.wins[0], 100.0 * res.wins[0] as f64 / res.games.max(1) as f64, res.wins[1], 100.0 * res.wins[1] as f64 / res.games.max(1) as f64, res.draws, res.failures);
                    for fp in 0..2 {
                        let n = res.wins_by_first[fp][0] + res.wins_by_first[fp][1] + res.draws_by_first[fp];
                        let n = n.max(1) as f64;
                        println!("  Primo P{} ({} partite): P0 {:.1}% · P1 {:.1}% · pareggi {}", fp, n as usize, 100.0 * res.wins_by_first[fp][0] as f64 / n, 100.0 * res.wins_by_first[fp][1] as f64 / n, res.draws_by_first[fp]);
                    }
                    println!("Round medi {:.2} · HP finali medi [{:.1}, {:.1}]", res.avg_rounds, res.avg_hp[0], res.avg_hp[1]);
                    if trace {
                        if let Some(r) = &res.first_result { println!("--- DUEL prima partita ---"); for l in &r.log { println!("{l}"); } }
                        if games > 1 { if let Some(r) = &res.last_result { println!("--- DUEL ultima partita ---"); for l in &r.log { println!("{l}"); } } }
                    }
                }
                Err(e) => eprintln!("Errore simulazione duel: {e}"),
            }
        }
        return;
    }
    if let Some(path) = policy_path {
        let src = match std::fs::read_to_string(&path) { Ok(s) => s, Err(e) => { eprintln!("Errore lettura policy {path}: {e}"); return; } };
        let data = crate::model::load_cached_data();
        let program: PolicyProgram = match compile_policy(&src, &data) { Ok(p) => p, Err(e) => { eprintln!("Errore policy {path}: {e}"); return; } };
        // resolve deck: explicit --deck wins, otherwise policy deck query, otherwise 0
        let mut chosen_deck = deck_idx;
        if !deck_explicit {
            if let Some(q) = &program.deck_query {
                if let Ok(idx) = find_deck_index(&Client::new(0).unwrap(), q) { chosen_deck = idx; }
            } else { chosen_deck = 0; }
        }
        let games = simulate.unwrap_or(1);
        if games <= 1 {
            let mut client = match Client::new(chosen_deck) { Ok(c) => c, Err(e) => { eprintln!("{e}"); return; } };
            client.set_log_enabled(true); client.set_history_enabled(true);
            match run_policy_game(&program, &mut client, trace) {
                Ok(run) => {
                    println!("Policy '{}' — deck [{}] {} — danno {} · MA R1 {} · azioni {}", program.name, chosen_deck, client.deck_name(), run.damage, if run.ma_r1 { "sì" } else { "no" }, run.actions);
                    if trace { for t in &run.trace { println!("  {t}"); } }
                    println!("--- Log gioco ---");
                    for l in client.log() { println!("  [R{}] {}", l.round, l.text); }
                }
                Err(e) => eprintln!("Errore esecuzione policy: {e}"),
            }
        } else {
            match simulate_policy(&program, chosen_deck, games, trace) {
                Ok(res) => {
                    if trace {
                        if !res.first_trace.is_empty() { println!("--- Trace prima partita ({}) ---", program.name); for t in &res.first_trace { println!("  {t}"); } }
                        if games > 1 && !res.last_trace.is_empty() { println!("--- Trace ultima partita ---"); for t in &res.last_trace { println!("  {t}"); } }
                    }
                    println!("Policy '{}' · deck [{}] · {} partite in {:.1} ms", program.name, chosen_deck, res.games, res.elapsed_ms);
                    println!("Danno medio: {:.2} · mediana {} · P10 {} · P90 {} · max {}", res.mean, res.median, res.p10, res.p90, res.max);
                    println!("MA R1: {:.1}% · azioni medie/partita {:.1} · errori policy {}", res.ma_r1_rate, res.avg_actions, res.failures);
                    if res.failures == 0 && res.games > 0 { println!("OK: policy eseguita senza errori."); }
                }
                Err(e) => eprintln!("Errore simulazione policy: {e}"),
            }
        }
        return;
    }
    if let Some(n) = simulate { simulate_headless(deck_idx, n); return; }
    if let Some(n) = simulate_all { simulate_all_decks(n); return; }
    if let Some(n) = fuzz { fuzz_headless(n); return; }
    let mut client = match Client::new(deck_idx) { Ok(c) => c, Err(e) => { eprintln!("Errore: {e}"); return; } };
    if let Some(sc) = script {
        for cmd in sc.split(';') { let cmd = cmd.trim(); if cmd.is_empty() { continue; } if !execute(&mut client, cmd) { break; } }
        return;
    }
    println!("gi-tcg-dummy — Rust headless simulator (Genius Invokation TCG 7.3.50)");
    println!("Digita 'help' per i comandi, 'state' per lo stato. Deck: {}", client.deck_name());
    let stdin = io::stdin(); let mut stdout = io::stdout();
    loop {
        print!("> "); let _ = stdout.flush();
        let mut line = String::new();
        match stdin.lock().read_line(&mut line) { Ok(0) => break, Ok(_) => {}, Err(_) => break }
        if !execute(&mut client, &line) { break; }
    }
}

fn hand_card_name(c: &Client, idx: usize) -> Option<String> { c.state().hand.get(idx).and_then(|e| c.data().card(&e.id)).map(|x| x.name.clone()) }

/// Simple deterministic auto-player used by `--simulate` to smoke-test the full
/// headless client loop (playable cards, equip choices, skills, end phase).
fn auto_turn(c: &mut Client, max_actions: usize) {
    for _ in 0..max_actions {
        if c.state().phase != Phase::Action { break; }
        let hand_len = c.state().hand.len();
        // 1) Play Master Adventurer first if present.
        let mut played = false;
        let mut order: Vec<usize> = (0..hand_len).collect();
        if let Some(pos) = order.iter().position(|&i| hand_card_name(c, i).as_deref() == Some("Master Adventurer")) {
            order.remove(pos); order.insert(0, pos);
        }
        for hand_i in order {
            match c.play_hand(hand_i) {
                Ok(PlayOutcome::Done(_)) => { played = true; break; }
                Ok(PlayOutcome::ChooseSummon { summons, .. }) => {
                    if let Some(s) = summons.first() { if c.confirm_ablessing(s.index).is_ok() { played = true; break; } }
                    c.cancel_choice();
                }
                Ok(PlayOutcome::ChooseOption { .. }) => {
                    let pick = c.pending_option().map(|p| p.default_index).unwrap_or(0);
                    if c.confirm_option(pick).is_ok() { played = true; break; }
                    c.cancel_choice();
                }
                Ok(PlayOutcome::ChooseEquip { targets, .. }) => {
                    if let Some(t) = targets.iter().find(|t| t.valid) {
                        if c.confirm_equip(t.index).is_ok() { played = true; break; }
                    }
                    c.cancel_choice();
                }
                Err(_) => {}
            }
        }
        if played { continue; }
        // 2) Try active skills.
        let active = c.state().active;
        let active_card = c.state().characters.get(active).and_then(|ch| c.data().card(&ch.id)).cloned();
        let skill_count = active_card.as_ref().map(|x| x.skills.len()).unwrap_or(0);
        let mut used = false;
        for si in 0..skill_count {
            let passive = active_card.as_ref().and_then(|x| x.skills.get(si)).map(|s| s.kind.contains("Passive")).unwrap_or(true);
            if passive { continue; }
            if c.use_skill(si).is_ok() { used = true; break; }
        }
        if used { continue; }
        // 3) Switch to another character (one try) and stop if no action.
        let mut switched = false;
        let chars_len = c.state().characters.len();
        for ci in 0..chars_len {
            if ci != active && c.switch_now(ci).is_ok() { switched = true; break; }
        }
        if !switched { break; }
    }
}

pub fn simulate_headless(deck_idx: usize, games: usize) {
    use std::time::Instant;
    let start = Instant::now();
    let mut damage = Vec::with_capacity(games);
    let mut ma_r1 = 0usize;
    for g_i in 0..games {
        let mut c = match Client::new(deck_idx) { Ok(c) => c, Err(e) => { eprintln!("{e}"); return; } };
        c.set_history_enabled(false);
        c.set_log_enabled(g_i + 1 == games);
        let _ = c.confirm_mulligan(&[]);
        let _ = c.choose_initial_active(0);
        let _ = c.start_game();
        auto_turn(&mut c, 40);
        let ma_now = c.state().characters.iter().any(|ch| ch.equipment.talent.iter().any(|id| c.data().card(id).map(|x| x.name == "Master Adventurer").unwrap_or(false)));
        if ma_now { ma_r1 += 1; }
        let _ = c.end_round();
        auto_turn(&mut c, 40);
        damage.push(c.state().total_damage);
        if g_i + 1 == games {
            println!("Ultima partita — {}", c.deck_name());
            println!("Dummy: {}/{} HP · danno totale {}", c.state().enemy.hp, c.state().enemy.max_hp, c.state().total_damage);
            for l in c.log().iter().rev().take(12).collect::<Vec<_>>().into_iter().rev() { println!("  [R{}] {}", l.round, l.text); }
        }
    }
    damage.sort();
    let mean = damage.iter().sum::<i32>() as f64 / damage.len().max(1) as f64;
    let median = if damage.is_empty() { 0 } else { damage[damage.len() / 2] };
    let p10 = if damage.is_empty() { 0 } else { damage[damage.len() / 10] };
    let p90 = if damage.is_empty() { 0 } else { damage[damage.len() * 9 / 10] };
    println!("\nHeadless simulation: {} partite, deck [{}], tempo {:.2?}", games, deck_idx, start.elapsed());
    println!("Danno medio: {:.2} · mediana {} · P10 {} · P90 {} · max {}", mean, median, p10, p90, damage.last().copied().unwrap_or(0));
    println!("MA equipaggiato in R1: {}/{} ({:.1}%)", ma_r1, games, 100.0 * ma_r1 as f64 / games.max(1) as f64);
}

fn collect_gts(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() { collect_gts(&p, out); }
            else if p.extension().and_then(|x| x.to_str()) == Some("gts") { out.push(p); }
        }
    }
}
pub fn scan_gts() {
    use crate::port::draft::gts_transpiler;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("gts-data");
    let mut files = vec![];
    collect_gts(&root, &mut files);
    files.sort();
    let (mut ok, mut failed, mut defines) = (0usize, 0usize, 0usize);
    for f in &files {
        let src = match std::fs::read_to_string(f) { Ok(s) => s, Err(_) => { failed += 1; continue; } };
        match gts_transpiler::parse(&src) {
            Ok(prog) => { ok += 1; for st in &prog.body { if matches!(st.kind, gts_transpiler::StatementKind::Define(_)) { defines += 1; } } }
            Err(e) => { failed += 1; if failed <= 10 { println!("FAIL {}: {:?}", f.display(), e); } }
        }
    }
    println!("GTS scan: {} file, {} parsati, {} falliti, {} define trovati", files.len(), ok, failed, defines);
}


use rand::Rng;
use rand::seq::SliceRandom;

fn check_invariants(c: &Client) -> Option<String> {
    let st = c.state(); let data = c.data();
    if st.hand.len() > 10 { return Some(format!("hand > 10: {}", st.hand.len())); }
    if st.dice.len() > 16 { return Some(format!("dice > 16: {}", st.dice.len())); }
    if st.player_supports.len() > 4 { return Some(format!("player supports > 4: {}", st.player_supports.len())); }
    if st.enemy_supports.len() > 4 { return Some(format!("enemy supports > 4: {}", st.enemy_supports.len())); }
    if st.player_summons.len() > 4 { return Some(format!("player summons > 4: {}", st.player_summons.len())); }
    if st.enemy_summons.len() > 4 { return Some(format!("enemy summons > 4: {}", st.enemy_summons.len())); }
    if st.enemy.hp < 0 || st.enemy.hp > st.enemy.max_hp { return Some(format!("enemy hp out of range {}", st.enemy.hp)); }
    if st.active >= st.characters.len() { return Some(format!("active index out of range {}", st.active)); }
    for ch in &st.characters {
        if ch.hp < 0 || ch.hp > ch.max_hp.max(0) + 50 { return Some(format!("char {} hp out of range {}/{}", ch.name, ch.hp, ch.max_hp)); }
        if ch.energy < 0 || ch.energy > ch.max_energy { return Some(format!("char {} energy out of range {}/{}", ch.name, ch.energy, ch.max_energy)); }
    }
    for (label, zone) in [("player", &st.player_summons), ("enemy", &st.enemy_summons)] {
        let mut seen = std::collections::HashSet::new();
        for s in zone {
            if !seen.insert(s.kind.clone()) { return Some(format!("duplicate {label} summon kind {} ({})", s.kind, s.name)); }
            if s.usage < 0 { return Some(format!("{label} summon negative usage {}", s.name)); }
        }
    }
    if st.dice.iter().any(|d| !crate::model::ELEMENTS.contains(&d.as_str())) { return Some("invalid die element".into()); }
    for e in st.hand.iter().chain(st.deck.iter()).chain(st.discard.iter()) { if data.card(&e.id).is_none() { return Some(format!("unknown card instance {}", e.id)); } }
    None
}

pub fn simulate_all_decks(games_per_deck: usize) {
    let start = std::time::Instant::now();
    let deck_count = Client::new(0).map(|c| c.deck_count()).unwrap_or(0);
    let mut total_games = 0usize;
    println!("Simulazione automatica su tutti i {} deck ({} partite ciascuno):", deck_count, games_per_deck);
    for deck_idx in 0..deck_count {
        let mut damage = Vec::with_capacity(games_per_deck);
        let mut ma_r1 = 0usize;
        let mut invariant_errs = 0usize;
        for g_i in 0..games_per_deck {
            let mut c = match Client::new(deck_idx) { Ok(c) => c, Err(e) => { eprintln!("{e}"); return; } };
            c.set_history_enabled(false);
            c.set_log_enabled(false);
            let _ = c.confirm_mulligan(&[]);
            let _ = c.choose_initial_active(0);
            let _ = c.start_game();
            auto_turn(&mut c, 40);
            let ma_now = c.state().characters.iter().any(|ch| ch.equipment.talent.iter().any(|id| c.data().card(id).map(|x| x.name == "Master Adventurer").unwrap_or(false)));
            if ma_now { ma_r1 += 1; }
            if let Some(e) = check_invariants(&c) { invariant_errs += 1; if invariant_errs <= 2 { println!("  INVARIANT deck {deck_idx} game {g_i}: {e}"); } }
            let _ = c.end_round();
            auto_turn(&mut c, 40);
            if let Some(e) = check_invariants(&c) { invariant_errs += 1; if invariant_errs <= 2 { println!("  INVARIANT deck {deck_idx} game {g_i}: {e}"); } }
            damage.push(c.state().total_damage);
            total_games += 1;
        }
        damage.sort();
        let mean = damage.iter().sum::<i32>() as f64 / damage.len().max(1) as f64;
        let median = damage.get(damage.len() / 2).copied().unwrap_or(0);
        let p10 = damage.get(damage.len() / 10).copied().unwrap_or(0);
        let p90 = damage.get(damage.len() * 9 / 10).copied().unwrap_or(0);
        let name = Client::new(deck_idx).map(|c| c.deck_name().to_string()).unwrap_or_default();
        println!("  [{:2}] {:<42} mean {:5.2} med {:2} P10-P90 {:2}-{:2} max {:2} · MA R1 {:5.1}% · inv {}", deck_idx, trunc_str(&name, 42), mean, median, p10, p90, damage.last().copied().unwrap_or(0), 100.0 * ma_r1 as f64 / games_per_deck.max(1) as f64, invariant_errs);
    }
    println!("Totale: {} partite in {:.2?}", total_games, start.elapsed());
}
fn trunc_str(s: &str, max: usize) -> String { if s.chars().count() > max { s.chars().take(max).collect::<String>() + "…" } else { s.to_string() } }

pub fn fuzz_headless(games: usize) {
    let start = std::time::Instant::now();
    let mut rng = rand::thread_rng();
    let data = crate::model::load_cached_data();
    let action_ids: Vec<String> = data.cards.values().filter(|c| c.is_action()).map(|c| c.id.clone()).collect();
    let mut total_actions = 0usize;
    let mut expected_errors = 0usize;
    let mut invariant_failures = 0usize;
    let mut ma_hits = 0usize;
    let mut tuning_ok = 0usize;
    let mut skill_ok = 0usize;
    let mut card_ok = 0usize;
    let mut switch_ok = 0usize;
    for g in 0..games {
        let deck_idx = rng.gen_range(0..Client::new(0).map(|c| c.deck_count()).unwrap_or(1));
        let mut c = match Client::new(deck_idx) { Ok(c) => c, Err(_) => continue };
        c.set_history_enabled(false);
        c.set_log_enabled(false);
        // random mulligan + active
        let hl = c.state().hand.len();
        let mull: Vec<usize> = (0..hl).filter(|_| rng.gen_bool(0.35)).collect();
        let _ = c.confirm_mulligan(&mull);
        let _ = c.choose_initial_active(rng.gen_range(0..3));
        let _ = c.start_game();
        for _round in 0..3 {
            let steps = rng.gen_range(10..32);
            for _ in 0..steps {
                if c.state().phase != Phase::Action { break; }
                let r: f64 = rng.gen();
                if r < 0.24 {
                    let n = c.state().hand.len();
                    if n > 0 {
                        let i = rng.gen_range(0..n);
                        match c.play_hand(i) {
                            Ok(PlayOutcome::Done(_)) => card_ok += 1,
                            Ok(PlayOutcome::ChooseSummon { .. }) => { c.cancel_choice(); }
                            Ok(PlayOutcome::ChooseOption { .. }) => { c.cancel_choice(); }
                            Ok(PlayOutcome::ChooseEquip { targets, .. }) => {
                                if let Some(t) = targets.iter().filter(|t| t.valid).collect::<Vec<_>>().choose(&mut rng) { if c.confirm_equip(t.index).is_ok() { card_ok += 1; } } else { c.cancel_choice(); }
                            }
                            Err(_) => expected_errors += 1,
                        }
                    }
                } else if r < 0.44 {
                    let active = c.state().active;
                    let sc = c.state().characters.get(active).and_then(|ch| c.data().card(&ch.id)).map(|x| x.skills.len()).unwrap_or(0);
                    if sc > 0 { if c.use_skill(rng.gen_range(0..sc)).is_ok() { skill_ok += 1; } else { expected_errors += 1; } }
                } else if r < 0.58 {
                    let hn = c.state().hand.len(); let dn = c.state().dice.len();
                    if hn > 0 && dn > 0 { if c.tune_now(rng.gen_range(0..hn), rng.gen_range(0..dn)).is_ok() { tuning_ok += 1; } else { expected_errors += 1; } }
                } else if r < 0.72 {
                    let d = c.state().dice.len();
                    match rng.gen_range(0..5) {
                        0 => { let _ = c.roll_dice(rng.gen_range(1..=8)); }
                        1 => { let el = crate::model::ELEMENTS[rng.gen_range(0..8)]; let _ = c.add_die(el); }
                        2 => { if d > 0 { let _ = c.remove_die(rng.gen_range(0..d)); } }
                        3 => { if d > 0 { let el = crate::model::ELEMENTS[rng.gen_range(0..8)]; let _ = c.set_die(rng.gen_range(0..d), el); } }
                        _ => { if d > 0 { let _ = c.cycle_die(rng.gen_range(0..d), if rng.gen_bool(0.5) { 1 } else { -1 }); } }
                    }
                } else if r < 0.82 {
                    if !action_ids.is_empty() {
                        let id = action_ids.choose(&mut rng).unwrap();
                        let _ = c.add_card_to_hand(id);
                    }
                } else if r < 0.90 {
                    let ci = rng.gen_range(0..c.state().characters.len());
                    if c.switch_now(ci).is_ok() { switch_ok += 1; } else { expected_errors += 1; }
                } else if r < 0.96 {
                    match rng.gen_range(0..5) {
                        0 => { let _ = c.draw(rng.gen_range(0..=3)); }
                        1 => { let _ = c.manual_damage(rng.gen_range(0..=8)); }
                        2 => { let _ = c.heal_active(rng.gen_range(0..=2)); }
                        3 => { let _ = c.energy_active(rng.gen_range(-1..=1)); }
                        _ => { let _ = c.set_enemy_hp(rng.gen_range(0..=100)); }
                    }
                } else if r < 0.98 {
                    let _ = c.undo(); // usually no-op in fast mode, exercises API
                } else {
                    if c.state().characters.first().map(|ch| ch.name == "Linnea").unwrap_or(false) { ma_hits += 0; }
                }
                total_actions += 1;
                if let Some(e) = check_invariants(&c) {
                    invariant_failures += 1;
                    if invariant_failures <= 5 { println!("FUZZ invariant g={g} deck={deck_idx}: {e}"); }
                }
            }
            if c.state().phase == Phase::Action { let _ = c.end_round(); }
        }
        if let Some(e) = check_invariants(&c) {
            invariant_failures += 1;
            if invariant_failures <= 5 { println!("FUZZ final invariant g={g} deck={deck_idx}: {e}"); }
        }
    }
    let _ = ma_hits;
    println!("Headless fuzz: {} partite, {} azioni casuali, errori attesi {} · carte {} · skill {} · tuning {} · switch {} · violazioni invarianti {} · tempo {:.2?}",
        games, total_actions, expected_errors, card_ok, skill_ok, tuning_ok, switch_ok, invariant_failures, start.elapsed());
}

pub fn run_self_tests() {
    let mut pass = 0usize; let mut fail = 0usize;
    let mut check = |name: &str, ok: bool| { if ok { pass += 1; } else { fail += 1; println!("FAIL: {name}"); } };
    let data = crate::model::load_cached_data();
    // 1. all decks initialize with 5 cards, 3 characters, 30 actions
    for (i, d) in data.decks.iter().enumerate() {
        let c = Client::new(i).unwrap();
        check(&format!("deck {i} init hand 5"), c.state().hand.len() == 5);
        check(&format!("deck {i} chars 3"), c.state().characters.len() == 3);
        check(&format!("deck {i} deck 25"), c.state().deck.len() == 25);
        // share code roundtrip
        let mut ids: Vec<u16> = vec![];
        for cid in d.characters.iter().chain(d.cards.iter()) {
            if let Some(card) = data.card(cid) { if let Some(sid) = card.share_id { ids.push(sid as u16); } }
        }
        if ids.len() == 33 {
            let code = crate::model::encode_share_code(&ids).unwrap_or_default();
            let dec = crate::model::decode_share_code(&code).unwrap_or_default();
            check(&format!("deck {i} share code roundtrip"), dec == ids);
            let loaded = data.deck_by_share_code(&code, "test");
            check(&format!("deck {i} share code load"), loaded.is_ok());
        }
    }
    // 2. MA discount + free immediate capture
    let mut c = Client::new(2).unwrap(); c.set_log_enabled(false);
    let _ = c.confirm_mulligan(&[]); let _ = c.choose_initial_active(0); let _ = c.start_game();
    for _ in 0..6 { let _ = c.add_die("Geo"); }
    let _ = c.add_card_to_hand("Master Adventurer");
    let idx = c.state().hand.iter().position(|e| c.data().card(&e.id).map(|x| x.name == "Master Adventurer").unwrap_or(false)).unwrap();
    match c.play_hand(idx) { Ok(PlayOutcome::ChooseEquip { targets, .. }) => { let _ = c.confirm_equip(targets.iter().find(|t| t.valid).unwrap().index); }, _ => {} }
    let card = c.data().card(&c.state().characters[0].id).cloned().unwrap();
    let sk = card.skills.iter().find(|s| s.name == "Capture Protocol").unwrap();
    let cost = c.game().compute_skill_cost(sk, &card).cost;
    check("MA applies Capture discount 1 Geo", cost_text(&cost) == "1 Geo");
    // 3. duplicate Silver refreshes instead of duplicating
    let _ = c.add_card_to_hand("Silver Capybara"); let _ = c.add_card_to_hand("Silver Capybara");
    let hand_idxs: Vec<usize> = c.state().hand.iter().enumerate().filter(|(_, e)| c.data().card(&e.id).map(|x| x.name == "Silver Capybara").unwrap_or(false)).map(|(i, _)| i).collect();
    for &hi in hand_idxs.iter().rev() { let _ = c.play_hand(hi); }
    check("Silver duplicates refresh (1 entity)", c.state().player_summons.iter().filter(|s| s.kind == "silver").count() == 1);
    // 4. Stormterror's Lair enters player supports
    let _ = c.add_card_to_hand("Stormterror's Lair");
    let hi = c.state().hand.iter().position(|e| c.data().card(&e.id).map(|x| x.name == "Stormterror's Lair").unwrap_or(false)).unwrap();
    let _ = c.play_hand(hi);
    check("Stormterror's Lair in player_supports", c.state().player_supports.iter().any(|s| s.name == "Stormterror's Lair"));
    // 4b. Kachina full kit: skill -> Turbo Twirly/Nightsoul, technique, switch-out Let It Rip,
    //     burst -> Turbo Drill Field, field bonus/usage, talent draw once/round
    let kachina_game = || {
        let cards: Vec<String> = std::iter::repeat("332004".to_string()).take(30).collect();
        let mut g = crate::engine::Game::new(data.clone(), DeckDef {
            name: "Kachina self-test".into(),
            characters: vec!["1614".into(), "1610".into(), "1612".into()],
            cards,
        });
        g.set_log_enabled(false);
        g.state.phase = Phase::Action;
        g.state.active = 1;
        g.state.round = 1;
        g.state.dice = vec!["Geo".to_string(); 8];
        g
    };
    let kachina_skills = data.card("1610").map(|c| c.skills.clone()).unwrap_or_default();
    let k_skill = kachina_skills.iter().position(|s| s.name == "Go, Go Turbo Twirly!").unwrap_or(1);
    let k_burst = kachina_skills.iter().position(|s| s.name == "Time to Get Serious!").unwrap_or(2);
    let k_tech = kachina_skills.iter().position(|s| s.name == "Twirly Twirly Bam Bam").unwrap_or(3);
    check("Kachina has synthetic technique skill", kachina_skills.iter().any(|s| s.name == "Twirly Twirly Bam Bam" && s.kind == "Technique"));
    let mut kg = kachina_game();
    let r = kg.use_skill(k_skill);
    check("Kachina skill attaches Turbo Twirly + Nightsoul 2", r.is_ok() && kg.state.characters[1].equipment.technique.as_deref() == Some("token_turbo_twirly") && kg.state.characters[1].nightsoul == 2 && kg.state.characters[1].statuses.get("nightsoul_blessing").copied().unwrap_or(0) > 0);
    check("Kachina skill blocked while in Nightsoul's Blessing", kg.use_skill(k_skill).is_err());
    let hp0 = kg.state.enemy.hp;
    let r = kg.use_skill(k_tech);
    check("Kachina technique deals 2 Geo and consumes 1 Nightsoul", r.is_ok() && kg.state.enemy.hp == hp0 - 2 && kg.state.characters[1].nightsoul == 1 && kg.state.characters[1].equipment.technique.is_some());
    // switch out with last Nightsoul point -> Let It Rip + discard Turbo Twirly/status
    kg.state.dice = vec!["Pyro".into()];
    let r = kg.choose_active(0);
    check("Kachina switch-out summons Let It Rip and ends Nightsoul at 0", r.is_ok() && kg.state.player_summons.iter().any(|s| s.kind == "turbo_twirly") && kg.state.characters[1].nightsoul == 0 && kg.state.characters[1].equipment.technique.is_none() && !kg.state.characters[1].statuses.contains_key("nightsoul_blessing"));
    let hp1 = kg.state.enemy.hp;
    let _ = kg.end_round();
    check("Let It Rip End Phase deals Geo (1 + Linnea summon buff)", kg.state.enemy.hp <= hp1 - 2 && !kg.state.player_summons.iter().any(|s| s.kind == "turbo_twirly"));
    // burst + field + field-boosted technique and usage consumption
    let mut bg = kachina_game();
    bg.state.characters[1].energy = 3;
    let hp0 = bg.state.enemy.hp;
    let r = bg.use_skill(k_burst);
    check("Kachina burst deals 3 Geo + Turbo Drill Field usage 3", r.is_ok() && bg.state.enemy.hp == hp0 - 3 && bg.state.player_effects.iter().any(|e| e.kind == "turbo_drill_field" && e.usage == 3));
    let _ = bg.use_skill(k_skill);
    let hp1 = bg.state.enemy.hp;
    let r = bg.use_skill(k_tech);
    check("Kachina technique with Turbo Drill Field deals 3 Geo and uses 1 field charge", r.is_ok() && bg.state.enemy.hp == hp1 - 3 && bg.state.player_effects.iter().any(|e| e.kind == "turbo_drill_field" && e.usage == 2));
    // clear Turbo Twirly so no Let It Rip consumes a field charge during End Phase
    bg.state.characters[1].equipment.technique = None;
    bg.state.characters[1].nightsoul = 0;
    bg.state.dice = vec!["Pyro".into()];
    let _ = bg.choose_active(0);
    let _ = bg.end_round();
    check("Turbo Drill Field persists through End Phase (not auto-decremented)", bg.state.player_effects.iter().any(|e| e.kind == "turbo_drill_field" && e.usage == 2));
    // talent Night Realm's Gift: Heart of Unity draws once/round on Turbo Twirly trigger
    let mut tg = kachina_game();
    if let Some(tid) = data.card_id_by_name("Night Realm's Gift: Heart of Unity") {
        tg.state.characters[1].equipment.talent.push(tid);
    }
    tg.state.hand.clear();
    let _ = tg.use_skill(k_skill);
    let r = tg.use_skill(k_tech);
    check("Kachina talent draws 1 on Turbo Twirly trigger (once/round)", r.is_ok() && tg.state.hand.len() == 1 && tg.state.flags.heart_of_unity_used_round);
    let _ = tg.use_skill(k_tech);
    check("Kachina talent does not draw twice in same round", tg.state.hand.len() == 1);
    check("Kachina second technique consumes last Nightsoul and discards Turbo Twirly", tg.state.characters[1].nightsoul == 0 && tg.state.characters[1].equipment.technique.is_none());
    // 4c. King's Squire: +1 DMG for Linnea character damage and 2-die discount on next Talent
    let mut sg = kachina_game();
    sg.state.active = 0;
    sg.state.dice = vec!["Geo".to_string(); 8];
    let kid = data.card_id_by_name("King's Squire").unwrap();
    sg.state.hand.push(crate::engine::CardInst { id: kid, cr: 0, emp: 0, cond: 0 });
    let hi = sg.state.hand.len() - 1;
    let r = sg.play_card(hi, Some(0));
    check("King's Squire equips on Bow Linnea and arms 2-die discount", r.is_ok() && sg.state.characters[0].equipment.weapon.is_some() && sg.state.flags.king_squire_discount == 2);
    let maid = data.card_id_by_name("Master Adventurer").unwrap();
    sg.state.hand.push(crate::engine::CardInst { id: maid, cr: 0, emp: 0, cond: 0 });
    let hi = sg.state.hand.len() - 1;
    let ma_cost = { let c = sg.data.card(&sg.state.hand[hi].id).cloned().unwrap(); sg.effective_cost(&c, &sg.state.hand[hi].clone()) };
    check("King's Squire makes next Talent (Master Adventurer) cost 0", ma_cost.is_empty());
    let _ = sg.play_card(hi, Some(0));
    let hp_before = sg.state.enemy.hp;
    let r = sg.use_skill(0);
    check("King's Squire +1 DMG on Linnea Normal Attack (2 -> 3)", r.is_ok() && sg.state.enemy.hp == hp_before - 3);
    // 4c-bis. Skyward Harp: +1 DMG passive and once/round +1 DMG on Normal Attacks
    let mut sh = kachina_game();
    sh.state.active = 0;
    sh.state.hand.clear();
    sh.state.dice = vec!["Geo".to_string(); 12];
    let shid = data.card_id_by_name("Skyward Harp").unwrap();
    sh.state.hand.push(crate::engine::CardInst { id: shid, cr: 0, emp: 0, cond: 0 });
    let r = sh.play_card(0, Some(0));
    check("Skyward Harp equips on Bow Linnea", r.is_ok() && sh.state.characters[0].equipment.weapon.is_some());
    let sh_hp1 = sh.state.enemy.hp;
    let r = sh.use_skill(0);
    check("Skyward Harp +1 DMG and +1 first Normal Attack (2 -> 4)", r.is_ok() && sh.state.enemy.hp == sh_hp1 - 4 && sh.state.characters[0].statuses.get("skyward_harp_used").copied().unwrap_or(0) == 1);
    let sh_hp2 = sh.state.enemy.hp;
    let r = sh.use_skill(0);
    check("Skyward Harp second Normal Attack in same round only +1 DMG (2 -> 3)", r.is_ok() && sh.state.enemy.hp == sh_hp2 - 3);
    // 4d. Heart of Khvarena's Brilliance draws on enemy Toy damage; Gambler's Earrings gives 2 Omni on defeat
    let mut hg = kachina_game();
    hg.state.active = 0;
    hg.state.hand.clear();
    let hid = data.card_id_by_name("Heart of Khvarena's Brilliance").unwrap();
    hg.state.hand.push(crate::engine::CardInst { id: hid, cr: 0, emp: 0, cond: 0 });
    let _ = hg.play_card(0, Some(0));
    let nid = data.card_id_by_name("Narration Footnotes").unwrap();
    hg.state.hand.push(crate::engine::CardInst { id: nid, cr: 0, emp: 0, cond: 0 });
    let _ = hg.play_card(0, None);
    let hand_before = hg.state.hand.len();
    let lifeline_hp = hg.state.characters[0].hp;
    let _ = hg.end_round();
    check("Heart of Khvarena's Brilliance draws 1 when enemy Toy damages active", hg.state.characters[0].hp == lifeline_hp - 1 && hg.state.hand.len() == hand_before + 3);
    let mut gg = kachina_game();
    gg.state.active = 0;
    gg.state.hand.clear();
    gg.state.dice = vec!["Geo".to_string(); 3];
    let gid = data.card_id_by_name("Gambler's Earrings").unwrap();
    gg.state.hand.push(crate::engine::CardInst { id: gid, cr: 0, emp: 0, cond: 0 });
    let _ = gg.play_card(0, Some(0));
    gg.state.dice = vec!["Geo".to_string(); 3];
    gg.state.enemy.hp = 2;
    let _ = gg.use_skill(0);
    check("Gambler's Earrings creates 2 Omni on opposing defeat", gg.state.enemy.hp == 0 && gg.state.dice.iter().filter(|d| *d == "Omni").count() == 2 && gg.state.characters[0].statuses.get("gambler_uses").copied().unwrap_or(0) == 1);
    // 4e. Escoffier / Streaming Song / Silver and Melus / All-Spectrum Cooking Mek
    let esco_game = || {
        let cards: Vec<String> = std::iter::repeat("332004".to_string()).take(30).collect();
        let mut g = crate::engine::Game::new(data.clone(), DeckDef {
            name: "Escoffier self-test".into(),
            characters: vec!["1115".into(), "1614".into(), "2206".into()],
            cards,
        });
        g.set_log_enabled(false);
        g
    };
    let mut eg = esco_game();
    let _ = eg.confirm_mulligan(&[]);
    check("Escoffier battle-start passive creates All-Spectrum Cooking Mek", eg.state.player_supports.iter().any(|x| x.name == "All-Spectrum Multi-Use Cooking Mek" && x.usage == Some(2)));
    eg.state.phase = Phase::Action;
    eg.state.active = 0;
    eg.state.dice = vec!["Cryo".to_string(); 8];
    let esco_skills = data.card("1115").map(|c| c.skills.clone()).unwrap_or_default();
    let e_skill = esco_skills.iter().position(|s| s.name == "Low-Temperature Cooking").unwrap_or(1);
    let hp0 = eg.state.enemy.hp;
    let r = eg.use_skill(e_skill);
    check("Escoffier Low-Temperature Cooking deals 1 Cryo + summons Cooking Mek usage 2", r.is_ok() && eg.state.enemy.hp == hp0 - 1 && eg.state.player_summons.iter().any(|x| x.kind == "cooking_mek_cold" && x.usage == 2));
    let hp_before_ep = eg.state.enemy.hp;
    let _ = eg.end_round();
    check("Cooking Mek deals 1 Cryo (+1 Linnea Summon buff) at End Phase", eg.state.enemy.hp == hp_before_ep - 2);
    // Streaming Song: play, convert dice, roll 3 Omni, reaction bonus + heal
    let mut sg = esco_game();
    let _ = sg.confirm_mulligan(&[]);
    sg.state.phase = Phase::Action;
    sg.state.active = 0;
    sg.state.round = 1;
    sg.state.hand.clear();
    if let Some(sid) = data.card_id_by_name("Streaming Song") { sg.state.hand.push(crate::engine::CardInst { id: sid, cr: 0, emp: 0, cond: 0 }); }
    sg.state.dice = vec!["Pyro".to_string(); 8];
    let r = sg.play_card(0, None);
    check("Streaming Song converts 3 dice to Omni and activates", r.is_ok() && sg.state.flags.streaming_song && sg.state.dice.iter().filter(|d| *d == "Omni").count() >= 3);
    let rolled = sg.roll_dice_values(8);
    check("Streaming Song Roll Phase always gives at least 3 Omni", rolled.len() == 8 && rolled.iter().filter(|d| *d == "Omni").count() >= 3);
    sg.state.enemy.hp = 100; sg.state.enemy.aura = Some("Cryo".into());
    sg.state.characters[0].hp = sg.state.characters[0].max_hp - 2;
    sg.state.flags.streaming_song_dmg_uses = 0; sg.state.flags.streaming_song_heal_uses = 0;
    let dmg = sg.damage_enemy(3, "Geo", crate::engine::DmgSource::Effect, crate::engine::DamageOpts::default());
    check("Streaming Song reaction adds +1 DMG and heals 1", dmg == 5 && sg.state.flags.streaming_song_dmg_uses == 1 && sg.state.flags.streaming_song_heal_uses == 1 && sg.state.characters[0].hp == sg.state.characters[0].max_hp - 1);
    // All-Spectrum triggers on Cryo-related reactions, creates food, usage2 -> discard -> Fell +1 usage
    let mut ag = esco_game();
    let _ = ag.confirm_mulligan(&[]);
    ag.state.phase = Phase::Action;
    ag.state.hand.clear();
    let _ = ag.add_summon("fell", "Fell Dragon", 1);
    ag.state.enemy.aura = Some("Cryo".into());
    let _ = ag.damage_enemy(1, "Geo", crate::engine::DmgSource::Effect, crate::engine::DamageOpts::default());
    check("All-Spectrum creates 1 food on Cryo-related reaction", ag.state.hand.len() == 1 && ag.state.player_supports.iter().any(|x| x.name == "All-Spectrum Multi-Use Cooking Mek" && x.usage == Some(1)));
    ag.state.enemy.aura = Some("Cryo".into());
    let _ = ag.damage_enemy(1, "Geo", crate::engine::DmgSource::Effect, crate::engine::DamageOpts::default());
    check("All-Spectrum second trigger discards support and gives Fell Dragon +1 usage", ag.state.hand.len() == 2 && !ag.state.player_supports.iter().any(|x| x.name == "All-Spectrum Multi-Use Cooking Mek") && ag.state.player_summons.iter().any(|x| x.kind == "fell" && x.usage >= 2));
    // Silver and Melus tracks 3 elemental types and draws 3 at End Phase
    let mut mg = esco_game();
    let _ = mg.confirm_mulligan(&[]);
    mg.state.phase = Phase::Action;
    mg.state.round = 1;
    mg.state.hand.clear();
    mg.state.player_supports.clear();
    if let Some(mid) = data.card_id_by_name("Silver and Melus") {
        mg.state.player_supports.push(crate::engine::Support { id: mid, name: "Silver and Melus".into(), usage: None, max_usage: None, discount_available: true, clues: 0 });
    }
    mg.state.enemy.aura = None;
    let _ = mg.damage_enemy(1, "Cryo", crate::engine::DmgSource::Effect, crate::engine::DamageOpts::default());
    let _ = mg.damage_enemy(1, "Geo", crate::engine::DmgSource::Effect, crate::engine::DamageOpts::default());
    let _ = mg.damage_enemy(1, "Hydro", crate::engine::DmgSource::Effect, crate::engine::DamageOpts::default());
    let _ = mg.end_round();
    check("Silver and Melus discards and draws 3 with 3 elemental types", !mg.state.player_supports.iter().any(|x| x.name == "Silver and Melus") && mg.state.hand.len() >= 5);
    // 4f. Lyney kit: Conclusive Ovation + Prop Arrow -> Grin-Malkin Hat/Prop Surplus + Ovation bonus,
    //     Bewildering Lights consumes surplus, Gladiator's Triumphus normal attack discount,
    //     The Other Side of the Frostmoon CR
    let lyney_game = || {
        let cards: Vec<String> = std::iter::repeat("332004".to_string()).take(30).collect();
        let mut g = crate::engine::Game::new(data.clone(), DeckDef {
            name: "Lyney self-test".into(),
            characters: vec!["1614".into(), "2206".into(), "1310".into()],
            cards,
        });
        g.set_log_enabled(false);
        let _ = g.confirm_mulligan(&[]);
        g.state.phase = Phase::Action;
        g.state.active = 2;
        g.state.round = 1;
        g.state.hand.clear();
        g.state.dice = vec!["Pyro".to_string(); 8];
        g
    };
    let mut lg = lyney_game();
    if let Some(cid) = data.card_id_by_name("Conclusive Ovation") { lg.state.hand.push(crate::engine::CardInst { id: cid, cr: 0, emp: 0, cond: 0 }); }
    let r = lg.play_card(0, Some(2));
    check("Conclusive Ovation equips + immediate Prop Arrow (2 Pyro, Hat, Surplus, self pierce)", r.is_ok() && lg.state.enemy.hp == 98 && lg.state.player_summons.iter().any(|x| x.kind == "grin_malkin_hat" && x.usage == 1) && lg.state.characters[2].statuses.get("prop_surplus").copied().unwrap_or(0) == 1 && lg.state.characters[2].hp == 9 && lg.state.enemy.aura.as_deref() == Some("Pyro"));
    let ly_skills = data.card("1310").map(|c| c.skills.clone()).unwrap_or_default();
    let bl = ly_skills.iter().position(|s| s.name == "Bewildering Lights").unwrap_or(2);
    // ensure enough dice for Bewildering Lights and target has Pyro aura
    lg.state.dice = vec!["Pyro".to_string(); 3];
    let hp_before = lg.state.enemy.hp;
    let r = lg.use_skill(bl);
    check("Bewildering Lights uses Prop Surplus + Conclusive Ovation (+6 total) and heals", r.is_ok() && lg.state.enemy.hp == hp_before - 6 && lg.state.characters[2].hp == 10 && lg.state.characters[2].statuses.get("prop_surplus").copied().unwrap_or(0) == 0 && lg.state.flags.conclusive_used_round);
    // second Prop Arrow stacks Grin-Malkin Hat usage to 2 and grants exactly 1 energy (use_skill already grants energy)
    let pa = ly_skills.iter().position(|s| s.name == "Prop Arrow").unwrap_or(1);
    lg.state.dice = vec!["Pyro".to_string(); 3];
    lg.state.characters[2].energy = 0;
    let r = lg.use_skill(pa);
    check("Prop Arrow stacks Grin-Malkin Hat usage to 2", r.is_ok() && lg.state.player_summons.iter().any(|x| x.kind == "grin_malkin_hat" && x.usage == 2));
    check("Prop Arrow grants exactly 1 energy on skill use", lg.state.characters[2].energy == 1);
    // Gladiator's Triumphus: Prop Arrow costs 2 with hand <= 2
    let mut gg = lyney_game();
    if let Some(gid) = data.card_id_by_name("Gladiator's Triumphus") { gg.state.hand.push(crate::engine::CardInst { id: gid, cr: 0, emp: 0, cond: 0 }); }
    let _ = gg.play_card(0, Some(2));
    gg.state.hand.clear();
    gg.state.dice = vec!["Pyro".to_string(); 2];
    let pa_idx = ly_skills.iter().position(|s| s.name == "Prop Arrow").unwrap_or(1);
    let r = gg.use_skill(pa_idx);
    check("Gladiator's Triumphus makes Prop Arrow cost 2 with hand <= 2 (once/round)", r.is_ok() && gg.state.characters[gg.state.active].statuses.get("gladiator_used").copied().unwrap_or(0) > 0 && gg.state.dice.is_empty());
    // Frostmoon arcane attaches Cost Reduction on play and at Action Phase
    let mut fg = lyney_game();
    if let Some(fid) = data.card_id_by_name("The Other Side of the Frostmoon") { fg.state.hand.push(crate::engine::CardInst { id: fid, cr: 0, emp: 0, cond: 0 }); }
    if let Some(sid) = data.card_id_by_name("Strategize") { fg.state.hand.push(crate::engine::CardInst { id: sid, cr: 0, emp: 0, cond: 0 }); }
    let r = fg.play_card(0, None);
    check("The Other Side of the Frostmoon activates and applies CR to a hand card", r.is_ok() && fg.state.flags.frostmoon_active && fg.state.hand.iter().any(|e| e.cr >= 1));
    let cr_before: i32 = fg.state.hand.iter().map(|e| e.cr).sum();
    fg.apply_frostmoon_action_phase();
    check("Frostmoon triggers CR again at Action Phase", fg.state.hand.iter().map(|e| e.cr).sum::<i32>() > cr_before);
    // 4g. Arlecchino kit + related cards
    let arle_game = || {
        let cards: Vec<String> = std::iter::repeat("332004".to_string()).take(30).collect();
        let mut g = crate::engine::Game::new(data.clone(), DeckDef {
            name: "Arlecchino self-test".into(),
            characters: vec!["1614".into(), "1314".into(), "1612".into()],
            cards,
        });
        g.set_log_enabled(false);
        let _ = g.confirm_mulligan(&[]);
        g.state.phase = Phase::Action;
        g.state.active = 1;
        g.state.round = 1;
        g.state.hand.clear();
        g.state.dice = vec!["Pyro".to_string(); 8];
        g
    };
    let ar_skills = data.card("1314").map(|c| c.skills.clone()).unwrap_or_default();
    let a_inv = ar_skills.iter().position(|s| s.name == "Invitation to a Beheading").unwrap_or(0);
    let a_ash = ar_skills.iter().position(|s| s.name == "All Is Ash").unwrap_or(1);
    let a_burst = ar_skills.iter().position(|s| s.name == "Balemoon Rising").unwrap_or(2);
    let mut ag = arle_game();
    let r = ag.use_skill(a_ash);
    check("All Is Ash: 2 Pyro + Blood-Debt Directive (trigger -> enemy/Arlecchino Bond 2)", r.is_ok() && ag.state.enemy.hp == 98 && ag.state.enemy_effects.iter().any(|e| e.kind == "blooddebt_directive" && e.usage == 2) && ag.state.enemy_bond_of_life == 2 && ag.state.characters[1].statuses.get("bond_of_life").copied().unwrap_or(0) == 2);
    ag.state.dice = vec!["Pyro".to_string(); 3];
    let r = ag.use_skill(a_inv);
    check("Invitation to a Beheading consumes target Bond (+2) and converts to Pyro with own Bond", r.is_ok() && ag.state.enemy.hp == 94 && ag.state.characters[1].statuses.get("bond_of_life").copied().unwrap_or(0) == 4);
    ag.state.characters[1].hp = 2;
    ag.state.characters[1].energy = 3;
    ag.state.dice = vec!["Pyro".to_string(); 3];
    let r = ag.use_skill(a_burst);
    check("Balemoon Rising: 4 Pyro, removes Bond and heals per stack", r.is_ok() && ag.state.enemy.hp == 90 && ag.state.characters[1].hp == 8 && ag.state.characters[1].statuses.get("bond_of_life").copied().unwrap_or(0) == 0);
    // Talent + Tada self-damage reduction
    let mut ag2 = arle_game();
    if let Some(tid) = data.card_id_by_name("All Reprisals and Arrears, Mine to Bear") { ag2.state.hand.push(crate::engine::CardInst { id: tid, cr: 0, emp: 0, cond: 0 }); }
    let _ = ag2.play_card(0, Some(1));
    check("All Reprisals talent attaches 3 Bond of Life", ag2.state.characters[1].statuses.get("bond_of_life").copied().unwrap_or(0) == 3);
    if let Some(tid) = data.card_id_by_name("Tada!") { ag2.state.hand.push(crate::engine::CardInst { id: tid, cr: 0, emp: 0, cond: 0 }); }
    let _ = ag2.play_card(0, None);
    check("Tada! damage reduced by Bond (talent consumes 1 Bond, no HP loss)", ag2.state.characters[1].hp == 10 && ag2.state.characters[1].statuses.get("bond_of_life").copied().unwrap_or(0) == 2 && ag2.state.flags.tada_extra_draws == 1);
    // Vortex Vanquisher + shield bonus
    let mut vg = arle_game();
    if let Some(vid) = data.card_id_by_name("Vortex Vanquisher") { vg.state.hand.push(crate::engine::CardInst { id: vid, cr: 0, emp: 0, cond: 0 }); }
    let _ = vg.play_card(0, Some(1));
    vg.add_shield(3);
    let dmg = vg.damage_enemy(2, "Pyro", crate::engine::DmgSource::Character { char_idx: 1, normal: false }, crate::engine::DamageOpts::character(false));
    check("Vortex Vanquisher: +1 holder DMG and +1 with active Shield (2 -> 4)", dmg == 4);
    // Tenacity: Action Phase shield + die after damage
    let mut tg2 = arle_game();
    tg2.state.active = 0;
    if let Some(tid) = data.card_id_by_name("Tenacity of the Millelith") { tg2.state.hand.push(crate::engine::CardInst { id: tid, cr: 0, emp: 0, cond: 0 }); }
    tg2.state.dice = vec!["Geo".to_string(); 3];
    let _ = tg2.play_card(0, Some(0));
    tg2.apply_action_phase_start_effects();
    let sh = tg2.state.player_shield;
    tg2.state.dice.clear();
    let mut o = vec![];
    tg2.damage_friendly_character(0, 1, &mut o);
    check("Tenacity of the Millelith: 2 Shield at Action Phase and creates Geo die after active damage", sh >= 2 && tg2.state.flags.tenacity_used_round && tg2.state.dice.iter().any(|d| d == "Geo"));
    // Opera Epiclese: on play triggers active-element die, usage 3 -> 2
    let mut og = arle_game();
    og.state.dice = vec!["Pyro".to_string(); 1];
    if let Some(oid) = data.card_id_by_name("Opera Epiclese") { og.state.hand.push(crate::engine::CardInst { id: oid, cr: 0, emp: 0, cond: 0 }); }
    let r = og.play_card(0, None);
    check("Opera Epiclese generates active-element die and uses 1 usage", r.is_ok() && og.state.dice.iter().filter(|d| *d == "Pyro").count() == 1 && og.state.player_supports.iter().any(|s| s.name == "Opera Epiclese" && s.usage == Some(2)));
    // Sleepy Meditation: generates Technique card + discount flag
    let mut sg2 = arle_game();
    sg2.state.dice = vec!["Pyro".to_string(); 1];
    if let Some(sid) = data.card_id_by_name("Art of Sleepy Meditation") { sg2.state.hand.push(crate::engine::CardInst { id: sid, cr: 0, emp: 0, cond: 0 }); }
    let r = sg2.play_card(0, None);
    check("Art of Sleepy Meditation creates a Technique card and -2 discount flag", r.is_ok() && sg2.state.hand.len() == 1 && data.card(&sg2.state.hand[0].id).map(|c| c.type_line.contains("Technique") || c.tags.iter().any(|t| t == "Technique")).unwrap_or(false) && sg2.state.flags.sleepy_discount == 2);
    // Lotus Flower Crisp reduces next damage by 3
    let mut lg2 = arle_game();
    lg2.state.active = 0;
    lg2.state.dice = vec!["Geo".to_string(); 1];
    if let Some(lid) = data.card_id_by_name("Lotus Flower Crisp") { lg2.state.hand.push(crate::engine::CardInst { id: lid, cr: 0, emp: 0, cond: 0 }); }
    let _ = lg2.play_card(0, None);
    let hp_before = lg2.state.characters[0].hp;
    let mut o = vec![];
    lg2.damage_friendly_character(0, 2, &mut o);
    check("Lotus Flower Crisp reduces next 2 DMG to 0", lg2.state.characters[0].hp == hp_before && !lg2.state.characters[0].statuses.contains_key("lotus_crisp"));
    // 4h. Dehya / Illuga-Elk-Nightingale / Dehya Fiery Sanctum / End of the Line / Song of Days Past / Seymour / Eye
    let dehya_game = || {
        let cards: Vec<String> = std::iter::repeat("332004".to_string()).take(30).collect();
        let mut g = crate::engine::Game::new(data.clone(), DeckDef {
            name: "Dehya self-test".into(),
            characters: vec!["1614".into(), "1612".into(), "1309".into()],
            cards,
        });
        g.set_log_enabled(false);
        let _ = g.confirm_mulligan(&[]);
        g.state.phase = Phase::Action;
        g.state.active = 2;
        g.state.round = 1;
        g.state.hand.clear();
        g.state.dice = vec!["Pyro".to_string(); 8];
        g
    };
    let dh_skills = data.card("1309").map(|c| c.skills.clone()).unwrap_or_default();
    let dh_skill = dh_skills.iter().position(|s| s.name == "Molten Inferno").unwrap_or(1);
    let dh_burst = dh_skills.iter().position(|s| s.name == "Leonine Bite").unwrap_or(2);
    let dh_drive = dh_skills.iter().position(|s| s.name == "Incineration Drive");
    check("Dehya has synthetic Incineration Drive Prepared skill", dh_drive.is_some());
    let mut dg = dehya_game();
    let r = dg.use_skill(dh_skill);
    check("Dehya Molten Inferno summons Fiery Sanctum usage 3, no DMG first time", r.is_ok() && dg.state.player_summons.iter().any(|x| x.kind == "fiery_sanctum" && x.usage == 3) && dg.state.enemy.hp == 100);
    dg.state.dice = vec!["Pyro".to_string(); 3];
    let r = dg.use_skill(dh_skill);
    check("Molten Inferno re-use deals 1 Pyro and refreshes field", r.is_ok() && dg.state.enemy.hp == 99 && dg.state.player_summons.iter().any(|x| x.kind == "fiery_sanctum" && x.usage == 3));
    let mut dg2 = dehya_game();
    if let Some(di) = dh_drive { check("Incineration Drive blocked if not prepared", dg2.use_skill(di).is_err()); }
    dg2.state.characters[2].energy = 2;
    dg2.state.dice = vec!["Pyro".to_string(); 8];
    let hp0 = dg2.state.enemy.hp;
    let r = dg2.use_skill(dh_burst);
    check("Dehya burst Leonine Bite deals 3 Pyro and prepares Incineration Drive", r.is_ok() && dg2.state.enemy.hp == hp0 - 3 && dg2.state.characters[2].statuses.get("incineration_drive").copied().unwrap_or(0) > 0);
    let r = dg2.use_skill(dh_drive.unwrap_or(4));
    check("Incineration Drive deals 3 Pyro and consumes prepared status", r.is_ok() && dg2.state.enemy.hp == hp0 - 6 && dg2.state.characters[2].statuses.get("incineration_drive").copied().unwrap_or(0) == 0);
    // Fiery Sanctum End Phase damage + protection on active non-Dehya
    let mut fg2 = dehya_game();
    fg2.state.active = 0;
    fg2.add_summon("fiery_sanctum", "Fiery Sanctum Field", 3);
    let _ = fg2.end_round();
    check("Fiery Sanctum End Phase 1 Pyro (+1 Linnea summon passive) = 98", fg2.state.enemy.hp == 98);
    let mut pg = dehya_game();
    pg.state.active = 0;
    pg.add_summon("fiery_sanctum", "Fiery Sanctum Field", 3);
    let hp_lin = pg.state.characters[0].hp; let hp_dh = pg.state.characters[2].hp;
    let mut o = vec![];
    pg.damage_friendly_character(0, 1, &mut o);
    check("Fiery Sanctum protection reduces 1 DMG to active non-Dehya (Dehya takes 1 piercing)", pg.state.characters[0].hp == hp_lin && pg.state.characters[2].hp == hp_dh - 1 && pg.state.flags.fiery_protection_used_round);
    // Illuga + Elk + Nightingale's Song Geo bonus/Aedon
    let mut ig = dehya_game();
    ig.state.active = 1;
    if let Some(eid) = data.card_id_by_name("Elk With Fanged Antlers") { ig.state.hand.push(crate::engine::CardInst { id: eid, cr: 0, emp: 0, cond: 0 }); }
    ig.state.dice = vec!["Geo".to_string(); 2];
    let r = ig.play_card(0, Some(1));
    check("Elk With Fanged Antlers equips on Illuga and creates Nightingale's Song", r.is_ok() && ig.state.player_effects.iter().any(|e| e.kind == "nightingale" && e.usage >= 1));
    ig.state.dice = vec!["Geo".to_string(); 3];
    let hp0 = ig.state.enemy.hp;
    let r = ig.use_skill(1);
    check("Illuga Dawnbearing Songbird + Nightingale: 3+1 Geo and creates Aedon", r.is_ok() && ig.state.enemy.hp == hp0 - 4 && ig.state.hand.iter().any(|e| data.card(&e.id).map(|c| c.name == "Aedon").unwrap_or(false)));
    // End of the Line: generated action card gains fishing, next skill +1 dmg + draw
    let mut eg2 = dehya_game();
    eg2.state.active = 0;
    if let Some(eid) = data.card_id_by_name("End of the Line") { eg2.state.hand.push(crate::engine::CardInst { id: eid, cr: 0, emp: 0, cond: 0 }); }
    eg2.state.dice = vec!["Geo".to_string(); 5];
    let _ = eg2.play_card(0, Some(0));
    if let Some(aid) = data.card_id_by_name("Aedon") { eg2.state.hand.push(crate::engine::CardInst { id: aid, cr: 0, emp: 0, cond: 0 }); }
    let ah = eg2.state.hand.len() - 1;
    let _ = eg2.play_card(ah, None);
    let fish_ok = eg2.state.characters[0].statuses.get("fishing").copied().unwrap_or(0) >= 1;
    eg2.state.dice = vec!["Geo".to_string(); 3];
    let hp0 = eg2.state.enemy.hp;
    let handn = eg2.state.hand.len();
    let r = eg2.use_skill(0);
    check("End of the Line: generated card gains fishing; skill +1 DMG and draws", r.is_ok() && fish_ok && eg2.state.enemy.hp == hp0 - 3 && eg2.state.characters[0].statuses.get("fishing").copied().unwrap_or(0) == 0 && eg2.state.hand.len() >= handn);
    // Song of Days Past + heal, Puff Pops on generated card
    let mut sg3 = dehya_game();
    sg3.state.active = 0;
    if let Some(sid) = data.card_id_by_name("Song of Days Past") { sg3.state.hand.push(crate::engine::CardInst { id: sid, cr: 0, emp: 0, cond: 0 }); }
    sg3.state.dice = vec!["Geo".to_string(); 4];
    let _ = sg3.play_card(0, Some(0));
    let mut o = vec![]; sg3.damage_friendly_character(0, 2, &mut o);
    if let Some(rid) = data.card_id_by_name("Rainbow Macarons") { sg3.state.hand.push(crate::engine::CardInst { id: rid, cr: 0, emp: 0, cond: 0 }); }
    let rh = sg3.state.hand.len() - 1;
    let _ = sg3.play_card(rh, None);
    check("Song of Days Past gains Yearning from heal; Rainbow Macarons heals", sg3.state.characters[0].statuses.get("song_longing").copied().unwrap_or(0) == 1);
    if let Some(pid) = data.card_id_by_name("Puff Pops") { sg3.state.hand.push(crate::engine::CardInst { id: pid, cr: 0, emp: 0, cond: 0 }); }
    let ph = sg3.state.hand.len() - 1;
    sg3.state.dice = vec!["Geo".to_string(); 2];
    let _ = sg3.play_card(ph, None);
    let mut o = vec![]; sg3.damage_friendly_character(0, 1, &mut o);
    let hp_p = sg3.state.characters[0].hp;
    let _ = sg3.add_hand_id_generated("token_lumi_impressive", 0);
    check("Puff Pops heals 1 when a generated card enters hand", sg3.state.characters[0].hp == hp_p + 1 && sg3.state.characters[0].statuses.get("puff_pops").copied().unwrap_or(0) == 2);
    // Seymour copy + Eye heal/play support
    let mut yg = dehya_game();
    yg.state.dice = vec!["Geo".to_string(); 1];
    if let Some(yid) = data.card_id_by_name("Seymour") { yg.state.hand.push(crate::engine::CardInst { id: yid, cr: 0, emp: 0, cond: 0 }); }
    let _ = yg.play_card(0, None);
    let seymour_copied = yg.state.hand.iter().any(|e| data.card(&e.id).map(|c| c.is_action() && !c.name.starts_with("Collectible:") && c.name != "Seymour").unwrap_or(false));
    check("Seymour enters support and copies a card to hand", yg.state.player_supports.iter().any(|s| s.name == "Seymour") && seymour_copied);
    let mut eyg = dehya_game();
    eyg.state.active = 0;
    let mut o = vec![]; eyg.damage_friendly_character(0, 2, &mut o);
    let hp_e = eyg.state.characters[0].hp;
    let _ = eyg.add_hand_id_generated("321043", 0);
    check("The Eye of Ibni-Belum heals 1 when entering hand", eyg.state.characters[0].hp == hp_e + 1);
    // clear Eye from hand then play it as support with 6 matching dice
    eyg.state.hand.clear();
    if let Some(eid) = data.card_id_by_name("The Eye of Ibni-Belum") { eyg.state.hand.push(crate::engine::CardInst { id: eid, cr: 0, emp: 0, cond: 0 }); }
    eyg.state.hand.push(crate::engine::CardInst { id: "332004".into(), cr: 0, emp: 0, cond: 0 });
    eyg.state.dice = vec!["Geo".to_string(); 6];
    let r = eyg.play_card(0, None);
    check("The Eye of Ibni-Belum plays as support and grants CR to hand", r.is_ok() && eyg.state.player_supports.iter().any(|s| s.name == "The Eye of Ibni-Belum") && eyg.state.hand.iter().any(|e| e.cr >= 1));
    // Lava Blessing support fixes roll-phase dice to 2 Pyro + 2 Geo
    let mut lg = dehya_game();
    lg.state.player_supports.push(crate::engine::Support { id: "331007".into(), name: "Elemental Transfiguration: Lava Blessing".into(), usage: None, max_usage: None, discount_available: true, clues: 0 });
    let rolled = lg.roll_dice_values(8);
    check("Lava Blessing fixes 2 Pyro + 2 Geo at roll phase", rolled.len() == 8 && rolled[0] == "Pyro" && rolled[1] == "Pyro" && rolled[2] == "Geo" && rolled[3] == "Geo");
    // Fell Dragon picks up match-long support discard counters when played later
    let mut fg3 = dehya_game();
    fg3.on_support_discard();
    if let Some(fid) = data.card_id_by_name("Fell Dragon's Awakening") { fg3.state.hand.push(crate::engine::CardInst { id: fid, cr: 0, emp: 0, cond: 0 }); }
    fg3.state.dice = vec!["Pyro".to_string(); 4];
    let r = fg3.play_card(0, None);
    check("Fell Dragon uses match support-discard counter (usage 2)", r.is_ok() && fg3.state.player_summons.iter().any(|s| s.kind == "fell" && s.usage == 2));
    // 4i. Linnea + Hydro Tulpa + Cryo Hypostasis kit / Flow Convergence / People of the Springs / Capture mapping / Soup / Maiden
    let tulpa_game = || {
        let cards: Vec<String> = std::iter::repeat("332004".to_string()).take(30).collect();
        let mut g = crate::engine::Game::new(data.clone(), DeckDef {
            name: "Tulpa self-test".into(),
            characters: vec!["1614".into(), "2206".into(), "2103".into()],
            cards,
        });
        g.set_log_enabled(false);
        let _ = g.confirm_mulligan(&[]);
        g.state.phase = Phase::Action;
        g.state.hand.clear();
        g.state.dice = vec!["Cryo".to_string(); 8];
        g
    };
    let cryo_sks = data.card("2103").map(|c| c.skills.clone()).unwrap_or_default();
    let cryo_skill = cryo_sks.iter().position(|s| s.name == "Ice Ring Waltz").unwrap_or(1);
    let cryo_burst = cryo_sks.iter().position(|s| s.name == "Plunging Ice Shards").unwrap_or(2);
    let mut cg = tulpa_game();
    cg.state.active = 2;
    let r = cg.use_skill(cryo_skill);
    check("Cryo Hypostasis Ice Ring Waltz: 3 Cryo + Overwhelming Ice + energy", r.is_ok() && cg.state.enemy.hp == 97 && cg.state.characters[2].statuses.get("overwhelming_ice").copied().unwrap_or(0) == 1 && cg.state.characters[2].energy == 1);
    cg.state.dice = vec!["Cryo".to_string(); 8];
    cg.state.characters[2].energy = 2;
    let r = cg.use_skill(cryo_burst);
    check("Cryo Hypostasis Plunging Ice Shards: 2 Cryo + Piercing Iceridge summon", r.is_ok() && cg.state.enemy.hp == 95 && cg.state.player_summons.iter().any(|s| s.kind == "piercing_iceridge" && s.usage == 2));
    let _ = cg.end_round();
    check("Piercing Iceridge End Phase 1 Cryo (+1 Linnea summon bonus) fires same round", cg.state.enemy.hp == 93);
    // Sternfrost Prism attaches Cryo Crystal Core on active Cryo Hypostasis
    let mut sg = tulpa_game();
    sg.state.active = 2;
    if let Some(sid) = data.card_id_by_name("Sternfrost Prism") { sg.state.hand.push(crate::engine::CardInst { id: sid, cr: 0, emp: 0, cond: 0 }); }
    sg.state.dice = vec!["Cryo".to_string(); 1];
    let r = sg.play_card(0, Some(2));
    check("Sternfrost Prism equips on Cryo Hypostasis with Cryo Crystal Core", r.is_ok() && sg.state.characters[2].equipment.talent.iter().any(|id| data.card(id).map(|c| c.name == "Sternfrost Prism").unwrap_or(false)) && sg.state.characters[2].statuses.get("cryo_crystal_core").copied().unwrap_or(0) > 0);
    // Flow Convergence on standby Hydro Tulpa -> declare end -> piercing + independent Half-Tulpa (Linnea +1 summon dmg)
    let mut fg = tulpa_game();
    fg.state.active = 0;
    if let Some(fid) = data.card_id_by_name("Flow Convergence") { fg.state.hand.push(crate::engine::CardInst { id: fid, cr: 0, emp: 0, cond: 0 }); }
    fg.state.dice = vec!["Hydro".to_string(); 2];
    let r = fg.play_card(0, Some(1));
    check("Flow Convergence equips on standby Hydro Tulpa", r.is_ok() && fg.state.characters[1].equipment.talent.iter().any(|id| data.card(id).map(|c| c.name == "Flow Convergence").unwrap_or(false)));
    let hp_t = fg.state.characters[1].hp;
    let _ = fg.end_round();
    check("Flow Convergence declare-end: Tulpa -2 Piercing + Half-Tulpa attacks same End Phase", fg.state.characters[1].hp == hp_t - 2 && fg.state.player_summons.iter().any(|s| s.kind == "half_tulpa_1") && fg.state.enemy.hp == 98);
    let _ = fg.end_round();
    check("Second Flow Convergence trigger spawns independent Half-Tulpa and expired Half heals Tulpa 2", fg.state.player_summons.iter().any(|s| s.kind == "half_tulpa_2") && fg.state.characters[1].hp == hp_t - 2);
    // People of the Springs boosts entering summon usage +1 (usage 3 support)
    let mut pg = tulpa_game();
    pg.state.active = 0;
    if let Some(pid) = data.card_id_by_name("\"People of the Springs\"") { pg.state.hand.push(crate::engine::CardInst { id: pid, cr: 0, emp: 0, cond: 0 }); }
    pg.state.dice = vec!["Geo".to_string(); 2];
    let r = pg.play_card(0, None);
    if let Some(nid) = data.card_id_by_name("Narration Footnotes") { pg.state.hand.push(crate::engine::CardInst { id: nid, cr: 0, emp: 0, cond: 0 }); }
    let r2 = pg.play_card(0, None);
    check("People of the Springs: entering Toy Guard gets usage 3, support usage 2", r.is_ok() && r2.is_ok() && pg.state.player_summons.iter().any(|s| s.kind == "toyguard" && s.usage == 3) && pg.state.player_supports.iter().any(|s| s.name == "\"People of the Springs\"" && s.usage == Some(2)));
    // Capture Protocol checks target usage before consuming: 2 -> Friendly, 1 -> Fierce
    let mut cg2 = tulpa_game();
    cg2.state.active = 0;
    cg2.add_enemy_summon("enemy_toy", "Toy Guard", 2);
    cg2.state.hand.clear();
    let _ = cg2.after_capture_token();
    let got_friendly = cg2.state.hand.iter().any(|e| data.card(&e.id).map(|c| c.name == "Friendly Companion").unwrap_or(false));
    let toy_u1 = cg2.state.enemy_summons.iter().any(|s| s.kind == "enemy_toy" && s.usage == 1);
    let _ = cg2.after_capture_token();
    let got_fierce = cg2.state.hand.iter().any(|e| data.card(&e.id).map(|c| c.name == "Fierce Companion").unwrap_or(false));
    check("Capture Protocol maps usage before consuming (2->Friendly, 1->Fierce)", got_friendly && toy_u1 && got_fierce);
    // Mystique Soup Fury status boosts next two character damage instances
    let mut mg = tulpa_game();
    mg.state.active = 0;
    mg.state.characters[0].statuses.insert("mystique_fury".into(), 2);
    let hp0 = mg.state.enemy.hp;
    let _ = mg.damage_enemy(1, "Physical", crate::engine::DmgSource::Character { char_idx: 0, normal: true }, crate::engine::DamageOpts::character(true));
    let s1 = mg.state.characters[0].statuses.get("mystique_fury").copied().unwrap_or(0);
    let _ = mg.damage_enemy(1, "Physical", crate::engine::DmgSource::Character { char_idx: 0, normal: true }, crate::engine::DamageOpts::character(true));
    let s2 = mg.state.characters[0].statuses.get("mystique_fury").copied().unwrap_or(0);
    check("Mystique Soup Fury: +1 DMG twice then consumed", mg.state.enemy.hp == hp0 - 4 && s1 == 1 && s2 == 0);
    // Maiden's Fading Beauty: non-artifact heal triggers extra heal most injured (max twice/round)
    let mut md = tulpa_game();
    md.state.characters[0].hp = 7;
    md.state.characters[0].equipment.artifact = Some("312031".into());
    let mut o = vec![];
    md.heal_character_amount(0, 1, false, &mut o);
    check("Maiden's Fading Beauty heals most injured 1 after non-artifact heal", md.state.characters[0].hp == 9 && md.state.characters[0].statuses.get("maiden_used").copied().unwrap_or(0) == 1);
    // Broken Sea + Narration Toy Guard + Fell Dragon + A Blessing interaction
    let mut bs = crate::engine::Game::new(data.clone(), DeckDef {
        name: "Broken Sea combo self-test".into(),
        characters: vec!["1614".into(), "2206".into(), "1211".into()],
        cards: std::iter::repeat("332004".to_string()).take(30).collect(),
    });
    bs.set_log_enabled(false);
    let _ = bs.confirm_mulligan(&[]);
    bs.state.phase = Phase::Action;
    bs.state.active = 0;
    bs.state.hand.clear();
    bs.state.dice = vec!["Omni".to_string(); 12];
    bs.state.player_supports.push(crate::engine::Support { id: "321015".into(), name: "Stormterror's Lair".into(), usage: Some(3), max_usage: Some(3), discount_available: true, clues: 0 });
    let push_hand = |g: &mut crate::engine::Game, name: &str| { if let Some(id) = data.card_id_by_name(name) { g.state.hand.push(crate::engine::CardInst { id, cr: 0, emp: 0, cond: 0 }); } };
    push_hand(&mut bs, "Narration Footnotes");
    let r = bs.play_card(0, None);
    push_hand(&mut bs, "Broken Sea");
    let r2 = bs.play_card(0, None);
    let toy_ok = bs.state.player_summons.iter().any(|x| x.kind == "toyguard" && x.usage == 3 && x.extra_dmg == 1);
    check("Narration + Broken Sea: Toy Guard usage3/effect+1, support discarded -> Fell support counter", r.is_ok() && r2.is_ok() && toy_ok && bs.state.flags.fell_support_discards == 1 && bs.state.player_supports.is_empty());
    push_hand(&mut bs, "Fell Dragon's Awakening");
    let r3 = bs.play_card(0, None);
    let fell_ok = bs.state.player_summons.iter().any(|x| x.kind == "fell" && x.usage == 2 && x.dmg_stacks == 0);
    push_hand(&mut bs, "\"A Blessing From 'M'\"");
    let r4 = bs.play_card(0, None);
    let fell2 = bs.state.player_summons.iter().find(|x| x.kind == "fell").cloned();
    check("Broken Sea feeds Fell usage, A Blessing discards buffed Toy -> Half-Tulpa + Fell effect stack", r3.is_ok() && r4.is_ok() && fell_ok && fell2.map(|x| x.dmg_stacks == 1 && x.usage == 2).unwrap_or(false) && bs.state.player_summons.iter().any(|x| x.kind.starts_with("half_tulpa")) && !bs.state.player_summons.iter().any(|x| x.kind == "toyguard"));
    // Elemental Transfiguration primaries / secondaries (all 11 implemented damage-relevant lines)
    let mut vg = crate::engine::Game::new(data.clone(), DeckDef {
        name: "Vaporize transfig self-test".into(),
        characters: vec!["1309".into(), "2206".into(), "1211".into()],
        cards: std::iter::once(data.card_id_by_name("Elemental Transfiguration: Vaporize Blessing").unwrap()).chain(std::iter::repeat("332004".to_string()).take(29)).collect(),
    });
    vg.set_log_enabled(false);
    let _ = vg.confirm_mulligan(&[]);
    vg.state.phase = Phase::Choose;
    vg.state.active = 0;
    let _ = vg.start_game();
    let has_vap_support = vg.state.player_supports.iter().any(|s| s.name == "Elemental Transfiguration: Vaporize Blessing");
    let fixed_dice_ok = vg.state.dice.iter().filter(|d| *d == "Hydro").count() >= 2 && vg.state.dice.iter().filter(|d| *d == "Pyro").count() >= 2;
    check("Vaporize Blessing auto-acquires for Hydro+Pyro team and fixes 2 Hydro + 2 Pyro dice", has_vap_support && fixed_dice_ok);
    vg.state.enemy.aura = Some("Hydro".into());
    let hp_before = vg.state.enemy.hp;
    let _ = vg.damage_enemy(1, "Pyro", crate::engine::DmgSource::Character { char_idx: 0, normal: false }, crate::engine::DamageOpts::character(false));
    let got_wild = vg.state.hand.iter().any(|e| data.card(&e.id).map(|c| c.name == "Vaporize Blessing: Wild Waves").unwrap_or(false));
    check("Vaporize reaction discards primary and adds Wild Waves (+2 Vaporize dmg)", got_wild && !vg.state.player_supports.iter().any(|s| s.name == "Elemental Transfiguration: Vaporize Blessing") && vg.state.enemy.hp <= hp_before - 3);
    let wild_pos = vg.state.hand.iter().position(|e| data.card(&e.id).map(|c| c.name == "Vaporize Blessing: Wild Waves").unwrap_or(false)).unwrap();
    vg.state.dice = vec!["Hydro".to_string(); 4];
    let r = vg.play_card(wild_pos, None);
    check("Wild Waves support can be played", r.is_ok() && vg.state.player_supports.iter().any(|s| s.name == "Vaporize Blessing: Wild Waves"));
    vg.state.enemy.aura = Some("Hydro".into());
    let _ = vg.damage_enemy(1, "Pyro", crate::engine::DmgSource::Character { char_idx: 0, normal: false }, crate::engine::DamageOpts::character(false));
    check("Wild Waves reaction grants +1 next character damage", vg.state.characters[0].statuses.get("next_dmg_bonus").copied().unwrap_or(0) == 1);
    let mut fr = crate::engine::Game::new(data.clone(), DeckDef {
        name: "Frost Rupture self-test".into(),
        characters: vec!["1309".into(), "2206".into(), "1211".into()],
        cards: std::iter::repeat("332004".to_string()).take(30).collect(),
    });
    fr.set_log_enabled(false);
    let _ = fr.confirm_mulligan(&[]);
    fr.state.phase = Phase::Action;
    fr.state.active = 0;
    fr.state.player_supports.push(crate::engine::Support { id: "303142".into(), name: "Frozen Blessing: Frost Rupture".into(), usage: None, max_usage: None, discount_available: false, clues: 0 });
    let hp0 = fr.state.enemy.hp;
    let _ = fr.damage_enemy(1, "Physical", crate::engine::DmgSource::Character { char_idx: 0, normal: true }, crate::engine::DamageOpts::character(true));
    check("Frost Rupture gives +1 Physical DMG", fr.state.enemy.hp == hp0 - 2);
    let mut es = crate::engine::Game::new(data.clone(), DeckDef {
        name: "Electric Surge self-test".into(),
        characters: vec!["1309".into(), "2206".into(), "1211".into()],
        cards: std::iter::repeat("332004".to_string()).take(30).collect(),
    });
    es.set_log_enabled(false);
    let _ = es.confirm_mulligan(&[]);
    es.state.phase = Phase::Action;
    es.state.active = 0;
    es.state.player_supports.push(crate::engine::Support { id: "303042".into(), name: "Superconduct Blessing: Electric Surge".into(), usage: None, max_usage: None, discount_available: false, clues: 0 });
    let hp_e = es.state.enemy.hp;
    es.trigger_transfiguration_reaction("Superconduct");
    check("Electric Surge deals 1 Piercing after Superconduct", es.state.enemy.hp == hp_e - 1 && es.state.player_supports[0].clues == 1);
    // Furina Universal Revelry: active DMG/heal adds stacks, next friendly damage +1 per stack
    let mut rv = crate::engine::Game::new(data.clone(), DeckDef {
        name: "Revelry self-test".into(),
        characters: vec!["1211".into(), "2206".into(), "1614".into()],
        cards: std::iter::repeat("332004".to_string()).take(30).collect(),
    });
    rv.set_log_enabled(false);
    let _ = rv.confirm_mulligan(&[]);
    rv.state.phase = Phase::Action;
    rv.state.active = 0;
    rv.state.hand.clear();
    rv.state.flags.revelry_duration = 2;
    rv.state.flags.revelry_stacks = 0;
    let mut ro = vec![];
    rv.damage_friendly_character(0, 1, &mut ro);
    let st_dmg = rv.state.flags.revelry_stacks;
    let hp_after_1 = rv.state.enemy.hp;
    let _ = rv.damage_enemy(1, "Hydro", crate::engine::DmgSource::Character { char_idx: 0, normal: false }, crate::engine::DamageOpts::character(false));
    let st_after = rv.state.flags.revelry_stacks;
    let hp_after_2 = rv.state.enemy.hp;
    rv.heal_character_amount(0, 1, false, &mut ro);
    check("Universal Revelry adds stack on active DMG/heal and +1 next damage", st_dmg == 1 && hp_after_1 - hp_after_2 == 2 && st_after == 0 && rv.state.flags.revelry_stacks == 1);
    // Friendly Companion auto-targets Fell Dragon over Silver
    let mut fr = tulpa_game();
    fr.state.active = 0;
    fr.add_summon("silver", "Silver Capybara", 2);
    fr.add_summon("fell", "Fell Dragon", 2);
    if let Some(fcid) = data.card_id_by_name("Friendly Companion") { fr.state.hand.push(crate::engine::CardInst { id: fcid, cr: 0, emp: 0, cond: 0 }); }
    fr.state.dice = vec!["Geo".to_string(); 1];
    let r = fr.play_card(0, None);
    check("Friendly Companion targets Fell Dragon over Silver", r.as_ref().map(|m| m.contains("Friendly Companion su Fell Dragon")).unwrap_or(false));
    // 4j. Adventure subsystem: Tonatiuh stages, sources, other spots, Chasm, artifacts
    let mut tg = tulpa_game();
    tg.state.dice = vec!["Pyro".to_string(), "Cryo".to_string()];
    let _ = tg.adventure_with_spot(Some("Tonatiuh"));
    let ton_ok = tg.state.player_supports.iter().any(|s| s.name == "Tonatiuh" && s.clues == 1)
        && tg.state.dice.iter().filter(|d| *d == "Omni").count() == 1;
    check("Adventure: Tonatiuh staged exp1 converts 1 die to Omni", ton_ok);
    let hand0 = tg.state.hand.len();
    let _ = tg.adventure();
    let exp2_ok = tg.state.player_supports.iter().any(|s| s.name == "Tonatiuh" && s.clues == 2)
        && tg.state.hand.len() == hand0 + 1
        && tg.state.dice.iter().filter(|d| *d == "Omni").count() >= 1;
    check("Adventure: Tonatiuh exp2 converts die + draws 1", exp2_ok);
    for _ in 0..2 { let _ = tg.adventure(); } // exp3, exp4
    let bp = tg.state.characters[tg.state.active].statuses.get("battle_plan").copied().unwrap_or(0);
    check("Adventure: Tonatiuh exp4 grants Battle Plan 2", bp == 2);
    tg.state.enemy_summons.push(crate::engine::Summon { uid: 999, kind: "enemy_toy".into(), name: "Toy Guard".into(), usage: 1, ferocity: 0, extra_dmg: 0, dmg_stacks: 0 });
    for _ in 0..2 { let _ = tg.adventure(); } // exp5, exp6
    let tide_ok = tg.state.player_summons.iter().any(|s| s.kind == "tide_lord" && s.usage == 3)
        && tg.state.enemy_summons.is_empty()
        && !tg.state.player_supports.iter().any(|s| s.name == "Tonatiuh")
        && tg.state.flags.adventure_completed;
    check("Adventure: Tonatiuh exp6 summons Tide Lord, removes enemy summon and completes spot", tide_ok);

    let mut tw = tulpa_game();
    tw.state.dice.clear();
    let hp_before: Vec<i32> = tw.state.characters.iter().map(|c| c.hp).collect();
    let _ = tw.adventure_with_spot(Some("Tower of Ipsissimus"));
    let tower_hit_ok = tw.state.characters[0].hp == hp_before[0] - 1
        && tw.state.characters[1].hp == hp_before[1]
        && tw.state.characters[2].hp == hp_before[2];
    check("Adventure: Tower staged deals 1 Piercing only to active character", tower_hit_ok);
    let _ = tw.adventure();
    check("Adventure: Tower exp2 generates 1 die", tw.state.dice.len() == 1);
    if let Some(s) = tw.state.player_supports.iter_mut().find(|s| s.name == "Tower of Ipsissimus") { s.clues = 4; }
    let _ = tw.adventure();
    let toy_sword = tw.state.hand.iter().any(|e| data.card(&e.id).map(|c| c.name == "Wooden Toy Sword").unwrap_or(false));
    check("Adventure: Tower exp5 creates Wooden Toy Sword", toy_sword);
    if let Some(s) = tw.state.player_supports.iter_mut().find(|s| s.name == "Tower of Ipsissimus") { s.clues = 11; }
    let _ = tw.adventure();
    let reforge = tw.state.hand.iter().any(|e| data.card(&e.id).map(|c| c.name == "Reforge the Holy Blade").unwrap_or(false));
    check("Adventure: Tower exp12 creates Reforge and completes spot", reforge && tw.state.flags.adventure_completed && !tw.state.player_supports.iter().any(|s| s.name == "Tower of Ipsissimus"));

    let mut hg = tulpa_game();
    let _ = hg.adventure_with_spot(Some("Hall of a Thousand Pillars"));
    let first_collectible = hg.state.hand.iter().any(|e| data.card(&e.id).map(|c| c.name.starts_with("Collectible:")).unwrap_or(false));
    hg.state.dice = vec!["Cryo".to_string(); 3];
    hg.state.hand.clear();
    let _ = hg.end_round();
    let collectibles = hg.state.hand.iter().filter(|e| data.card(&e.id).map(|c| c.name.starts_with("Collectible:")).unwrap_or(false)).count();
    check("Adventure: Hall staged and End Phase absorb dice create collectibles", first_collectible && collectibles == 2 && hg.state.dice.len() >= 8);

    let mut dg = tulpa_game();
    let _ = dg.adventure_with_spot(None);
    check("Adventure: unforced default spot is Hall of a Thousand Pillars", dg.state.player_supports.iter().any(|s| s.name == "Hall of a Thousand Pillars"));

    let mut rg = tulpa_game();
    let _ = rg.adventure_with_spot(Some("Hall of a Thousand Pillars"));
    rg.state.hand.clear();
    for c in rg.state.characters.iter_mut() { c.max_hp = 12; }
    if let Some(s) = rg.state.player_supports.iter_mut().find(|s| s.name == "Hall of a Thousand Pillars") { s.clues = 0; }
    if let Some(cid) = data.card_id_by_name("Collectible: Ruin Grader") { rg.state.hand.push(crate::engine::CardInst { id: cid, cr: 0, emp: 0, cond: 0 }); }
    rg.state.dice = vec!["Geo".to_string()];
    let _ = rg.play_card(0, None);
    check("Collectible Ruin Grader: exp0 refills dice to 2 Omni", rg.state.dice.len() == 2 && rg.state.dice.iter().all(|d| d == "Omni"));
    if let Some(s) = rg.state.player_supports.iter_mut().find(|s| s.name == "Hall of a Thousand Pillars") { s.clues = 6; }
    if let Some(cid) = data.card_id_by_name("Collectible: Ruin Grader") { rg.state.hand.push(crate::engine::CardInst { id: cid, cr: 0, emp: 0, cond: 0 }); }
    let r6 = rg.play_card(0, None);
    check("Collectible Ruin Grader: exp6 refills dice to 3 Omni", r6.is_ok() && rg.state.dice.len() == 3 && rg.state.dice.iter().all(|d| d == "Omni"));
    if let Some(s) = rg.state.player_supports.iter_mut().find(|s| s.name == "Hall of a Thousand Pillars") { s.clues = 24; }
    if let Some(cid) = data.card_id_by_name("Collectible: Ruin Grader") { rg.state.hand.push(crate::engine::CardInst { id: cid, cr: 0, emp: 0, cond: 0 }); }
    let r24 = rg.play_card(0, None);
    check("Collectible Ruin Grader: exp24 caps refill at 4 Omni", r24.is_ok() && rg.state.dice.len() == 4 && rg.state.dice.iter().all(|d| d == "Omni"));

    let mut fg2 = tulpa_game();
    let _ = fg2.adventure_with_spot(Some("Hall of a Thousand Pillars"));
    fg2.state.hand.clear();
    fg2.state.deck.clear();
    if let Some(s) = fg2.state.player_supports.iter_mut().find(|s| s.name == "Hall of a Thousand Pillars") { s.clues = 0; }
    if let Some(cid) = data.card_id_by_name("Collectible: Floating Dendro Fungus") { fg2.state.hand.push(crate::engine::CardInst { id: cid, cr: 0, emp: 0, cond: 0 }); }
    fg2.state.dice = vec!["Dendro".to_string()];
    let ff0 = fg2.play_card(0, None);
    let unique2 = fg2.state.hand.len() == 2 && fg2.state.hand[0].id != fg2.state.hand[1].id;
    let events2 = fg2.state.hand.iter().all(|e| data.card(&e.id).map(|c| c.type_line.contains("Event Card")).unwrap_or(false));
    check("Collectible Floating Dendro Fungus: exp0 adds 2 distinct events and draws 2", ff0.is_ok() && unique2 && events2);
    fg2.state.hand.clear();
    if let Some(s) = fg2.state.player_supports.iter_mut().find(|s| s.name == "Hall of a Thousand Pillars") { s.clues = 4; }
    if let Some(cid) = data.card_id_by_name("Collectible: Floating Dendro Fungus") { fg2.state.hand.push(crate::engine::CardInst { id: cid, cr: 0, emp: 0, cond: 0 }); }
    fg2.state.dice = vec!["Dendro".to_string()];
    let ff4 = fg2.play_card(0, None);
    let mut ids3: Vec<String> = fg2.state.hand.iter().map(|e| e.id.clone()).collect();
    ids3.sort(); ids3.dedup();
    check("Collectible Floating Dendro Fungus: exp4 adds and draws 3 distinct events", ff4.is_ok() && fg2.state.hand.len() == 3 && ids3.len() == 3);

    let mut bb = tulpa_game();
    let _ = bb.adventure_with_spot(Some("Hall of a Thousand Pillars"));
    bb.state.hand.clear();
    for c in bb.state.characters.iter_mut() { c.max_hp = 12; }
    bb.state.characters[0].hp = 8;
    bb.state.characters[1].hp = 4;
    bb.state.characters[2].hp = 7;
    if let Some(s) = bb.state.player_supports.iter_mut().find(|s| s.name == "Hall of a Thousand Pillars") { s.clues = 0; }
    if let Some(cid) = data.card_id_by_name("Collectible: Blubberbeast") { bb.state.hand.push(crate::engine::CardInst { id: cid, cr: 0, emp: 0, cond: 0 }); }
    bb.state.dice = vec!["Hydro".to_string()];
    let b0 = bb.play_card(0, None);
    check("Collectible Blubberbeast: exp0 heals most injured alive 2", b0.is_ok() && bb.state.characters[1].hp == 6 && bb.state.characters[0].hp == 8 && bb.state.characters[2].hp == 7);
    bb.state.characters[0].hp = 8;
    bb.state.characters[1].hp = 4;
    bb.state.characters[2].hp = 0;
    if let Some(s) = bb.state.player_supports.iter_mut().find(|s| s.name == "Hall of a Thousand Pillars") { s.clues = 4; }
    if let Some(cid) = data.card_id_by_name("Collectible: Blubberbeast") { bb.state.hand.push(crate::engine::CardInst { id: cid, cr: 0, emp: 0, cond: 0 }); }
    bb.state.dice = vec!["Hydro".to_string()];
    let b4 = bb.play_card(0, None);
    check("Collectible Blubberbeast: exp4 heals alive 3 and never revives KO", b4.is_ok() && bb.state.characters[1].hp == 7 && bb.state.characters[2].hp == 0);

    let mut cg = tulpa_game();
    cg.state.starting_deck_names.clear();
    cg.state.starting_deck_names.insert("Strategize".to_string());
    let deck_before = cg.state.deck.len();
    let _ = cg.adventure_with_spot(Some("The Chasm"));
    check("Adventure: The Chasm staged adds 5 event cards to deck", cg.state.deck.len() == deck_before + 5);
    if let Some(s) = cg.state.player_supports.iter_mut().find(|s| s.name == "The Chasm") { s.clues = 9; }
    let _ = cg.adventure();
    check("Adventure: The Chasm exp10 enables The Chasm in Effect", cg.state.flags.chasm_in_effect && cg.state.player_supports.iter().any(|s| s.name == "The Chasm"));
    cg.state.hand.clear();
    if let Some(cid) = data.card_id_by_name("Changing Shifts") {
        cg.state.hand.push(crate::engine::CardInst { id: cid.clone(), cr: 0, emp: 0, cond: 0 });
        cg.state.hand.push(crate::engine::CardInst { id: cid, cr: 0, emp: 0, cond: 0 });
    }
    let dice_before = cg.state.dice.len();
    let _ = cg.play_card(0, None);
    let after_one = cg.state.flags.chasm_in_effect && cg.state.flags.chasm_noninitial_cards_round == 1;
    let _ = cg.play_card(0, None);
    check("Adventure: Chasm in Effect 2 non-initial cards -> 3 Omni and support disposed", after_one && !cg.state.flags.chasm_in_effect && cg.state.dice.len() == dice_before + 3 && !cg.state.player_supports.iter().any(|s| s.name == "The Chasm"));

    let mut ng = tulpa_game();
    ng.state.dice = vec!["Omni".to_string(); 2];
    if let Some(nid) = data.card_id_by_name("The Narzissenkreuz Adventure") { ng.state.hand.push(crate::engine::CardInst { id: nid, cr: 0, emp: 0, cond: 0 }); }
    let nr = ng.play_card(0, None);
    let spot_name = ng.state.player_supports.iter().find(|s| crate::engine::Game::is_adventure_spot_name(&s.name)).map(|s| s.name.clone());
    check("Adventure source: Narzissenkreuz duplicate faction starts Adventure", nr.is_ok() && spot_name.is_some() && ng.state.player_supports.iter().any(|s| Some(&s.name) == spot_name.as_ref() && s.clues == 1));
    if let Some(mid) = data.card_id_by_name("\"An Adventure Through the Morning Mist\"") {
        ng.state.hand.clear();
        ng.state.hand.push(crate::engine::CardInst { id: mid, cr: 0, emp: 0, cond: 0 });
        let _ = ng.remove_from_hand(0);
    }
    check("Adventure source: Morning Mist discarded from hand advances Adventure", ng.state.player_supports.iter().any(|s| Some(&s.name) == spot_name.as_ref() && s.clues == 2));

    let mut gg = tulpa_game();
    gg.state.player_supports.push(crate::engine::Support { id: "321031".into(), name: "Adventurers' Guild".into(), usage: Some(3), max_usage: Some(3), discount_available: true, clues: 0 });
    let _ = gg.end_round();
    let guild = gg.state.player_supports.iter().find(|s| s.name == "Adventurers' Guild");
    check("Adventure source: Adventurers' Guild End Phase Adventures and loses 1 usage", guild.map(|s| s.usage == Some(2)).unwrap_or(false) && gg.state.player_supports.iter().any(|s| crate::engine::Game::is_adventure_spot_name(&s.name) && s.clues == 1));

    let mut nm = tulpa_game();
    nm.state.characters[0].equipment.artifact = Some("312043".into());
    let lcard = data.card("1614").cloned().unwrap();
    let skill = lcard.skills[0].clone();
    nm.after_skill_used(&lcard, &skill);
    nm.after_skill_used(&lcard, &skill);
    let exp_two = nm.state.player_supports.iter().filter(|s| crate::engine::Game::is_adventure_spot_name(&s.name)).map(|s| s.clues).sum::<i32>();
    nm.after_skill_used(&lcard, &skill);
    let exp_after_three = nm.state.player_supports.iter().filter(|s| crate::engine::Game::is_adventure_spot_name(&s.name)).map(|s| s.clues).sum::<i32>();
    let hp_before_nm = nm.state.enemy.hp;
    let _ = nm.damage_enemy(1, "Hydro", crate::engine::DmgSource::Character { char_idx: 0, normal: false }, crate::engine::DamageOpts::character(false));
    let base_dmg = hp_before_nm - nm.state.enemy.hp;
    nm.state.flags.adventure_completed = true;
    let hp_before_nm2 = nm.state.enemy.hp;
    let _ = nm.damage_enemy(1, "Hydro", crate::engine::DmgSource::Character { char_idx: 0, normal: false }, crate::engine::DamageOpts::character(false));
    let bonus_dmg = hp_before_nm2 - nm.state.enemy.hp;
    check("Nymph's Dream Adventures twice/round and +1 damage after Adventure completed", exp_two == 2 && exp_after_three == 2 && base_dmg == 1 && bonus_dmg == 2);

    // 4k. 7.3/7.2 targeted mechanics: Eye+To the Moon, Netochka, Scions, Power of Research, Calligraphy/Origami
    let mut eg = tulpa_game();
    eg.state.hand.clear();
    eg.state.dice = vec!["Omni".to_string(); 8];
    for nm in ["Dummy A", "Dummy B", "Dummy C"] {
        eg.state.player_supports.push(crate::engine::Support { id: "dummy".into(), name: nm.into(), usage: None, max_usage: None, discount_available: true, clues: 0 });
    }
    let eye_id = data.card_id_by_name("The Eye of Ibni-Belum").unwrap();
    let ttm_id = data.card_id_by_name("To the Moon").unwrap();
    eg.state.deck.clear();
    eg.state.deck.push(crate::engine::CardInst { id: eye_id.clone(), cr: 0, emp: 0, cond: 0 });
    eg.state.hand.push(crate::engine::CardInst { id: ttm_id, cr: 0, emp: 0, cond: 0 });
    let r_ttm = eg.play_card(0, None);
    let eye_entry = eg.state.hand.iter().find(|e| e.id == eye_id).cloned();
    let eye_discount_ok = eye_entry.as_ref().map(|e| e.cr == 3).unwrap_or(false);
    let eye_eff_cost = eye_entry.as_ref().and_then(|e| data.card(&eye_id).map(|c| crate::engine::Game::cost_dice_total(&eg.effective_cost(c, e)))).unwrap_or(99);
    check("To the Moon draws Eye of Ibni-Belum and discounts it by supports count (6->3)", r_ttm.is_ok() && eye_discount_ok && eye_eff_cost == 3);
    let strat_id = data.card_id_by_name("Strategize").unwrap();
    for _ in 0..5 { eg.state.hand.push(crate::engine::CardInst { id: strat_id.clone(), cr: 0, emp: 0, cond: 0 }); }
    let eye_pos = eg.state.hand.iter().position(|e| e.id == eye_id).unwrap();
    let r_eye = eg.play_card(eye_pos, None);
    let cr_cards = eg.state.hand.iter().filter(|e| e.cr == 1).count();
    let eye_on_field = eg.state.player_supports.iter().any(|s| s.name == "The Eye of Ibni-Belum");
    check("Eye of Ibni-Belum grants CR to 4 distinct non-free hand cards on play", r_eye.is_ok() && eye_on_field && cr_cards == 4 && eg.state.hand.len() == 5);
    eg.state.hand.clear();
    for _ in 0..4 { eg.state.hand.push(crate::engine::CardInst { id: strat_id.clone(), cr: 0, emp: 0, cond: 0 }); }
    eg.state.dice.clear();
    let _ = eg.end_round();
    let ep_cr_ok = eg.state.hand.iter().filter(|e| e.cr >= 1).count() >= 4;
    check("Eye of Ibni-Belum grants CR to 4 hand cards again in End Phase", ep_cr_ok);

    let mut nt = tulpa_game();
    nt.state.player_supports.push(crate::engine::Support { id: "322034".into(), name: "Netochka".into(), usage: None, max_usage: None, discount_available: true, clues: 0 });
    nt.state.enemy.aura = Some("Hydro".into());
    let _ = nt.damage_enemy(1, "Geo", crate::engine::DmgSource::Character { char_idx: 0, normal: false }, crate::engine::DamageOpts::character(false));
    let bp1 = nt.state.characters[nt.state.active].statuses.get("battle_plan").copied().unwrap_or(0);
    let nf1 = nt.state.flags.netochka_used_round;
    nt.state.enemy.aura = Some("Hydro".into());
    let _ = nt.damage_enemy(1, "Geo", crate::engine::DmgSource::Character { char_idx: 0, normal: false }, crate::engine::DamageOpts::character(false));
    let bp2 = nt.state.characters[nt.state.active].statuses.get("battle_plan").copied().unwrap_or(0);
    check("Netochka grants Battle Plan once per round on Lunar reaction", bp1 == 1 && nf1 && bp2 == 1 && nt.state.flags.lunar_reactions >= 2);

    let mut sc = tulpa_game();
    sc.state.hand.clear();
    sc.state.dice = vec!["Omni".to_string(); 4];
    sc.state.starting_deck_names.clear();
    sc.state.starting_deck_names.insert("Strategize".to_string());
    sc.state.player_supports.push(crate::engine::Support { id: "321024".into(), name: "\"Scions of the Canopy\"".into(), usage: None, max_usage: None, discount_available: true, clues: 1 });
    let fcomp_id = data.card_id_by_name("Friendly Companion").unwrap();
    sc.state.hand.push(crate::engine::CardInst { id: fcomp_id, cr: 0, emp: 0, cond: 0 });
    sc.add_summon("toyguard", "Toy Guard", 2);
    let r_sc = sc.play_card(0, None);
    check("Scions of the Canopy generates a die on non-initial cost>=Daredevil card and increments count", r_sc.is_ok() && sc.state.player_supports[0].clues == 2 && sc.state.dice.len() == 4);

    let mut pr = tulpa_game();
    pr.state.hand.clear();
    pr.state.dice = vec!["Omni".to_string(); 8];
    let pri_id = data.card_id_by_name("The Power of Research").unwrap();
    pr.state.hand.push(crate::engine::CardInst { id: pri_id, cr: 0, emp: 0, cond: 0 });
    let r_pr1 = pr.play_card(0, None);
    let uses_after_play = pr.state.flags.power_of_research_uses;
    let cd3_id = data.card_id_by_name("Countdown to the Show: 3").unwrap();
    pr.state.hand.push(crate::engine::CardInst { id: cd3_id.clone(), cr: 0, emp: 0, cond: 0 });
    let r_pr2 = pr.play_card(0, None);
    let uses_after_hi = pr.state.flags.power_of_research_uses;
    check("The Power of Research gives 3 uses and triggers on card cost>=3", r_pr1.is_ok() && r_pr2.is_ok() && uses_after_play == 3 && uses_after_hi == 2);
    // Power of Research + Sing Your Heart Out: cost3 card triggers Research, draws2, next2 switches free
    let mut sr = tulpa_game();
    sr.state.hand.clear();
    sr.state.dice = vec!["Omni".to_string(); 8];
    let pri2_id = data.card_id_by_name("The Power of Research").unwrap();
    sr.state.hand.push(crate::engine::CardInst { id: pri2_id, cr: 0, emp: 0, cond: 0 });
    let _ = sr.play_card(0, None);
    let sing_id = data.card_id_by_name("Sing Your Heart Out").unwrap();
    sr.state.hand.push(crate::engine::CardInst { id: sing_id.clone(), cr: 0, emp: 0, cond: 0 });
    let hand_before_sing = sr.state.hand.len();
    let r_sing = sr.play_card(0, None);
    let sing_ok = r_sing.is_ok() && sr.state.flags.power_of_research_uses == 2
        && sr.state.flags.sing_used_round && sr.state.efficient_switch == 2
        && sr.state.hand.len() == hand_before_sing - 1 + 2
        && sr.state.dice.len() == 8 - 1 - 3 + 1; // Research cost1, Sing cost3, Research refund1
    check("Sing Your Heart Out cost3 triggers Power of Research, draws 2 and grants 2 free switches", sing_ok);
    let active_before = sr.state.active;
    let target = (active_before + 1) % sr.state.characters.len();
    let r_sw = sr.choose_active(target);
    let r_sw2 = sr.choose_active(active_before);
    check("Sing Your Heart Out free switches consume the 2 Efficient Switch stacks", r_sw.is_ok() && r_sw2.is_ok() && sr.state.efficient_switch == 0);
    sr.state.hand.clear();
    sr.state.hand.push(crate::engine::CardInst { id: sing_id, cr: 0, emp: 0, cond: 0 });
    sr.state.dice = vec!["Omni".to_string(); 3];
    let r_sing2 = sr.play_card(0, None);
    check("Sing Your Heart Out Satiated blocks a second copy in the same round", r_sing2.is_err());

    let mut ct = tulpa_game();
    ct.state.hand.clear();
    ct.state.dice = vec!["Omni".to_string(); 8];
    let tav_id = data.card_id_by_name("Calligraphy Tavern").unwrap();
    ct.state.hand.push(crate::engine::CardInst { id: tav_id, cr: 0, emp: 0, cond: 0 });
    let r_tav = ct.play_card(0, None);
    let tav_usage = ct.state.player_supports.iter().find(|s| s.name == "Calligraphy Tavern").and_then(|s| s.usage);
    let has_origami = ct.state.hand.iter().any(|e| data.card(&e.id).map(|c| matches!(c.name.as_str(), "Origami Flying Squirrel" | "Pop-Up Paper Frog" | "Origami Hamster")).unwrap_or(false));
    check("Calligraphy Tavern enters with usage3 and creates a random origami card in hand", r_tav.is_ok() && tav_usage == Some(3) && has_origami);
    ct.state.hand.clear();
    ct.state.dice = vec!["Omni".to_string(); 8];
    for nm in ["Origami Flying Squirrel", "Pop-Up Paper Frog", "Origami Hamster"] {
        let id = data.card_id_by_name(nm).unwrap();
        ct.state.hand.push(crate::engine::CardInst { id, cr: 0, emp: 0, cond: 0 });
    }
    for _ in 0..3 {
        if let Some(pos) = ct.state.hand.iter().position(|e| data.card(&e.id).map(|c| matches!(c.name.as_str(), "Origami Flying Squirrel" | "Pop-Up Paper Frog" | "Origami Hamster")).unwrap_or(false)) {
            let _ = ct.play_card(pos, None);
        }
    }
    let summons_ok = ct.state.player_summons.iter().any(|s| s.kind == "origami_squirrel" && s.usage == 2)
        && ct.state.player_summons.iter().any(|s| s.kind == "paper_frog" && s.usage == 2)
        && ct.state.player_summons.iter().any(|s| s.kind == "origami_hamster" && s.usage == 1);
    check("Origami tokens summon Squirrel/Frog/Hamster with usages 2/2/1", summons_ok);
    ct.state.hand.clear();
    let deck_before_frog = ct.state.deck.len();
    if let Some(frog) = ct.state.player_summons.iter().find(|s| s.kind == "paper_frog").map(|s| s.uid) {
        let mut fo = vec![];
        ct.trigger_summon_uid(frog, &mut fo);
        check("Pop-Up Paper Frog End Phase draws 1", ct.state.hand.len() == 1 && deck_before_frog >= 1);
    }
    let sq_uid = ct.state.player_summons.iter().find(|s| s.kind == "origami_squirrel").map(|s| s.uid).unwrap();
    let eff_before = ct.state.efficient_switch;
    let mut so = vec![];
    ct.trigger_summon_uid(sq_uid, &mut so);
    check("Origami Flying Squirrel End Phase gains 1 Efficient Switch", ct.state.efficient_switch == eff_before + 1);

    let mut ct2 = tulpa_game();
    ct2.state.hand.clear();
    ct2.state.dice.clear();
    ct2.add_summon("toyguard", "Toy Guard", 2);
    ct2.state.player_supports.push(crate::engine::Support { id: "321029".into(), name: "Calligraphy Tavern".into(), usage: Some(3), max_usage: Some(3), discount_available: true, clues: 0 });
    let hp_before_tav = ct2.state.enemy.hp;
    let _ = ct2.end_round();
    let tav_after = ct2.state.player_supports.iter().find(|s| s.name == "Calligraphy Tavern").and_then(|s| s.usage);
    let toy_after = ct2.state.player_summons.iter().find(|s| s.kind == "toyguard").map(|s| s.usage).unwrap_or(0);
    check("Calligraphy Tavern triggers a Simulanka summon End Phase on declareEnd (usage-1, toy consumed+dealt)", tav_after == Some(2) && toy_after == 0 && ct2.state.enemy.hp <= hp_before_tav - 2);

    // 4k2. Ultimate Surfing Buddy! legality + deterministic trigger with 1 friendly + 1 enemy summon
    let mut us = tulpa_game();
    us.state.hand.clear();
    us.state.dice.clear();
    let us_id = data.card_id_by_name("Ultimate Surfing Buddy!").unwrap();
    us.state.hand.push(crate::engine::CardInst { id: us_id.clone(), cr: 0, emp: 0, cond: 0 });
    let us_blocked = us.play_card(0, None).is_err();
    us.add_summon("toyguard", "Toy Guard", 2);
    us.add_enemy_summon("enemy_toy", "Toy Guard", 2);
    let us_hp_before = us.state.characters[us.state.active].hp;
    let us_play = us.play_card(0, None);
    let us_player_usage = us.state.player_summons.iter().find(|s| s.kind == "toyguard").map(|s| s.usage).unwrap_or(0);
    let us_enemy_usage = us.state.enemy_summons.iter().find(|s| s.kind == "enemy_toy").map(|s| s.usage).unwrap_or(0);
    check("Ultimate Surfing Buddy! blocked with <2 summons; with 1 friendly +1 enemy triggers both End Phase effects", us_blocked && us_play.is_ok() && us_player_usage == 1 && us_enemy_usage == 1 && us.state.characters[us.state.active].hp == us_hp_before - 1);

    // 4l. Foods (Northern Smoked Chicken / Minty Meat Rolls), Flickering Four-Leaf Sigil, Golden Wolflord
    let mut fn_game = tulpa_game();
    fn_game.state.hand.clear();
    fn_game.state.dice = vec!["Omni".to_string(); 3];
    let nsc_id = data.card_id_by_name("Northern Smoked Chicken").unwrap();
    fn_game.state.hand.push(crate::engine::CardInst { id: nsc_id.clone(), cr: 0, emp: 0, cond: 0 });
    let r_nsc = fn_game.play_card(0, Some(0));
    let linnea_card = data.card("1614").cloned().unwrap();
    let normal_idx = linnea_card.skills.iter().position(|s| s.kind.contains("Normal Attack")).unwrap();
    let base_normal_cost = crate::engine::Game::cost_dice_total(&linnea_card.skills[normal_idx].cost);
    let discounted_cost = crate::engine::Game::cost_dice_total(&fn_game.compute_skill_cost(&linnea_card.skills[normal_idx], &linnea_card).cost);
    let r_na = fn_game.use_skill(normal_idx);
    check("Northern Smoked Chicken (0 cost) discounts next Normal Attack by 1 unaligned and is consumed", r_nsc.is_ok() && discounted_cost == base_normal_cost - 1 && r_na.is_ok() && !fn_game.state.characters[0].statuses.contains_key("northern_smoked_chicken"));
    let mut mmr_game = tulpa_game();
    mmr_game.state.hand.clear();
    mmr_game.state.dice = vec!["Omni".to_string(); 6];
    let mmr_id = data.card_id_by_name("Minty Meat Rolls").unwrap();
    mmr_game.state.hand.push(crate::engine::CardInst { id: mmr_id, cr: 0, emp: 0, cond: 0 });
    let r_mmr = mmr_game.play_card(0, Some(0));
    let mmr_cost = crate::engine::Game::cost_dice_total(&mmr_game.compute_skill_cost(&linnea_card.skills[normal_idx], &linnea_card).cost);
    let r_na2 = mmr_game.use_skill(normal_idx);
    let mmr_uses = mmr_game.state.characters[0].statuses.get("minty_meat_rolls").copied().unwrap_or(0);
    check("Minty Meat Rolls discounts Normal Attack by 1 unaligned for 3 uses this round", r_mmr.is_ok() && mmr_cost == base_normal_cost - 1 && r_na2.is_ok() && mmr_uses == 2);
    // Satiated blocks second food on the same character in the same round
    let mut sat_game = tulpa_game();
    sat_game.state.hand.clear();
    sat_game.state.dice = vec!["Omni".to_string(); 6];
    let nsc2 = data.card_id_by_name("Northern Smoked Chicken").unwrap();
    let mmr2 = data.card_id_by_name("Minty Meat Rolls").unwrap();
    sat_game.state.hand.push(crate::engine::CardInst { id: nsc2, cr: 0, emp: 0, cond: 0 });
    let _ = sat_game.play_card(0, Some(0));
    sat_game.state.hand.push(crate::engine::CardInst { id: mmr2, cr: 0, emp: 0, cond: 0 });
    let r_sat = sat_game.play_card(0, Some(0));
    check("Food Satiated blocks a second food on the same character in one round", r_sat.is_err());

    let mut sig_game = tulpa_game();
    sig_game.state.hand.clear();
    sig_game.state.dice = vec!["Omni".to_string(); 4];
    let _ = sig_game.choose_active(1);
    let sig_id = data.card_id_by_name("Flickering Four-Leaf Sigil").unwrap();
    sig_game.state.hand.push(crate::engine::CardInst { id: sig_id, cr: 0, emp: 0, cond: 0 });
    let r_sig = sig_game.play_card(0, Some(0));
    let sig_attached = sig_game.state.characters[0].statuses.get("four_leaf_sigil").copied().unwrap_or(0) > 0;
    let active_before_end = sig_game.state.active;
    sig_game.state.dice.clear();
    let _ = sig_game.end_round();
    check("Flickering Four-Leaf Sigil triggers End Phase switch to attached character", r_sig.is_ok() && sig_attached && active_before_end == 1 && sig_game.state.active == 0);

    let mut wg = crate::engine::Game::new(data.clone(), DeckDef {
        name: "Wolflord self-test".into(),
        characters: vec!["2603".into(), "1614".into(), "1211".into()],
        cards: std::iter::repeat("332004".to_string()).take(30).collect(),
    });
    wg.set_log_enabled(false);
    let _ = wg.confirm_mulligan(&[]);
    wg.state.phase = Phase::Action;
    wg.state.hand.clear();
    wg.state.dice = vec!["Geo".to_string(); 3];
    let wcard = data.card("2603").cloned().unwrap();
    let how_idx = wcard.skills.iter().position(|s| s.name == "Howling Riftcall").unwrap();
    let hp_w0 = wg.state.enemy.hp;
    let r_how = wg.use_skill(how_idx);
    let skull_ok = wg.state.player_summons.iter().any(|s| s.kind == "rifthound_skull" && s.usage == 2);
    check("Golden Wolflord Howling Riftcall: 2 Geo, +2 Golden Corrosion, summons Rifthound Skull usage2", r_how.is_ok() && hp_w0 - wg.state.enemy.hp == 2 && wg.state.flags.golden_corrosion == 2 && skull_ok);
    // Talent Beastly Corrosion: immediate Howling Riftcall, cap5, active corrosion works in End Phase
    wg.state.hand.clear();
    wg.state.dice = vec!["Geo".to_string(); 4];
    let bc_id = data.card_id_by_name("Beastly Corrosion").unwrap();
    wg.state.hand.push(crate::engine::CardInst { id: bc_id, cr: 0, emp: 0, cond: 0 });
    let hp_w1 = wg.state.enemy.hp;
    let r_bc = wg.play_card(0, Some(0));
    let talent_ok = wg.state.characters[0].equipment.talent.iter().any(|id| data.card(id).map(|c| c.name == "Beastly Corrosion").unwrap_or(false));
    check("Beastly Corrosion equip triggers Howling Riftcall and raises Golden Corrosion cap to 5", r_bc.is_ok() && talent_ok && hp_w1 - wg.state.enemy.hp == 2 && wg.state.flags.golden_corrosion == 4);
    let hp_w2 = wg.state.enemy.hp;
    wg.state.dice.clear();
    let _ = wg.end_round();
    // End Phase: Rifthound Skull 1 Geo + corrosion +1 -> cap5, then Golden Corrosion deals 5 Piercing and decrements to4
    // Team includes Linnea: Rifthound Skull gets Summon DMG Increase +1 (2 Geo total) + Golden Corrosion 5 Piercing = 7
    check("Beastly Corrosion: End Phase Rifthound (+Linnea summon +1) adds corrosion then Golden Corrosion deals stacks Piercing", hp_w2 - wg.state.enemy.hp == 7 && wg.state.flags.golden_corrosion == 4);

    // 4b. Moonsign: CR only targets hand cards with >=1 elemental die cost
    {
        let mut mg = crate::engine::Game::new(data.clone(), data.decks[0].clone());
        mg.set_log_enabled(false);
        mg.state.phase = Phase::Action;
        mg.state.dice.clear();
        let id_ms = data.card_id_by_name("Moonsign: Ascendant Gleam").unwrap();
        let id_ct = data.card_id_by_name("Cleaning Time").unwrap();
        let id_tm = data.card_id_by_name("To the Moon").unwrap();
        mg.state.hand = vec![
            crate::engine::CardInst { id: id_ms, cr: 0, emp: 0, cond: 0 },
            crate::engine::CardInst { id: id_ct.clone(), cr: 0, emp: 0, cond: 0 },
            crate::engine::CardInst { id: id_tm.clone(), cr: 0, emp: 0, cond: 0 },
        ];
        let r_ms = mg.play_card(0, None);
        let ct_cr = mg.state.hand.iter().find(|e| e.id == id_ct).map(|e| e.cr).unwrap_or(-1);
        let tm_cr = mg.state.hand.iter().find(|e| e.id == id_tm).map(|e| e.cr).unwrap_or(-1);
        check("Moonsign CR skips 0-cost cards and hits a card with >=1 die cost", r_ms.is_ok() && ct_cr == 0 && tm_cr == 1);
    }
    // 4m. Deck 8 / 19 mechanics audit tests (descriptions read from gts-data)
    let mk_game = |chars: Vec<&str>| -> crate::engine::Game {
        let cards: Vec<String> = std::iter::repeat("332004".to_string()).take(30).collect();
        let mut g = crate::engine::Game::new(data.clone(), DeckDef {
            name: "mechanics self-test".into(),
            characters: chars.into_iter().map(|s| s.to_string()).collect(),
            cards,
        });
        g.set_log_enabled(false);
        g.state.phase = Phase::Action;
        g.state.round = 1;
        g.state.active = 0;
        g.state.hand.clear();
        g.reset_round_flags();
        g
    };
    let ph = |g: &mut crate::engine::Game, name: &str| {
        let id = data.card_id_by_name(name).unwrap_or_else(|| panic!("card name missing: {name}"));
        g.state.hand.push(crate::engine::CardInst { id, cr: 0, emp: 0, cond: 0 });
        g.state.hand.len() - 1
    };
    let idx_card = |g: &crate::engine::Game, name: &str| -> Option<usize> {
        g.state.hand.iter().position(|e| data.card(&e.id).map(|c| c.name == name).unwrap_or(false))
    };

    // Token costs and action tags from gts-data
    if let Some(a) = data.card_by_name("Aedon") {
        check("Aedon token is 2 Matching dice + Combat Action", a.cost.len() == 1 && a.cost[0].kind == "same" && a.cost[0].count == 2 && a.tags.iter().any(|t| t == "Combat Action"));
    } else { check("Aedon token is 2 Matching dice + Combat Action", false); }
    if let Some(mh) = data.card_by_name("Moondrift Harmony") {
        check("Moondrift Harmony token costs 2 Geo", mh.cost.len() == 1 && mh.cost[0].kind == "geo" && mh.cost[0].count == 2);
    } else { check("Moondrift Harmony token costs 2 Geo", false); }
    if let Some(we) = data.card_by_name("Windbound Execution") {
        check("Windbound Execution event token exists with 2 Matching cost", we.kind == "action" && we.cost.len() == 1 && we.cost[0].kind == "same" && we.cost[0].count == 2);
    } else { check("Windbound Execution event token exists with 2 Matching cost", false); }
    if let Some(vk) = data.card("1517") {
        check("Varka has prepared skills Four Winds' Ascension / Azure Devour", vk.skills.iter().any(|s| s.name == "Four Winds' Ascension" && s.kind == "Prepared") && vk.skills.iter().any(|s| s.name == "Azure Devour" && s.kind == "Prepared"));
    }

    // Draw pile does not reshuffle discard pile; filtered draws are random from pile only
    {
        let mut dg = mk_game(vec!["1517", "1413", "1217"]);
        dg.state.deck.clear();
        dg.state.discard.push(crate::engine::CardInst { id: "332004".into(), cr: 0, emp: 0, cond: 0 });
        let drawn_empty = dg.draw_entries(1, None);
        let no_reshuffle = drawn_empty.is_empty() && dg.state.discard.len() == 1;
        let drawn_tag_empty = dg.draw_entries(1, Some(|c: &crate::model::CardDef| c.tags.iter().any(|t| t == "Talent")));
        check("Draw pile never reshuffles discard; empty draws nothing", no_reshuffle && drawn_tag_empty.is_empty() && dg.state.discard.len() == 1);
    }

    // Varka: Windbound Execution, Sturm und Drang, infusion priority, Sturm creates event, talent bonuses, prepared skills
    {
        let mut vg = mk_game(vec!["1517", "1413", "1217"]);
        vg.state.dice = vec!["Anemo".to_string(); 8];
        let vcard = data.card("1517").unwrap();
        let sk_wind = vcard.skills.iter().position(|s| s.name == "Windbound Execution").unwrap();
        let sk_na = vcard.skills.iter().position(|s| s.name == "Favonius Bladework: Dancing Radiance").unwrap();
        let sk_fw = vcard.skills.iter().position(|s| s.name == "Four Winds' Ascension").unwrap();
        let sk_az = vcard.skills.iter().position(|s| s.name == "Azure Devour").unwrap();
        let hp0 = vg.state.enemy.hp;
        let r = vg.use_skill(sk_wind);
        let infusion_hydro = vg.state.characters[0].statuses.get("varka_infusion_hydro").copied().unwrap_or(0) == 2;
        check("Varka Windbound Execution: 1 Anemo, Sturm und Drang, Hydro infusion (priority Hydro > Electro)",
            r.is_ok() && vg.state.enemy.hp == hp0 - 1 && vg.state.characters[0].statuses.get("sturm_und_drang").copied().unwrap_or(0) == 2
            && infusion_hydro && vg.state.characters[0].statuses.get("varka_infusion_electro").copied().unwrap_or(0) == 0);
        // prepared skill blocked before preparation
        check("Varka prepared skill blocked until prepared", vg.use_skill(sk_fw).is_err() && vg.use_skill(sk_az).is_err());
        // Two Normal Attacks: infusion Hydro converts physical, Sturm deals 1 Anemo each, 2nd creates Windbound Execution
        vg.state.enemy.aura = None;
        vg.state.dice = vec!["Anemo".to_string(); 8];
        let hp1 = vg.state.enemy.hp;
        let r1 = vg.use_skill(sk_na);
        let hp_loss1 = hp1 - vg.state.enemy.hp;
        vg.state.dice = vec!["Anemo".to_string(); 8];
        let r2 = vg.use_skill(sk_na);
        let hp_loss2 = hp1 - vg.state.enemy.hp - hp_loss1;
        let got_wind_event = idx_card(&vg, "Windbound Execution").is_some();
        let count_reset = vg.state.characters[0].statuses.get("sturm_na_count").copied().unwrap_or(0) == 0;
        check("Varka NA: Hydro infusion + Sturm 1 Anemo; 2 NAs create Windbound Execution and reset count",
            r1.is_ok() && r2.is_ok() && hp_loss1 == 3 && hp_loss2 == 3 && got_wind_event && count_reset);
        // Windbound Execution event chooses Azure Devour vs Electro aura when Columbina is in team
        vg.state.hand.clear();
        ph(&mut vg, "Windbound Execution");
        vg.state.dice = vec!["Electro".to_string(), "Electro".to_string()];
        vg.state.enemy.aura = Some("Electro".into());
        let r = vg.play_card(0, None);
        check("Windbound Execution event (2 same dice) selects Azure Devour on Electro aura with Columbina",
            r.is_ok() && vg.state.dice.is_empty() && vg.state.characters[0].statuses.get("azure_devour_effect").copied().unwrap_or(0) == 1);
        // End round -> start next Action Phase: remove 1 die, switch to Varka, apply infusion + prepare 2 Azure Devour
        let _ = vg.end_round();
        let dice_ok = vg.state.dice.len() == 7;
        let prep_ok = vg.state.characters[0].statuses.get("varka_prep_azure").copied().unwrap_or(0) == 2
            && vg.state.characters[0].statuses.get("azure_devour_effect").copied().unwrap_or(0) == 0
            && vg.state.characters[0].statuses.get("varka_infusion_hydro").copied().unwrap_or(0) == 2;
        let en0 = vg.state.characters[0].energy;
        vg.state.enemy.aura = None;
        vg.state.enemy.hp = 100;
        let r1 = vg.use_skill(sk_az);
        let r2 = vg.use_skill(sk_az);
        let r3 = vg.use_skill(sk_az);
        check("Varka Azure Devour: 2 uses, 2 Hydro DMG each, no energy, no Sturm events, then consumed",
            r1.is_ok() && r2.is_ok() && r3.is_err() && vg.state.enemy.hp == 96 && vg.state.characters[0].energy == en0
            && vg.state.characters[0].statuses.get("varka_prep_azure").copied().unwrap_or(0) == 0
            && vg.state.characters[0].statuses.get("sturm_na_count").copied().unwrap_or(0) == 0);
    }
    {
        let mut vg = mk_game(vec!["1517", "1413", "1217"]);
        let _ = vg.apply_windbound_execution_choice(0, false);
        let _ = vg.end_round();
        let prep_fw = vg.state.characters[0].statuses.get("varka_prep_four_winds").copied().unwrap_or(0) == 1;
        let dice7 = vg.state.dice.len() == 7;
        let sk_fw = data.card("1517").unwrap().skills.iter().position(|s| s.name == "Four Winds' Ascension").unwrap();
        let en0 = vg.state.characters[0].energy;
        let hp0 = vg.state.enemy.hp;
        let r = vg.use_skill(sk_fw);
        check("Varka Four Winds' Ascension prepared: 6 Anemo, no energy/events, consumed",
            prep_fw && dice7 && r.is_ok() && hp0 - vg.state.enemy.hp == 6 && vg.state.characters[0].energy == en0
            && vg.state.characters[0].statuses.get("varka_prep_four_winds").copied().unwrap_or(0) == 0);
        // official Prepare Skill lock: while a prepared skill is ready, only that skill may be used
        vg.state.characters[0].statuses.insert("varka_prep_four_winds".into(), 1);
        vg.state.dice = vec!["Omni".to_string(); 2];
        let sw_blocked = vg.choose_active(1).is_err();
        ph(&mut vg, "Strategize");
        let play_blocked = vg.play_card(vg.state.hand.len() - 1, None).is_err();
        let tune_blocked = vg.elemental_tuning(0, 0).is_err();
        let end_blocked = vg.end_round().is_err();
        let vk_na = data.card("1517").unwrap().skills.iter().position(|s| s.name == "Favonius Bladework: Dancing Radiance").unwrap();
        let other_skill_blocked = vg.use_skill(vk_na).is_err();
        check("Varka prepared skill locks other actions (switch/play/tune/end/other skills)", sw_blocked && play_blocked && tune_blocked && end_blocked && other_skill_blocked);
    }
    {
        // For None May Take... immediate Windbound Execution, Swirl trigger -> next Anemo & matching element +1
        let mut vt = mk_game(vec!["1517", "1413", "1217"]);
        vt.state.dice = vec!["Anemo".to_string(); 4];
        ph(&mut vt, "\"For None May Take From Us Our Freedom of Song\"");
        vt.state.enemy.aura = Some("Electro".into());
        let hp0 = vt.state.enemy.hp;
        let r = vt.play_card(0, Some(0));
        let swirl_ok = vt.state.enemy.aura.is_none(); // Swirl Electro consumed the Electro aura
        let bonuses = vt.state.characters[0].statuses.get("varka_next_anemo").copied().unwrap_or(0) == 1
            && vt.state.characters[0].statuses.get("varka_next_electro").copied().unwrap_or(0) == 1;
        let hp1 = vt.state.enemy.hp;
        vt.damage_enemy(1, "Electro", crate::engine::DmgSource::Effect, crate::engine::DamageOpts::effect());
        let electro_boosted = hp1 - vt.state.enemy.hp == 2;
        let hp2 = vt.state.enemy.hp;
        vt.damage_enemy(1, "Anemo", crate::engine::DmgSource::Effect, crate::engine::DamageOpts::effect());
        let anemo_boosted = hp2 - vt.state.enemy.hp == 2;
        let consumed = vt.state.characters[0].statuses.get("varka_next_anemo").copied().unwrap_or(0) == 0
            && vt.state.characters[0].statuses.get("varka_next_electro").copied().unwrap_or(0) == 0;
        check("For None May Take: immediate Windbound Execution + Swirl sets next Anemo/matching +1 and consumes",
            r.is_ok() && vt.state.enemy.hp > 0 && swirl_ok && bonuses && electro_boosted && anemo_boosted && consumed
            && hp0 - hp1 == 1);
    }

    // Sethos: non-damage Electro application reactions & Lunar-Charged; Thunder Convergence after-use order; Black Kite; Twilight
    {
        let mut sg = mk_game(vec!["1413", "1517", "1217"]);
        sg.state.enemy.aura = Some("Hydro".into());
        sg.state.dice = vec!["Electro".to_string(); 2];
        let sk_ancient = data.card("1413").unwrap().skills.iter().position(|s| s.name == "Ancient Rite: The Thundering Sands").unwrap();
        let hp0 = sg.state.enemy.hp;
        let r = sg.use_skill(sk_ancient);
        let th = sg.state.player_summons.iter().find(|s| s.kind == "thundercloud").cloned();
        let cond_req = sg.state.pending_conductive.iter().copied().sum::<i32>();
        check("Sethos Ancient Rite on Hydro aura: Lunar-Charged (Thundercloud dmg2) + Gravity Interference Electro reapplies Electro",
            r.is_ok() && hp0 - sg.state.enemy.hp == 1 && sg.state.enemy.aura.as_deref() == Some("Electro")
            && th.map(|t| t.usage == 1 && t.extra_dmg == 2).unwrap_or(false) && cond_req == 1
            && sg.state.flags.lunar_reactions == 1 && sg.state.active == 1);
    }
    {
        let mut sg = mk_game(vec!["1413", "1517", "1217"]);
        sg.state.dice = vec!["Electro".to_string(); 2];
        let sk_ancient = data.card("1413").unwrap().skills.iter().position(|s| s.name == "Ancient Rite: The Thundering Sands").unwrap();
        let r = sg.use_skill(sk_ancient);
        check("Sethos Ancient Rite on no aura: applies Electro, switches next, attaches Thunder Convergence; no reaction",
            r.is_ok() && sg.state.enemy.aura.as_deref() == Some("Electro") && sg.state.active == 1
            && sg.state.characters[0].statuses.get("thunder_convergence").copied().unwrap_or(0) == 1
            && sg.state.player_summons.is_empty() && sg.state.flags.lunar_reactions == 0);
        // Now Sethos active with Thunder Convergence + Twilight; NA triggers Lunar-Charged. That same NA's Black Kite must
        // consume the pre-existing Energy BEFORE Thunder Convergence's post-skill +1 Energy.
        sg.state.active = 0;
        sg.state.enemy.aura = Some("Hydro".into());
        sg.state.enemy.hp = 100;
        sg.state.characters[0].energy = 1;
        sg.state.characters[0].statuses.insert("twilight_meditation".into(), 1);
        sg.state.dice = vec!["Electro".to_string(), "Electro".to_string(), "Electro".to_string()];
        let sk_na = data.card("1413").unwrap().skills.iter().position(|s| s.name == "Royal Reed Archery").unwrap();
        let card = data.card("1413").unwrap().clone();
        let cost = crate::model::cost_text(&sg.compute_skill_cost(&card.skills[sk_na], &card).cost);
        let r = sg.use_skill(sk_na);
        // 3 Electro (2+Twilight) + Gravity 1 + Twilight piercing 1 + Black Kite (1 Energy +1 = 2) = 7
        check("Sethos NA Twilight+Black Kite+Thunder Convergence ordering and costs",
            r.is_ok() && cost == "1 Electro + 1 Unaligned" && sg.state.enemy.hp == 93
            && sg.state.characters[0].energy == 1
            && sg.state.characters[0].statuses.get("thunder_convergence").copied().unwrap_or(0) == 0);
        sg.state.characters[0].energy = 0;
        sg.state.dice = vec!["Electro".to_string(), "Electro".to_string()];
        let _ = sg.use_skill(sk_na);
        check("Sethos Normal Attacks do not generate Energy (Black Kite consumes it)", sg.state.characters[0].energy == 0);
    }

    // Columbina: Lunar-Charged has no +1 reaction bonus; Lunar Domain +2 / 3-cost-reduction / 3 Moondrift / Thundercloud dmg3;
    // Moonlit Melancholy creates domain before its damage; Gravity Ripple refreshes (not stacks); Moondew top of deck.
    {
        let mut cg = mk_game(vec!["1217", "1413", "1517"]);
        cg.state.characters[0].energy = 3;
        cg.state.dice = vec!["Hydro".to_string(); 3];
        cg.state.enemy.aura = Some("Electro".into());
        let sk_burst = data.card("1217").unwrap().skills.iter().position(|s| s.name == "Moonlit Melancholy").unwrap();
        let hp0 = cg.state.enemy.hp;
        let r = cg.use_skill(sk_burst);
        let th = cg.state.player_summons.iter().find(|s| s.kind == "thundercloud").cloned();
        let dom_usage = cg.state.player_effects.iter().find(|e| e.kind == "lunar_domain").map(|e| e.usage).unwrap_or(0);
        let reqs: Vec<i32> = cg.state.pending_conductive.clone();
        check("Moonlit Melancholy: creates Lunar Domain first (+2 on same-hit Lunar-Charged), Thundercloud dmg3, Gravity 1",
            r.is_ok() && hp0 - cg.state.enemy.hp == 6 && dom_usage == 2
            && th.map(|t| t.extra_dmg == 3).unwrap_or(false)
            && reqs == vec![1, 3] && cg.state.enemy.aura.as_deref() == Some("Electro"));
        // Lunar Domain expires after its remaining 1 reaction; its +2 still applies to that reaction.
        cg.state.player_effects.iter_mut().find(|e| e.kind == "lunar_domain").unwrap().usage = 1;
        cg.state.gravity_interference_used = true;
        let hp1 = cg.state.enemy.hp;
        cg.damage_enemy(1, "Hydro", crate::engine::DmgSource::Character { char_idx: 0, normal: true }, crate::engine::DamageOpts::character(true));
        check("Lunar Domain last usage: +2 still applies then domain expires",
            hp1 - cg.state.enemy.hp == 3 && !cg.state.player_effects.iter().any(|e| e.kind == "lunar_domain"));
    }
    {
        let mut cg = mk_game(vec!["1217", "1413", "1517"]);
        cg.state.dice = vec!["Hydro".to_string(); 6];
        cg.state.enemy.aura = Some("Electro".into());
        let sk_e = data.card("1217").unwrap().skills.iter().position(|s| s.name == "Eternal Tides").unwrap();
        let th_hp0 = cg.state.enemy.hp;
        let r1 = cg.use_skill(sk_e);
        let after1 = th_hp0 - cg.state.enemy.hp;
        let th1 = cg.state.player_summons.iter().find(|s| s.kind == "thundercloud").map(|s| s.extra_dmg).unwrap_or(0);
        let ripple1 = cg.state.player_effects.iter().filter(|e| e.kind == "gravity").map(|e| e.usage).sum::<i32>();
        let r2 = cg.use_skill(sk_e);
        let after2 = th_hp0 - cg.state.enemy.hp;
        let ripple2 = cg.state.player_effects.iter().filter(|e| e.kind == "gravity").map(|e| e.usage).sum::<i32>();
        check("Lunar-Charged no +1 bonus; Gravity Interference once/round; Gravity Ripple refreshes max2",
            r1.is_ok() && r2.is_ok() && after1 == 2 && after2 == 3 && th1 == 2 && ripple1 == 2 && ripple2 == 2);
    }
    {
        let mut cg = mk_game(vec!["1217", "1413", "1517"]);
        cg.state.flags.lunar_reactions = 4;
        cg.state.gravity_interference_ready = true;
        cg.state.gravity_interference_used = false;
        let cr_id = data.card_id_by_name("Strategize").unwrap();
        cg.state.hand.push(crate::engine::CardInst { id: cr_id, cr: 1, emp: 0, cond: 0 });
        cg.state.dice = vec!["Hydro".to_string(); 3];
        cg.state.enemy.aura = None;
        let hp0 = cg.state.enemy.hp;
        let sk_n = data.card("1217").unwrap().skills.iter().position(|s| s.name == "Moondew Cascade").unwrap();
        let r = cg.use_skill(sk_n);
        let top_ok = cg.state.deck.last().map(|e| e.cr == 1).unwrap_or(false) && cg.state.hand.is_empty();
        // 1 Hydro + (1 Dendro +1 Lunar-Bloom) + Gravity 1 Dendro = 4
        check("Moondew Cascade puts CR card on top of deck and deals Lunar-Bloom Dendro + Gravity",
            r.is_ok() && top_ok && cg.state.flags.columbina_normal_round && hp0 - cg.state.enemy.hp == 4
            && cg.state.enemy.aura.as_deref() == Some("Dendro") && cg.state.flags.lunar_reactions == 5);
    }
    {
        let mut lb = mk_game(vec!["1217", "1413", "1517"]);
        let seats_id = data.card_id_by_name("Seats Sacred and Secular").unwrap();
        let ven_id = data.card_id_by_name("The Legend of Vennessa").unwrap();
        lb.state.hand.push(crate::engine::CardInst { id: seats_id, cr: 0, emp: 0, cond: 0 });
        lb.state.hand.push(crate::engine::CardInst { id: ven_id, cr: 0, emp: 0, cond: 0 });
        for _ in 0..5 { lb.apply_reaction_core_effects("Lunar-Bloom", true); }
        let seats_cr = lb.state.hand.iter().find(|e| lb.card_name(e) == "Seats Sacred and Secular").map(|e| e.cr).unwrap_or(-1);
        let ven_cr = lb.state.hand.iter().find(|e| lb.card_name(e) == "The Legend of Vennessa").map(|e| e.cr).unwrap_or(-1);
        check("Lunar-Bloom only applies CR to non-free hand cards (skips 0-cost, stops at 0 current cost)", seats_cr == 0 && ven_cr == 3);
    }
    {
        let mut dg = mk_game(vec!["1217", "1413", "1517"]); // no Linnea summon buff for exact 3 dmg check
        for _ in 0..3 { ph(&mut dg, "Moondrift Harmony"); }
        dg.state.dice = vec!["Geo".to_string(); 6];
        let hp0 = dg.state.enemy.hp;
        let r1 = dg.play_card(0, None);
        let r2 = dg.play_card(0, None);
        let eff2 = dg.state.player_summons.iter().find(|s| s.kind == "moondrift").map(|s| s.extra_dmg).unwrap_or(-1);
        let hp_after2 = dg.state.enemy.hp;
        let r3 = dg.play_card(0, None);
        let eff3 = dg.state.player_summons.iter().find(|s| s.kind == "moondrift").map(|s| s.extra_dmg).unwrap_or(-1);
        check("Moondrift Harmony: 2 Geo cost, effect 1->2 then 3 triggers 3 Geo immediately and resets to 1",
            r1.is_ok() && r2.is_ok() && r3.is_ok() && eff2 == 1 && eff3 == 0 && hp_after2 == hp0 && hp0 - dg.state.enemy.hp == 3);
    }

    // Furina: Seats start, Soloist once/round condition, Seats form switch, Salon/Singer effects, Revelry persistence
    {
        let c = Client::new(8).unwrap();
        let had_furina = c.state().characters.iter().any(|ch| ch.name == "Furina");
        let mut c2 = Client::new(8).unwrap();
        let _ = c2.confirm_mulligan(&[]);
        let seats_cnt = c2.state().hand.iter().filter(|e| c2.data().card(&e.id).map(|x| x.name == "Seats Sacred and Secular").unwrap_or(false)).count();
        check("Furina Arkhe battle-start creates Seats in hand (deck with Furina)", !had_furina || seats_cnt == 1);
    }
    {
        let seats_id = data.card_id_by_name("Seats Sacred and Secular").unwrap();
        let mut fu = mk_game(vec!["1614", "1211", "1612"]);
        fu.state.active = 1;
        fu.state.dice = vec!["Hydro".to_string(); 8];
        fu.state.hand.push(crate::engine::CardInst { id: seats_id.clone(), cr: 0, emp: 0, cond: 0 });
        let solo = data.card("1211").unwrap().skills.iter().position(|s| s.name == "Soloist's Solicitation").unwrap();
        let _ = fu.use_skill(solo);
        let still_one = fu.state.hand.iter().filter(|e| e.id == seats_id).count() == 1 && !fu.state.flags.furina_seats_round;
        // Play Seats (0 cost Fast Action), then next Soloist can create a new one
        let seats_pos = fu.state.hand.iter().position(|e| e.id == seats_id).unwrap();
        let r_play = fu.play_card(seats_pos, None);
        fu.state.dice = vec!["Hydro".to_string(); 8];
        let _ = fu.use_skill(solo);
        let created_after = fu.state.hand.iter().filter(|e| e.id == seats_id).count() == 1 && fu.state.flags.furina_seats_round;
        check("Furina Soloist: Seats already in hand doesn't consume once/round; playing it allows creating one",
            still_one && r_play.is_ok() && created_after);
    }
    {
        let seats_id = data.card_id_by_name("Seats Sacred and Secular").unwrap();
        let mut fs = mk_game(vec!["1614", "1211", "1612"]);
        fs.state.active = 1;
        fs.state.dice = vec!["Hydro".to_string(); 12];
        let salon = data.card("1211").unwrap().skills.iter().position(|s| s.name == "Salon Solitaire").unwrap();
        let r1 = fs.use_skill(salon);
        let s1 = fs.state.player_summons.iter().find(|s| s.kind == "salon").map(|s| s.usage).unwrap_or(-1);
        let r2 = fs.use_skill(salon);
        let s2 = fs.state.player_summons.iter().find(|s| s.kind == "salon").map(|s| s.usage).unwrap_or(-1);
        check("Furina Salon summons usage 2 and recast stacks up to cap 4", r1.is_ok() && r2.is_ok() && s1 == 2 && s2 == 4);
        // fresh game to test Seats transform and cap
        let mut fs2 = mk_game(vec!["1614", "1211", "1612"]);
        fs2.state.active = 1;
        fs2.state.dice = vec!["Hydro".to_string(); 12];
        let _ = fs2.use_skill(salon);
        fs2.state.hand.push(crate::engine::CardInst { id: seats_id.clone(), cr: 0, emp: 0, cond: 0 });
        let r_seats = fs2.play_card(0, None);
        let singer2 = fs2.state.player_summons.iter().find(|s| s.kind == "singer").map(|s| s.usage).unwrap_or(-1);
        let _ = fs2.use_skill(salon);
        let singer4 = fs2.state.player_summons.iter().find(|s| s.kind == "singer").map(|s| s.usage).unwrap_or(-1);
        fs2.state.hand.push(crate::engine::CardInst { id: seats_id.clone(), cr: 0, emp: 0, cond: 0 });
        let r_seats2 = fs2.play_card(0, None);
        let back_salon = fs2.state.player_summons.iter().find(|s| s.kind == "salon").map(|s| s.usage).unwrap_or(-1);
        check("Seats switches Furina form and transforms Salon<->Singer preserving/stacking usage",
            r_seats.is_ok() && r_seats2.is_ok() && singer2 == 2 && singer4 == 4 && back_salon == 4);
    }
    {
        let mut se = mk_game(vec!["1211", "1517", "1413"]);
        se.state.active = 0;
        se.state.characters[0].hp = 1;
        se.state.characters[1].hp = 10;
        se.state.characters[2].hp = 5;
        se.add_summon("salon", "Salon Members", 2);
        let hp0 = se.state.enemy.hp;
        let _ = se.end_round();
        check("Salon Members End Phase: 1 Hydro, then HP>=6 ally condition -> 1 Piercing to least injured + 1 Hydro",
            hp0 - se.state.enemy.hp == 2 && se.state.characters[1].hp == 9
            && se.state.player_summons.iter().find(|s| s.kind == "salon").map(|s| s.usage).unwrap_or(0) == 1);
    }
    {
        let mut se = mk_game(vec!["1211", "1517", "1413"]);
        se.state.active = 0;
        se.state.characters[0].hp = 5;
        se.state.characters[1].hp = 3;
        se.state.characters[2].hp = 0; // defeated: must not be healed
        se.add_summon("singer", "Singer of Many Waters", 2);
        let _ = se.end_round();
        // first heal all alive: Furina 5->6, Varka 3->4; Varka (<=5) most injured gets +1 -> 5; Sethos stays 0
        check("Singer of Many Waters heals all alive 1, extra most injured if any <=5, never revives defeated",
            se.state.characters[0].hp == 6 && se.state.characters[1].hp == 5 && se.state.characters[2].hp == 0);
    }
    {
        let mut rv = mk_game(vec!["1211", "1517", "1413"]);
        rv.state.flags.revelry_duration = 2;
        rv.state.flags.revelry_stacks = 0;
        let mut o = vec![];
        rv.damage_friendly_character(0, 1, &mut o);
        rv.heal_character_amount(0, 1, false, &mut o);
        let stacks = rv.state.flags.revelry_stacks;
        let _ = rv.end_round();
        let _ = rv.end_round();
        check("Universal Revelry stacks survive expiry of its 2-round duration",
            stacks == 2 && rv.state.flags.revelry_duration == 0 && rv.state.flags.revelry_stacks == 2);
    }

    // Illuga: passive CR conditions, Nightingale's Song own summons / no end-phase decay
    {
        let mut ig = mk_game(vec!["1614", "1211", "1612"]);
        let lumi_id = data.card_id_by_name("Lumi Unleashes an Impressive Strike!").unwrap();
        let aedon_id = data.card_id_by_name("Aedon").unwrap();
        let _ = ig.add_hand_id_generated(&lumi_id, 0);
        let lumi_no_cr = ig.state.hand.iter().find(|e| e.id == lumi_id).map(|e| e.cr).unwrap_or(-1) == 0 && !ig.state.flags.illuga_cr_round;
        let _ = ig.add_hand_id_generated(&aedon_id, 0);
        let aedon_cr1 = ig.state.hand.iter().find(|e| e.id == aedon_id).map(|e| e.cr).unwrap_or(-1) == 1 && ig.state.flags.illuga_cr_round;
        let _ = ig.add_hand_id_generated(&aedon_id, 0);
        let aedon_cr0 = ig.state.hand.iter().filter(|e| e.id == aedon_id).map(|e| e.cr).sum::<i32>() == 1;
        let _ = ig.end_round();
        let _ = ig.add_hand_id_generated(&aedon_id, 0);
        let aedon_next_round = ig.state.hand.iter().filter(|e| e.id == aedon_id).map(|e| e.cr).sum::<i32>() == 2;
        check("Illuga passive: skips 0-cost generated cards, applies once/round to first positive-cost non-initial card",
            lumi_no_cr && aedon_cr1 && aedon_cr0 && aedon_next_round);
    }
    {
        let mut ng = mk_game(vec!["1614", "1211", "1612"]);
        ng.state.active = 2;
        ng.state.characters[2].energy = 2;
        ng.state.dice = vec!["Geo".to_string(); 4];
        let sk_burst = data.card("1612").unwrap().skills.iter().position(|s| s.name == "Shadowless Reflection").unwrap();
        let r = ng.use_skill(sk_burst);
        let u0 = ng.state.player_effects.iter().find(|e| e.kind == "nightingale").map(|e| e.usage).unwrap_or(-1);
        ng.add_summon("toyguard", "Toy Guard", 2);
        let u1 = ng.state.player_effects.iter().find(|e| e.kind == "nightingale").map(|e| e.usage).unwrap_or(-1);
        ng.add_enemy_summon("enemy_toy", "Toy Guard", 2);
        let u2 = ng.state.player_effects.iter().find(|e| e.kind == "nightingale").map(|e| e.usage).unwrap_or(-1);
        ng.state.enemy.hp = 100;
        ng.state.enemy.aura = None;
        ng.damage_enemy(1, "Geo", crate::engine::DmgSource::Character { char_idx: 2, normal: false }, crate::engine::DamageOpts::character(false));
        let u3 = ng.state.player_effects.iter().find(|e| e.kind == "nightingale").map(|e| e.usage).unwrap_or(-1);
        // End phase: Nightingale must not decay at end phase (Toy Guard may attack and Linnea summon buff may apply)
        let _ = ng.end_round();
        let u4 = ng.state.player_effects.iter().find(|e| e.kind == "nightingale").map(|e| e.usage).unwrap_or(-1);
        check("Nightingale's Song: burst usage 3, own summon +1, enemy summon no, Geo DMG +1 consumes 1, persists end phase",
            r.is_ok() && u0 == 3 && u1 == 4 && u2 == 4 && u3 == 3 && u4 == 3);
    }

    // Legality: Lumi duplicate, A Blessing/Lyresong/Friendly requirements, Food Satiated, Lotus target/reduction, Empowerment
    {
        let mut lm = mk_game(vec!["1614", "1211", "1612"]);
        lm.state.dice = vec!["Omni".to_string(); 4];
        ph(&mut lm, "Lumi Unleashes an Impressive Strike!");
        let r1 = lm.play_card(0, None);
        ph(&mut lm, "Lumi Unleashes an Impressive Strike!");
        let r2 = lm.play_card(0, None);
        check("Lumi token can only be played while no Lumi is on your side", r1.is_ok() && r2.is_err());
        let mut eg = mk_game(vec!["1614", "1211", "1612"]);
        eg.state.dice = vec!["Omni".to_string(); 4];
        ph(&mut eg, "\"A Blessing From 'M'\"");
        let ra = eg.play_card(0, None);
        let ly_idx = ph(&mut eg, "Lyresong");
        let rl = eg.play_card(ly_idx, None);
        let fr_idx = ph(&mut eg, "Friendly Companion");
        let rf = eg.play_card(fr_idx, None);
        let seats_id = data.card_id_by_name("Seats Sacred and Secular").unwrap();
        let st_idx = { eg.state.hand.push(crate::engine::CardInst { id: seats_id, cr: 0, emp: 0, cond: 0 }); eg.state.hand.len() - 1 };
        let rs_ok = eg.play_card(st_idx, None).is_ok(); // Furina in team
        let mut pl = mk_game(vec!["1217", "1517", "1413"]);
        pl.state.dice = vec!["Omni".to_string(); 4];
        pl.state.hand.push(crate::engine::CardInst { id: data.card_id_by_name("Seats Sacred and Secular").unwrap(), cr: 0, emp: 0, cond: 0 });
        let rs_bad = pl.play_card(0, None);
        check("Legality: A Blessing needs summon; Lyresong needs artifact; Friendly needs summon; Seats needs Furina",
            ra.is_err() && rl.is_err() && rf.is_err() && rs_ok && rs_bad.is_err());
    }
    {
        let mut fg = mk_game(vec!["1217", "1517", "1413"]);
        fg.state.dice = vec!["Omni".to_string(); 6];
        ph(&mut fg, "Lotus Flower Crisp");
        let r1 = fg.play_card(0, Some(0));
        let sat1 = fg.state.characters[0].statuses.get("satiated").copied().unwrap_or(0) > 0
            && fg.state.characters[0].statuses.get("lotus_crisp").copied().unwrap_or(0) > 0;
        ph(&mut fg, "Lotus Flower Crisp");
        let r2 = fg.play_card(0, Some(0));
        let r3 = fg.play_card(0, Some(1));
        let mut o = vec![];
        fg.damage_friendly_character(0, 5, &mut o);
        check("Lotus Flower Crisp: targets chosen char, sets Satiated, blocks same-char Food but allows other char, reduces next DMG by 3",
            r1.is_ok() && sat1 && r2.is_err() && r3.is_ok() && fg.state.characters[0].hp == 8
            && fg.state.characters[1].statuses.get("satiated").copied().unwrap_or(0) > 0
            && fg.state.characters[0].statuses.get("lotus_crisp").is_none());
    }
    {
        let mut eg = mk_game(vec!["1217", "1517", "1413"]);
        eg.state.dice = vec!["Electro".to_string(); 4];
        let st_id = data.card_id_by_name("Strategize").unwrap();
        eg.state.hand.clear();
        eg.state.hand.push(crate::engine::CardInst { id: st_id.clone(), cr: 0, emp: 1, cond: 0 });
        let cdef = data.card(&st_id).unwrap();
        let eff = eg.effective_cost(cdef, &eg.state.hand[0].clone());
        let emp_ok = eff.len() == 1 && eff[0].kind == "unaligned" && eff[0].count == 1;
        let old_die = eg.state.dice[0].clone();
        let _ = eg.elemental_tuning(0, 0);
        let tune_ok = eg.state.dice[0] == "Omni" && old_die != "Omni";
        // Genius only empowers non-empowered cards and never stacks Empowerment
        let mut gg = mk_game(vec!["1217", "1517", "1413"]);
        gg.state.hand.clear();
        gg.state.dice = vec!["Omni".to_string(); 2];
        let strat_id = data.card_id_by_name("Strategize").unwrap();
        gg.state.hand.push(crate::engine::CardInst { id: strat_id.clone(), cr: 0, emp: 1, cond: 0 });
        ph(&mut gg, "Genius's Upgrade Technique");
        let r_gen = gg.play_card(1, None);
        let no_stack = gg.state.hand.iter().all(|e| e.emp <= 1);
        check("Empowerment makes dice cost Unaligned and tuning produce Omni; Genius doesn't stack on empowered cards",
            emp_ok && tune_ok && r_gen.is_ok() && no_stack && gg.state.hand.iter().any(|e| e.emp == 1));
    }

    // More deck mechanics: Thundercloud, Varka burst priority, Lair, Witch's Homework, Cleaning Time,
    // Moon and Homeland expiry, Conductive end phase, Moondrift end phase.
    {
        let mut tc = mk_game(vec!["1217", "1413", "1517"]);
        tc.state.enemy.aura = Some("Electro".into());
        tc.state.enemy.hp = 100;
        tc.damage_enemy(1, "Hydro", crate::engine::DmgSource::Effect, crate::engine::DamageOpts::effect());
        tc.damage_enemy(1, "Hydro", crate::engine::DmgSource::Effect, crate::engine::DamageOpts::effect());
        let th_u2 = tc.state.player_summons.iter().find(|s| s.kind == "thundercloud").map(|s| s.usage).unwrap_or(-1);
        let hp_before_ep = tc.state.enemy.hp;
        let _ = tc.end_round();
        let after_ep = hp_before_ep - tc.state.enemy.hp;
        let th_left = tc.state.player_summons.iter().find(|s| s.kind == "thundercloud").map(|s| s.usage).unwrap_or(0);
        check("Thundercloud stacks usage, End Phase deals 2 Electro, consumes 1 usage; Conductive requests per entry",
            th_u2 == 2 && after_ep == 2 && th_left == 1 && tc.state.pending_conductive.len() == 2);
    }
    {
        let mut vb = mk_game(vec!["1517", "1413", "1217"]);
        vb.state.characters[0].energy = 3;
        vb.state.dice = vec!["Anemo".to_string(); 3];
        vb.state.enemy.aura = None;
        let hp0 = vb.state.enemy.hp;
        let sk_b = data.card("1517").unwrap().skills.iter().position(|s| s.name == "Northwind Avatar").unwrap();
        let r = vb.use_skill(sk_b);
        check("Varka Northwind Avatar: priority Hydro over Electro (3 Hydro converted) + 2 Anemo",
            r.is_ok() && hp0 - vb.state.enemy.hp == 5 && vb.state.characters[0].energy == 0);
    }
    {
        // Varka talent next matching element applies team-wide even after switching Varka out
        let mut vt = mk_game(vec!["1517", "1413", "1217"]);
        vt.state.dice = vec!["Anemo".to_string(); 4];
        ph(&mut vt, "\"For None May Take From Us Our Freedom of Song\"");
        vt.state.enemy.aura = Some("Electro".into());
        let _ = vt.play_card(0, Some(0));
        vt.state.dice = vec!["Omni".to_string(); 1];
        let _ = vt.choose_active(1);
        let hp0 = vt.state.enemy.hp;
        vt.damage_enemy(1, "Electro", crate::engine::DmgSource::Character { char_idx: 1, normal: false }, crate::engine::DamageOpts::character(false));
        check("Varka talent bonus consumed team-wide after switching out", vt.state.enemy.hp <= hp0 - 2 && vt.state.characters[1].name == "Sethos");
    }
    {
        let mut la = mk_game(vec!["1614", "1211", "1612"]);
        la.state.dice = vec!["Hydro".to_string(); 5];
        la.state.active = 1;
        la.state.characters[1].energy = 2;
        la.state.player_supports.push(crate::engine::Support { id: "321015".into(), name: "Stormterror's Lair".into(), usage: Some(3), max_usage: Some(3), discount_available: true, clues: 0 });
        let hp0 = la.state.enemy.hp;
        let sk_b = data.card("1211").unwrap().skills.iter().position(|s| s.name == "Let the People Rejoice").unwrap();
        let r = la.use_skill(sk_b);
        let sup = la.state.player_supports.iter().find(|s| s.name == "Stormterror's Lair").cloned();
        check("Stormterror's Lair discounts original-cost-4 Skill by 1 once/round and uses 1 usage",
            r.is_ok() && la.state.dice.len() == 2 && hp0 - la.state.enemy.hp == 2
            && sup.map(|s| s.usage == Some(2) && !s.discount_available).unwrap_or(false));
    }
    {
        let mut wh = mk_game(vec!["1517", "1413", "1217"]);
        wh.state.dice = vec!["Omni".to_string(); 2];
        wh.state.deck.clear();
        let maid = data.card_id_by_name("Master Adventurer").unwrap();
        wh.state.deck.push(crate::engine::CardInst { id: maid.clone(), cr: 0, emp: 0, cond: 0 });
        wh.state.starting_talent_count = 3;
        ph(&mut wh, "Witch's Homework");
        let r = wh.play_card(0, None);
        let drawn = wh.state.hand.iter().find(|e| e.id == maid).cloned();
        check("Witch's Homework uses total Talent copies (>=3), draws random Talent and discounts it",
            r.is_ok() && drawn.map(|e| e.cr == 1).unwrap_or(false));
    }
    {
        let mut cl = mk_game(vec!["1614", "1211", "1612"]);
        let sid = data.card_id_by_name("Strategize").unwrap();
        cl.state.hand.push(crate::engine::CardInst { id: sid.clone(), cr: 1, emp: 0, cond: 0 });
        cl.state.hand.push(crate::engine::CardInst { id: sid.clone(), cr: 0, emp: 1, cond: 0 });
        cl.state.hand.push(crate::engine::CardInst { id: sid, cr: 0, emp: 0, cond: 2 });
        ph(&mut cl, "Cleaning Time");
        cl.state.dice.clear();
        let r = cl.play_card(3, None);
        check("Cleaning Time counts distinct hand attachment types (CR/Emp/Conductive) capped at 2 dice",
            r.is_ok() && cl.state.dice.len() == 2);
    }
    {
        let mut mh = mk_game(vec!["1614", "1211", "1612"]);
        mh.state.dice = vec!["Omni".to_string(); 4];
        ph(&mut mh, "Moon and Homeland");
        let _ = mh.play_card(0, None); // pending but no next card this round
        let _ = mh.end_round();
        let expired = !mh.state.moon_homeland_pending && mh.state.moon_homeland_copy.is_none();
        let mut mh2 = mk_game(vec!["1614", "1211", "1612"]);
        mh2.state.dice = vec!["Omni".to_string(); 4];
        ph(&mut mh2, "Moon and Homeland");
        let _ = mh2.play_card(0, None);
        let ven_id = data.card_id_by_name("The Legend of Vennessa").unwrap();
        let v_idx = ph(&mut mh2, "The Legend of Vennessa");
        let _ = mh2.play_card(v_idx, None);
        let saved = mh2.state.moon_homeland_copy.as_deref() == Some(ven_id.as_str());
        let _ = mh2.end_round();
        let copied = mh2.state.hand.iter().any(|e| e.id == ven_id);
        check("Moon and Homeland expires if no next card this round; copies next played card next round",
            expired && saved && copied && mh2.state.moon_homeland_copy.is_none());
    }
    {
        let mut cd = mk_game(vec!["1217", "1517", "1413"]);
        cd.state.characters[0].hp = 4;
        cd.state.characters[1].hp = 11;
        cd.state.characters[2].hp = 9;
        let sid = data.card_id_by_name("Strategize").unwrap();
        cd.state.hand.push(crate::engine::CardInst { id: sid.clone(), cr: 0, emp: 0, cond: 1 });
        cd.state.hand.push(crate::engine::CardInst { id: sid, cr: 0, emp: 0, cond: 2 });
        let _ = cd.end_round();
        check("Conductive triggers in owner's End Phase: each card deals Piercing = layers to highest-HP character",
            cd.state.characters[1].hp == 8 && cd.state.characters[0].hp == 4 && cd.state.characters[2].hp == 9);
    }
    {
        let mut dg = mk_game(vec!["1217", "1413", "1517"]);
        for _ in 0..3 { ph(&mut dg, "Moondrift Harmony"); }
        dg.state.dice = vec!["Geo".to_string(); 6];
        let _ = dg.play_card(0, None);
        let _ = dg.play_card(0, None);
        let _ = dg.play_card(0, None);
        let hp_after3 = dg.state.enemy.hp;
        let _ = dg.end_round();
        check("Moondrift End Phase deals 1 Geo after effect reset", hp_after3 - dg.state.enemy.hp == 1
            && dg.state.player_summons.iter().find(|s| s.kind == "moondrift").map(|s| s.usage).unwrap_or(0) == 1);
    }

    {
        // Linnea passive converts Hydro Crystallize into Lunar-Crystallize; Illuga passive gives CR to generated Moondrift Harmony
        let mut lc = mk_game(vec!["1614", "1211", "1612"]);
        lc.state.enemy.aura = Some("Hydro".into());
        lc.state.enemy.hp = 100;
        let hp0 = lc.state.enemy.hp;
        lc.damage_enemy(1, "Geo", crate::engine::DmgSource::Character { char_idx: 0, normal: false }, crate::engine::DamageOpts::character(false));
        let md = lc.state.hand.iter().find(|e| lc.card_name(e) == "Moondrift Harmony").cloned();
        check("Linnea passive: Hydro Crystallize -> Lunar-Crystallize (bonus +1, Moondrift Harmony generated with Illuga CR)",
            hp0 - lc.state.enemy.hp == 2 && lc.state.flags.lunar_reactions == 1
            && md.map(|e| e.cr == 1).unwrap_or(false) && lc.state.flags.illuga_cr_round);
    }
    {
        // Linnea Summon DMG Increase once/round on any side's summon entry (Narration: own + enemy = only +1); resets next round
        let mut ls = mk_game(vec!["1614", "1211", "1612"]);
        ls.state.dice = vec!["Omni".to_string(); 2];
        ph(&mut ls, "Narration Footnotes");
        let r = ls.play_card(0, None);
        let one = ls.state.summon_inc_triggered && ls.state.summon_inc_stacks == 1;
        ls.add_summon("toyguard", "Toy Guard", 1);
        let still = ls.state.summon_inc_stacks == 1;
        let _ = ls.end_round();
        let reset = !ls.state.summon_inc_triggered && ls.state.summon_inc_stacks == 0;
        check("Linnea passive Summon DMG Increase triggers once/round on any summon (both sides) and resets", r.is_ok() && one && still && reset);
    }
    {
        // Stormterror's Lair draws a random Talent on play
        let mut la = mk_game(vec!["1614", "1211", "1612"]);
        let maid = data.card_id_by_name("Master Adventurer").unwrap();
        la.state.deck.clear();
        la.state.deck.push(crate::engine::CardInst { id: maid.clone(), cr: 0, emp: 0, cond: 0 });
        la.state.dice = vec!["Omni".to_string(); 2];
        ph(&mut la, "Stormterror's Lair");
        let r = la.play_card(0, None);
        let drawn = la.state.hand.iter().any(|e| e.id == maid);
        check("Stormterror's Lair draws a random Talent card on play", r.is_ok() && drawn && la.state.player_supports.iter().any(|s| s.name == "Stormterror's Lair" && s.usage == Some(3)));
    }
    {
        // Furina burst: 2 Hydro + Universal Revelry duration 2; active damage stacks Revelry
        let mut fb = mk_game(vec!["1211", "1517", "1413"]);
        fb.state.characters[0].energy = 2;
        fb.state.dice = vec!["Hydro".to_string(); 4];
        let hp0 = fb.state.enemy.hp;
        let sk_b = data.card("1211").unwrap().skills.iter().position(|s| s.name == "Let the People Rejoice").unwrap();
        let r = fb.use_skill(sk_b);
        let mut o = vec![];
        fb.damage_friendly_character(0, 1, &mut o);
        check("Furina burst deals 2 Hydro, sets Universal Revelry 2 rounds, stacks Revelry on active damage",
            r.is_ok() && hp0 - fb.state.enemy.hp == 2 && fb.state.flags.revelry_duration == 2 && fb.state.flags.revelry_stacks == 1);
    }

    // 5. reaction table with CryoDendro dual aura
    use crate::port::enums::{Aura, DamageType};
    let (aura, r) = crate::port::reaction::get_reaction(Aura::Cryo, DamageType::Dendro, &[]);
    check("Cryo+Dendro produces CryoDendro aura", aura == Aura::CryoDendro && r.is_none());
    // 5b. pilot policy file compiles and runs
    let policy_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("policies/linnea_furina_columbina.policy");
    if policy_path.exists() {
        if let Ok(src) = std::fs::read_to_string(&policy_path) {
            match compile_policy(&src, &data) {
                Ok(prog) => {
                    check("pilot policy compiles", true);
                    check("pilot policy has stages", !prog.stages.is_empty());
                }
                Err(e) => { println!("policy compile error: {e}"); check("pilot policy compiles", false); }
            }
        }
    }
    // 5c. interactive GUI policy stepper: one visible action per step, undoable, completes 2 rounds
    let step_policy_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("policies/linnea_furina_jahoda.policy");
    if let Ok(src) = std::fs::read_to_string(&step_policy_path) {
        if let Ok(prog) = compile_policy(&src, &data) {
            use crate::policy::runner::PolicyRuntime;
            let mut c = Client::new(0).unwrap();
            let mut rt = PolicyRuntime::new(&prog);
            let mut steps = 0usize;
            let mut all_ok = true;
            while !rt.done && steps < 200 {
                match rt.step(&prog, &mut c) { Ok(_) => steps += 1, Err(_) => { all_ok = false; break; } }
            }
            check("GUI policy stepper completes 2-round game", all_ok && rt.done && c.state().round > 2 && c.state().total_damage > 0);
            // internal SetFlag with goto must advance stage (not loop/fallback end round)
            let flag_src = r#"
policy "stepper flag goto" {
  deck "Linnea + Furina + Jahoda"
  rounds 2
  max_actions 10
  mulligan keep all
  start active "Linnea"
  stage a {
    try goto b
  }
  stage b {
    try set flag done -> goto c
  }
  stage c {
    try end
  }
}
"#;
            if let Ok(fprog) = compile_policy(flag_src, &data) {
                let mut fc = Client::new(0).unwrap();
                let mut frt = PolicyRuntime::new(&fprog);
                let _ = frt.step(&fprog, &mut fc); // mulligan
                let _ = frt.step(&fprog, &mut fc); // start
                let fprev = frt.preview(&fprog, &fc);
                let fstep = frt.step(&fprog, &mut fc);
                let ok = fstep.as_ref().map(|s| s.action == "Dichiara fine round" && s.stage_name == "c").unwrap_or(false);
                check("GUI policy stepper SetFlag goto advances stage", ok && fprev == "Dichiara fine round");
            } else { check("GUI policy stepper SetFlag goto advances stage", false); }
            // Deterministic first action (tuning never jumps stages) so the undo check is not
            // affected by random opening hands that equip MA and trigger a stage goto.
            let undo_src = r#"
policy "stepper undo" {
  deck "Linnea + Furina + Jahoda"
  rounds 2
  max_actions 10
  mulligan keep all
  start active "Linnea"
  stage a {
    try tune "lowest" worst
    try end
  }
}
"#;
            if let Ok(uprog) = compile_policy(undo_src, &data) {
                let mut c2 = Client::new(0).unwrap();
                let mut rt2 = PolicyRuntime::new(&uprog);
                let _ = rt2.step(&uprog, &mut c2); // mulligan
                let _ = rt2.step(&uprog, &mut c2); // start
                let before_rt = rt2.clone();
                let depth_before = c2.history_len();
                let r_step = rt2.step(&uprog, &mut c2);
                let depth_after = c2.history_len();
                let r_undo = c2.undo();
                check("GUI policy stepper action is undoable", r_step.is_ok() && depth_after == depth_before + 1 && r_undo.is_ok() && c2.history_len() == depth_before && before_rt.stage == rt2.stage);
            } else { check("GUI policy stepper action is undoable", false); }
        }
    }
    // 4o. Mechanics audit fixes (cost priority, item supports, Catalyzing, attempt, etc.)
    {
        let mut c1 = mk_game(vec!["1517", "1413", "1217"]);
        let mut cost = vec![CostPart { kind: "unaligned".into(), count: 1 }, CostPart { kind: "geo".into(), count: 1 }];
        let _ = crate::engine::Game::reduce_one_die(&mut cost);
        let geo_first = cost.iter().find(|p| p.kind == "geo").map(|p| p.count).unwrap_or(0) == 0
            && cost.iter().find(|p| p.kind == "unaligned").map(|p| p.count) == Some(1);
        let mut cost2 = vec![CostPart { kind: "unaligned".into(), count: 1 }, CostPart { kind: "geo".into(), count: 1 }, CostPart { kind: "same".into(), count: 1 }];
        let _ = crate::engine::Game::reduce_one_die(&mut cost2);
        let same_first = cost2.iter().find(|p| p.kind == "same").map(|p| p.count).unwrap_or(0) == 0;
        c1.state.active = 1;
        c1.state.characters[1].equipment.artifact = Some("312029".into());
        let sethos = data.card("1413").unwrap().clone();
        let na = sethos.skills.iter().find(|s| s.name == "Royal Reed Archery").unwrap();
        c1.state.hand.clear();
        let cc = c1.compute_skill_cost(na, &sethos);
        let glad_ok = crate::engine::Game::cost_dice_total(&cc.cost) == 2 && cc.cost.iter().all(|p| p.kind == "unaligned");
        check("Cost reduction priority: same -> element -> unaligned (Gladiator reduces Sethos NA to 2 unaligned)", geo_first && same_first && glad_ok);
    }
    {
        let mut sg = mk_game(vec!["1614", "1211", "1612"]);
        sg.state.summon_inc_stacks = 2;
        let hp0 = sg.state.enemy.hp;
        let _ = sg.damage_enemy(1, "Physical", crate::engine::DmgSource::Summon(999), crate::engine::DamageOpts::summon());
        let first = hp0 - sg.state.enemy.hp == 2 && sg.state.summon_inc_stacks == 1;
        let hp1 = sg.state.enemy.hp;
        let _ = sg.damage_enemy(1, "Physical", crate::engine::DmgSource::Summon(999), crate::engine::DamageOpts::summon());
        let second = hp1 - sg.state.enemy.hp == 2 && sg.state.summon_inc_stacks == 0;
        check("Summon DMG Increase: each stack adds +1 to one summon damage instance", first && second);
    }
    {
        let mut mg = mk_game(vec!["1614", "1211", "1612"]);
        let strat = data.card_id_by_name("Strategize").unwrap();
        let chicken = data.card_id_by_name("Northern Smoked Chicken").unwrap();
        mg.state.deck = vec![
            crate::engine::CardInst { id: strat.clone(), cr: 0, emp: 0, cond: 0 },
            crate::engine::CardInst { id: chicken.clone(), cr: 0, emp: 0, cond: 0 },
        ];
        let hi = ph(&mut mg, "Moonsign: Ascendant Gleam");
        let r = mg.play_card(hi, None);
        let strat_cr = mg.state.deck.iter().find(|e| e.id == strat).map(|e| e.cr).unwrap_or(0);
        let chicken_cr = mg.state.deck.iter().find(|e| e.id == chicken).map(|e| e.cr).unwrap_or(0);
        check("Moonsign Ascendant Gleam: top-deck CR skips 0-cost top card and hits next non-free card", r.is_ok() && strat_cr == 1 && chicken_cr == 0);
    }
    {
        let mut rg = mk_game(vec!["1517", "1413", "1217"]);
        let hi1 = ph(&mut rg, "\"I'd Rather Lose Money Myself...\"");
        let _ = rg.play_card(hi1, None);
        let hi2 = ph(&mut rg, "\"I'd Rather Lose Money Myself...\"");
        let _ = rg.play_card(hi2, None);
        check("I'd Rather Lose: second copy refreshes/takes max usage 3 (not 6)", rg.state.flags.rather_lose_uses == 3);
    }
    {
        let mut tg = mk_game(vec!["1614", "1211", "1612"]);
        let strat = data.card_id_by_name("Strategize").unwrap();
        let lair = data.card_id_by_name("Stormterror's Lair").unwrap();
        tg.state.starting_deck_names.insert("Stormterror's Lair".into());
        tg.state.player_supports.push(crate::engine::Support { id: "x".into(), name: "dummy support".into(), usage: None, max_usage: None, discount_available: true, clues: 0 });
        tg.state.deck = vec![
            crate::engine::CardInst { id: lair.clone(), cr: 0, emp: 0, cond: 0 },
            crate::engine::CardInst { id: strat.clone(), cr: 0, emp: 0, cond: 0 },
        ];
        tg.state.hand.push(crate::engine::CardInst { id: strat.clone(), cr: 0, emp: 0, cond: 0 });
        tg.state.dice = vec!["Geo".into()];
        let hi = ph(&mut tg, "To the Moon");
        let r = tg.play_card(hi, None);
        let drawn_lair_cr = tg.state.hand.iter().find(|e| e.id == lair).map(|e| e.cr).unwrap_or(0);
        let other_strat_untouched = tg.state.hand.iter().any(|e| e.id == strat && e.cr == 0);
        check("To the Moon: draws Location and applies support-count Cost Reduction to that drawn card", r.is_ok() && drawn_lair_cr == 1 && other_strat_untouched);
    }
    {
        let mut ig = mk_game(vec!["1614", "1211", "1612"]);
        ig.state.dice.clear();
        let seed = ph(&mut ig, "Seed Dispensary");
        let ok_seed = ig.play_card(seed, None).is_ok();
        let lair = ph(&mut ig, "Stormterror's Lair");
        ig.state.dice = vec!["Geo".into()];
        let ok_seed_discount = ig.play_card(lair, None).is_ok()
            && ig.state.player_supports.iter().find(|s| s.name == "Seed Dispensary").map(|s| s.usage).unwrap_or(None) == Some(1);
        let mut mg2 = mk_game(vec!["1517", "1413", "1217"]);
        let mem = ph(&mut mg2, "Memento Lens");
        mg2.state.dice = vec!["Geo".into()];
        let ok_mem = mg2.play_card(mem, None).is_ok();
        let sh1 = data.card_id_by_name("Shadow of the Sand King").unwrap();
        mg2.state.hand.push(crate::engine::CardInst { id: sh1.clone(), cr: 0, emp: 0, cond: 0 });
        mg2.state.dice = vec!["Geo".into()];
        let first_sh = mg2.play_card(mg2.state.hand.len() - 1, Some(0)).is_ok();
        mg2.state.hand.push(crate::engine::CardInst { id: sh1.clone(), cr: 0, emp: 0, cond: 0 });
        mg2.state.dice.clear();
        let second_sh = mg2.play_card(mg2.state.hand.len() - 1, Some(0)).is_ok();
        let memento_ok = ok_mem && first_sh && second_sh
            && mg2.state.player_supports.iter().find(|s| s.name == "Memento Lens").map(|s| s.usage).unwrap_or(None) == Some(1);
        check("Items: Seed Dispensary discounts support cost>=2 once/round; Memento Lens discounts repeat card by 2", ok_seed && ok_seed_discount && memento_ok);
    }
    {
        let mut ng = mk_game(vec!["1614", "1211", "1612"]);
        let chicken = data.card_id_by_name("Northern Smoked Chicken").unwrap();
        ng.state.deck = vec![
            crate::engine::CardInst { id: chicken.clone(), cr: 0, emp: 0, cond: 0 },
            crate::engine::CardInst { id: chicken.clone(), cr: 0, emp: 0, cond: 0 },
            crate::engine::CardInst { id: chicken.clone(), cr: 0, emp: 0, cond: 0 },
        ];
        ng.state.dice = vec!["Geo".into()];
        let nre = ph(&mut ng, "NRE");
        let r1 = ng.play_card(nre, None);
        let drew_on_play = ng.state.hand.iter().filter(|e| e.id == chicken).count();
        let hi_food = ng.state.hand.iter().position(|e| e.id == chicken).unwrap();
        let r2 = ng.play_card(hi_food, Some(0));
        let drew_on_food = ng.state.hand.iter().filter(|e| e.id == chicken).count();
        check("NRE: draws Food on play and one more after playing a Food card",
            r1.is_ok() && r2.is_ok() && drew_on_play == 1 && drew_on_food == 1 && ng.state.deck.iter().filter(|e| e.id == chicken).count() == 1);
    }
    {
        let mut lg = mk_game(vec!["1614", "1211", "1612"]);
        lg.state.dice = vec!["Omni".into(); 3];
        let lum = ph(&mut lg, "Lumenstone Adjuvant");
        let r_lum = lg.play_card(lum, None);
        let play_by_name = |g: &mut crate::engine::Game, name: &str| -> bool {
            if let Some(i) = g.state.hand.iter().position(|e| data.card(&e.id).map(|c| c.name == name).unwrap_or(false)) {
                g.play_card(i, None).is_ok()
            } else { false }
        };
        ph(&mut lg, "Moon and Homeland");
        ph(&mut lg, "Narration Footnotes");
        ph(&mut lg, "Elemental Resonance: Woven Stone");
        let p1 = play_by_name(&mut lg, "Moon and Homeland");
        let p2 = play_by_name(&mut lg, "Narration Footnotes");
        let p3 = play_by_name(&mut lg, "Elemental Resonance: Woven Stone");
        let lum_sup = lg.state.player_supports.iter().find(|s| s.name == "Lumenstone Adjuvant").cloned();
        check("Lumenstone Adjuvant: 3rd Action Card in round draws 1 + creates 1 Omni, consumes 1 usage (once/round)",
            r_lum.is_ok() && p1 && p2 && p3 && lum_sup.map(|s| s.clues == 3 && s.usage == Some(2)).unwrap_or(false)
            && lg.state.dice.iter().any(|d| d == "Omni"));
    }
    {
        let mut kg = mk_game(vec!["1517", "1413", "1217"]);
        kg.state.active = 1;
        kg.state.dice = vec!["Omni".into()];
        let kus = ph(&mut kg, "Kusava");
        let r_k = kg.play_card(kus, None);
        // fill hand with 2 cost-1 cards then advance round: Action Phase start discards up to 2 highest-cost cards into memory
        let strat = data.card_id_by_name("Strategize").unwrap();
        for _ in 0..2 { kg.state.hand.push(crate::engine::CardInst { id: strat.clone(), cr: 0, emp: 0, cond: 0 }); }
        // empty deck so next round draw 2 draws nothing, then Kusava discards our 2 cards
        kg.state.deck.clear();
        let _ = kg.end_round();
        let mem = kg.state.player_supports.iter().find(|s| s.name == "Kusava").map(|s| s.clues).unwrap_or(-1);
        // next Action Phase no card played yet: Sethos NA costs 1 fewer die (Electro reduced first -> 2 unaligned)
        kg.state.active = 1;
        kg.state.dice = vec!["Cryo".into(), "Pyro".into()];
        let hp0 = kg.state.enemy.hp;
        let r_na = kg.use_skill(0);
        let kus_mem_after = kg.state.player_supports.iter().find(|s| s.name == "Kusava").map(|s| s.clues).unwrap_or(-1);
        check("Kusava: Action Phase start discards high-cost hand cards into Memories; next Skill (no card played) costs 1 less and consumes 1 memory",
            r_k.is_ok() && mem == 2 && r_na.is_ok() && kg.state.enemy.hp < hp0 && kus_mem_after == 1);
    }
    {
        let mut pg = mk_game(vec!["1517", "1413", "1217"]);
        pg.state.active = 1;
        pg.state.dice = vec!["Omni".into(); 2];
        let par = ph(&mut pg, "Parametric Transformer");
        let r_p = pg.play_card(par, None);
        let burst = data.card("1413").unwrap().skills.iter().position(|s| s.name == "Secret Rite: Twilight Shadowpiercer").unwrap();
        for _ in 0..3 {
            pg.state.active = 1;
            pg.state.characters[1].energy = 4;
            pg.state.dice = vec!["Electro".into(); 3];
            let _ = pg.use_skill(burst);
        }
        let removed = !pg.state.player_supports.iter().any(|s| s.name == "Parametric Transformer");
        let unique: std::collections::HashSet<String> = pg.state.dice.iter().cloned().collect();
        check("Parametric Transformer: 3 elemental skill uses create 3 different basic dice and discard it",
            r_p.is_ok() && removed && pg.state.dice.len() == 3 && unique.len() == 3 && !unique.contains("Omni"));
    }
    {
        let mut fg = mk_game(vec!["1517", "1413", "1217"]);
        fg.state.active = 1;
        fg.state.dice = vec!["Omni".into(); 3];
        let rf = ph(&mut fg, "Red Feather Fan");
        let r_rf = fg.play_card(rf, None);
        let r_sw1 = fg.choose_active(0);
        let granted = r_rf.is_ok() && r_sw1.is_ok() && fg.state.efficient_switch == 1 && fg.state.agile_switch == 1;
        fg.state.dice.clear();
        let r_sw2 = fg.choose_active(2);
        check("Red Feather Fan: after switch grants Efficient+Agile Switch (1/round); next switch is free and consumes both",
            granted && r_sw2.is_ok() && fg.state.active == 2 && fg.state.efficient_switch == 0 && fg.state.agile_switch == 0);
    }
    {
        let mut qg = mk_game(vec!["1413", "1217", "1517"]);
        qg.state.enemy.aura = Some("Electro".into());
        let hp0 = qg.state.enemy.hp;
        qg.damage_enemy(1, "Dendro", crate::engine::DmgSource::Effect, crate::engine::DamageOpts::effect());
        let quicken_ok = hp0 - qg.state.enemy.hp == 2 && qg.state.player_effects.iter().any(|e| e.kind == "catalyzing" && e.usage == 2);
        let hp1 = qg.state.enemy.hp;
        qg.damage_enemy(1, "Electro", crate::engine::DmgSource::Effect, crate::engine::DamageOpts::effect());
        let catalyzing_bonus = hp1 - qg.state.enemy.hp == 2 && qg.state.player_effects.iter().find(|e| e.kind == "catalyzing").map(|e| e.usage).unwrap_or(0) == 1;
        check("Quicken creates Catalyzing Field (usage 2) and boosts next Electro/Dendro DMG by +1 while consuming usage", quicken_ok && catalyzing_bonus);
    }
    {
        // For None May Take immediate skill: emits after-skill events (Thunder Convergence gains Energy on Electro-related Swirl).
        let mut vg = mk_game(vec!["1517", "1413", "1217"]);
        vg.state.active = 0;
        vg.state.enemy.aura = Some("Electro".into());
        vg.state.characters[1].statuses.insert("thunder_convergence".into(), 1);
        vg.state.dice = vec!["Anemo".into(); 3];
        let tid = ph(&mut vg, "\"For None May Take From Us Our Freedom of Song\"");
        let r = vg.play_card(tid, Some(0));
        check("For None May Take immediate Windbound Execution triggers after-skill Thunder Convergence (+1 Energy)",
            r.is_ok() && vg.state.characters[0].energy == 1 && vg.state.characters[1].energy == 1
            && vg.state.characters[0].statuses.get("sturm_und_drang").copied().unwrap_or(0) == 2);
    }

    {
        // Lost Legacies in the Sand: interactive A/B option prompt + both option effects.
        let mut lc = crate::client::Client::new(20).unwrap();
        lc.set_log_enabled(false);
        let _ = lc.confirm_mulligan(&[]);
        let _ = lc.choose_initial_active(0);
        let _ = lc.start_game();
        let li = lc.state().hand.iter().position(|e| lc.data().card(&e.id).map(|c| c.name == "Lost Legacies in the Sand").unwrap_or(false))
            .unwrap_or_else(|| { let _ = lc.add_card_to_hand("Lost Legacies in the Sand"); lc.state().hand.len() - 1 });
        let hand_before = lc.state().hand.len();
        let outcome = lc.play_hand_interactive(li);
        let labels_ok = match &outcome {
            Ok(crate::client::PlayOutcome::ChooseOption { options, .. }) => options.len() == 2 && options[0].label == "Opzione A" && options[1].label == "Opzione B",
            _ => false,
        };
        let pending_ok = lc.pending_option().is_some();
        let rb = lc.confirm_option(1);
        let b_ok = rb.is_ok() && lc.state().arcane_used && lc.pending_option().is_none() && lc.state().hand.len() == hand_before;
        check("Lost Legacies in the Sand: interactive Opzione A/B prompt and Opzione B cycle", labels_ok && pending_ok && b_ok);

        let mut la = crate::client::Client::new(20).unwrap();
        let mut lo = crate::client::Client::new(20).unwrap();
        lo.set_log_enabled(false);
        let mid = data.card_id_by_name("Master Adventurer").unwrap();
        let sid = data.card_id_by_name("Strategize").unwrap();
        lo.game_mut().state.hand.clear();
        lo.game_mut().state.hand.push(crate::engine::CardInst { id: sid.clone(), cr: 0, emp: 0, cond: 0 });
        lo.game_mut().state.hand.push(crate::engine::CardInst { id: mid.clone(), cr: 0, emp: 0, cond: 0 });
        la.game_mut().state.pending_enemy_hand_bottom = 1;
        let moved = crate::duel::apply_lost_legacies_option_a(&mut la, &mut lo);
        let bottom_ok = lo.state().deck.first().map(|e| e.id == mid).unwrap_or(false);
        let a_ok = moved == vec!["Master Adventurer".to_string()] && bottom_ok && lo.state().hand.len() == 1 && lo.state().hand[0].id == sid && la.state().pending_enemy_hand_bottom == 0;
        check("Lost Legacies in the Sand: Opzione A bottoms opponent's highest-current-cost hand card", a_ok);
    }

    for (name, ok) in crate::duel::duel_mechanics_self_tests() { check(&name, ok); }
    // 6. all images present for every card (if assets dir exists)
    let img_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../simulator/images");
    if img_dir.exists() {
        let missing = data.cards.values().filter(|c| !c.slug.is_empty() && !img_dir.join(format!("{}.png", c.slug)).exists()).count();
        check("all card images present", missing == 0);
    }
    println!("Self-test: {} passati, {} falliti", pass, fail);
}
