# Deck 20 policy optimization — persistent loop state

Policy: `policies/linnea_jahoda_hydro_tulpa_otk.policy` (deck preset 20: Linnea + Jahoda + Hydro Tulpa — Fell OTK).
Baseline opponent for A/B: `policies/varka_sethos_columbina_pvp.policy` (deck 19).
Mirror: same policy vs itself (one game + trace per iteration).

## Test protocol (user rule)
- Use 1,000 games per test (`--simulate 1000 --duel-rounds 15`); for adoption require 3 independent 1,000-game runs (3,000 games) vs current saved policy (mirror) AND vs Varka PvP (compare recent saved baseline; also 3x when practical). 0 errors/draws expected.
- Single 1,000 run SD is ~1.6 points at p=0.5; do not adopt from single runs. Keep only logical, reproducible gains.
- Run mirror trace:
  `./target/release/gi-tcg-dummy --duel policies/linnea_jahoda_hydro_tulpa_otk.policy policies/linnea_jahoda_hydro_tulpa_otk.policy --simulate 1 --duel-rounds 15 > /tmp/mirror.txt 2>&1`
- Candidate test:
  `./target/release/gi-tcg-dummy --duel /tmp/cand.policy policies/linnea_jahoda_hydro_tulpa_otk.policy --simulate 1000 --duel-rounds 15`
  `./target/release/gi-tcg-dummy --duel /tmp/cand.policy policies/varka_sethos_columbina_pvp.policy --simulate 1000 --duel-rounds 15`
- On adoption: update policy, append MEMORY.md, self-test `./target/release/gi-tcg-dummy --self-test` (315), remove temp policies.

## Actual deck 20 cards (30)
2× A Blessing From 'M', 2× Chang the Ninth, 2× Cleaning Time, 2× Countdown to the Show: 3, 2× Fell Dragon's Awakening, 1× Flow Convergence, 1× Gambler's Earrings, 1× Genius's Upgrade Technique, 1× Lost Legacies in the Sand, 2× Master Adventurer, 2× Moonsign: Ascendant Gleam, 2× Narration Footnotes, 2× Strategize, 2× The Narzissenkreuz Adventure, 2× Treasure-Seeking Seelie, 2× Ultimate Surfing Buddy!, 2× Witch's Homework.
Generated tokens/summons: Purr-loined Treasure Flask (Jahoda), Silver Capybara, Friendly Companion, Fierce Companion, Lumi Impressive/Superduper, Half-Tulpa, items from Genius (Seed Dispensary 0-cost, Memento Lens, Lumenstone Adjuvant, Red Feather Fan, Parametric Transformer, NRE, Kusava).
DEAD rules/cards not in deck 20 (do not chase as improvements): To the Moon, Stormterror's Lair, Flowing Rings, The Legend of Vennessa, Moon and Homeland, Shadow of the Sand King, etc. Some policy lines mention them; edits there are no-ops.

## Adopted improvements (chronological)
1. **Hold Ultimate Surfing Buddy! for R2+** (removed R1 play): mirror +~2.1 (3x3000), Varka +~4.9 vs old baseline.
2. **Witch's Homework after first discounted Capture R1** when MA equipped and no MA in hand, to tutor second MA. Mirror 50.1 neutral; Varka 75.5 vs 73.6 (+1.9).
3. **Dead Linnea tutors**: `char_hp("Linnea") > 0` guard on R1/R2 Witch's Homework (To the Moon/Stormterror's Lair guards are dead/no-op). Varka +~0.9, mirror neutral.
4. **Reserve R1 tank die**: R1 Fell Dragon `total_dice >= 3 || not can_switch`; R1 Purr `total_dice >= 5 || not can_switch` so switch Jahoda still possible end R1. Mirror 51.2 (3k), Varka 74.2.
5. **Don't replay Silver Capybara** (`not has_summon("Silver")` in R1/R2; avoids wasted refresh + opponent Zeitlind heal from non-initial-deck token). Mirror 49.7 neutral, Varka 75.5 vs ~74.2 (+1.3).
6. **R2/R3 lethal fast-path before setup** when `enemy_hp` low: Memo/Superduper/Countermeasure/Capture(MA)/Capture paid(<=2)/Purr(<=3)/Jahoda Strike(<=2)/Hidden Aces(<=3). Mirror 51.3, Varka 76.8 (3k).
7. **Single Treasure-Seeking Seelie** (`not has_support("Treasure-Seeking Seelie")` R1/R2; duplicate support filled slots for marginal clue engine). Mirror 52.2, Varka 78.2 (3k).
8. (No-op correction) Removing `not ma_equipped` from R1 To the Moon is a no-op for deck 20 (card not in deck); do not count it.

- **Countdown to the Show: 3 solo senza MA**: le 2 regole di play R1/R2 ora richiedono `not ma_equipped && not hand_has("Master Adventurer")`; 3×1000 mirror vs saved 56.7/54.2/54.1% (avg 55.0%), vs Varka 88.1/87.4/87.1 (neutro). Countdown resta fodder di tuning. Adottato 2026-12-26.

## Rejected (do not retry blindly)
- R2/R1 fast-race block with `ally_alive <= 2` (mirror 44-46%, Varka 64-69%).
- R1 Ultimate requiring 2 summons / removing Ultimate entirely.
- Cleaning Time condition/removal variants (neutral).
- Fell Dragon moved early R1 / early R2 (worse/neutral).
- R2 Ultimate conditions (2/3/strong summons; neutral/lower).
- Switch Linnea R2 dice thresholds (2 vs 3 etc; neutral/worse).
- Flow Convergence HP>=4 (neutral), Flowing Rings bench (worse), mulligan Flow/A Blessing/Genius (neutral/worse), Lost R2 any-summon (worse), protect Friendly/Fierce/Silver from lowest tuning (mirror 45-48% worse), R2 Strategize total_dice>=1 (worse), R1 tank guards on Flow/Narz (neutral), keep Flow/Genius before Lost (neutral/lower).
- Gem/other item support bundles, Gambler equip (historically worse/rejected).
- Note: candidate changes involving dead cards are RNG noise; verify card is in deck 20 before believing an A/B change.

## Loop batch 1 (2026-12-26): 20 auto-iterations — 2 adopted, 18 rejected/skipped
- Adopted 9: **R2 Flow Convergence before Treasure-Seeking Seelie** (`10_r2_flow_before_seelie`): confirmation 3×1000 mirror [51.5, 51.0, 51.2] avg **51.23%**; Varka [79.0, 78.7, 76.6] avg **78.10%** vs base 77.43% (+0.67). New Varka base ~78.10%.
- Adopted 10: **R2 A Blessing requires Toy Guard usage >=2** (`19_r2_abless_toy_usage2`): confirmation 3×1000 mirror [52.1, 51.9, 52.6] avg **52.20%** vs saved policy; Varka [78.5, 77.6, 77.4] avg **77.83%** (base 78.10, -0.27 noise). New Varka base ~77.83%.
- Rejected single-run results (log in `POLICY_LOOP_LOG.md`): R1 Chang single (49.9/76.1), lethal <=4 (47.7/77.4), lethal Hydro skills (48.2/77.7), remove unconditional Cleaning (50.8/78.4), R2 Witch after MA (49.8/75.1), R2 Witch after Capture (50.7/76.7), R2 Moonsign before Genius (49.8/76.6), R1 Moonsign before Genius (50.8/77.5), R1 Flow before Seelie (51.0/77.1), R1 Countdown before Chang (49.3/78.5), R2 Countdown before Chang (48.2/75.8), R1 Strat hand<=7 (49.2/78.2), R2 Strat hand<=7 (50.5/77.4), R1 Silver A Blessing before Half (49.9/77.0), R1 Purr before Capture (49.3/76.8), Seelie hand<=8 (51.2/77.9; below confirm bar), Mulligan +Cleaning (46.2/78.1), R1 Witch dice>=2 (47.6/77.5).
- Current saved policy self-test 315/315.

## Loop batch 2 (28 candidates) and batch 3 (24 candidates) — no new adoptions
- Batch 2 (`POLICY_LOOP_LOG.md` section "Loop batch 2"): 28 candidates (R2 late A Blessing/Toy tweaks, mulligan keep removals, R2 skill/summon orderings, Hydro HP>=2, Strategize/Countdown hand-size thresholds, Cleaning Time unconditional removals, Capture dice>=2, Friendly Companion conditions, Fell before Purr, revert Flow/Seelie). Only `30_r2_swap_storm_savage` entered confirm3: mirror [51.4, 49.4, 49.9] avg 50.23%, Varka [78.4, 77.5, 78.7] avg 78.20% → rejected. `48_r2_seelie_before_flow_revert` entered confirm3: mirror [53.7, 49.6, 49.6] avg 50.97%, Varka [78.1, 78.2, 76.3] avg 77.53% → rejected at the time.
- Batch 3 (`POLICY_LOOP_LOG.md` section "Loop batch 3"): 24 candidates (R1/R2 switch thresholds, remove Linnea flag/switch, Purr/Fell/Sunyata early moves, Friendly once flags, mulligan removes/adds, Strategize/Lost ordering, Flow/Seelie ordering). Only `55_r2_switch_jahoda_dice3` entered confirm3: mirror [52.5, 49.4, 49.8] avg 50.57%, Varka [77.5, 77.0, 78.8] avg 77.77% → rejected.
- Follow-up confirm3 on near-miss single-run candidates: `60_r2_purr_before_burst` mirror 50.0/49.9/49.1 (Varka 76.4/75.8/77.7), `63_r2_sunyata_early` mirror 52.1/50.2/47.9 (Varka 76.5/77.4/75.2), `72_r1_strat_before_lost` mirror 48.5/51.0/51.4 (Varka 78.7/75.4/77.8), `52_r1_switch_jahoda_dice2` mirror 48.7/48.4/45.8 → all rejected/noise.
- Flow/Seelie order re-check: 24k total mirror games across batch1 confirm, batch2/3 confirms, and 12 fresh runs show the original order (Seelie before Flow) is ~50.4% vs current order (~neutral, within noise); Varka ~-0.5 for original order. Conclusion: `10_r2_flow_before_seelie` is effectively neutral/noise; leave current order as-is for now and do not count as a strong gain.
- Current policy unchanged since batch 1; self-test 315/315.

## Trace-driven 20-cycle session (2026-12-26) — 2 new adoptions
- Adopted 11: **R2 switch Linnea skips if Jahoda can use Savvy Strategy** (`&& !can_skill("Savvy Strategy")` on switch-to-Linnea rule): 7×1000 mirror avg ~50.1 (neutral), 4×1000 Varka avg 79.05% vs 77.13% before → strong Varka gain (+~1.9 pts), logical Savvy Strategy before switch. Confirmed with fresh runs.
- Adopted 12: **Friendly Companion only with high-value summons** `Fierce/Lumi/Half-Tulpa/Fell` (removed Toy Guard/Silver from R1/R2 conditions, added Fell): 4×1000 mirror 51.95% vs saved, 4×1000 Varka 78.6% (neutral within noise) → mirror gain +1.95 pts; logical save Friendly for valuable summons.
- 18 other trace-driven candidates rejected after 1,000 screen and/or 3×1,000 confirmation (details in `POLICY_LOOP_LOG.md` section "Trace-driven 20-cycle session"). Notable rejected: Genius unlimited hand, global fodder tuning, R2 Ultimate summon thresholds, remove unconditional Cleaning Time, Seed Dispensary, Gambler's Earrings, Narration slot guard, Countermeasure variants, Savvy-before-Strike, R2 Witch's Homework before setup, ULB tuning protection.
- Post-session current policy vs Varka 3×1,000: 77.8/77.1/77.6 (avg 77.5); self-test 315/315; temp files clean. Current saved policy includes c5e + c9b.
