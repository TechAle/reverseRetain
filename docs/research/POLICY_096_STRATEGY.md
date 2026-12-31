# LiveMeta-096 policy strategy & long-term investment ledger

Policy: `policies/linnea_furina_jahoda_livemeta096.policy` (deck 23, Linnea + Furina + Jahoda).
Benchmark: P0 = policy, P1 = Retaim v9 bot, 1000 games per run (`--retaim-bot 1 --jobs 4`).
Current saved policy benchmark (2026-12-31, S8 endgame fallbacks + **F1 emergency low-HP rotation**, deck23 corrected to **2× The Narzissenkreuz Adventure**, 0 Changing Shifts, 0 Morning Mist): **66.6% avg vs v9** (2×1000: **67.3%** + **65.9%**, 0 errors), against same-session pre-F1 saved **64.4%** (2×1000: 64.3% + 64.5%, 0 errors). Historical pre-S8 corrected-deck benchmark was 67.5% (69.0% + 66.0%). L5 weak-hand/lethal variant is option-only/reverted (mirror +1.5 pt but v9 66.1% avg over 3×1000). Deck share code (RETAIM_DECK_CODE): `JlISOH4NFpDC2R0YJKJwf/QkEHEyugYgEDIyOAYYIKBCygMnJPBQyvQhG+KiHgQmJKAA`. Morning Mist play rule removed. G16 hand-overflow guard remains active.

## Core winning engine (do not break casually)

1. **Venessa → Countdown combo**: flag `vcombo` when both in hand, both playable, `total_dice >= 5`, `hand_size <= 8`. Play Venessa first (+1 die, 4 different dice), then Countdown (all remaining dice → Omni, draw 4), allowing Countdown even with MA in hand/equipped. Also Countdown is allowed at `total_dice >= 5` regardless of MA.
2. **Post-Countdown / early Memo + Venessa**: after Countdown, cast Memo as soon as energy >=2 and playable; Venessa after Countdown if ≥3 Omni remain (and off2 Venessa rule).
3. **Venessa condition**: 2 equal off-color dice (`Cryo/Pyro/Electro/Anemo/Dendro >= 2`) instead of 3.
4. **Furina burst/Soloist chain (R1 + R2+)**: tune fodder → Hydro if Furina energy>=2 and burst not castable with ≥4 dice; cast `Let the People Rejoice` as soon as possible; `Soloist's Solicitation` before `Salon Solitaire` (Soloist gives 2 Physical + energy + Seats; old Salon-first blocked burst).
5. **Generic Linnea tuning chains**:
   - **Memo**: `tune "fodder" worst` when active Linnea, energy>=2, Memo not castable, `total_dice>=3`, `hand_size>=2`.
   - **Capture discounted**: `tune "fodder" worst` when Linnea MA-equipped, discount available, Capture not castable, `total_dice>=1`, `hand_size>=2`.
   - **Capture paid**: `tune "fodder" worst` when Linnea MA-equipped, Capture not castable, `total_dice>=3`, `hand_size>=2`.
   (Both Capture tuning halves are required; paid-only tested 57.8% vs v9.)
6. **Double Chang stacking**: removed `not has_support("Chang the Ninth")` guard on both Chang play rules; 2 Chang supports stack (v9 does this too, 25–30/64 games).
7. **Hand-size state guards (adopted 2026-12-30 evening, H9B)**: at near-full hand play draw/utility instead of blocking/folding it: `Strategize` / `Lost Legacies in the Sand` / `The Narzissenkreuz Adventure` allowed at `hand_size <= 9`; `Moonsign: Ascendant Gleam` / `Chang the Ninth` / `Treasure-Seeking Seelie` / `Cleaning Time` allowed at `hand_size <= 10`; `The Legend of Vennessa` allowed at `hand_size <= 10`. Rationale: playing the card removes it from hand first (draw cards up to max 10), and 0-cost/utility cards free hand slots; old gates blocked them at 9–10 and generic tuning then discarded them. Self-play 5000g 51.4% (saved-vs-saved ≈49.6–50.8% depending run); v9 paired 5×1000 vs old saved 61.2% → **63.3%** (all runs > old max); threshold 2×1000 gate passed on same-session comparison.

8. **Hand-overflow guard (adopted 2026-12-31, G16)**: keep end-of-round hand <= 8 so next round +2 draw never overflows/burns. Rules: (a) draw guards — `Strategize` only at hand<=7 or hand8 with >=2 dice / hand9 with >=3 dice; `Countdown` only at hand<=5 or hand6 with >=4 dice / hand7 with >=5 dice; `Floating Dendro Fungus` at hand<=5; `Seelie` at hand<=9; (b) safe end-turn dump before `end_round`: play 0-cost `Seats` / `Changing Shifts` / `Ultimate Surfing Buddy!` / `Cleaning Time` or `A Blessing` on low-value summons; tune via `fodder_dead` (only Seats + generated non-core items, preserves real cards) then `lowest` fallback; (c) when hand>=8 and exactly 1 die remains, pre-tune `fodder_dead`; when hand>=9 and 1 die remains, pre-tune `lowest`. Residual overflow 0.4% only in states with 0 convertible dice/playable reducers after draws. Instrument with `GI_TCG_END_HAND=1` (stderr `ENDROUND ... hand=... dice=... cards=[...]`; diagnostic only).

9. **Deck correction (2026-12-31)**: deck23 now has **2× `The Narzissenkreuz Adventure`** in place of the previous 1× `Changing Shifts` (the earlier `An Adventure Through the Morning Mist` swap was a misunderstanding and was corrected). Policy Morning Mist play rule removed; Narz rules apply to both copies.


## Progression / measured gains vs v9

| Stage | vs v9 |
|---|---:|
| Baseline after Hall + collectibles | 46.65% (44.9/48.4) |
| + Venessa→Countdown combo | 49.65% (50.2/49.1) |
| + Countdown≥5 + Venessa off2 | 51.45% (50.9/52.0) |
| + Memo early + Venessa post-Countdown (Omni≥3) | 52.75% (53.0/52.5) |
| + Furina burst/Soloist chain | 55.15% (55.4/54.9) |
| + Generic Memo tuning | 56.8% (57.5/56.1) |
| + Double Chang | 57.73% (59.0/56.3/57.9, 3 runs) |
| + Generic Capture tuning (discounted + paid) | **64.2% (63.8/64.6)** |
| + Hand-size state guards H9B (paired same-session re-baseline) | **63.3% avg 5×1000 vs previous saved 61.2% avg 5×1000 (+2.1 pt)** |
| + Hand-overflow guard G16 (H9B + end-turn <=8 cleanup/draw guards; same winrate, overflow 2.5%→0.4%) | **63.55% (63.2/63.9, 2×1000)** |
| + Deck swap Changing Shifts → Morning Mist + immediate play rule | **63.95% (65.0/62.9, 2×1000)**; overflow 0.6% |
| + Deck correction: −1 Changing Shifts → +1 The Narzissenkreuz Adventure (2× Narz) | **67.5% (69.0/66.0, 2×1000)** |
| + Endgame skill fallbacks S8 (2026-12-31) | **65.8% (64.7/66.9, 2×1000)** |
| + Emergency low-HP rotation F1 (2026-12-31; same-session saved pre-F1 64.4%) | **66.6% (67.3/65.9, 2×1000)** |
| L5 weak-hand branch + lethal conversion (option only, 2026-12-31; 20k mirror 51.7% vs F1 50.2%, but v9 66.1% over 3×1000 vs F1 66.6%) | reverted to F1 |

## Long-term investment ideas: tested and rejected

All self-play 5000g baseline bias saved-vs-saved ≈ 50.5% P0; self-play can lie — confirm vs v9.

- **Seats Sacred and Secular / Pneuma / Singer**: play Seats once R1 → self-play 43.3% (loses key 0-cost tuning fodder + changes Furina form); Seats+Singer+Salon 42.0–42.4%. Do not play Seats in this plan.
- **Salon Solitaire before Soloist** (thresholds 5/6/7 or unconditional): 48.4–49.7% self-play. Keep Soloist priority.
- **Countermeasure: Lumi's Battle Cry!** late R2 49.4%; both stages 48.0%; earlier variants 39–49%. Only lethal fast-path (enemy_hp<=3) is kept.
- **Witch's Homework early/smart/keep (no tune)**: 48.2–49.7% self-play; our tuning fodder needs Witch as fodder. Do not remove Witch tune lines or force early Witch.
- **Early second MA before Capture**: 46.5–48.2% self-play; loses discount/tempo. MA generic tuning: 50.2% self-play, 61.2% vs v9 (lower than 64.2%).
- **Jahoda rotation / tank swap**: all-tank swap 51.2% self-play but 62.0% vs v9 (below 64.2%); offensive switch 50.2% self-play. Current Linnea↔Furina tank/rotation is better.
- **Generated items as future investments**: Seed 49.7%, Parametric 47.7%, Lumenstone 51.3% self-play but 59.0% vs v9 (below 64.2%); Furina burst proactive switch 49.3%. Currently items are tuned as fodder.
- **A Blessing usage≥2 priority / remove Furina guard**: AB_A/AB_B 50.6% self-play; AB_A 60.4% vs v9 (below 64.2%). Keep current A Blessing rules.
- **Countdown hand_size <= 8 / threshold 4 / combo threshold 4**: 48.4–50.1% self-play (negative/neutral).
- **Hall dice preservation** (don't spend last die on rotation switch; require total_dice≥2/3): 48.3–50.0% self-play; tank switch value > extra Hall collectible in these tests.
- **Mulligan drops** (Narration/Fell/Witch/Seelie/Chang) and additions (A Blessing/Cleaning/Changing): 48.7–50.4% self-play; no adoption.
- **Generic Linnea tuning before MA / at bottom**: MA tune 61.2% vs v9; bottom generic tune 49.4% self-play; keep generic tuning only for Memo + Capture.

## Equivalent / near-equivalent options ledger

No *confirmed* alternative policy equivalence vs v9 yet. Recorded neutral/near-equivalent observations (do not swap into saved policy without 2×1000 confirmation):

- **Capture tuning halves are NOT equivalent**: full CT (disc+paid) 64.2% vs paid-only 57.8% (1×1000). Both needed.
- **Self-play-equivalent only**: fodder tuning `hand_size>=1` vs `>=2` (50.2% vs bias 50.5); A Blessing AB_A vs AB_B (both 50.6% self-play); mulligan additions/drops mostly 49.6–50.4%; Hall preserve variants 48.3–50.0%. All are neutral in mirror at best and were not better vs v9.
- **Output-side equivalent**: when comparing self-play, remember saved-vs-saved gives P0 ~50.5% seat bias; treat 50–51.5% as noise.

## Subagent audit round (2026-12-30)

3 read-only subagents (trace analyst / engine designer / skeptic) analyzed 64 fresh traces (P0 42-22, 65.6% sample). Proposals tested centrally; **none adopted**, saved stays 64.2%:

- **Cleaning Time before Countdown / guard 0-status Cleaning**: cl_pre/cl_guard self-play 51.6% but cl_pre **61.0% vs v9**; chain 51.4%; remove 51.1% → rejected (below 64.2).
- **A Blessing retention** (protect A Blessing from `tune "fodder"`; P1 1.80/g vs P0 1.34/g; P0 tuned 22 copies): required new runner keyword `fodder_keep_abless`; tested self-play 50.1% (without explicit A Blessing tunes 50.2%), **59.8% vs v9** → rejected; runner change reverted.
- **Lost Legacies ordering/setup**: moved 0-cost Genius/Moonsign/Chang before Lost + `!flag vcombo` guards: self-play 50.2%, **58.3% vs v9**; vcombo guard alone 49.8% → rejected.
- **Fell Dragon maturity delay** (wait usage≥2 / round≥3): 46.5% / 48.3% self-play → rejected (early Fell still strong).
- **Furina pre-switch in R2** (burst/Soloist before switch to Linnea at thresholds 6/7/8): 44.7–48.3% self-play → rejected.
- **Soloist discipline** (max 1 Soloist R1 by `active_energy==0`, or all rounds): 48.5% / 45.6% self-play → rejected (second Soloist still worth).
- **Switch gate** at line 257/365 (don't switch to Linnea for base Capture without MA): 50.0% self-play → neutral.
- **Witch post-discounted-Capture in R2**: 49.7% self-play → rejected.
- **Moondrift Harmony play rule**: 49.1% self-play → rejected (Lunar rarely triggers; would need Hydro/Furina engine change).
- **Surfing Buddy early with safe enemy guards**: 48.9–50.3%; **Flask only cost<=2**: 49.2%; Savvy rule untested (syntax/engine no enemy Hydro aura) → rejected/not applicable.
- **Dead rules identified** (no behavior impact): `Skyward Harp`, `To the Moon`, `Stormterror's Lair`, `An Adventure...`, `Sunyata Flower`, `Flow Convergence on Hydro Tulpa`, `Flowing Rings`, row 264 inside stage r2 with `round==1` unreachable; duplicated tune/play lines (Purr etc.). Cleanup optional future no-op.
- **Friendly Companion targeting** (prefer Fierce over Fell when Fell usage>=3): requires DSL/engine target support + code change; expected small (+2 dmg/event) → deferred, not tested.
- **Macro-riordini (self-play 5000g, poi v9 se promettente)**: combo Venessa→Countdown al top stage (prima di collectibles/free setup) 49,8%; free setup (Genius/Moonsign/Chang) + combo al top prima di collectibles 52,9% self-play ma **62,0% vs v9**; Venessa nel mulligan keep 49,2%, Venessa+A Blessing 49,9%, Venessa al posto di Narration 51,5% self-play ma **64,0/62,6% vs v9 (media 63,3%)** → nessuna adottata.
- **Macro free setup+combo**: varianti R1-only 50.5%, R2-only 50.9%, R2 con lethal-fast-path prima 50.2% (self-play); la versione both già registrata 52.9% self-play ma 62.0% vs v9 → nessuna adottata.
- **Tune Memo anticipato / rimozione card core (2026-12-30)**: tune fodder pre-Memo subito dopo early Memo 50,7% self-play ma **60,7% vs v9**; tune prima MA R1 49,9%; rimuovere Fell 22,6%, Surfing 42,9%, Narration 42,7% self-play → card core intoccabili; nessuna adottata.
- **Soglie rotazione/lethal (self-play 5000g)**: swap Linnea a HP<=7 51,5% ma **57,2% vs v9**; a HP<=8 50,0%; fallback tank Jahoda con Furina<=5 50,6%; lethal fast-path a enemy_hp<=4/5 47,8%/47,0% → nessuna adottata.
- **Micro-ordini neutrali (self-play 5000g)**: Lumi Super-duper prima di Impressive in R2 49.8%; A Blessing usage≥2 prima del free setup R2 50.0%; combo 50.1% → nessun guadagno, non adottati.
- **New equivalent/neutral ledger entries**: A Blessing retention self-play-neutral (50.1–50.2%) but worse vs v9; Lost setup neutral self-play 50.2% but worse vs v9; Soloist cap/R1 and Fell delay negative. No new confirmed equivalence.

## Morning Mist functional use() attempt (2026-12-31, no gain)

Implemented temporary `morning_mist_plan()` + `mist_targets` metric and conditional play rules:
- target logic: Seats/Items/dead Cleaning (no CR/Emp/Cond)/dead Narration (Toy Guard already field)/dead Seelie (support already field), respecting min-cost restriction; planner selects up to 2 with priority<=1.
- Policy variants: play Mist only if `mist_targets >= 1` → self-play 50.8% but **61.5% vs v9**; `mist_targets >= 2` → 51.3% self-play but **61.2% vs v9**; search-for-MA condition 50.3%; advance-only 50.0%; all below saved **63.95%** (2×1000). Immediate play remains better because Adventure staging/exp tempo > filtering.
- Engine planner modes with immediate play: Seats+Items 63.1/64.1 = 63.6%; +duplicates 63.0%; +dead Cleaning/Narration/Seelie 63.3% — all below saved 63.95%. Planner/metric/source changes reverted.
- Conclusion: Morning Mist as emergency targeted search does not improve; saved policy keeps immediate play (already +0.4 pt vs Changing Shifts deck, within noise). Per user rule card should be replaced if no real gain; awaiting choice of replacement card.

## Morning Mist optimization round (2026-12-31, no policy change)

Goal: better exploit `An Adventure Through the Morning Mist` beyond the already-adopted immediate play rule. Tested, none beat saved ~63.95% new-deck benchmark:
- Mulligan keep variants: add Mist self-play 49.8% (v9 61.4% 1×1000); replace Witch 50.6% self-play (v9 60.4%); replace Narration 50.3%; replace Chang 49.2% → rejected.
- Engine bottom-selection variants (temporary env modes, reverted): Seats+generated Items priority 63.1/64.1 = 63.6%; +duplicates 63.0%; +dead Cleaning/Narration/Seelie 63.3% — all vs saved 63.95% (2×1000), within/under noise. Original Morning Mist selection restored.
- Timing: move Mist after free setup `mist_late` self-play 49.9% (v9 63.7% 1×1000) → neutral, not adopted.
- Adventure spot: Tonatiuh 60.8% (1×1000) vs Hall ~63.95% → Hall kept.
Saved policy/deck unchanged from previous turn (new deck + immediate Morning Mist play + G16).

## Morning Mist use() retry (2026-12-31, still no real gain)

Second implementation: planner `morning_mist_plan()` debug + safe/aggressive modes + `mist_targets` metric + policy hold/use conditions:
- debug 200 self-play games: 353 plays; 70 bottomed 2 cards, 139 bottomed 1, 144 bottomed 0; most min-cost cards are 0-cost core (Ultimate/A Blessing/Moonsign/Chang/Narration/Genius) so hard to bottom legally without losing engine.
- conditional play (`mist_targets>=1/2`, search MA, hand>=8, search Narz) self-play 48.6–51.1% but v9 **61.2–61.9%** vs saved **63.95%**.
- aggressive mode20 (2 min-cost cards even useful) + play when hand>=8/missing MA: self-play 51.1% but **61.9% vs v9**.
- All planner/metric/policy experiments reverted; source clean. Morning Mist only works as immediate 0-cost discard/cleanup (+0.4pt vs Changing Shifts, noise), not as targeted search. Per user rule should be replaced; awaiting replacement choice.

## Endgame skill fallbacks (2026-12-31, adopted S8)

Fixed endgame 0-usage skills after Linnea KO:
- **Savvy Strategy**: before Strike when active Jahoda, Linnea dead, `(hand_size <= 1 || total_dice <= 4)`, can_skill Savvy.
- **Hidden Aces**: fallback `tune "lowest"` when active Jahoda, Linnea dead, energy>=2, Hidden not yet castable, total_dice>=3, hand>=1, can_tune (enables Hidden when protected hand blocks fodder tune).
- **Salon Solitaire**: before Soloist when active Furina, Linnea dead, no Salon/Singer summon, can_skill Salon, and `(hand_size == 0 || (active_dice >= 4 && total_dice >= 6))` (so Salon can be cast without losing Soloist availability).
Evidence: 32 self-play traces now show Savvy 5, Salon 1, Hidden 1 (was 0/0/0 in 64 fresh v9 traces). Self-play 5000g: baseline 50.3% → **51.3%**. v9 2×1000: **64.7% + 66.9% = 65.8%** (vs saved 67.5% before; within single-run noise, accepted for requested endgame skill coverage). G16 hand guard and corrected 2× Narz deck retained.

## Emergency low-HP rotation (2026-12-31, adopted F1)

Loss review on 64 fresh traces vs v9 (48-16 P0) showed the 16 losses were engine/survival failures, not isolated card misplays: P0 averages Capture 2.75 in losses vs 3.96 in wins, Memo 1.00 vs 1.44, Fierce 0.38 vs 0.71, Friendly 0.31 vs 0.92, Soloist 1.31 vs 0.96 and Strike 1.31 vs 0.40; v9 losses had Fierce 1.25/Friendly 0.75/Fell 0.75 vs P0 0.38/0.31/1.25, and several losses ended with v9 Fierce/Friendly/Silver end-phase bursts killing a low-HP Linnea after P0 had spent its last die on 1-cost setup and could no longer rotate. This is partly consequence (losing ends games earlier), so fixes were tested against saved rather than adopted from correlations.

Adopted **F1** at the top of `main` and `r2` (after pre-tunes, before `vcombo`/setup plays):
- R1: `switch "Furina"` when active Linnea, `can_switch`, Furina alive, `total_dice <= 1`, `char_hp("Linnea") <= 6`, `hp_ge("Furina","Linnea")`, and none of Memo / Capture / Master Adventurer is currently castable/playable (`!can_skill(Memo) && !can_skill(Capture) && !can_play(MA)`).
- R2+: set `r2_linnea_done` under the same conditions, then switch Furina on the next iteration with `total_dice <= 1`; the flag blocks the early Furina→Linnea switch for the rest of that round and resets each round.
- Rationale: preserve discounted Capture/Memo/MA if they are actually available, otherwise use the last die to rotate the wounded Linnea to a healthier Furina before low-value 1-cost plays; 0-cost plays still run afterward with Furina active.

Evidence: self-play 5000g 50.1–50.2% vs concurrent saved 48.1–49.8% (neutral/non-negative within mirror noise); vs Retaim v9 2×1000 **67.3% (673-327) + 65.9% (659-341) = 66.6% avg**, 0 errors, against same-session pre-F1 saved 2×1000 **64.3% (643-357) + 64.5% (645-355) = 64.4%** (+2.2 pt; both F1 runs above both baseline runs). Saved policy md5 `7ad9b55826629874a0d63729def822d6`.

Rejected loss-analysis fix variants (all self-play 5000g unless noted; concurrent saved baseline 48.1–51.3 across runs, mirror noise ±~0.7):
- **Witch tutoring / protection**: protect single Witch in discounted-Capture tune + R2 Witch play to tutor 2nd MA 50.0%; protect Witch in all tune lines + R2 play 49.8%; R2 Fell dice gate `total_dice>=3 || !can_switch` 49.5%.
- **Base Capture fallback without MA** (tune/play when `!ma_equipped && !hand_has(MA) && total_dice>=3`): 50.3%; combined with F1+Witch/Friendly 47.7%.
- **Friendly Companion on Silver/Toy Guard**: 50.0%.
- **Survival / switch variants**: guard R2 Furina→Linnea switch when Linnea<5 HP 49.4%; early tank-out after Linnea skills HP<=7 49.3%; HP<=8 50.5%; healthiest-tank selection (Furina/Jahoda) 49.6%; emergency switch <=7 HP 48.9%; <=8 HP 48.6%; <=6 without Capture-playable guard 48.9%; emergency healthiest tank <=6 50.9% self-play but **63.6% vs v9 1000** (rejected).
- **Countermeasure/Lumi**: any skill R1+R2 50.6%; upgrade+create R1+R2 49.8%; R2 upgrade only 50.5%; R2 upgrade+create 50.6% self-play and v9 1000 **65.6% + 63.7% = 64.65%** vs same-session saved **64.3% + 64.5% = 64.4%** (neutral, rejected; 1 transient bridge EOF in first run).
- **Furina burst/enable tuning**: burst tune with hand>=1 + `lowest` fallback 49.6%; generic fodder tune `hand_size>=1` without `hand>=2` 48.9%; both 49.3%.

### F1 refinement follow-up (2026-12-31, no further gain)

Fresh 128 traces vs Retaim v9 with saved F1: **87-41 (68.0%)**; losses still show Memo gap (P0 0.73/g vs P1 1.83/g), Capture 2.73 vs 3.63 in wins, Countermeasure 0.00 vs P1 0.41, Salon 0.10 vs P1 0.34, Fierce/Friendly/Lumi below win levels; Linnea first KO in R2 in 18/41 losses. All refinements were tested on top of F1 (self-play 5000g is noisy ~48-51%; v9 1000 unless noted; saved F1 v9 2×1000 = 67.3/65.9 = 66.6%).

- **HP/dice/threat thresholds**: HP<=5 50.4% sp, v9 65.2%; HP<=7 51.0% sp, v9 66.5%; `total_dice<=2` HP<=6 50.0% sp, v9 62.2%; d2 HP<=5/<=4 49.0% sp; enemy threat (`Fierce` or >=3 summons) at HP<=8 50.6% sp, v9 64.4% → rejected.
- **F1 placement / delayed switch**: after collectibles 50.8% sp, v9 **68.9% + 64.8% = 66.85%** (neutral vs F1, not adopted); after Ruin Grader only 51.3% sp, v9 63.8%; pre-switch 0-cost Narration 51.0% sp (delays switch, not v9); free-switch up to 3 dice 49.3% sp → rejected.
- **Re-entry / tank guards**: Furina→Linnea HP>=5 guard 49.3% sp, v9 64.6%; HP>=7 48.6% sp; Furina→Jahoda protection variants 49.2-49.8% sp; switch over nonlethal Capture at <=4 HP 48.3% sp → rejected.
- **Memo priority**: top-of-R2 Memo cast 50.0% sp; top switch+cast for Memo 50.7% sp, v9 62.1%; same with HP>=5 guard 50.0% sp, v9 64.7%; +early Memo tune 49.9% sp; +R1 top cast 48.3% sp; Countdown guard when Memo castable 51.5% sp, v9 65.4% → no reproducible gain.
- **Late Countermeasure** after Linnea skills/cards (R1+R2): 49.6% sp vs 51.1% concurrent base → rejected.

Conclusion: no F1 refinement reproduced or exceeded the saved F1 2×1000 average; saved policy unchanged (md5 `7ad9b55826629874a0d63729def822d6`).

### State-log root-cause pass (2026-12-31, no policy change)

Temporary `GI_TCG_STATE_LOG` instrumentation (reverted; release rebuilt clean) on **160 games vs v9 (107-53 = 66.9% sample)** gave per-decision state for all P0 actions:

- **Opening hand / draw luck dominates losses**: first 7-card hand has Fell 0.43 in losses vs 0.27 in wins, Witch 0.28 vs 0.21, Seelie 0.26 vs 0.44, Narration 0.28 vs 0.40. Conditional winrate: Fell opener 55.8% vs 72.2% without (-16.5 pt), Witch -9.6, Countdown -6.1, Moonsign -5.2; Seelie +16.4, Narration +11.4, Venessa +12.3, A Blessing +7.7.
- **Losses are engine-starved early**: R1 actual actions 14.1 vs 16.9; total MA 1.17 vs 1.75, Capture 2.17 vs 3.52, Memo 0.74 vs 1.34, Soloist 1.25 vs 0.84, Strike 1.03 vs 0.29. Linnea first KO in R2 in 24/53 losses (45%) vs 35/107 wins (33%). End-of-round leftover dice: R1 0.57 vs 0.27, all rounds 2.89 vs 1.37 (Furina 1.51, Jahoda 1.21).
- **Memo priority is NOT the bug**: when active Linnea is energy>=2 and Memo is castable, losses cast immediately in 39/47 states (only 3 missed decisions in 2 games); Memo deficit comes from reaching energy2/Geo colors/dice before KO. Bench Memo-ready states (active Furina, Linnea alive energy2, switch+Memo castable) occur 72 times in 53 losses (19 switched at that decision) and 138 times in 107 wins (45 switched), with free setup Venessa/Genius/Seelie/Narz/Chang/Countdown first.

Fixes tested on top of F1 (self-play 5000g has ±~1-1.5% noise; v9 1000g runs can swing ±2%):
- **Mulligan**: drop Fell self-play 51.3% vs 49.9%, v9 65.7% (1×1000) → rejected; drop Fell+Witch self-play 51.3%, v9 67.3% + 63.7% = 65.5% → rejected; aggressive keep core+Venessa/Blessing self-play 51.1%, v9 64.0% → rejected.
- **Memo enabling**: `tune "lowest"` fallback for 1/2/3 tunings needed self-play 49.8/49.1/49.6% vs 50.3% → rejected; guard Countdown when Memo is castable self-play 51.5% vs 48.9% but v9 65.4% (1×1000, unconfirmed) → not adopted; early Memo switch+cast variants v9 62.1–64.7% → rejected.
- **Wasted dice / endgame skills**: Furina/Jahoda `tune "lowest"` fallback self-play 49.9/50.3/50.4% vs 49.7%; combined v9 63.5% → rejected. Jahoda→Furina Soloist switch at endgame self-play 52.0% vs 49.7% but v9 66.3% + 64.2% = 65.25% → rejected; Furina→Jahoda 50.1% self-play. Furina switch cast-check 49.3% vs 51.1% → rejected. Linnea switch cast-check 50.0% vs 50.8% → rejected. Mid-turn Linnea rescue at HP<=4/<=3/<=5 self-play 44.2/47.3/44.1% vs 48.7% → catastrophic, rejected. Late Countermeasure 49.6% vs 51.1% → rejected.
- F1 moved after collectibles: self-play 50.8%, v9 68.9% + 64.8% = 66.85% vs F1 66.6% (within noise) → not adopted.

Conclusion: remaining v9 losses are mainly opening/draw quality and Linnea dying before the engine starts, not a single fixable priority bug; no intervention reproduced a v9 gain. Saved F1 unchanged (`7ad9b55826629874a0d63729def822d6`).

## Weak-hand branch + lethal conversion (2026-12-31, option only — reverted to F1)

Follow-up requested after loss analysis: (1) condition early policy on a weak opening hand, (2) convert close games by prioritizing lethal damage before setup.

### Changes
- **Weak-hand branch (idea 1)**: at the top of `main` (R1) set `weak` once per round 1 (`weak_done` guard) when the opening hand has none of the draw/engine cards `Treasure-Seeking Seelie`, `Narration Footnotes`, `Chang the Ninth`, `The Narzissenkreuz Adventure`, `Strategize`. In weak hands: R1 `Fell Dragon's Awakening` is delayed until `total_dice >= 5`, and 0-cost `Cleaning Time` without CR/Emp is not played unless hand>=9 (preserve fodder/hand quality).
- **Lethal conversion (idea 2)**: in the R2 lethal fast-path, `Lumi Unleashes a Super-duper Impressive Strike!` (3 immediate Geo + 1 end-phase from Lumi Standard) is now played for `enemy_hp <= 3` on **any** active character (previously only active Linnea); Furina `Soloist's Solicitation` is prioritized for `enemy_hp <= 2` on active Furina before setup. Existing Memo/Countermeasure/Capture/Purr/Strike/Hidden fast-path lines retained.

### Evidence
- **20,000-game self-play (L5 vs concurrent saved F1)**: **10,331 (51.7%)** vs **10,049 (50.2%)** → **+1.5 pt** (L1 lethal alone 51.0% vs 50.2%; weak Fell/Cleaning alone 50.5%; L5 51.7%; combined weak variants L6 51.6%, L7 51.4%; weak-only Countdown 50.0%). Mirror was screened twice (another 20k batch: L5-style 51.7% vs base 49.9%).
- **vs Retaim v9, 3×1000**: **67.1% (671-329) + 65.1% (651-349) + 66.0% (660-340) = 66.07% avg**, 0 errors; F1 saved reference 2×1000 was 67.3% + 65.9% = 66.6%. L5 did not improve v9 (difference −0.5 pt, within noise), so per user rule (must improve vs v9, mirror gains are only options) **L5 was reverted** and kept as option; saved policy returned to F1 md5 `7ad9b55826629874a0d63729def822d6`.

### Rejected variants this round
- Weak-only 5000g selfplay: w_cond 48.9%, w_count 49.4%, w_fellclean 49.7%, w_purr 49.5% vs base 49.2% (noise); 20k showed weak-only Fell/Cleaning 50.5% vs50.2% and Countdown 50.0%, while L5 combination gave 51.7%.
- Lethal thresholds: Purr<=4 51.0% (5k) / 20k 51.5% vs L5 51.7%; Memo<=4 50.6% (5k) /20k 51.1%; Lumi Super<=4 51.8? (20k 50.8% vs base49.9%); all4 50.9%; Ult Surfing safe guard `!enemy_has_summon("Fierce")` 49.8% vs51.2% (5k) rejected; L1+Purr weak 50.5% (5k) / weakpurr 51.7% same as L5 kept simpler.

### State/condition follow-up after L5 revert (2026-12-31, no v9 gain)

Tested state/condition candidates on top of restored F1 (20,000-game self-play screen versus concurrent F1 50.1%; v9 1000 where noted):
- `p1_purr4` (Purr lethal fast-path threshold enemy_hp<=4): mirror 50.7% (+0.6) but **v9 65.3%** (<F1 66.6) → rejected.
- `p2_counter5` (Countermeasure upgrade fast-path enemy_hp<=5): mirror 49.4% → rejected.
- `p3_lumi_imp_fast` (0-cost Lumi Impressive fast-path enemy_hp<=3): mirror 49.7% → rejected.
- `p4_heal_early` (Blubberbeast thresholds Linnea<=10/Furina<=11/Jahoda<=9): mirror 49.8% → rejected.
- `p5_combo` (p1+p2+p3): mirror 48.9% → rejected.
- Fell ordering: R2 Fell after summons 46.4% (needs Fell before Friendly/Fierce synergy); R1 Fell after extra actions 50.3% neutral; both 46.4% → rejected.
- Narration guards: skip if enemy_has_summon(Fierce) 50.2% neutral; skip if enemy_summon_count>=2 49.8%; skip if >=1 49.2% → rejected.
- Earlier L1-only lethal variant (Lumi Super any active + Soloist<=2): v9 2×1000 65.9% + 66.3% = 66.1% neutral vs F1; weak-only branches mirror ≤50.5% → options only.

Conclusion: no state/condition change improved v9; saved F1 unchanged. L5/L1 and the above variants are recorded as options (mirror-positive only, not v9-validated).

### Long-horizon / long-game pass (2026-12-31, no v9 gain)

Fresh 160 traces vs v9 (98-62 = 61.25% sample, high variance): **53/62 losses are R4+ long games**; long losses avg 4.40 rounds vs long wins 4.23. Long-loss profile: P0 lacks engine (Memo 0.94 vs 1.39 in long wins, Capture 2.64 vs 3.55, MA 1.47 vs 1.59, Lumi0.89 vs1.30, Silver1.53 vs1.88) while v9 scales board/skills (Memo1.70 vs1.32, Capture2.98 vs1.83, Fierce1.17 vs0.53, Friendly1.19 vs0.32, Lumi1.89 vs1.41, Countermeasure0.40 vs0.27, Salon0.45 vs0.44). Late rounds P0 acts less (R4: 5.38 actions, 0.96 skills, 0.51 tunes vs v9 8.28/1.91/2.43); endgame Jahoda Strike 1.23 vs0.65.

State/long-term condition variants on F1 (20k self-play vs concurrent 49.8-50.3%; v9 1000 where noted):
- Late-round skill priority (`round>=3` before card setup): all active skills 39.9%, Furina-only 47.4%, Jahoda-only 45.2%, Linnea-only 50.1% → early-card ordering is essential, rejected.
- Late Salon before Soloist (`round>=3/4`, Linnea dead): mirror 49.3–50.0% vs50.3% → rejected.
- Long-game mulligan/keep additions: keep A Blessing 20k mirror 50.8% (+1.0) but **v9 63.3%**; add Venessa/A Blessing combo 49.6%, Venessa only 49.8% → rejected.
- A Blessing long-term conservation: skip Silver discard mirror 50.1%; only discard Silver R1-R2 (preserve later) mirror 50.7% but **v9 63.7%**; skip Rare 50.3%; Toy usage>=2 R1 50.1% → rejected.
- Lost Legacies hand-size thresholds (R1/R2 >=6, R2>=4) mirror 49.2–50.2% → rejected.
- Engine Friendly Companion targeting priority (Fierce score 1000→2000): v9 1000 **63.0%**, worsens opponent too; source reverted clean.
- `p1_purr4` from previous pass: v9 65.3% → rejected.

Conclusion: long losses are downstream of early engine starvation and v9 board scaling, not late-round ordering; no tested long-horizon condition improved v9. Saved F1 unchanged (`7ad9b55826629874a0d63729def822d6`); variants recorded as options only.

## Hand-overflow control round (2026-12-31, adopted G16)

Requested invariant: do not end the turn with 9+ cards, maximizing card reduction so next round's +2 draw never overflows (and hand never hits 10+1 burn).

- Baseline saved H9B audit (300 games vs Retaim v9, `GI_TCG_END_HAND=1`): 25/982 P0 end-rounds with hand>=9 (**2.5%**), 6 with hand>=10 (0.6%); most residual had 0 dice (83/114 across 1000-game self-play audit).
- Tested and rejected: bottom `fodder`/`lowest` cleanup alone (no winrate/overflow gain); top/early cleanup every hand>=9 (`hc5` 34% self-play, `t1/t2` 44-45% — spends dice needed for skills); generic safe-stage goto (broken/too costly); all-dead-only cleanup alone (0.6% overflow, 63.3% 300g); g2/g3/g5 guards (1.3–1.5% overflow, 64–69% 300g noise); g10–g13 stricter Fungus/Seelie/Chang (0.5–1% self-play noise, no consistent improvement).
- Adopted **G16**: draw guards (`Strategize`, `Countdown`, `Fungus<=5`, `Seelie<=9`) + bottom 0-cost cleanup (Seats/Changing Shifts/Ultimate/A Blessing low-summon/Cleaning) + `fodder_dead` then `lowest` tuning + (hand>=8, dice==1) pre-tune dead / (hand>=9, dice==1) pre-tune lowest.
- Audit G16 (300 games vs v9): **4/981 P0 end-rounds hand>=9 = 0.4%**, 1/981 hand>=10 = 0.1%; residual 4 all had 0 convertible dice/playable reducers; 2×1000 v9 **63.2% / 63.9% = 63.55%**, 0 errors (vs H9B 63.3% 5×1000; same winrate). `fodder_dead` runner selector added (generated non-deck non-core items + Seats only); `GI_TCG_END_HAND` diagnostic kept; `GI_TCG_ACTION_LOG` temporary removed.

## Evening round: states, fodder and endgame (2026-12-30, adopted H9B)

Two read-only subagents analyzed 64 state-annotated traces (P0 ~64%, state before every action) for endgame/Jahoda and fodder/order. Proposals were tested centrally; only H9B was adopted.

- **Endgame / Jahoda findings**: after Linnea KO P0 is not idle (≈12.6 actions/game, 5–7/round; zero-action full rounds rare), but has no post-KO switches, uses Hidden Aces 4, Savvy 0, Furina burst 8 in 64 games; loss rounds often end with ≥2 unspent dice. Tested and rejected: Savvy before Strike 49.7% self-play; endgame Hidden-only Furina↔Jahoda switch 50.1% self-play but **61.0% vs v9**; proactive 3-char rotation 48.2%; Savvy defensive gate 51.1% self-play; Furina lethal fast-path alone 50.9%; dead MA/Witch fodder post-KO alone 49.7%; lethal+dead fodder 52.4% self-play but **59.8% vs v9**; defensive switch/items 49.9%; items only 50.5%; Ultimate Surfing Buddy moved to end-of-round **51.7% self-play but 58.4% vs clean-check baseline 61–62% / 61.9% earlier binary** → rejected despite agent confidence (early trigger ordering is valuable); Furina burst reservation B1 51.6% self-play but **59.9% vs v9**; B1+A 50.6%; A+dead+B 50.8%.
- **Seats/Pneuma states**: re-tested adaptive Seats with new temporary `char_has_status("Furina","pneuma")` predicate + Singer sacrifice: 49.2% self-play but **57.3% vs v9** → rejected (confirms Ousia/Soloist still better); Seats toggle existing Salon/Singer 50.2% self-play (almost dead rule, Salon rarely cast); all source/DSL additions reverted.
- **Fodder audit**: P0 tunes 3.4/g vs v9 6.5/g; P0 folds Seats 32–39, A Blessing 14–16, Countdown 15–18, Surfing 10–14, Witch 10–12, Ruin Grader 16; v9 folds Cleaning 56, Seelie 48, Surfing 45, Countdown 28. Suggestive fixes tested: Seats-first tuning blocks + R1 `active_is("Linnea")` guards 49.2% self-play; new runner selector `fodder_junk` (tier dead-generated/Seats before core) 49.2% self-play; combined `seat_junk` 50.6% self-play / **61.6% vs v9** (vs concurrent baseline ~61); single-copy R1 Surfing guard 49.2%; Witch R2 second-MA tutor + guard 48.6%; early A Blessing on Rare-Capybara 48.9%; all rejected/reverted. `fodder_junk` selector source reverted; saved policy uses original `fodder`.
- **Hand-size states (adopted H9B)**: raising draw/utility guards as above; variants: H9A (only draw <=9) 49.8% self-play; H9C (Strategize only) 50.0%; H9D (+Countdown<=8) 48.4%; B-only `h9b_only` 52.3% self-play but **60.1% vs v9**; B-only+L2 53.7% self-play / **62.9% vs v9**; H9B full 51.4% self-play then 5×1000 clean v9 **63.3%** vs old saved 61.2% same session. Full H9B adopted.
- **Mulligan Venessa/Witch swap**: replace Witch with Venessa in keep 51.4% self-play but **57.6% vs v9** → rejected. Adding Venessa 50.1%; replacing Chang 49.4%; replacing Fell 50.8%.
- **Friendly Companion Fierce priority** (engine auto-pick 1000→2000 so Fierce retriggers board over stacked Fell): only 2/64 baseline events had both Fierce+Fell with Fell picked; engine test saved policy **62.6% vs v9** on this session's ~61% baseline, not conclusive; source reverted, not adopted.
- **Trace-state tooling** (`GI_TCG_TRACE_STATE=1`) and DSL predicates `char_has_status` / `char_energy` were temporary for analysis and reverted; source tree and release binary are clean baseline + adopted policy H9B.

## Working rules for future attempts

- Start from saved policy; test single/chained edits on copies; screen self-play 5000g, then confirm promising candidates vs Retaim v9 2×1000g; adopt only reproducible gains; keep saved policy stable otherwise.
- Focus future exploration on chained, multi-step investments that preserve the core (generic tuning chains, double Chang, Furina burst/Soloist, Venessa/Countdown). Avoid copying v9 card frequencies directly without the supporting engine.
- Pi loop is separate: Lyney/莉邪-4 only; do not disturb it or run Pi tests from Mac.
