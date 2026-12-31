//! v9-vs-v9 deck tournament orchestrator (Swiss -> top cut round-robin -> final).
//! Calls the external `retaim-ai arena` binary (native Metal FP16, 0-sim v9 policy) for
//! paired-mirror matches between two single-deck TOML pools, collects per-pair results,
//! fits Bradley-Terry ratings with parametric bootstrap confidence intervals, and writes
//! JSON + Markdown reports.
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Candidate {
    name: String,
    #[serde(default)]
    characters: String,
    share_code: String,
    #[serde(default)]
    old_rank: Option<usize>,
    #[serde(default)]
    old_score: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct MatchRecord {
    a: usize,
    b: usize,
    a_wins: usize,
    b_wins: usize,
    draws: usize,
    stage: String,
    seed: u64,
    elapsed_ms: f64,
    elo_delta: f64,
    mean_rounds: f64,
}

impl MatchRecord {
    fn games(&self) -> usize { self.a_wins + self.b_wins + self.draws }
}

#[derive(Clone, Debug)]
struct RemoteConfig {
    host: String,
    bin: String,
    ckpt: String,
    dir: String,
    frac: f64,
    workers: usize,
}

struct ArenaConfig {
    bin: String,
    ckpt: String,
    workers: usize,
    out_dir: PathBuf,
    force: bool,
    remote: Option<RemoteConfig>,
}

struct PairContext<'a> {
    cfg: &'a ArenaConfig,
    candidates: &'a [Candidate],
    deck_files: &'a [PathBuf],
}

fn default_bin() -> String {
    std::env::var("RETAIM_BIN").unwrap_or_else(|_| {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        format!("{home}/retaim-v9/retaim-ai")
    })
}

fn default_ckpt() -> String {
    std::env::var("RETAIM_CKPT").unwrap_or_else(|_| {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        format!("{home}/retaim-v9/pt_bw_v9_deep_l8_final.ema.safetensors")
    })
}

fn toml_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn write_deck_pools(dir: &Path, candidates: &[Candidate]) -> Result<Vec<PathBuf>, String> {
    let decks_dir = dir.join("decks");
    fs::create_dir_all(&decks_dir).map_err(|e| format!("create {}: {e}", decks_dir.display()))?;
    let mut out = Vec::new();
    for (i, c) in candidates.iter().enumerate() {
        let path = decks_dir.join(format!("deck_{i:02}.toml"));
        let body = format!(
            "[[deck]]\nname = \"{}\"\nshare_code = \"{}\"\nweight = 1.0\ntags = [\"linnea\", \"v9-tournament\"]\n",
            toml_escape(&c.name), toml_escape(&c.share_code),
        );
        fs::write(&path, body).map_err(|e| format!("write {}: {e}", path.display()))?;
        out.push(path);
    }
    Ok(out)
}

fn parse_pair_report(raw: &str, a: usize, b: usize, stage: &str, seed: u64, elapsed_ms: f64) -> Result<MatchRecord, String> {
    let v: Value = serde_json::from_str(raw).map_err(|e| format!("parse arena report: {e}"))?;
    let r = v.get("results").ok_or("arena report missing results")?;
    let a_wins = r.get("a_wins").and_then(Value::as_u64).unwrap_or(0) as usize;
    let b_wins = r.get("a_losses").and_then(Value::as_u64).unwrap_or(0) as usize;
    let draws = r.get("draws").and_then(Value::as_u64).unwrap_or(0) as usize;
    let elo_delta = r.get("elo_delta").and_then(Value::as_f64).unwrap_or(0.0);
    let mean_rounds = r.get("mean_rounds").and_then(Value::as_f64).unwrap_or(0.0);
    if a_wins + b_wins + draws == 0 {
        return Err("arena report has 0 games".into());
    }
    Ok(MatchRecord { a, b, a_wins, b_wins, draws, stage: stage.to_string(), seed, elapsed_ms, elo_delta, mean_rounds })
}

fn run_pair(ctx: &PairContext, a: usize, b: usize, games: usize, seed: u64, stage: &str) -> Result<MatchRecord, String> {
    let games = ((games.max(2) / 2) * 2) as usize;
    let pairs_dir = ctx.cfg.out_dir.join("pairs");
    fs::create_dir_all(&pairs_dir).map_err(|e| format!("create {}: {e}", pairs_dir.display()))?;
    let cache_path = pairs_dir.join(format!("pair_{a:02}_{b:02}_n{games}_s{seed}.json"));
    if !ctx.cfg.force {
        if let Ok(raw) = fs::read_to_string(&cache_path) {
            if let Ok(m) = parse_pair_report(&raw, a, b, stage, seed, 0.0) {
                println!("  [cache] {:<42} vs {:<42} {}-{} ({}g, {})", trunc(&ctx.candidates[a].name, 42), trunc(&ctx.candidates[b].name, 42), m.a_wins, m.b_wins, m.games(), stage);
                return Ok(m);
            }
        }
    }
    if cache_path.exists() { let _ = fs::remove_file(&cache_path); }
    let t0 = Instant::now();
    let output = Command::new(&ctx.cfg.bin)
        .arg("arena")
        .arg("--ckpt-a").arg(&ctx.cfg.ckpt)
        .arg("--ckpt-b").arg(&ctx.cfg.ckpt)
        .arg("--native-metal")
        .arg("--precision").arg("f16")
        .arg("--decks-a").arg(&ctx.deck_files[a])
        .arg("--decks-b").arg(&ctx.deck_files[b])
        .arg("--games").arg(games.to_string())
        .arg("--workers").arg(ctx.cfg.workers.to_string())
        .arg("--seed").arg(seed.to_string())
        .arg("--out").arg(&cache_path)
        .output()
        .map_err(|e| format!("spawn {}: {e}", ctx.cfg.bin))?;
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!("arena failed for {} vs {} (status {:?})\nSTDOUT:\n{}\nSTDERR:\n{}", ctx.candidates[a].name, ctx.candidates[b].name, output.status.code(), trunc(&stdout, 2000), trunc(&stderr, 2000)));
    }
    let raw = fs::read_to_string(&cache_path).map_err(|e| format!("read {}: {e}", cache_path.display()))?;
    let m = parse_pair_report(&raw, a, b, stage, seed, elapsed_ms)?;
    println!("  [match] {:<42} vs {:<42} {}-{} ({}g, {:.1}%, {:.1}s) [{}]", trunc(&ctx.candidates[a].name, 42), trunc(&ctx.candidates[b].name, 42), m.a_wins, m.b_wins, m.games(), 100.0 * m.a_wins as f64 / m.games().max(1) as f64, elapsed_ms / 1000.0, stage);
    Ok(m)
}


fn run_remote_chunk(ctx: &PairContext, rc: &RemoteConfig, a: usize, b: usize, games: usize, seed: u64, stage: &str) -> Result<MatchRecord, String> {
    let pairs_dir = ctx.cfg.out_dir.join("pairs");
    fs::create_dir_all(&pairs_dir).map_err(|e| format!("create {}: {e}", pairs_dir.display()))?;
    let cache_path = pairs_dir.join(format!("remote_{a:02}_{b:02}_n{games}_s{seed}.json"));
    if !ctx.cfg.force {
        if let Ok(raw) = fs::read_to_string(&cache_path) {
            if let Ok(m) = parse_pair_report(&raw, a, b, stage, seed, 0.0) { return Ok(m); }
        }
    }
    if cache_path.exists() { let _ = fs::remove_file(&cache_path); }
    let out_file = format!("{}/out_{a:02}_{b:02}_n{games}_s{seed}.json", rc.dir);
    let remote_cmd = format!(
        "{} arena --ckpt-a {} --ckpt-b {} --decks-a {}/decks/deck_{a:02}.toml --decks-b {}/decks/deck_{b:02}.toml --games {} --workers {} --seed {} --out {} >/dev/null 2>&1 && cat {}",
        rc.bin, rc.ckpt, rc.ckpt, rc.dir, rc.dir, games, rc.workers, seed, out_file, out_file
    );
    let t0 = Instant::now();
    let output = Command::new("ssh")
        .args(["-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=no", "-o", "ConnectTimeout=10", &rc.host, &remote_cmd])
        .output()
        .map_err(|e| format!("spawn ssh: {e}"))?;
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!("remote arena failed for {} vs {} (status {:?}): {}\n{}", ctx.candidates[a].name, ctx.candidates[b].name, output.status.code(), trunc(&stderr, 800), trunc(&stdout, 800)));
    }
    let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let m = parse_pair_report(&raw, a, b, stage, seed, elapsed_ms)?;
    let _ = fs::write(&cache_path, &raw);
    Ok(m)
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn prepare_remote(rc: &RemoteConfig, out_dir: &Path) -> Result<(), String> {
    let check_cmd = format!("test -x {} && test -f {} && mkdir -p {}/decks", shell_quote(&rc.bin), shell_quote(&rc.ckpt), shell_quote(&rc.dir));
    let out = Command::new("ssh")
        .args(["-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=no", "-o", "ConnectTimeout=8", &rc.host, &check_cmd])
        .output().map_err(|e| format!("ssh check: {e}"))?;
    if !out.status.success() {
        return Err(format!("remote check failed: {}", trunc(&String::from_utf8_lossy(&out.stderr), 400)));
    }
    let cmd = format!(
        "tar -C {} -cf - decks | ssh -o BatchMode=yes -o StrictHostKeyChecking=no {} {}",
        shell_quote(&out_dir.to_string_lossy()),
        shell_quote(&rc.host),
        shell_quote(&format!("tar -C {} -xf -", rc.dir)),
    );
    let out = Command::new("sh").arg("-c").arg(&cmd).output().map_err(|e| format!("tar/ssh: {e}"))?;
    if !out.status.success() {
        return Err(format!("sync decks to remote failed: {}", trunc(&String::from_utf8_lossy(&out.stderr), 400)));
    }
    Ok(())
}

fn merge_records(local: &MatchRecord, remote: &MatchRecord, stage: &str, seed: u64) -> MatchRecord {
    let g1 = local.games() as f64;
    let g2 = remote.games() as f64;
    let g = (g1 + g2).max(1.0);
    MatchRecord {
        a: local.a, b: local.b,
        a_wins: local.a_wins + remote.a_wins,
        b_wins: local.b_wins + remote.b_wins,
        draws: local.draws + remote.draws,
        stage: stage.to_string(), seed,
        elapsed_ms: local.elapsed_ms + remote.elapsed_ms,
        elo_delta: (local.elo_delta * g1 + remote.elo_delta * g2) / g,
        mean_rounds: (local.mean_rounds * g1 + remote.mean_rounds * g2) / g,
    }
}

fn run_stage_pairs(ctx: &PairContext, jobs: &[(usize, usize, u64)], games: usize, stage: &str) -> Result<Vec<MatchRecord>, String> {
    let games = ((games.max(2) / 2) * 2) as usize;
    let remote_games: Vec<usize> = if let Some(rc) = ctx.cfg.remote.as_ref() {
        jobs.iter().map(|_| {
            let target = (((games as f64 * rc.frac) / 2.0).round() as usize) * 2;
            if games >= 4 && target >= 2 && target <= games - 2 { target } else { 0 }
        }).collect()
    } else { vec![0; jobs.len()] };
    let local_games: Vec<usize> = remote_games.iter().map(|&rg| games - rg).collect();
    let any_remote = remote_games.iter().any(|&g| g > 0);
    if any_remote {
        let total_remote: usize = remote_games.iter().sum();
        println!("  [remote] {}: offloading {} games ({} pair chunks) to {}", stage, total_remote, remote_games.iter().filter(|&&g| g > 0).count(), ctx.cfg.remote.as_ref().map(|r| r.host.as_str()).unwrap_or("?"));
    }
    std::thread::scope(|scope| -> Result<Vec<MatchRecord>, String> {
        let remote_handle = if any_remote {
            let rc = ctx.cfg.remote.as_ref().unwrap();
            let remote_games_ref = &remote_games;
            let jobs_ref = jobs;
            let ctx_ref = ctx;
            let rc_ref = rc;
            Some(scope.spawn(move || -> Vec<Option<Result<MatchRecord, String>>> {
                let mut out = Vec::with_capacity(jobs_ref.len());
                for (i, &(a, b, seed)) in jobs_ref.iter().enumerate() {
                    let rg = remote_games_ref[i];
                    if rg > 0 {
                        let rseed = seed.wrapping_add(777_777);
                        out.push(Some(run_remote_chunk(ctx_ref, rc_ref, a, b, rg, rseed, stage)));
                    } else {
                        out.push(None);
                    }
                }
                out
            }))
        } else { None };
        let mut local_results: Vec<Result<MatchRecord, String>> = Vec::with_capacity(jobs.len());
        for (i, &(a, b, seed)) in jobs.iter().enumerate() {
            local_results.push(run_pair(ctx, a, b, local_games[i], seed, stage));
        }
        let remote_results = match remote_handle {
            Some(h) => h.join().unwrap_or_else(|_| vec![None; jobs.len()]),
            None => vec![None; jobs.len()],
        };
        let mut out = Vec::with_capacity(jobs.len());
        let mut local_iter = local_results.into_iter();
        for (i, &(a, b, seed)) in jobs.iter().enumerate() {
            let lr = match local_iter.next().unwrap() { Ok(m) => m, Err(e) => return Err(e) };
            let merged = if remote_games[i] > 0 {
                match &remote_results[i] {
                    Some(Ok(rm)) => {
                        let m = merge_records(&lr, rm, stage, seed);
                        println!("  [merged] {:<42} vs {:<42} {}-{} ({}g, {:.1}%) [{} + remote]", trunc(&ctx.candidates[a].name, 42), trunc(&ctx.candidates[b].name, 42), m.a_wins, m.b_wins, m.games(), 100.0 * m.a_wins as f64 / m.games().max(1) as f64, stage);
                        m
                    }
                    Some(Err(e)) => {
                        eprintln!("  [remote] fallback local full pair {} vs {}: {}", ctx.candidates[a].name, ctx.candidates[b].name, trunc(e, 300));
                        run_pair(ctx, a, b, games, seed, stage)?
                    }
                    None => lr,
                }
            } else { lr };
            out.push(merged);
        }
        Ok(out)
    })
}

fn trunc(s: &str, max: usize) -> String {
    if s.chars().count() > max { s.chars().take(max).collect::<String>() + "…" } else { s.to_string() }
}

fn stage_bt(candidates: &[Candidate], matches: &[MatchRecord]) -> Vec<f64> {
    let n = candidates.len();
    let mut wins = vec![vec![0.0f64; n]; n];
    let mut games = vec![vec![0.0f64; n]; n];
    for m in matches {
        if m.a >= n || m.b >= n || m.a == m.b { continue; }
        let g = m.games() as f64;
        let wa = m.a_wins as f64 + 0.5 * m.draws as f64;
        let wb = m.b_wins as f64 + 0.5 * m.draws as f64;
        wins[m.a][m.b] += wa; wins[m.b][m.a] += wb;
        games[m.a][m.b] += g; games[m.b][m.a] += g;
    }
    bt_fit_elo(&wins, &games)
}

fn bt_fit_elo(wins: &[Vec<f64>], games: &[Vec<f64>]) -> Vec<f64> {
    let n = wins.len();
    if n == 0 { return vec![]; }
    let mut s = vec![1.0f64; n];
    for _ in 0..2000 {
        let mut new_s = vec![0.0f64; n];
        let mut changed = 0.0f64;
        for i in 0..n {
            let mut wi = 0.0f64;
            let mut denom = 0.0f64;
            for j in 0..n {
                if i == j { continue; }
                wi += wins[i][j];
                if games[i][j] > 0.0 {
                    denom += games[i][j] / (s[i] + s[j]);
                }
            }
            if denom > 0.0 {
                let val = if wi > 0.0 { wi / denom } else { 1e-4 / denom };
                new_s[i] = val.max(1e-9);
            } else {
                new_s[i] = s[i];
            }
        }
        let logmean = new_s.iter().map(|x| x.ln()).sum::<f64>() / n as f64;
        let scale = (-logmean).exp();
        for (i, x) in new_s.iter_mut().enumerate() {
            *x *= scale;
            changed = changed.max(((x.ln() - s[i].ln()).abs()));
        }
        s = new_s;
        if changed < 1e-9 { break; }
    }
    let k = 400.0 / std::f64::consts::LN_10;
    s.iter().map(|x| 1500.0 + k * x.ln()).collect()
}

fn bt_bootstrap_ci(candidates: &[Candidate], matches: &[MatchRecord], reps: usize) -> Vec<(f64, f64)> {
    let n = candidates.len();
    if n == 0 { return vec![]; }
    // Aggregate each unordered pair over all matches.
    let mut agg_wins = vec![vec![0usize; n]; n];
    let mut agg_games = vec![vec![0usize; n]; n];
    let mut pairs: Vec<(usize, usize)> = vec![];
    for m in matches {
        if m.a >= n || m.b >= n || m.a == m.b { continue; }
        let (lo, hi, wlo, w_hi) = if m.a < m.b {
            (m.a, m.b, m.a_wins, m.b_wins)
        } else {
            (m.b, m.a, m.b_wins, m.a_wins)
        };
        if agg_games[lo][hi] == 0 { pairs.push((lo, hi)); }
        agg_games[lo][hi] += m.games();
        agg_wins[lo][hi] += wlo;
        let _ = w_hi;
    }
    let mut samples: Vec<Vec<f64>> = vec![vec![]; n];
    let mut rng = StdRng::seed_from_u64(0x9E37_79B9_7F4A_7C15);
    for _ in 0..reps {
        let mut wins = vec![vec![0.0f64; n]; n];
        let mut games = vec![vec![0.0f64; n]; n];
        for &(lo, hi) in &pairs {
            let g = agg_games[lo][hi];
            if g == 0 { continue; }
            // Smoothing avoids degenerate p=0/1 and keeps bootstrap intervals finite.
            let p = (agg_wins[lo][hi] as f64 + 0.5) / (g as f64 + 1.0);
            let mut w = 0usize;
            for _ in 0..g { if rng.gen::<f64>() < p { w += 1; } }
            wins[lo][hi] = w as f64;
            wins[hi][lo] = (g - w) as f64;
            games[lo][hi] = g as f64;
            games[hi][lo] = g as f64;
        }
        let elo = bt_fit_elo(&wins, &games);
        for (i, e) in elo.into_iter().enumerate() {
            if e.is_finite() { samples[i].push(e); }
        }
    }
    samples.into_iter().map(|mut v| {
        if v.is_empty() { return (1500.0, 1500.0); }
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let lo = v[(v.len() as f64 * 0.025) as usize % v.len()];
        let hi = v[((v.len() as f64 * 0.975) as usize).min(v.len() - 1)];
        (lo, hi)
    }).collect()
}

fn swiss_pairing(order: &[usize], played: &HashSet<(usize, usize)>, round: usize) -> (Vec<(usize, usize)>, Option<usize>) {
    let mut rem = order.to_vec();
    let mut pairs = Vec::new();
    // Rotate slightly on later rounds to avoid deterministic rematch dead-ends.
    if round > 1 && rem.len() > 2 && round % 2 == 0 {
        let x = rem.remove(0);
        rem.push(x);
    }
    while rem.len() >= 2 {
        let a = rem.remove(0);
        let pos = rem.iter().position(|&b| {
            let key = if a < b { (a, b) } else { (b, a) };
            !played.contains(&key)
        }).unwrap_or(0);
        let b = rem.remove(pos);
        pairs.push((a, b));
    }
    (pairs, rem.first().copied())
}

fn stage_key(a: usize, b: usize) -> (usize, usize) { if a < b { (a, b) } else { (b, a) } }

fn compute_stats(n: usize, matches: &[MatchRecord]) -> Vec<(usize, usize, usize, usize)> {
    // (games, wins, losses, draws)
    let mut st = vec![(0usize, 0usize, 0usize, 0usize); n];
    for m in matches {
        if m.a >= n || m.b >= n { continue; }
        st[m.a].0 += m.games(); st[m.a].1 += m.a_wins; st[m.a].2 += m.b_wins; st[m.a].3 += m.draws;
        st[m.b].0 += m.games(); st[m.b].1 += m.b_wins; st[m.b].2 += m.a_wins; st[m.b].3 += m.draws;
    }
    st
}

fn write_reports(candidates: &[Candidate], matches: &[MatchRecord], swiss_points: &[f64], rr_cut: &[usize], final_cut: &[usize], out_dir: &Path, cfg: &ArenaConfig, stage_info: &str) -> Result<(), String> {
    let n = candidates.len();
    let elo = stage_bt(candidates, matches);
    let ci = bt_bootstrap_ci(candidates, matches, 120);
    let stats = compute_stats(n, matches);
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| elo[b].partial_cmp(&elo[a]).unwrap_or(std::cmp::Ordering::Equal));
    // Structured JSON
    let mut rank_rows = Vec::new();
    for (rank0, &i) in order.iter().enumerate() {
        let (g, w, l, d) = stats[i];
        rank_rows.push(serde_json::json!({
            "rank": rank0 + 1,
            "index": i,
            "name": candidates[i].name,
            "characters": candidates[i].characters,
            "share_code": candidates[i].share_code,
            "old_rank": candidates[i].old_rank,
            "old_score": candidates[i].old_score,
            "elo": elo[i],
            "elo_ci95": [ci[i].0, ci[i].1],
            "swiss_points": swiss_points.get(i).copied().unwrap_or(0.0),
            "games": g, "wins": w, "losses": l, "draws": d,
            "winrate": if g > 0 { w as f64 / g as f64 } else { 0.0 },
            "in_final_cut": final_cut.contains(&i),
        }));
    }
    let report_json = serde_json::json!({
        "config": {
            "bin": cfg.bin, "ckpt": cfg.ckpt, "workers": cfg.workers,
            "seed": matches.first().map(|m| m.seed).unwrap_or(0),
            "stages": stage_info,
        },
        "candidates": candidates,
        "matches": matches,
        "ranking": rank_rows,
    });
    fs::write(out_dir.join("results.json"), serde_json::to_string_pretty(&report_json).unwrap_or_else(|_| "{}".into()))
        .map_err(|e| format!("write results.json: {e}"))?;
    // Markdown report
    let mut md = String::new();
    md.push_str("# V9 Linnea Tournament\n\n");
    md.push_str(&format!("Stages: {}\n\n", stage_info));
    md.push_str(&format!("Binary: `{}` · checkpoint: `{}` · workers: {}\n\n", cfg.bin, cfg.ckpt, cfg.workers));
    md.push_str("## Ranking (Bradley-Terry Elo, mean 1500)\n\n");
    md.push_str("| Rank | Deck | Characters | Elo (95% CI) | Swiss pts | W-L-D | Win% | Old rank/score |\n|---:|---|---|---:|---:|---:|---:|---|\n");
    for (rank0, &i) in order.iter().enumerate() {
        let (g, w, l, d) = stats[i];
        let old = match candidates[i].old_rank {
            Some(r) => format!("#{} {}", r, candidates[i].old_score.clone().unwrap_or_default()),
            None => "new/corrected".into(),
        };
        md.push_str(&format!("| {} | {} | {} | {:.1} ({:.1}–{:.1}) | {:.1} | {}-{}-{} | {:.1}% | {} |\n",
            rank0 + 1, candidates[i].name, candidates[i].characters, elo[i], ci[i].0, ci[i].1,
            swiss_points.get(i).copied().unwrap_or(0.0), w, l, d,
            if g > 0 { 100.0 * w as f64 / g as f64 } else { 0.0 }, old));
    }
    for (label, cut) in [("Top cut H2H (games won)", rr_cut), ("Final cut H2H (games won)", final_cut)] {
        if cut.len() < 2 { continue; }
        md.push_str(&format!("\n## {label}\n\n"));
        md.push_str("| |");
        for &j in cut { md.push_str(&format!(" {} |", trunc(&candidates[j].name, 18))); }
        md.push('\n');
        md.push_str("|---|");
        for _ in cut { md.push_str("---:|"); }
        md.push('\n');
        for &i in cut {
            md.push_str(&format!("| {} |", trunc(&candidates[i].name, 24)));
            for &j in cut {
                if i == j { md.push_str(" — |"); continue; }
                let (mut wi, mut wj) = (0usize, 0usize);
                for m in matches {
                    let (lo, hi) = if m.a < m.b { (m.a, m.b) } else { (m.b, m.a) };
                    if (lo, hi) != stage_key(i, j) { continue; }
                    if m.a == i { wi += m.a_wins; wj += m.b_wins; } else { wi += m.b_wins; wj += m.a_wins; }
                }
                md.push_str(&format!(" {}-{} |", wi, wj));
            }
            md.push('\n');
        }
    }
    md.push_str("\n## All matches\n\n");
    md.push_str("| Stage | A | B | A-B-D | A win% | Elo delta (A-B) |\n|---|---|---|---:|---:|---:|\n");
    for m in matches {
        md.push_str(&format!("| {} | {} | {} | {}-{}-{} | {:.1}% | {:+.1} |\n",
            m.stage, candidates[m.a].name, candidates[m.b].name, m.a_wins, m.b_wins, m.draws,
            if m.games() > 0 { 100.0 * m.a_wins as f64 / m.games() as f64 } else { 0.0 }, m.elo_delta));
    }
    fs::write(out_dir.join("report.md"), md).map_err(|e| format!("write report.md: {e}"))?;

    // Console summary (top 15)
    println!("\n=== V9 LINNEA TOURNAMENT RANKING (Bradley-Terry Elo) ===");
    for (rank0, &i) in order.iter().enumerate().take(15) {
        let (g, w, l, d) = stats[i];
        println!("{:>2}. {:<46} Elo {:>7.1} [{:>7.1}..{:>7.1}]  W-L-D {}-{}-{} ({:>5.1}%)  Swiss {:.1}",
            rank0 + 1, trunc(&candidates[i].name, 46), elo[i], ci[i].0, ci[i].1,
            w, l, d, if g > 0 { 100.0 * w as f64 / g as f64 } else { 0.0 },
            swiss_points.get(i).copied().unwrap_or(0.0));
    }
    println!("Reports: {} / {}", out_dir.join("report.md").display(), out_dir.join("results.json").display());
    Ok(())
}

fn print_help() {
    println!("Usage: gi-tcg-dummy --v9-tournament [options]");
    println!("  --out-dir <dir>        output dir (default: v9_tournament_out)");
    println!("  --decks-file <json>    candidate list (default: embedded data/v9_linnea_decks.json)");
    println!("  --swiss-rounds <n>     default 5");
    println!("  --swiss-games <n>      games per Swiss pairing (even, default 60)");
    println!("  --top-cut <n>          default 8");
    println!("  --rr-games <n>         games per round-robin top-cut pairing (default 100)");
    println!("  --final-cut <n>        default 4");
    println!("  --final-games <n>      games per final-cut pairing (default 400)");
    println!("  --seed <u64>           base seed (default 42)");
    println!("  --workers <n>          arena worker threads (default 4)");
    println!("  --ckpt <path>          v9 checkpoint (default $RETAIM_CKPT or ~/retaim-v9/...)");
    println!("  --bin <path>           retaim-ai binary (default $RETAIM_BIN or ~/retaim-v9/retaim-ai)");
    println!("  --remote <user@host>   optional Raspberry Pi/remote worker via ssh (adds ~4.5% throughput)");
    println!("  --remote-bin <path>    remote retaim-ai path (default /home/alessandro/xie4-pi/retaim-v9/retaim-ai)");
    println!("  --remote-ckpt <path>   remote v9 checkpoint path");
    println!("  --remote-frac <0..0.5> fraction of games offloaded to remote (default 0.045)");
    println!("  --force                ignore cached pair reports");
}

pub fn run_cli(args: &[String]) {
    let mut out_dir = PathBuf::from("v9_tournament_out");
    let mut decks_file: Option<PathBuf> = None;
    let mut swiss_rounds: usize = 5;
    let mut swiss_games: usize = 60;
    let mut top_cut: usize = 8;
    let mut rr_games: usize = 100;
    let mut final_cut: usize = 4;
    let mut final_games: usize = 400;
    let mut seed: u64 = 42;
    let mut workers: usize = 4;
    let mut bin = default_bin();
    let mut ckpt = default_ckpt();
    let mut force = false;
    let mut remote_host: Option<String> = None;
    let mut remote_bin = "/home/alessandro/xie4-pi/retaim-v9/retaim-ai".to_string();
    let mut remote_ckpt = "/home/alessandro/xie4-pi/retaim-v9/pt_bw_v9_deep_l8_final.ema.safetensors".to_string();
    let mut remote_frac: f64 = 0.045;
    let mut remote_workers: usize = 1;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--out-dir" => { if let Some(v) = args.get(i + 1) { out_dir = PathBuf::from(v); i += 1; } }
            "--decks-file" => { if let Some(v) = args.get(i + 1) { decks_file = Some(PathBuf::from(v)); i += 1; } }
            "--swiss-rounds" => { if let Some(v) = args.get(i + 1).and_then(|x| x.parse().ok()) { swiss_rounds = v; i += 1; } }
            "--swiss-games" => { if let Some(v) = args.get(i + 1).and_then(|x| x.parse().ok()) { swiss_games = v; i += 1; } }
            "--top-cut" => { if let Some(v) = args.get(i + 1).and_then(|x| x.parse().ok()) { top_cut = v; i += 1; } }
            "--rr-games" => { if let Some(v) = args.get(i + 1).and_then(|x| x.parse().ok()) { rr_games = v; i += 1; } }
            "--final-cut" => { if let Some(v) = args.get(i + 1).and_then(|x| x.parse().ok()) { final_cut = v; i += 1; } }
            "--final-games" => { if let Some(v) = args.get(i + 1).and_then(|x| x.parse().ok()) { final_games = v; i += 1; } }
            "--seed" => { if let Some(v) = args.get(i + 1).and_then(|x| x.parse().ok()) { seed = v; i += 1; } }
            "--workers" => { if let Some(v) = args.get(i + 1).and_then(|x| x.parse::<usize>().ok()) { workers = v.max(1); i += 1; } }
            "--ckpt" => { if let Some(v) = args.get(i + 1) { ckpt = v.clone(); i += 1; } }
            "--bin" => { if let Some(v) = args.get(i + 1) { bin = v.clone(); i += 1; } }
            "--remote" => { if let Some(v) = args.get(i + 1) { remote_host = Some(v.clone()); i += 1; } }
            "--remote-bin" => { if let Some(v) = args.get(i + 1) { remote_bin = v.clone(); i += 1; } }
            "--remote-ckpt" => { if let Some(v) = args.get(i + 1) { remote_ckpt = v.clone(); i += 1; } }
            "--remote-frac" => { if let Some(v) = args.get(i + 1).and_then(|x| x.parse::<f64>().ok()) { remote_frac = v.clamp(0.0, 0.5); i += 1; } }
            "--remote-workers" => { if let Some(v) = args.get(i + 1).and_then(|x| x.parse::<usize>().ok()) { remote_workers = v.max(1); i += 1; } }
            "--force" => { force = true; }
            "--help" | "-h" => { print_help(); return; }
            _ => { /* ignore unknown top-level args */ }
        }
        i += 1;
    }
    if let Err(e) = run(out_dir, decks_file, swiss_rounds, swiss_games, top_cut, rr_games, final_cut, final_games, seed, workers, bin, ckpt, force, remote_host, remote_bin, remote_ckpt, remote_frac, remote_workers) {
        eprintln!("V9 tournament error: {e}");
    }
}

#[allow(clippy::too_many_arguments)]
fn run(out_dir: PathBuf, decks_file: Option<PathBuf>, swiss_rounds: usize, swiss_games: usize, top_cut: usize, rr_games: usize, final_cut: usize, final_games: usize, seed: u64, workers: usize, bin: String, ckpt: String, force: bool, remote_host: Option<String>, remote_bin: String, remote_ckpt: String, remote_frac: f64, remote_workers: usize) -> Result<(), String> {
    fs::create_dir_all(&out_dir).map_err(|e| format!("create {}: {e}", out_dir.display()))?;
    let decks_path = decks_file.unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/v9_linnea_decks.json"));
    let raw = fs::read_to_string(&decks_path).map_err(|e| format!("read {}: {e}", decks_path.display()))?;
    let candidates: Vec<Candidate> = serde_json::from_str(&raw).map_err(|e| format!("parse {}: {e}", decks_path.display()))?;
    if candidates.len() < 2 { return Err("servono almeno 2 candidati".into()); }
    if !Path::new(&bin).exists() { return Err(format!("retaim-ai non trovato: {bin}")); }
    if !Path::new(&ckpt).exists() { return Err(format!("checkpoint non trovato: {ckpt}")); }
    let n = candidates.len();
    let deck_files = write_deck_pools(&out_dir, &candidates)?;
    let mut remote = remote_host.map(|host| RemoteConfig {
        host, bin: remote_bin, ckpt: remote_ckpt,
        dir: format!("/tmp/v9_tour_{}", std::process::id()),
        frac: remote_frac.clamp(0.0, 0.5), workers: remote_workers.max(1),
    });
    if let Some(rc) = remote.as_mut() {
        match prepare_remote(rc, &out_dir) {
            Ok(()) => println!("[remote] using {} for ~{:.1}% of games (bin {}, ckpt {}, dir {})", rc.host, rc.frac * 100.0, rc.bin, rc.ckpt, rc.dir),
            Err(e) => { eprintln!("[remote] disabled: {e}"); remote = None; }
        }
    }
    let cfg = ArenaConfig { bin, ckpt, workers: workers.max(1), out_dir: out_dir.clone(), force, remote };
    let ctx = PairContext { cfg: &cfg, candidates: &candidates, deck_files: &deck_files };
    let mut matches: Vec<MatchRecord> = Vec::new();
    let mut swiss_points = vec![0.0f64; n];
    let mut played: HashSet<(usize, usize)> = HashSet::new();

    println!("V9 tournament: {} candidates, Swiss {} rounds × {} games, top{} RR × {} games, final top{} × {} games (seed {}, workers {})",
        n, swiss_rounds, swiss_games, top_cut.min(n), rr_games, final_cut.min(n), final_games, seed, cfg.workers);
    // ---- Swiss stage ----
    for round in 1..=swiss_rounds {
        let stats = compute_stats(n, &matches);
        let elo_now = stage_bt(&candidates, &matches);
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| {
            swiss_points[b].partial_cmp(&swiss_points[a]).unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| elo_now[b].partial_cmp(&elo_now[a]).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| {
                    let wa = if stats[a].0 > 0 { stats[a].1 as f64 / stats[a].0 as f64 } else { 0.0 };
                    let wb = if stats[b].0 > 0 { stats[b].1 as f64 / stats[b].0 as f64 } else { 0.0 };
                    wb.partial_cmp(&wa).unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.cmp(&b))
        });
        let (pairs, bye) = swiss_pairing(&order, &played, round);
        if let Some(b) = bye {
            swiss_points[b] += 1.0;
            println!("  [swiss r{round}] bye -> {}", candidates[b].name);
        }
        println!("[swiss] round {round}/{swiss_rounds}: {} pairings", pairs.len());
        let jobs: Vec<(usize, usize, u64)> = pairs.iter().enumerate().map(|(mi, &(a, b))| {
            (a, b, seed.wrapping_add((round as u64) * 100_000 + (mi as u64) * 2))
        }).collect();
        let stage = format!("swiss-r{round}");
        let round_results = run_stage_pairs(&ctx, &jobs, swiss_games, &stage)?;
        for ((a, b, _), m) in jobs.iter().zip(round_results.into_iter()) {
            played.insert(stage_key(*a, *b));
            if m.a_wins > m.b_wins { swiss_points[*a] += 1.0; }
            else if m.b_wins > m.a_wins { swiss_points[*b] += 1.0; }
            else { swiss_points[*a] += 0.5; swiss_points[*b] += 0.5; }
            matches.push(m);
        }
    }
    let mut swiss_order: Vec<usize> = (0..n).collect();
    let elo_swiss = stage_bt(&candidates, &matches);
    swiss_order.sort_by(|&a, &b| {
        swiss_points[b].partial_cmp(&swiss_points[a]).unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| elo_swiss[b].partial_cmp(&elo_swiss[a]).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.cmp(&b))
    });
    let top_indices: Vec<usize> = swiss_order.iter().copied().take(top_cut.min(n)).collect();
    println!("\n[swiss] top {} cut: {}", top_indices.len(), top_indices.iter().map(|&i| candidates[i].name.as_str()).collect::<Vec<_>>().join(" | "));
    write_reports(&candidates, &matches, &swiss_points, &top_indices, &top_indices, &out_dir, &cfg, &format!("Swiss {swiss_rounds}×{swiss_games}g; cut top{}", top_cut))?;

    // ---- Round-robin top cut ----
    if top_indices.len() >= 2 {
        println!("\n[round-robin] top {}: {} pairings × {} games", top_indices.len(), top_indices.len() * (top_indices.len() - 1) / 2, rr_games);
        let mut jobs: Vec<(usize, usize, u64)> = Vec::new();
        let mut idx = 0usize;
        for ai in 0..top_indices.len() {
            for bi in (ai + 1)..top_indices.len() {
                jobs.push((top_indices[ai], top_indices[bi], seed.wrapping_add(5_000_000 + (idx as u64) * 2)));
                idx += 1;
            }
        }
        let rr_results = run_stage_pairs(&ctx, &jobs, rr_games, "round-robin")?;
        matches.extend(rr_results);
    }
    let mut rr_order: Vec<usize> = top_indices.clone();
    let elo_rr = stage_bt(&candidates, &matches);
    rr_order.sort_by(|&a, &b| elo_rr[b].partial_cmp(&elo_rr[a]).unwrap_or(std::cmp::Ordering::Equal));
    let final_indices: Vec<usize> = rr_order.iter().copied().take(final_cut.min(rr_order.len())).collect();
    println!("\n[round-robin] final top {}: {}", final_indices.len(), final_indices.iter().map(|&i| candidates[i].name.as_str()).collect::<Vec<_>>().join(" | "));
    write_reports(&candidates, &matches, &swiss_points, &top_indices, &final_indices, &out_dir, &cfg, &format!("Swiss {swiss_rounds}×{swiss_games}g; RR top{}×{}g; final cut top{}", top_cut, rr_games, final_cut))?;

    // ---- Final confirmation among final cut ----
    if final_indices.len() >= 2 {
        println!("\n[final] top {}: {} pairings × {} games", final_indices.len(), final_indices.len() * (final_indices.len() - 1) / 2, final_games);
        let mut jobs: Vec<(usize, usize, u64)> = Vec::new();
        let mut idx = 0usize;
        for ai in 0..final_indices.len() {
            for bi in (ai + 1)..final_indices.len() {
                jobs.push((final_indices[ai], final_indices[bi], seed.wrapping_add(9_000_000 + (idx as u64) * 2)));
                idx += 1;
            }
        }
        let final_results = run_stage_pairs(&ctx, &jobs, final_games, "final")?;
        matches.extend(final_results);
    }
    write_reports(&candidates, &matches, &swiss_points, &top_indices, &final_indices, &out_dir, &cfg, &format!("Swiss {swiss_rounds}×{swiss_games}g; RR top{}×{}g; final top{}×{}g", top_cut, rr_games, final_cut, final_games))?;
    Ok(())
}
