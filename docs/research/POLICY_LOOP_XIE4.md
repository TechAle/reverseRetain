# Overnight policy optimization — 莉邪-4 (deck 24, v9 #2)

## Goal
Improve the heuristic policy `policies/linnea_lyney_illuga_xie4.policy` for preset 24
(`Linnea + Lyney + Illuga — 莉邪-4 (v9 #2)`) toward **50% P0 wins vs Retaim v9 P1 on the same deck**
(1000 games, 15 rounds, 0 errors, 0 draws).

## Current state
- Saved policy: `policies/linnea_lyney_illuga_xie4.policy`
- Start-of-overnight seed (best candidate found so far, 1k screen): **26.2%** (`opt2_rebase40`).
- Original baseline: 4.6%; straight deck20-policy rebase: 0.5%; best other candidates: 26.0%, 25.9%, 25.2%.
- Backups: `/Users/alessandrocondello/xie4-overnight/backups/`.
- Current saved policy is a 1k screen, not yet confirmed. First re-check if convenient.

## Exact test setup (Retaim v9, deck 24)
Environment:
```sh
export RETAIM_ROOT="/Users/alessandrocondello/retaim-v9"
export RETAIM_CKPT="/Users/alessandrocondello/retaim-v9/pt_bw_v9_deep_l8_final.ema.safetensors"
export RETAIM_DECK_CODE="KJHi6xoPJ6PTRoAlKFHy9TQQFEMyBJQhGjMyBaAhDUOhB8shDmORa9onDqOxc+olD0EB"
```
Run a 1000-game screen (one at a time, never concurrent):
```sh
cd /Users/alessandrocondello/WebstormProjects/foundryWar/genshin-tcg/rust-sim
./target/release/gi-tcg-dummy --duel <CANDIDATE.policy> policies/linnea_lyney_illuga_xie4.policy \
  --deck-a 24 --deck-b 24 --simulate 1000 --duel-rounds 15 --retaim-bot 1 --jobs 4
```
Helper scripts (preferred):
- `/Users/alessandrocondello/xie4-overnight/test_xie4.sh <CANDIDATE.policy>` → 1000-game vs v9, prints summary.
- `/Users/alessandrocondello/xie4-overnight/trace_xie4.sh <POLICY.policy> <OUT.txt>` → single-game trace vs v9.
- IMPORTANT: before running helpers, ensure python3 has `google.protobuf` (otherwise bridge dies with
  `bridge json: EOF`): `export PATH="/opt/homebrew/anaconda3/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"`

Rules:
- Default test is 1000 games. A single 1000 run has ~±1.6% noise.
- If a candidate beats the saved baseline by a real margin, confirm with a second independent 1000-game run before adopting.
- Adopt only reproducible improvements; backup the old policy, copy candidate to `policies/linnea_lyney_illuga_xie4.policy`, update this file.
- Do not modify source code, `data/decks.json`, other policies, or docs other than this file. Temp files: `/Users/alessandrocondello/xie4-overnight/tmp/xie4_*` (clean up when done).
- Use the correct v9 environment every time; verify no errors/draws.

## What already works / known facts
- The rebase from `linnea_jahoda_hydro_tulpa_otk.policy` (deck20 core) gave the biggest jump.
- 莉邪-4 characters: Linnea (1614), Lyney (1310), Illuga (1612); 30 cards include MA×2, Woven Stone×2,
  Enduring Rock×2, Lava Blessing, Heart×2, Gladiator×2, Elk, Fell×2, Narration×2, Seelie×2, Chang, Covenant of Rock, Koholasaurus.
- v9 trace behavior at R1 (observed): engine first (Moonsign/Seelie/draw), Master Adventurer on Linnea → free
  Capture on Rare-Colored Capybara → Silver; paid Capture Protocol chains; Memo/Lumi; Heart; Enduring Rock shield;
  Fierce Companion; Lyney/Illuga used only later/fallback or for finishing. Do NOT switch to Lyney early before the
  Linnea/MA engine is developed.
- Known engine limitations: Koholasaurus effect is not automated (fodder); Lyney has no Conclusive Ovation in deck 24.
- Iteration 0 insight: end-R1 switch to Lyney (tank/next-round) is essential (removing it → 15.6%). Loss traces show
  Linnea dying early R2 after low-HP R1; guarding the R2 switch back by HP>3 was neutral (24.0% vs 24.4% recheck).
- Current gaps to study with traces: mulligan/draw priorities, exact opener ordering, shield/Lava timing, when to
  play Heart/Gladiator/Elk, Lyney/Illuga switch conditions, tuning targets/fodder protection, R2/R3 rotation.

## Per-iteration protocol (do this in every invocation)
1. Read this file and current `policies/linnea_lyney_illuga_xie4.policy`.
2. Generate 1–3 trace games vs v9 (helper `trace_xie4.sh`), compare P0 vs P1 v9 actions and identify one concrete gap.
3. Make ONE small targeted change in a temp candidate policy (do not edit the saved policy until proven).
4. Run a 1000-game test with `test_xie4.sh`; if it beats the saved baseline convincingly, confirm with a second 1000-game
   run. Keep only verified gains; discard/rollback regressions.
5. Update the results log below (timestamp, candidate, change, score, errors, adopted Y/N) and finish this invocation.
   Do at most 3 tested candidates per invocation, then exit cleanly so the loop can start a fresh session.

## Results log (append; newest at bottom)
| time | candidate/change | 1000 score | errors | 2nd run | adopted? |
|---|---|---:|---:|---:|---|
| start | rebase40 saved seed | 26.2% | 0 | — | seed |
| 21:30 | baseline recheck (saved policy vs saved) | 24.4% | 0 | — | reference |
| 21:21 | c1: end-R1 Lyney only with >=4 dice for a skill; end-R1 Illuga tank; R2 keep active Lyney/Illuga while skill playable | 23.9% | 0 | — | N |
| 21:25 | c2: remove unconditional end-R1 switch to Lyney (require >=4 dice + Lyney skill) | 15.6% | 0 | — | N |
| 21:30 | c3: R2 switch back to Linnea only if Linnea HP > 3 | 24.0% | 0 | — | N |
