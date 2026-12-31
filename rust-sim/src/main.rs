mod client;
mod model;
mod policy;
mod port;
mod engine;
mod effects;
mod cli;
mod replay;
mod duel;
mod retaim;
mod pvp_cli;
mod tournament;
#[cfg(feature = "desktop")]
mod gui;
#[cfg(feature = "desktop")]
mod replay_state;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--gts-scan") {
        cli::scan_gts();
        return;
    }
    let pvp_headless = args.iter().any(|a| a == "--pvp-headless" || a == "--pvp-cli")
        || (args.iter().any(|a| a == "--pvp-retaim") && args.iter().any(|a| a == "--headless"));
    if pvp_headless {
        if let Err(e) = pvp_cli::run(&args) { eprintln!("Errore PvP headless: {e}"); }
        retaim::shutdown_pool();
        return;
    }
    if args.iter().any(|a| a == "--v9-tournament" || a == "--v9-tour") {
        tournament::run_cli(&args);
        retaim::shutdown_pool();
        return;
    }
    if args.iter().any(|a| a == "--spectate-v9-bench") {
        let games = args.windows(2).find(|w| w[0] == "--games").and_then(|w| w[1].parse::<usize>().ok()).unwrap_or(100);
        let jobs = args.windows(2).find(|w| w[0] == "--jobs").and_then(|w| w[1].parse::<usize>().ok()).unwrap_or(4);
        let rounds = args.windows(2).find(|w| w[0] == "--duel-rounds").and_then(|w| w[1].parse::<u32>().ok()).unwrap_or(15);
        let p0 = args.windows(2).find(|w| w[0] == "--p0").and_then(|w| w[1].parse::<usize>().ok()).unwrap_or(24);
        let p1 = args.windows(2).find(|w| w[0] == "--p1").and_then(|w| w[1].parse::<usize>().ok()).unwrap_or(23);
        let code = |d: usize| -> &'static str {
            match d { 23 => crate::duel::V9_DECK23_CODE, _ => crate::duel::V9_DECK24_CODE }
        };
        match crate::duel::simulate_v9_bridge_games_opts(games, jobs, rounds, [p0, p1], [code(p0), code(p1)]) {
            Ok(res) => {
                let total = (res.p0_wins + res.p1_wins + res.draws).max(1) as f64;
                println!("BRIDGE-V9-BENCH P0 deck{} vs P1 deck{} — {} games, {} jobs, {:.1}s", p0, p1, res.games, jobs, res.elapsed_ms / 1000.0);
                println!("P0 (deck{}): {} ({:.1}%) · P1 (deck{}): {} ({:.1}%) · draws {} · errors {} · avg round {:.2}",
                    p0, res.p0_wins, 100.0 * res.p0_wins as f64 / total,
                    p1, res.p1_wins, 100.0 * res.p1_wins as f64 / total,
                    res.draws, res.errors, res.avg_rounds);
            }
            Err(e) => eprintln!("BRIDGE-V9-BENCH error: {e}"),
        }
        retaim::shutdown_pool();
        return;
    }
    if args.iter().any(|a| a == "--spectate-v9-smoke") {
        let steps = args.windows(2).find(|w| w[0] == "--steps").and_then(|w| w[1].parse::<usize>().ok()).unwrap_or(12);
        match crate::duel::SpectatorRetaim::new_v9_default(15) {
            Ok(mut sess) => {
                for _ in 0..steps {
                    if sess.game_over || sess.winner.is_some() { break; }
                    if let Err(e) = sess.step_one() { eprintln!("SPECTATE-SMOKE step err: {e}"); break; }
                }
                println!("SPECTATE-SMOKE round={} current=P{} actions={} winner={:?} game_over={} p0_hp={} p1_hp={}",
                    sess.round, sess.current, sess.actions_count, sess.winner, sess.game_over,
                    sess.state(0).characters.iter().map(|c| c.hp.max(0)).sum::<i32>(),
                    sess.state(1).characters.iter().map(|c| c.hp.max(0)).sum::<i32>());
                for l in sess.log.iter().rev().take(25).collect::<Vec<_>>().into_iter().rev() { println!("  {l}"); }
            }
            Err(e) => eprintln!("SPECTATE-SMOKE error: {e}"),
        }
        retaim::shutdown_pool();
        return;
    }
    if args.iter().any(|a| a == "--pvp-smoke") {
        let dh = args.windows(2).find(|w| w[0] == "--pvp-deck").and_then(|w| w[1].parse::<usize>().ok()).unwrap_or(20);
        let db = args.windows(2).find(|w| w[0] == "--pvp-bot-deck").and_then(|w| w[1].parse::<usize>().ok()).unwrap_or(20);
        let mut human = match crate::client::Client::new(dh) { Ok(c) => c, Err(e) => { eprintln!("PVP-SMOKE client err: {e}"); return; } };
        let _ = human.confirm_mulligan(&[]);
        let active = human.state().characters.iter().position(|c| c.name == "Linnea").unwrap_or(0);
        let _ = human.choose_initial_active(active);
        if let Err(e) = human.start_game() { eprintln!("PVP-SMOKE start err: {e}"); return; }
        match crate::duel::PvpRetaim::new_adopted(dh, db, 1, 15, &mut human) {
            Ok(mut sess) => {
                if let Ok(a) = sess.refresh_advice(&mut human) { println!("PVP-SMOKE advice={:?}", a); }
                let mut steps = 0usize;
                while !sess.game_over && sess.winner.is_none() && steps < 500 {
                    steps += 1;
                    let acts = sess.with_human(&mut human, |s| s.human_legal_actions());
                    if acts.is_empty() { break; }
                    let act = acts.into_iter().next().unwrap();
                    if let Err(e) = sess.with_human(&mut human, |s| s.human_act(act)) { eprintln!("pvp smoke action err: {e}"); break; }
                    if steps % 3 == 0 { let _ = sess.refresh_advice(&mut human); }
                }
                println!("PVP-SMOKE winner={:?} game_over={} actions={} round={}", sess.winner, sess.game_over, sess.actions_count, sess.round);
                for l in sess.log.iter().rev().take(10).collect::<Vec<_>>().into_iter().rev() { println!("{l}"); }
            }
            Err(e) => eprintln!("PVP-SMOKE error: {e}"),
        }
        retaim::shutdown_pool();
        return;
    }
    if args.iter().any(|a| a == "gui" || a == "--gui" || a == "--pvp-retaim" || a == "--start-pvp" || a == "--spectate-v9" || a == "--v9-spectate") {
        #[cfg(feature = "desktop")]
        {
            if let Err(e) = gui::run_gui(&args) { eprintln!("Errore GUI: {e}"); std::process::exit(1); }
            retaim::shutdown_pool();
            return;
        }
        #[cfg(not(feature = "desktop"))]
        { eprintln!("GUI non compilata: ricompila senza --no-default-features."); std::process::exit(1); }
    }
    cli::run_cli(args);
    retaim::shutdown_pool();
}
