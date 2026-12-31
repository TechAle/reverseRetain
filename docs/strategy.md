# Genius Invokation TCG 7.3.50 — Strategy Notes (Linnea decks)

> **Workflow rule (user):** optimizing an existing deck always starts from its
> saved policy + deck and proceeds by incremental swaps/measurements; never rewrite
> the policy from scratch ("don't reinvent the wheel"). For Linnea+Illuga+Klee use
> `linnea_illuga_klee.policy` as the base (16.27 current baseline on 10k).
> **Parallelize independent tests whenever possible (user):** independent policy
> variants/simulations/deck probes should run in parallel (separate temp result files
> to avoid interleaved output), serializing only true dependencies or shared rebuilds.


Living notes from headless Rust simulator testing (`genshin-tcg/rust-sim`).
All card behavior below is based on the local data plus the Rust sandbox implementation
(`src/engine.rs`, `src/effects.rs`); engine quirks are marked **[engine]**.

## 1. Testing protocol

- Dummy: 100 HP, passive (no enemy actions except generated enemy summon effects).
- Horizon: 2 rounds, including End Phase of Round 2.
- Primary metrics: mean total damage, median, P10–P90, max, and **MA R1** =
  `Master Adventurer` equipped during Round 1 (target ≥ 90%).
- Benchmark command:

```bash
cd genshin-tcg/rust-sim
./target/release/gi-tcg-dummy --policy policies/<file>.policy --simulate 10000
```

- Policy DSL: ordered `try` rules inside stages, fallback to next rule on failure,
  optional `-> goto stage`, flags, conditions. The parser/runner live in
  `src/policy/{parser.rs,runner.rs,mod.rs}`.
- Performance: ~10k games in 5–20 s depending on policy length; rules are re-parsed once
  per process and data is cached (`OnceLock`).

## 2. Results so far (Rust headless policies)

| Deck (preset) | Policy | Mean dmg | MA R1 | Notes |
|---|---|---:|---:|---|
| Linnea + Furina + Columbina — MA (deck 2) | `linnea_furina_columbina.policy` | **23.01** | 93.2% | Median 23, P10 19, P90 27, max 37 (30k; −2 Countdown +2 Opera Epiclese; policy pass §3.24: Geo-tuning fallbacks, no Countdown plays, R2 Furina switch after burst, mulligan without Witch + Opera) |
| Linnea + Furina + Columbina — Fell Dragon (deck 12) | `linnea_furina_columbina_dragon.policy` | **22.90** | 95.2% | Median 23, P10 19, P90 27, max 38 (30k; -2 Countdown +2 Opera Epiclese; policy pass §3.23: Geo-tuning fallbacks, no Countdown plays, R2 Furina switch after burst) |
| Linnea + Amber + Xiangling — MA (deck 7) | `linnea_amber_xiangling.policy` | **26.58** | 97.5% | Median 26, P10 23, P90 30, max 34 (30k; Emperor→Amber bench swap identical damage, Amber never used; share code `J6Dg8hQPASAg494OJzDy5H8OBELiRGogJmKgBsEYDKISBIIgKEEgA/QQDzJCAyogIjAA`; Turnfire fix applied) |
| Linnea + Furina + Albedo — MA (deck 1) | `linnea_furina_albedo.policy` | **24.23** | 97.3% | Median 24, P10 20, P90 29, max 34 (30k on current build; −1 Shadow +Opera Epiclese, mulligan +Opera; historical table 24.51@old build; current saved baseline 24.12) |
| Linnea + Furina + Illuga — Silver OTK (deck 18) | `linnea_furina_illuga_silver_otk.policy` | **25.24** | 72.3% | Median 26, P10 17, P90 33, max 43 (10k; Furina start Salon R1, MA/Silver R1, R2 Fierce/Friendly combo + second MA + burst/Lumi; Quick Knit → Fell Dragon's Awakening played late R2 after summons/attacks to inherit Summon-Zone discard stacks) |
| Linnea + Hydro Tulpa + Jahoda — Fell Dragon (deck 13) | `linnea_hydro_tulpa_jahoda.policy` | **23.15** | 94.8% | Median 24, P10 17, P90 29, max 37 (30k games; same deck/share code; policy-only optimization pass §3.21: burst/Lumi priority, R2 tutor/extra Capture/Cleaning ordering, no Countdown/Mist plays) |
| Linnea + Furina + Illuga — NEW (deck 8) | `linnea_furina_illuga.policy` | **23.86** | 96.7% | Median 24, P10 21, P90 27, max 36 (30k; −Elk +Opera Epiclese; policy pass §3.27: Geo-tuning fallbacks, energy Capture, Cleaning both-status gate, R2 Furina switch after burst, no early Narration) |
| Linnea + Columbina + Fischl — MA (deck 3) | `linnea_columbina_fischl.policy` | **21.98** | 98.0% | Median 22, P10 19, P90 25, max 32 (30k; same deck/share code; policy pass §3.22: burst/Capture/MA Geo-tuning fallbacks, energy Capture before burst, Cleaning/status gating) |
| Linnea + Eula + Freminet — MA (deck 4) | `linnea_eula_freminet.policy` | **22.74** | 95.2% | Median 23, P10 19, P90 27, max 32 (30k; −2 Vennessa +2 Opera Epiclese; policy pass §3.25: Geo-tuning fallbacks, energy Capture, preserve Silver/Fierce tokens, no Changing Shifts/early Narration) |
| Linnea + Hydro Tulpa + Columbina — MA (deck 5) | `linnea_hydro_tulpa_columbina.policy` | **25.01** | 96.0% | Median 25, P10 20, P90 29, max 39 (30k on current build; −2 Morning Mist +Opera Epiclese +Flowing Rings(2nd); policy pass §3.31: Geo-tuning fallbacks, energy Capture, Cleaning both-status gate, no early Narration) |
| Linnea + Mavuika + Furina — MA (deck 6) | `linnea_mavuika_furina.policy` | **24.23** | 94.3% | Median 25, P10 16, P90 29, max 33 (30k; −2 Morning Mist +2 Opera Epiclese; policy pass §3.28: Geo-tuning fallbacks, Cleaning Emp gate, kept R1 Salon priority) |
| Linnea + Illuga + Mavuika — MA (deck 9) | `linnea_illuga_mavuika.policy` | **24.53** | 97.3% | Median 24, P10 22, P90 29, max 33 (30k; −Mist −Surfing +Opera +Cleaning; policy pass §3.29: Geo-tuning fallbacks, energy Capture, Cleaning status gate, no early Narration, mulligan +Opera) |
| Linnea + Jahoda + Mavuika — MA (deck 10) | `linnea_jahoda_mavuika.policy` | **23.05** | 97.5% | Median 23, P10 20, P90 27, max 34 (30k; −2 Vennessa +1 Genius +1 Opera; policy pass §3.26: Geo-tuning fallbacks, energy Capture, Cleaning status gating, no early Narration) |
| Linnea + Illuga + Klee — Crystallize/Lava (deck 11) | `linnea_illuga_klee.policy` | **16.24** | — | Median 17, P10 12, P90 20, max 23 (20k games; no MA; Turnfire/Remelting/Sparkborne/Klee charged rules implemented) |
| Linnea + Furina + Jahoda — MA (deck 0) | `linnea_furina_jahoda.policy` | **27.60** | 99.6% | Median 28, P10 25, P90 31, max 41 (30k on current build; policy-only deep pass §3.33: Salon reservation/fallback tuning→100% Salon, Cleaning gate, R2 burst/MA2 tune fallbacks, Moon copied-MA keep, Friendly/Moondrift/Blessing slot engine, Lost Legacies MA guard; deck unchanged; baseline 25.38 current build, historical 25.70 old build) |

## 3. Core engines and card combos

### 3.1 Master Adventurer (MA) + Capture Protocol (Linnea) — main engine

- Cost 1 Geo + 1 Unaligned; must equip on active Linnea.
- On equip: summons enemy Rare-Colored Capybara (usage 2), immediately uses Capture
  Protocol for free (2 Physical, +1 Linnea Energy, triggers Capture token effect).
- MA discount: **once per round**, Linnea's Capture Protocol costs 2 fewer Unaligned
  (1 Geo + 2 Unaligned -> 1 Geo). The free immediate Capture does **not** consume it.
- After each Capture with MA equipped: reduce 1 random enemy summon usage by 1 and add:
  - Rare-Colored Capybara -> **Silver Capybara**
  - another enemy summon with remaining usage ≥ 2 -> **Friendly Companion**
  - another enemy summon with remaining usage < 2 -> **Fierce Companion**
- **Pros**: best R1 consistency/damage engine; 4 direct damage R1 for MA + discounted
  Capture; generates Silver/Fierce tokens; Energy for Linnea burst.
- **Cons**: requires Geo; active character must be Linnea; random capture target when
  both Rare and enemy Toy Guard are present.
- **When/how**: always prioritize in MA decks. In R1, equip MA before playing Narration
  if you want the free Capture to hit Rare (Silver); play Narration after free Capture
  so enemy Toy Guard is available for the discounted Capture (Fierce).
- **Ordering trick**: if you play Narration before MA, the free Capture can hit enemy Toy
  Guard (Fierce) instead of Rare, trading the Silver token for an earlier Fierce token.

### 3.2 Silver Capybara + Fierce Companion (Ferocity pop)

- Silver Capybara token: cost 0; summon Silver (usage 2). End Phase: heal most injured
  ally 1 HP; whenever **another** friendly summon deals damage, gain +1 Ferocity (each
  damage instance counts — e.g. Salon's extra Hydro hit is a separate instance).
  When Silver's usage hits 0 it is discarded and deals Physical DMG equal to Ferocity.
- Fierce Companion token: cost 1 Unaligned; summon Fierce (usage 1). End Phase: deals 2
  Physical, then triggers the End Phase effects of all other friendly summons (usage > 0)
  in entry/summon-list order.
- **Key ordering**: play Silver **last**, after Toy/Salon/Fierce (and after Dragon/Lumi
  if present), so Silver gains Ferocity from their damage before popping. Fierce placed
  before Silver can give Silver a second trigger in the same End Phase:
  - Toy, Silver, Fierce (Fierce before Silver? see nuance):
    - Order `[Toy, Silver, Fierce]`: loop Toy (u2→1), Silver (u2→1), Fierce (2 dmg +
      retrigger Toy → expires, Silver → expires and pops with accumulated Ferocity).
    - Order `[Toy, Fierce, Silver]`: Fierce retriggers Toy (expires) and Silver (u2→1),
      then loop Silver triggers again and pops; this is usually slightly worse for
      Ferocity because Toy/Salon retriggers happen after Silver inside Fierce's loop
      depending on list order. Preferred: `[Toy, Silver, Fierce]` (or generally Silver
      before Fierce only when you specifically need Fierce to expire Silver/Toy in the
      same End Phase).
- **Cons**: Silver refresh in R2 uses `takeMax` (same-name summon refresh; cannot stack
  two Silvers). Never play a second Silver in R2 if an existing Silver is at usage 1
  and you need it to pop this round — refreshing to usage 2 delays its pop to R3.
  Silver fresh in R2 without Fierce only triggers once (u2→1) and deals no pop damage.
- **When/how**: play Silver in R1 whenever there is another summon (Toy/Salon/Fierce) so
  it either pops R1 with Fierce or accumulates Ferocity and pops in R2. Do not play
  Silver R1 if it is the only summon (it would pop for 0 later).

### 3.3 Narration Footnotes + Toy Guard

- Cost 0: both sides summon Toy Guard (usage 2): End Phase deals 1 Physical to the
  opposing active character / dummy.
- Enemy Toy Guard is a Capture target: with ≥2 usage it yields Friendly Companion; after
  one Capture reduction (<2 usage) it yields Fierce Companion. Thus Narration is the
  enabler for Fierce tokens.
- With Fierce on field and Toy usage 2, Fierce's retrigger makes Toy expire in the same
  End Phase (2 total damage from Toy + Fierce stack).
- **Pros**: free damage, free Capture fuel, pairs with Fierce/Silver/Dragon.
- **Cons**: enemy Toy Guard hits your active character at End Phase (irrelevant for dummy
  race usually); duplicate Narration only refreshes usage to max 2 (no stacking).
- **When/how**: play R1 before discounted Capture if you want a chance at Fierce; or after
  MA free Capture to guarantee Silver from Rare. Refresh with second copy in R2 when
  Toy usage < 2 (condition `summon_usage("Toy Guard") < 2`).

### 3.4 Salon Members (Furina)

- Furina skill, cost 3 Hydro (requires switching to Furina unless already active).
- Summons Salon Members (usage 2). End Phase triggers: 1 Hydro; if any friendly character
  has HP ≥ 6, also 1 piercing self-damage to least-injured and 1 extra Hydro damage
  **[engine]**. In practice early game it produces two Hydro damage instances per trigger.
- **Pros**: 2 triggers per cast (R1 cast gives value in R1 and R2 End Phase), Hydro aura
  for Geo Crystallize/Lunar-Crystallize, each Hydro hit feeds Silver Ferocity (+1 per
  instance), good with Fierce retrigger.
- **Cons**: needs 3 Hydro + switch cost (or free switch Changing Shifts / Seats tuning);
  consumes a summon slot (competes with Toy/Fierce/Silver/Dragon); recasting in R2 often
  costs more dice/cards than the extra trigger yields (Jahoda test: skipping R2 recast
  gained ~+1.8 mean). Recasting only refreshes usage to 2, giving at most one extra
  trigger in R2 unless Fierce retriggers it.
- **When/how**: cast R1 whenever affordable; switch Furina last in the round if you have
  no more Linnea actions; use Seats Sacred and Secular (0-cost generated at battle start)
  or surplus fodder to tune dice to Hydro. Prefer skipping R2 recast unless spare dice.

### 3.5 Lumi package (Linnea burst / Countermeasure)

- Linnea skill `Countermeasure: Lumi's Battle Cry!` (2 Geo): creates `Lumi Unleashes an
  Impressive Strike!` in hand; if one is already in hand, converts it to
  `Lumi Unleashes a Super-duper Impressive Strike!`.
- Linnea burst `Memo: Survival Guide in Extreme Conditions` (3 Geo + 2 Energy): deals
  3 Geo, heals all allies 1, creates `Impressive Strike` in hand.
- Playing `Impressive Strike` (0): summons Lumi: Super Power Form (usage 1; End Phase
  2 Geo). Only if no Lumi summon on field.
- Playing `Super-duper Strike` (0): deals 3 Geo immediately + summons Lumi: Standard
  Power Form (usage 1; End Phase 1 Geo).
- **Trick**: to get both Lumi forms, play `Impressive Strike` **before** `Super-duper`
  (Superduper does not check for existing Lumi in this engine; Impressive checks). If both
  Impressive and Superduper are in hand, playing Impressive first gives 2 Geo EP + 3
  immediate + 1 Geo EP = 6 damage total from the pair.
- **Pros**: good Geo conversion for leftover Geo dice; Lumi summons expire at End Phase
  (usage 1), providing summon-discard triggers (e.g. Fell Dragon +1 Effect), Geo damage,
  and another damage instance for Silver Ferocity.
- **Cons**: one summon slot each; Countermeasure bursts can be expensive (2 Geo each);
  without Geo dice it is dead.
- **When/how**: burst first when Energy ≥ 2 and 3 Geo available; then Countermeasure
  conversion/creation; play Superduper immediately (free 3 dmg even if summon slot is
  full — summon fails but direct damage still happens); play Impressive only with a free
  summon slot.

### 3.6 Fell Dragon's Awakening + summons that expire ("dragon variant")

- Cost 2 Matching dice: summons Fell Dragon (usage 1). End Phase: 1 Piercing + 1 per
  Effect stack (max 4 stacks -> 5 Piercing). While on field, each card discarded from
  Summon Zone gives +1 Effect; each support discarded gives +1 Usage.
- **Pros**: Piercing ignores shields; high ceiling if stacks accumulate before its
  trigger; pairs with Toy/Silver/Fierce/Lumi expirations; A Blessing From 'M' can discard
  a summon while Dragon is on field for +1 stack and dice.
- **Cons [engine/structural]**: occupies one of 4 summon slots; Fierce's retrigger also
  triggers Dragon early (it can fire before later expirations/discards); Fierce itself
  expires after retriggering others, so its discard does not buff Dragon in the same
  trigger; support discard extension is hard in 2 rounds (Stormterror's Lair usage 3 can
  only be used once per copy per round because discount resets each round); Fell Dragon
  variants in the tested Furina+Columbina list produced only ~0.5 dmg/game from Dragon
  and were not better than Salon/Silver lines (22.04–22.12 vs 22.19).
- **When/how**: play Dragon as the 4th summon, after Toy and Silver and (if using Fierce)
  after Silver before Fierce; order `[Toy, Silver, Fierce, Dragon]` gave Dragon 3
  Piercing in the ideal scripted test. Use A Blessing From 'M' only as a situational
  discard/fuel; avoid if it kills Silver/Toy value unless the extra stack/dice enables a
  bigger line.

- **Fell Dragon + Hydro Tulpa + Narzissenkreuz/Sunyata (deck 13)**: Narzissenkreuz
  Adventure creates Tonatiuh (draw 1 if duplicate weapon; Adventure if duplicate faction;
  Tonatiuh converts a die to Omni and draws at exp 2). Sunyata Flower discards Tonatiuh
  -> Fell Dragon +1 Usage (and 2 random supports, next support costs 1 less). Hydro Tulpa's
  Branching Flow triggers whenever a non-Half-Tulpa summon leaves play (Toy discarded by
  Blessing, Fierce/Lumi/Toy/Silver expiring, etc.) if Tulpa HP >= 3: Tulpa takes 2
  Piercing and summons the first free Half-Tulpa (usage 2, End Phase 1 Hydro; when
  discarded heals Tulpa 2). Per user ruling this can fire multiple times in one round,
  limited by HP >= 3 and the 4-summon cap. This is a high-variance combo deck without
  Feasting: max 40 with full stacks, but average only ~20.8 without Feasting because
  assembling Fell+Sunyata+Tonatiuh+Narration+Toy/Blessing consistently is hard.

### 3.7 A Blessing From 'M'

- Cost 0: choose a friendly summon to discard; convert its usage into up to 2 basic
  element dice of different types; if usage ≥ 3 heal most damaged ally 2.
- **Engine auto-choice [engine]**: prefers discarding Toy Guard (lowest score), then
  Half-Tulpa (slight bonus), strongly avoids Silver Capybara (+100 score) and **Fell
  Dragon (+1000 score; never discard Fell if another summon exists)**. Do not play it
  when only Silver/Fell is on field unless you accept losing it.
- **Hydro Tulpa loop**: discarding Toy Guard with Blessing gives up to 2 dice + +1 Effect
  stack to Fell Dragon and triggers Branching Flow -> Half-Tulpa. With 2 Narration + 2
  Blessing the Toy->discard loop can repeat multiple times in one round (each discard
  gives dice and Fell stack; Branching Flow can also fire repeatedly per user ruling).
  Narration must be allowed to re-play when only *our* Toy is missing, even if the enemy
  Toy still exists.
- **Pros**: converts expiring/low-value summons into dice + frees a summon slot; can fuel
  missing plays (dragon stack, burst, missing 1–2 dice) for 0 dice cost.
- **Cons**: discarding Toy/Lumi loses future End Phase damage/retrigger/Ferocity; don't
  use blindly when Toy is about to deal 2×1 + feed Silver Ferocity.
- **When/how**: use when a summon is low value/spare, when slots are full and you need to
  make room, or to reach a key cost threshold; most policies currently keep it as tuning
  fodder unless specifically built for discard (e.g. Dragon line).

### 3.8 Elemental Tuning (universal color fixing)

- Discard one card from hand; convert one die to active character's element.
- **Best fodder** (check `can_tune_useful`: requires an off-color non-Omni die):
  duplicate Silver Capybara (keep one if none on field; all copies if Silver is on field),
  `Shadow of the Sand King`, `An Adventure Through the Morning Mist`,
  `Lost Legacies in the Sand` (after Arcane used or when enabling key play),
  `A Blessing From 'M'` when no useful non-Silver summon target exists,
  duplicate `Flowing Rings` when Linnea already has rings,
  `The Legend of Vennessa` / `Countdown to the Show: 3` when not playable now,
  duplicate `Fierce Companion` when Fierce already on field,
  `Narration Footnotes` when Toy usage already ≥ 2,
  `Moon and Homeland` in R2, `Seats Sacred and Secular` when Salon is already cast or in R2.
- **Pros**: turns dead cards into needed Geo/Hydro; preserves Omni/exact element dice for
  key costs (engine payment solver prefers exact non-Omni For "same" and preserves
  Geo/Hydro for element requirements).
- **Cons**: consumes cards and one action per conversion; sometimes sacrifices a card
  that would have generated more value (e.g. Narration for R2 refresh, second MA, Fierce
  token, Adventure before it can draw). Keep protected hand cards when possible.
- **DSL `fodder` query (engine addition)**: `try tune "fodder" worst` picks the lowest-cost
  non-protected card (protects Master Adventurer, Sunyata Flower, Fell Dragon in runner);
  useful when hands contain random generated supports. Note: in some decks plain
  `lowest` (no protection) still scored better because it could sacrifice situational
  combo pieces for crucial Geo fixing.
- **Ordering**: tune surplus fodder **before** Seats (when Salon still might need Seats
  tuning) and before using key element dice; conversions to Geo help Linnea burst/Capture/
  Countermeasure; conversions to Hydro help Furina Salon/normal attack.

### 3.9 Draw / tutor / dice engine

- **Master Adventurer** tutors: `Witch's Homework` (1 Matching, draws 1 Talent),
  `Stormterror's Lair` (2 Matching support, draws 1 Talent, once/round discount 1 die on
  next Talent or skill with original cost ≥4; usage 3), `To the Moon` (1 Matching, draws
  Location; gives CR = 1 + support count; with 0 supports draws Lair with CR1 so total
  To the Moon + Lair = 2 dice, same as Lair alone, and thins deck; after a support is on
  field To the Moon draws another Lair with CR 2 = 0 cost).
- **In Every House a Stove** (Arcane, 0 dice): R1 draws 2 Talents if deck initially has
  ≥4 different Talents, 1 Talent if ≥2 different, else 0; R2+ draws Round−1 cards (max4).
  It is always in opening hand. Needs at least one non-MA Talent (e.g. Crossfire or
  Molten Mail with Linnea/Emperor/Xiangling) to draw 1. Note engine Witch's Homework CR
  clause checks `starting_talent_distinct >= 3` [engine]; Linnea+Emperor+Xiangling can
  reach only 3 distinct Talents (MA, Crossfire, Molten Mail) and adding a third distinct
  Talent dilutes Stove/Lair/Witch hits, often not worth it.
- **Strategize** (1 Matching, draw 2): best generic draw; keep hand ≤8 to avoid discard
  overflow.
- **"Revelrous Beats"** (2 Unaligned): draw 2, then create **1 Omni** if the hand contains
  >1 Weapon card and **1 Omni** if it contains >1 Artifact card (max 2 Omni). The counts
  are checked **after** drawing; only cards tagged Weapon/Artifact count (Master Adventurer
  is a Talent, not an Artifact). This is a strong missing draw+dice piece for artifact/
  weapon-heavy shells (duplicate Shadow of the Sand King, Flowing Rings, etc.) and can
  turn two off-color dice into 2 cards plus up to 2 Omni. Play at hand ≤8 to avoid overdraw.
- **Quick Knit** (1 Matching): choose a friendly summon and grant it +1 Usage. In 2-round
  sims it only adds damage when used in R1 on a usage-1 summon that will otherwise expire
  after R1 EP (Fierce Companion, Lumi Super/Standard, Fell Dragon) so it triggers again
  in R2 EP; usage-2 summons already trigger both rounds. Auto-target picks the best-value
  summon (Fierce > Fell > Lumi Super > Guoba/Pyronado > ...). Prefer playing it late in R1
  only if a die is spare; early use can steal dice from core actions.
- **Countdown to the Show: 3** (3 Matching, converts all dice to Omni + draw 4):
  powerful hand/color reset; requires 3 same/Omni dice; discard effect places Countdown 2
  at bottom of deck in this engine (rarely relevant in 2-round horizon). Play only with
  hand ≤7 to avoid overdraw loss.
- **The Legend of Vennessa** (3 Matching -> 4 distinct basic dice): net +1 die but random
  basic types without Omni; good only if you have surplus same/off-color dice and need
  any extra die; often tuning fodder in fixed-color decks.
- **Elemental Resonance: Woven Waters / Woven Stone / Woven Flames**: 0 cost +1 die of
  that element (deck element requirement). Always play; free value/fixing.
- **Elemental Resonance: Fervent Flames** (cost 1 Pyro): next Pyro-related reaction by
  the current active character deals +3. Engine stores `fervent` status on active char and
  only applies to DmgSource::Character whose char_idx == active. Best used in R2 before
  Linnea's Geo burst on a Pyro aura (Pyro Crystallize): +1 base Crystallize +3 Fervent
  = +4 extra burst damage (and Lava Blessing trigger).
- **The Bestest Travel Companion!** cost **2 Unaligned -> 2 Omni dice**: net dice neutral,
  only color fixing. Not a free 0-cost card.
- **Heavy Strike**: cost 1 Matching; next Normal Attack deals +1, +1 additional if
  Charged Attack. Engine sets `charged_attack = dice.len() % 2 == 0` at start of each
  Action Phase and does not recompute mid-round **[engine]**; starting with 8 dice (even)
  makes Heavy Strike effectively +2 damage to the next Normal Attack (including MA's free
  Capture and Capture Protocol). Promising in Linnea/MA decks to boost Capture damage.
- **Genius's Upgrade Technique** (0 cost): creates 1 random Item card + grants Empowerment
  to 2 highest-cost cards; Empowerment currently does not modify cost/damage in engine
  [engine]. **Cleaning Time** (0 cost): creates 1 random basic die if hand has CR, +1 die
  if hand has Empowerment (max 2) [engine]. Combo: Genius's Upgrade -> two Cleaning Time
  copies = up to +2 free dice for three 0-cost slots; Cleaning Time alone is dead.
- **Flowing Rings** (0 cost artifact): draw 1 after Normal Attack once/round; free cycle
  on Linnea/Capture decks; duplicate becomes tuning fodder.
- **Moon and Homeland** (0 cost): after next card played this round, create a copy at
  start of next round; good copies: MA (another free Capture + Silver), Fierce token,
  Narration (R2 refresh), Silver; low value if copied card is situational.
- **An Adventure Through the Morning Mist** (0 cost): bottom up to 2 lowest-cost cards
  then draw same; engine heuristic bottoms only low-value surplus cards (extra Silver,
  duplicate Flowing Rings, Lost Legacies after arcane used); risky/weak otherwise.

### 3.10 Lava Blessing / Pyro-Geo package (Linnea + Emperor + Xiangling, Klee)

- **Elemental Transfiguration: Lava Blessing**: only legal with exactly Pyro+Geo team
  elements (Linnea+Emperor+Xiangling or Linnea+Illuga+Klee; not Linnea+Mavuika+Furina
  because Anemo/third element breaks it). Auto-plays at round start from hand/deck into
  Support Zone and converts up to 4 dice into 2 Pyro + 2 Geo (only once unless recreated).
- **Pyro Crystallize trigger**: when the opponent has Pyro aura and takes Geo damage,
  Pyro Crystallize deals +1 dmg, adds 1 Shield, discards Lava Blessing from Support Zone,
  and creates **Lava Blessing: Turnfire** in hand.
- **Lava Blessing: Turnfire** (2 Pyro support): Roll Phase fixes 2 Pyro + 2 Geo; while
  you have any Shield status (Crystallize shield or Enduring Rock), Pyro and Geo DMG +1
  up to 3 times per round. **Remelting** (3 Geo support): same roll fixing; after opponent
  takes Pyro/Geo DMG gain 2 Shield (once/round). Both tokens are now in `data/cards.json`
  and wired in `damage_enemy`/`roll_dice_values`.
- **Klee / Spark / Charged Attack**:
  - Charged Attack is now evaluated from **current dice parity** (`dice.len() % 2 == 0`)
    before every skill, not fixed at round start. With an even number of dice, Klee's
    Kaboom! is a Charged Attack.
  - Explosive Spark (1 use; 2 with Pounding Surprise equipped) reduces Kaboom! Pyro cost
    by 1 and adds +1 dmg (Kaboom! now uses `bonus_damage`; earlier engine bug ignored it).
  - Pounding Surprise (3 Pyro): equip Klee + immediate Jumpy Dumpty (3 Pyro dmg) + Spark
    with 2 uses. Sparkborne Magic (1 Pyro, Hexerei): equip Klee + Spark and after a
    Charged Attack deals +2 Pyro dmg (up to 2/round).
  - Sparks 'n' Splash burst still only logs the opponent-side status in this engine
    (dummy never acts, so no practical effect).
- **Klee + Linnea Crystallize line (deck 11)**: Klee applies Pyro with Jumpy Dumpty /
  Pounding Surprise -> switch Linnea -> Countermeasure ×2 turns Impressive into Superduper
  -> Superduper Geo triggers Pyro Crystallize, adds Turnfire and Shield -> Turnfire
  boosts later Pyro/Geo hits. Tested alternative line "Linnea double Countermeasure ->
  Klee skill -> Superduper/Covenant of Rock -> Klee charged Kaboom": ~12.2 mean, worse
  than Klee-first/Linnea-second (~16.2). Deck 11 remains low (~16.2) because many preset
  cards are inert/fodder and there is no MA/Furina engine.

### 3.11 Engine simplifications / unimplemented or approximate effects

These matter for policy decisions; do not expect full official behavior in this sandbox:

- **Furina burst `Let the People Rejoice` (audited 2026-12-25)**: deals 2 Hydro and sets Universal Revelry (duration 2). After that, every time your active character takes DMG (including friendly/piercing/0-damage events) or is healed, gain 1 Revelry stack; each stack adds +1 to the next non-Piercing friendly damage instance and is consumed one per instance; stacks persist after the duration expires until consumed.
- **Columbina**:
  - `Eternal Tides` (3 Hydro): 1 Hydro dmg + **Gravity Ripple effect** (End Phase 1 Hydro,
    usage 2; it is an effect, not a summon, so it does not feed Silver Ferocity or occupy a
    summon slot; it resolves before player summons in End Phase).
  - `Moonlit Melancholy` (3 Hydro + 3 Energy, audited): creates **Lunar Domain first**, then deals 3 Hydro (so domain +2 applies to a Lunar-Charged triggered by the same hit). Domain: +2 DMG to your Lunar-Charged inflictions, its Lunar-Charged summons Thundercloud with damage 3, Lunar-Bloom attaches 3 CR instead of 1, Lunar-Crystallize creates 3 Moondrift Harmony instead of 1; enemy receives 3 random-hand-card Conductive on Lunar-Charged; usage 3 decremented only when an opponent receives a Lunar reaction; recast refreshes max 3.
  - `Moondew Cascade` (Normal Attack): 1 Hydro; after 4 accumulated Lunar reactions received by opponents in the match, once/round if hand has a CR card, put a random CR card from hand on top of deck and deal 1 Dendro.
  - Passive: with Linnea/Columbina in team, converts Hydro Crystallize into Lunar-Crystallize (+1 DMG, create Moondrift Harmony); Columbina also enables Lunar-Charged (Thundercloud 2, no damage bonus, Conductive on entry/gain usage) and Lunar-Bloom (+1 DMG, CR on random non-free hand card). Gravity Interference (gts 112174): at Action Phase start if Columbina alive gain 1 ready trigger; once/round after opponent receives any Lunar reaction deal 1 normal matching elemental DMG (Electro/Dendro/Geo; can shield/react; Lunar-Charged hit reapplies Electro).
  - Hydro Crystallize requires Hydro aura + Geo attack or Geo aura + Hydro attack; the
    reaction consumes aura. Pyro Crystallize is relevant for Lava Blessing/Fervent.
- **Moondrift Harmony** (2 Geo, audited): summons Moondrift (usage 2, End Phase 1 Geo +1 per extra Harmony effect; same-name refresh) or enhances existing Moondrift effect +1; when effect reaches 3, deal 3 Geo immediately and reset effect to 1. It is an Event Card (Fast Action); created by Lunar-Crystallize (3 copies under Lunar Domain and Illuga CR can apply).
- **Albedo**: `Book of Blinding Light` talent equips on Albedo, summons Solar Isotoma
  (usage 3; End Phase 1 Geo) + creates 1 random basic die; `Abiogenesis: Solar Isotoma`
  skill also summons Solar Isotoma (usage 3); `Rite of Progeniture: Tectonic Tide` burst
  deals 4 Geo (+2 if Solar Isotoma is on field). Albedo/Book were tested in the
  Furina+Albedo policy but **dropped** because Solar Isotoma competes for the 4-summon
  slot with Fierce/Moondrift; Illuga/Elk = mostly fodder/passive.
- **Jahoda**:
  - `Savvy Strategy: Splitting the Spoils` (3 Anemo? engine cost from data): 2 Anemo dmg,
    +1 Agile Switch, creates/CRs Purr-loined Treasure Flask, then auto-switches to the
    next character (in engine forced automatic switch can be awkward for policy).
  - `Hidden Aces` burst: 3 Anemo + Robots effect (End Phase 1 elemental dmg, usage 2;
    healing text is simplified in engine).
  - Purr-loined Treasure Flask: cost 4 Unaligned, deals 2 Anemo + 1 Anemo.
  - `Katheryne`: engine only logs, switch-as-fast-action not enforced; `Ultimate Surfing
    Buddy!` randomly triggers an existing summon EP effect heuristically.
  - Jahoda testing: skip recasting Salon in R2; use Cleaning Time + Genius's Upgrade for
    free dice; Narration after discounted Capture so enemy Toy survives for R2 Fierce.
  - **Optimized Jahoda policy findings**: 25.70 mean / MA R1 99.4% (30k games), no
    Bestest Travel Companion. Katheryne is unimplemented (only logs; switch-as-fast-action
    is not enforced), so it is replaced by Moon and Homeland: copy MA before playing MA in
    R1 (guarantees a second MA in R2), copy Narration Footnotes if MA is already equipped
    (guarantees R2 Toy/Fierce), otherwise tune it as Geo fodder. Ultimate Surfing Buddy!
    stays as fodder. Best-in-slot overall was Bestest x2 (26.13), but the user rejects it;
    without it the Moon-and-Homeland list is the best non-Bestest version (original
    Katheryne build measured 25.71 with the same policy, i.e. Moon is neutral-to-better
    with real utility). Mulligan keeps MA, Witch's Homework, To the Moon, Strategize,
    Flowing Rings, Narration, Genius and Shadow (drops Lair, Cleaning Time, Moonsign).
    Key R2 fixes: when Linnea already has 2 Energy, skip paid Strategize/Shadow/Lost
    Legacies dig for Narration; cast burst then play Lumi Impressive after Fierce/Silver
    if a slot remains (or Countermeasure -> Super-duper when 2 Geo spare); extend Geo
    tuning to Strategize, To the Moon, Lair, Blessing, Silver, Narration, Changing
    Shifts/Leave It to Me! and Moon; play Changing/Leave only when no free switch is
    active so spare copies remain fodder; switch back to Linnea with spare R1 dice.
- **Optimized Albedo policy findings**: 24.51 mean / MA R1 98.1% (30k games) without
  Heavy Strike or Bestest. 2x Flowing Rings replace 2x Heavy Strike and are kept in
  mulligan (MA, Narration, Witch's Homework, Lair, To the Moon, Strategize, Flowing
  Rings); spare Rings copies are tuned to Geo. Changing Shifts/Leave It to Me! are played
  only when no free switch is active so extra copies remain fodder; Surfing Buddy is
  played with >=2 summons. Albedo/Book remain passive/fodder because Solar Isotoma
  competes with Fierce/Moondrift for the 4-summon cap.
- **Illuga**:
  - Passive first generated card each round gets Cost Reduction (`illuga_cr_round`).
  - Skills (Dawnbearing Songbird 3 Geo -> 3 dmg + Aedon; Shadowless Reflection 3 Geo ->
    3 dmg + Nightingale's Song usage 3; Aedon token 2 Matching + **Combat Action** -> 1 Geo dmg, auto-target active in simulator). Nightingale's Song: +1 Geo DMG per stack, consumes 1 usage per Geo damage instance; gains +1 usage whenever **your own** summon enters; persists through End Phase; recast appends 3. In the optimized policy Illuga is never switched in, only the passive is used.
  - `Elk With Fanged Antlers`: adds Nightingale's Song (usage +1 per own summon entering in engine model) and converts every 2 Nightingale usages consumed into an Aedon; tuning fodder in the tested policy.
- **Xiangling/Emperor**: Pyronado after-skill triggers are implemented (2 Pyro after each
  skill, usage 2); Guoba 2 Pyro x2 End Phase; Emperor starts with 3 self-only Carapace,
  shield conversion gives +2 Carapace, Buster Blaze 1/2 Pyro +2 Carapace; Battle-Line
  Detonation prepares Searing Blast but policy rarely uses it.
- **Lava Blessing: Turnfire / Remelting**: now implemented as real support cards/tokens
  (see 3.10). Turnfire/Remelting roll fixing and damage/Shield hooks work.
- **Charged Attack / Heavy Strike**: parity is now checked dynamically from current dice
  count before each skill (and when Heavy Strike is played), not fixed at round start;
  +2 next Normal Attack for Heavy Strike when dice count is even at play time.
- **Genius's Upgrade + Cleaning Time (audited 2026-12-25)**: Empowerment changes all elemental dice cost components to Unaligned of the same total and makes Elemental Tuning produce Omni; Genius empowers the 2 highest-current-cost non-Empowered hand cards, so it affects costs and tuning. Genius generates 1 random Item from all 8 Item supports; all 8 are now implemented: Parametric Transformer (either side's elemental-damage skill adds progress; at 3 create 3 different basic dice and discard), NRE (draw random Food Event on play; once/round after playing a Food), Red Feather Fan (after your switch gain Efficient+Agile Switch, once/round), Treasure-Seeking Seelie (clue per own skill; at 3 draw 3 and discard), Seed Dispensary (support cost>=2 costs 1 fewer die once/round, 2 uses), Memento Lens (repeat Weapon/Artifact/Location/Companion card costs 2 fewer once/round, 2 uses), Lumenstone Adjuvant (3rd Action Card after it while in field: draw 1 + 1 Omni, once/round, 3 uses), Kusava (Action Phase start discard up to 2 highest-current-cost hand cards into Memories, max 2; a skill used before playing any Action Card that round consumes 1 Memory for -1 die). Cleaning Time counts distinct attachment types on hand cards (CR/Empowerment/Conductive), max 2, and generates that many different basic elements.
- **Katheryne, Tideseal Stone, Crossfire equip details, Molten Mail, most random
  Items/Food**: simplified or inert vs the passive dummy (Katheryne fast-action constraint
  not modeled; Tideseal triggers only on opponent cards; random items/foods mostly no-op),
  treat as fodder unless agent has added explicit automation.
- **Treasure-Seeking Seelie**: actually implemented (support cost 1 Aligned; after your
  character uses a Skill, clue +1; at 3 clues discard and draw 3). Docs earlier listed it
  as unimplemented; combo-lab test replacing dead People of the Springs copies with Seelie
  scored lower (~17.9 vs ~18.8), so draw arrives too late in 2 rounds.
- **Furina Universal Revelry**: now implemented: `Let the People Rejoice` sets 2-round
  Revelry; active character taking DMG (friendly/piercing included) or being healed adds
  1 stack (cap 30); next non-Piercing friendly damage instance gets +1 per stack and
  consumes 1. Still hard to cast in 2 rounds (4 Hydro + 2 Energy); combo potential is in
  longer/heal-heavy lines.
- **Elemental Transfigurations (implemented in combo-lab session)**: all 11 primary
  blessings now auto take/discard/play when the team has exactly their 2 elements, fix
  2+2 matching dice in Roll Phase, discard on their reaction/aura condition and add a
  chosen secondary token (tokens added to `data/cards.json` with slug "", shareId null).
  Implemented secondary hooks for damage-relevant lines: Vaporize Wild Waves (next
  character damage +1, 2/round), Superconduct Electric Surge (1 Piercing after each
  Superconduct, 3/round), Bloom Overgrow (1 Hydro after any reaction, 1/round),
  Rimegrass Cold Vine (after skill on CryoDendro aura: clear Cryo, 2 Dendro, draw 1,
  2/round), Stormgale Wind Force (2 Anemo after Swirl, 1/round), Aquabreeze Vortex
  (+1 Swirl-related DMG, 2/round), Frozen Frost Rupture (+1 all Physical DMG). Still
  approximate/inert secondary choices: Searing Burn discount, Amrita HP (heal ignored),
  Thorn Frost end-phase, Swift Bolt energy, Waterburst heal trigger, Thunderbloom
  discounts (no CatalyzingField), Overload switch line (dummy doesn't switch), Burning
  line (no Burning Flame summon), Chillwater aura/heal. Primary reaction hooks cover
  Superconduct/Vaporize/Bloom+Frozen/Rimegrass/Stormgale/Aquabreeze/Thunderbloom/
  Overload/Burning/Frozen.
- **Furina Salon/Singer (audited 2026-12-25)**: Salon Members: End Phase deal 1 Hydro; if any alive ally has HP>=6, deal 1 Piercing to the least-injured ally then 1 extra Hydro; usage starts 2, each resummon appends 2 up to 4. Singer of Many Waters: End Phase heal all alive allies 1; if any alive ally has HP<=5 after that, heal the most injured 1 more; usage 2, append to max 4. Seats Sacred and Secular switches form and transforms existing Salon<->Singer preserving usage; it is generated at battle start and once per round by Furina's NA while none is in hand. Singer no longer revives defeated characters; heals go through shared heal helper (Song/Maiden/Revelry hooks).
- **Reaction ordering**: player effects (Gravity Ripple/Robots) resolve first in End
  Phase, then player summons in entry order, then enemy summons. Fierce retrigger uses
  the current summon list order (excluding Fierce itself); this is critical for Silver
  pop timing and Dragon stacks.
- **Payment solver [engine fix]**: exact non-Omni dice are preferred for `same` costs over
  Omni (fixed bug where Omni was burned first); unaligned spends off-color before Geo/
  Hydro/Omni to preserve future skill costs. This affects tuning/ordering advice.
- **Newly implemented cards/rules (session addendum)**:
  - **Flowing Rings**: "once per round" draw is tracked **per equipped artifact instance**
    (`flowing_used` status on the character). Replacing Rings with another copy or
    returning/replaying via Lyresong resets the draw for the new instance.
  - **The Boar Princess** (0): gain 1 Omni (max 2/round) whenever an equipped Weapon/
    Artifact is replaced. **Lyresong**: returns highest-cost equipped Artifact to hand;
    next Artifact costs 1 less (2 if first card of round). Both work but the package
    scored below the core in Jahoda tests (~25.17 best vs 25.70).
  - **The Narzissenkreuz Adventure**: duplicate weapon -> draw 1; duplicate faction ->
    Adventure (creates/levels Tonatiuh); duplicate element -> heal 1. Simplified to always
    choose Tonatiuh (no Hall of a Thousand Pillars/collectibles). Tonatiuh converts a die
    to Omni and draws at exp 2.
  - **Sunyata Flower**: discards highest-priority support (Tonatiuh/Hall first), triggers
    `on_support_discard` (Fell Dragon +1 Usage), creates 2 random supports, next support
    costs 1 less.
  - **Hydro Tulpa / Half-Tulpa**: Branching Flow triggers repeatedly per round per user
    ruling (HP >= 3, 4-summon cap); Half-Tulpa leaving play heals Tulpa 2 and counts as a
    summon discard for Fell Dragon. Enemy summon expiry does **not** trigger friendly
    on-summon-leave effects.
  - **Quick Knit / Revelrous Beats** (implemented; in `cards.json` as 332012 share 252 and
    332055 share 519; docs in `md/standard-event-cards.md`): Quick Knit auto-extends the
    best-value friendly summon by +1 usage; Revelrous Beats draws 2, then creates 1 Omni
    if hand has >1 Weapon and 1 Omni if hand has >1 Artifact (checked after draw). Tested
    the external Linnea+Furina+Illuga variant with Quick Knit + 2x Revelrous Beats
    (-Vennessa/Power of Research/Sing Your Heart Out): ~21.2-21.4 mean, similar to the
    other external variant (~21.3) and below preset deck 8 (~23.2); keep Revelrous Beats
    as a valuable future draw/Omni candidate for artifact/weapon-heavy decks.
  - **Kachina full kit (implemented + self-tested)**: `Go, Go Turbo Twirly!` (2 Geo; blocked
    while Nightsoul's Blessing active) attaches Turbo Twirly (technique slot), enters
    Nightsoul's Blessing and grants 2 Nightsoul points; synthetic Technique **Twirly Twirly
    Bam Bam** (1 Geo, only with Turbo Twirly + Nightsoul > 0) consumes 1 Nightsoul, deals
    2 Geo (+1 field = 3 Geo) plus 1 Piercing to next opposing standby (ignored by single
    dummy), triggers Turbo Twirly effects; switching Kachina out with Nightsoul > 0 consumes
    1 and summons **Turbo Twirly: Let It Rip** (usage 1; End Phase 1 Geo, or 2 Geo with
    field; Piercing standby ignored); reaching 0 Nightsoul discards Turbo Twirly and ends
    Nightsoul's Blessing; burst `Time to Get Serious!` (3 Geo + 3 Energy) deals 3 Geo and
    creates **Turbo Drill Field** (usage 3; +1 Geo/+1 Piercing to Turbo Twirly effects and
    consumes 1 usage on each trigger); talent **Night Realm's Gift: Heart of Unity** draws 1
    once/round on Turbo Twirly trigger. Self-tests cover skill/technique/switch-out/Let It
    Rip/burst/field/talent.
  - **King's Squire** (Bow weapon, 3 Matching): +1 DMG to all Character-source damage dealt
    by the equipped character; when played, next Talent card or Elemental Skill this round
    costs 2 fewer Elemental Dice (implemented in cost/payment + consumed on play/use).
  - **Heart of Khvarena's Brilliance**: cost 0 Artifact, draws 1 once/round when equipped
    active character takes DMG. In this deck enemy `Toy Guard` (from Narration Footnotes)
    hits our active character at End Phase every round, so equipping Heart on active Linnea
    reliably draws 1 during End Phase; also replacement by Shadow triggers Boar Princess.
    Implemented with on-damage hook; tested in policy (neutral in 2-round average because
    draw arrives after actions, but real value with Boar/Lyresong artifact cycling).
  - **Gambler's Earrings**: +2 Omni when an opposing character is defeated (max 3/match).
    Implemented with on-defeat hook; inert against 100 HP dummy in 2 rounds but strong in
    real games if a character/KO is reached.
  - **Quick Knit on Let It Rip**: Let It Rip has usage 1; Quick Knit raises it to 2 so it
    triggers in both R1 and R2 End Phases (+2–3 Geo per extra trigger; Linnea Summon DMG
    Increase adds +1 when Let It Rip enters, and Turbo Drill Field adds +1 more). Also
    works on Fierce Companion/Lumi Super for an extra R2 trigger.
  - **Artifact cycle insight**: Shadows/Heart/Gambler (4 Artifacts in this deck) fuel
    Revelrous Beats (>1 Artifact in hand after draw -> +1 Omni), Boar Princess (+1 Omni
    on replacing an artifact) and Lyresong (bounce Shadow, replay for 0 with discount to
    draw again). Sequence is clunky with this list's dice costs, so the best tested policy
    uses it only as tuning/draw support rather than the core.
  - **Kachina external deck (Linnea + Kachina + Illuga, 3 Geo)**: 2 MA, King's Squire,
    Gambler, Shadow, 2 Heart, Lost Legacies, 2 Moonsign, 2 Strategize, Quick Knit, 2
    Lyresong, 2 Boar, 2 Countdown, 2 Narration, 2 Blessing, 2 Revelrous Beats, 2
    Narzissenkreuz Adventure, Genius, 2 Cleaning. Kachina enables Adventure duplicate
    weapon (Kachina+Illuga Polearm) + duplicate faction (Linnea+Illuga Nod-Krai) + all-Geo
    duplicate element; Kachina active line (Turbo Twirly) competes with Linnea's MA/Capture
    dice, so best policy keeps Linnea active and uses Kachina only as rare spare-dice
    fallback; ~16.7 mean / MA R1 81.4% / median 17 / P10 11 / P90 23 / max 35 (20k games).
  - **Streaming Song** (Arcane Legend, implemented): requires 3 different elemental
    characters (e.g. Escoffier Crit/Geo/Hydro); on play converts 3 dice to Omni; from then
    on each Roll Phase gives 3 Omni dice; when you trigger an Elemental Reaction, DMG +1
    (3/round) and heal most injured for 1 (3/round). Self-tested.
  - **Escoffier full kit (implemented + self-tested)**: passive creates **All-Spectrum
    Multi-Use Cooking Mek** support at battle start (usage 2; on any Cryo-related reaction
    create 1 random food card: Gilded Hall / Autumn Frost / Wavekissed Sands / Verdant
    Gift; when usage hits 0 it is discarded and triggers support-discard effects such as
    Fell Dragon +1 Usage). Skill **Low-Temperature Cooking** (3 Cryo): 1 Cryo DMG +
    summon **Cooking Mek: Cold Storage Mode** (usage 2, End Phase 1 Cryo). Burst
    **Scoring Cuts**: 1 Cryo DMG + heal all allies 2. Normal **Kitchen Skills**: 2
    Physical DMG. Food tokens implemented: Gilded Hall (next active DMG +2), Autumn Frost
    (heal 1 + Max HP +1), Wavekissed Sands (next Skill -1 die all chars), Verdant Gift
    (next DMG +1 all chars).
  - **Silver and Melus** (implemented): records distinct elemental DMG types taken by the
    opponent (bitmask, max 4); at End Phase if ≥3 points, discard it, draw equal to points
    (3), and trigger Fell Dragon +1 Usage.
  - **Linnea + Escoffier + Hydro Tulpa (external deck)**: 2 MA, 2 Tideseal Stone, 2 Chang
    the Ninth, Silver and Melus, Streaming Song, 2 Changing Shifts, 2 Strategize, 2 Leave
    It to Me!, 2 Legend of Vennessa, 2 I'd Rather Lose Money Myself, 2 Ultimate Surfing
    Buddy!, 2 Fell Dragon's Awakening, 2 Narration Footnotes, 2 A Blessing From 'M', 2 Hot
    Spring O'Clock, 2 Mystique Soup. Gameplan: MA if drawn, else 2x Linnea Countermeasure
    -> Superduper Lumi; play Streaming Song; switch to Escoffier, Low-Temperature Cooking
    -> Cooking Mek; play Lumi Superduper; summons trigger reactions/Crystallize boosted by
    Streaming Song; Hydro Tulpa Branching Flow spawns Half-Tulpas; Fell Dragon stacks from
    support/summon discards; Silver and Melus draws 3 at End Phase if Cryo/Geo/Hydro all
    hit. Best tested policy also uses R2 switch back Linnea + Hydro Tulpa Storm Surge to
    trigger a summon End Phase early; result **20.33** mean, median 20, P10 16, P90 26,
    max 37, MA R1 41.5% (20k games). Many cards (Tideseal, I'd Rather, Hot Spring,
    Mystique Soup, Chang) are inert/situational vs the 100 HP dummy and serve as tuning
    fodder. Self-tests 103/103 after cleanup. **Policy lessons**: core dice cost of 2x
    Countermeasure + Streaming Song + Escoffier skill is 4+2+3 = 9 dice (8 base), so
    without an extra die from Narration+Blessing (+2) or Legend of Vennessa (+1) it is
    better to stop at 1 Countermeasure (Impressive/Lumi Super) and use the remaining
    dice for Escoffier skill (7-8 dice line) than forcing Superduper with no Cryo/summon;
    policy branches on total_dice/free_switch. Never switch to Escoffier just to play
    Lumi events (they work from Linnea too); only switch when enough dice (>=3 free or
    >=4 paid) to actually cast Low-Temperature Cooking. In R2, switching to Linnea first
    for captures/burst/Countermeasure scored better (~19.4) than casting Escoffier skill
    first (~17.4); Storm Surge is then used after re-summoning; All-Spectrum/Silver
    discards feed Fell Dragon usage, and Blessing discarding Toy triggers Branching Flow
    into Half-Tulpa (Hydro for Silver/reactions).
  - **Lyney kit + related cards (implemented + self-tested)**: Lyney normal Prop Arrow
    (3 Pyro -> 2 Pyro DMG + Grin-Malkin Hat summon usage 1 stack up to 2 + 1 Prop Surplus
    stack up to 3, self 1 Piercing if HP>=6); Bewildering Lights (3 Pyro -> 3+Prop Surplus
    Pyro DMG and heals surplus, consumes surplus); burst Wondrous Trick (3 Pyro + 3
    + Hat + surplus); **Conclusive Ovation** talent equips + immediately uses Prop Arrow,
    and while Lyney has it, Lyney/Grin-Malkin Hat deal +2 DMG to Pyro-affected targets
    once/round; **Grin-Malkin Hat** End Phase 1 Pyro summon; **Gladiator's Triumphus**
    (artifact 0): Normal Attack costs 1 fewer die when hand <= 2 (once/round);
    **The Other Side of the Frostmoon** (Arcane): on play and at each Action Phase CR
    +1 to random hand card; Heart of Khvarena's Brilliance now also triggers from Lyney's
    self Piercing (draws 1/round when Heart is on active Lyney).
  - **External Linnea + Hydro Tulpa + Lyney deck tested**: base arcane = The Other Side
    of the Frostmoon. Arcane comparison (15k games each): **Streaming Song 18.76** (median 18, P10 14, P90 23, max 32 on 25k; Frostmoon 14.51 median 15 P10 9 P90 19; Lost 14.49 median 14 P10 8 P90 22)
    (clear winner, +4 vs base; reactions/heal + 3 Omni roll hugely boost the Hat/Half-Tulpa
    summon soup), **Lost Legacies 14.6** (slightly above base, consistency 66% MA R1),
    Frostmoon base **14.5** (CR value but no damage/reaction payoff). Gladiator's
    Triumphus and Changing Shifts (replacing Gambler/inert or Tideseal/Chang) were
    essentially neutral/slightly lower in 2-round sim (Streaming+Glad 18.64, +Shift 18.62,
    +Glad+Shift 18.52 vs 18.79 plain Streaming): Gladiator works (Prop Arrow 3->2 dice
    with hand<=2, once/round) but hand management costs cards/tempo, and starting Lyney
    rarely switches enough for Changing Shifts to pay off; removing Tideseal hurts the
    Sunyata→Fell engine. Best tested recommendation: Streaming Song replacing Frostmoon
    (optionally +Gladiator replacing inert Gambler's Earrings; within noise). Many cards
    (Tideseal, Chang, Hot Spring non-present) are inert/dummy-fodder. Self-test now
    109/109 after cleanup.
  - **Arlecchino kit + related cards (implemented + self-tested)**: Invitation to a
    Beheading (2 Physical; consumes up to 3 stacks of target Bond of Life for +DMG;
    converts to Pyro when Arlecchino has own Bond of Life); All Is Ash (3 Pyro: 2 Pyro
    DMG + Blood-Debt Directive usage 3; after each damage to opponent attaches Bond of
    Life 2 to the enemy target and to our Arlecchino); Balemoon Rising (4 Pyro, removes
    all own Bond to heal per stack); All Reprisals and Arrears talent (1 Pyro: +3 Bond;
    while equipped consumes 1 Bond to negate 1 DMG taken); enemy Bond tracking added.
    Vortex Vanquisher (+1 DMG holder, +1 all DMG while active protected by Shield,
    +1 Shield after Elemental Skill once/round); Tenacity of the Millelith (2 Shield at
    Action Phase start, after active takes DMG creates 1 die of its element once/round);
    Opera Epiclese (1 matching support: generates active-element die once/round, usage3);
    Tada! now routes through friendly damage pipeline (so triggers Bond reduction/Heart/
    Tenacity/Lotus); Art of Sleepy Meditation (random Technique + next non-initial card
    -2 dice); Lotus Flower Crisp (-3 next DMG taken); Lost Legacies existing.
  - **External Linnea + Arlecchino + Illuga deck tested (Lava Blessing Pyro/Geo)**:
    no Master Adventurer in list; Lava Blessing auto-fixes dice; plan: Linnea 1-2x
    Countermeasure -> Lumi, switch Arlecchino, All Is Ash (Pyro aura + Blood-Debt),
    Lumi Geo on Pyro aura -> Pyro Crystallize (discards Lava -> Turnfire), then R2
    Arlecchino skills/burst with Vortex/Enduring shield and Turnfire bonuses, using
    Invitation on enemy Bond of Life for +3 dmg; Moon and Homeland can copy Lumi for R2.
    Best policy result **13.48** mean, median 14, P10 8, P90 17, max 25 (20k games);
    many cards are inert/situational vs dummy (Tideseal, Sleepy Meditation, Lotus,
    Tenacity partly, Moon) and only used as tuning fodder. Branching: second Countermeasure
    only if after it still 4 dice for switch+All Is Ash; otherwise one Countermeasure
    (Impressive/Lumi Super) then switch; Arlecchino tunes low-value cards to Pyro to
    enable All Is Ash/Invitation; Vortex equipped only with ≥6 dice spare. Self-tests
    now 119/119 after cleanup.
  - **Dehya kit + related cards (implemented + self-tested)**: Dehya Molten Inferno
    (3 Pyro: summon Fiery Sanctum Field usage 3, End Phase 1 Pyro; if already present
    first deal 1 Pyro and refresh usage), Leonine Bite (3 Pyro + prepare synthetic
    Incineration Drive skill: 3 Pyro), Sandstorm Assault (2 Physical), Fiery Sanctum
    protection (-1 DMG to active non-Dehya once/round while field exists; Dehya takes
    1 Piercing if HP>=7), Nightingale's Song Geo +1 per consumed usage, Illuga Elk
    Aedon generation every 2 consumed Nightingales (tested), End of the Line
    (fishing stacks from non-initial cards; +1 DMG and draw per stack on next skill),
    Song of Days Past (Yearning on non-artifact heal, Action Phase heal, +1 DMG at 4),
    The Eye of Ibni-Belum (heal on enter hand, declare-end return to deck, CR to 4
    random hand cards on play/End Phase), Seymour (random copied action card;
    Adventure counter), Rainbow Macarons/Puff Pops healing hooks, and Fell Dragon
    match-long support/summon discard counters (initialize usage/effect at play and
    update existing Fell Dragon). Also fixed Lava Blessing roll-phase fix: the auto
    support is named "Elemental Transfiguration: Lava Blessing", so exact-name
    matching previously skipped the 2 Pyro + 2 Geo fix; now any Lava Blessing support
    fixes its dice at Roll Phase (Turnfire also matches).
  - **External Linnea + Illuga + Dehya deck tested (Lava/Pyro Crystallize/Turnfire)**:
    decoded exact 30 from user image: 1x Elk, 2x Master Adventurer, 2x End of the Line,
    2x Song of Days Past, 2x The Eye of Ibni-Belum, 2x Seymour, 1x In Every House a
    Stove, 1x Lava Blessing, 2x Woven Stone, 2x Enduring Rock, 2x Moonsign, 2x Moon and
    Homeland, 1x Ultimate Surfing Buddy!, 2x Fell Dragon's Awakening, 2x To the Moon,
    2x Rainbow Macarons, 2x Puff Pops. Best policy starts Dehya: R1 Stove/Woven/Moonsign ->
    Enduring shield -> Molten Inferno (tune off-color/Geo to Pyro when needed) ->
    switch Linnea -> MA + free Capture + discounted Capture; R1 End Phase Fiery Sanctum
    Pyro sets Pyro aura. R2 Linnea burst (or Illuga Dawnbearing/Aedon) Geo hit on Pyro
    aura triggers Pyro Crystallize -> discards Lava -> Turnfire in hand (Illuga passive
    discounts generated Turnfire); play Turnfire with Shield for fixed 2 Pyro + 2 Geo
    dice and +1 Pyro/Geo DMG 3/round; use EOL/Eye/Seymour/To the Moon as spare-dice
    options/support bodies. Mulligan keep only MA + Woven Stone + Elk (Stove always
    kept; broad keep or keeping Enduring/EOL/copy cards is lower); starting Linnea
    (~13.5) or Illuga (~10.7) much worse than Dehya. Playing End of the Line lowers the
    2-round score (~0.5) because its 2-dice setup competes with core actions; Song/
    Rainbow/Puff are inert vs the passive dummy and serve as tuning fodder (EOL is also
    used as fodder); Eye only minor option in 2 rounds. Final result **19.44 mean**
    (second 30k run 19.36; median 21, P10 12, P90 23, max 31, MA R1 84.6%, actions 16.8;
    ~19.4 across 60k). Temporary preset/policy were removed after testing; all 14
    presets remain clean. Self-tests then 137/137 after cleanup.
  - **Linnea + Hydro Tulpa + Cryo Hypostasis deck tested (MA/Summon/Fell)**:
    decoded 68-char code (33 share ids): Linnea, Hydro Tulpa, Cryo Hypostasis; action
    cards 1 MA, 1 Sternfrost Prism, 1 Flow Convergence, 2 Heart of Khvarena, 2 Maiden's
    Fading Beauty, 2 Stormterror's Lair, 2 "People of the Springs", 2 Zeitlind, 1
    Stove, 2 Strategize, 2 Leave It to Me!, 2 Ultimate Surfing Buddy!, 2 Fell Dragon,
    2 Narration Footnotes, 2 "A Blessing From 'M'", 2 Witch's Homework, 2 Mystique
    Soup. Implemented/fixed engine: Cryo Hypostasis kit (Icespike Shot 1 Cryo, Ice
    Ring Waltz 3 Cryo + Overwhelming Ice, Plunging Ice Shards 2 Cryo + Piercing
    Iceridge summon 2 usage, Cryo Crystal Core passive), Sternfrost Prism, Flow
    Convergence (equip standby Hydro Tulpa; declare-end 2 Piercing + independent
    Half-Tulpa before End Phase; max 4 summons), People of the Springs (usage+1 to
    entering friendly summon, support usage 3), Maiden's Fading Beauty (heal most
    injured after non-artifact heal, 2/round), Mystique Soup (random subset 3 of 6,
    auto-picks Fury/Providence/Healing/Inspiration; Fury +1 next 2 character damage,
    Providence next skill -2 dice), Friendly Companion smart target (Fierce/Fell/
    Moondrift/Half/Toy over Silver), Fierce-independent Half-Tulpa fix (add_summon
    matched name "Half-Tulpa" and refreshed first copy; now distinct kinds 1..4),
    Capture Protocol token mapping fixed to check target usage *before* consuming
    (2 -> Friendly Companion, 1 -> Fierce Companion), Surfing Buddy enemy Toy damage
    routed through friendly damage pipeline (Heart triggers), and A Blessing target
    heuristic protects Fierce/Fell/Moondrift/Lumi while preferring Toy/Half.
    Refined policy (card-iteration pass) ~**19.43 mean** over 30k (median 19, P10 14,
    P90 24, max 36, MA R1 73.0%, actions 19.4; temp preset/policy removed after testing,
    all 14 presets clean). Iteration gains (~+0.56 vs 18.87): play Countermeasure on a
    Lumi Impressive token BEFORE playing it (converts to Super-duper: 3 Geo immediate +
    Standard summon); play Silver Capybara last (bottom of action list) so Ferocity counts
    all other summon hits and pops at R2; add explicit fallback tuning for dead duplicate
    cards (Silver already on field, duplicate Stormterror's Lair/Narration) after generic
    fodder rules — protected-list alone left those copies unplayable in hand. Line: Linnea active, Heart, Narration Toy, Flow Convergence on standby
    Tulpa, Fell Dragon, A Blessing discard Toy for dice/Branching Flow/Fell stacks;
    MA free+discounted Capture + Memo burst/Lumi + Moondrift; Mystique Soup before
    skills; Cryo/Tulpa fallback with Leave It to Me!; tune dead cards (People of the
    Springs/Sternfrost/Zeitlind/Maiden/extra Blessing) to Geo/Hydro. People of the
    Springs is implemented/tested but *not played* in 2-round policy (usage boost on
    Silver/Fell often extends beyond horizon and delays Silver Ferocity burst; removing
    it raised ~0.5-0.6); Narration/Flow/Fell/MA/Blessing/Lair/Soup all positive in
    ablations; Silver placed late to maximise Ferocity; starting Tulpa/Cryo or keeping
    broad mulligan lower. Self-tests now 158/158 after cleanup.
  - **Official share-code format**: external codes use the newer piovium/GI-Code-Converter
    format (base64 of 51 bytes with a `last` offset byte; not the old zero-cover-bit gicc
    codec currently in `model.rs`). Decode/encode with the official algorithm/Python when
    importing new user codes; share codes in `deck testati.md` were produced with the
    official encoder.

### 3.12 Combo lab probes (pre-mass-optimization)

Temporary lab decks (removed after testing) probed the candidate archetypes before
optimizing every preset:

- **Summon/Ferocity/Fell dedicated (Linnea + Hydro Tulpa + Furina; MAx2, Flow, Narration,
  Fell, A Blessing, Heart, People's, Quick Knit, Lair/Witch/Stove, Strategize, Leave,
  Woven Waters, Mystique Soup)**: 17.51 mean / MA R1 87.7% on 12k (median 17, P10 12,
  P90 24, max 40). Strong engine but still below the dedicated 2-round deck ~19.4:
  People's/Quick Knit/Furina Salon tempo competes with dice; dead cards (People's,
  Zeitlind, Sternfrost, Maiden) are valuable as tuning fodder.
- **Lunar-Crystallize/Moondrift combo (Linnea + Hydro Tulpa + Columbina, same shell)**:
  15.77 mean / MA R1 76.6% on 8k (median 15, P10 10, P90 22, max 37). Moondrift tokens
  are real value but too slow/zone-hungry vs direct MA/Fell damage; not a new top core.
- **Self-damage/heal loop (Linnea + Hydro Tulpa + Furina; MA, Flow, Song, Maiden,
  Tenacity, Heart, Narration, Fell, A Blessing, etc.)**: 17.63 mean / MA R1 91.6% on
  10k (median 18, P10 12, P90 23, max 35). Fixes found: Silver/Memo heals now route
  through `heal_character_amount` (trigger Song/Maiden/Revelry), Tenacity/Heart now
  trigger from piercing damage helper too. Sustain/Song stacks are real but slower than
  immediate summon damage in 2-round dummy.
- **Seelie draw engine instead of dead People's copies (new ~19.4 deck shell)**: 17.87
  on 12k; draw3 arrives too late and costs 1 die.
- **Quick Knit instead of dead People's copies (new shell)**: 17.69 on 12k; usage+1
  doesn't beat keeping dead cards as tuning fodder.
- **Old vs new engine capture mapping**: fixing Capture Protocol to check target usage
  before consuming (2 -> Friendly Companion, 1 -> Fierce Companion) changed the optimal
  token/target values; smart Friendly Companion targeting and A Blessing target priority
  were updated accordingly.
- **3-round horizon check (new deck policy, rounds 3)**: 29.06 mean (median 29, P10 23,
  P90 35, max 48); adding People's in 3R still scored lower (27.88) because 2-dice
  tempo outweighs delayed usage even with an extra round. Longer-horizon checks are
  useful to see Song/Ibnibelum/Eye/Revelry potential, but 2-round remains the table
  benchmark.
- **Generic policy levers validated**: fallback elemental tuning when a key skill/card is
  unaffordable (+~1.5 on the new deck), ordering Silver late for Ferocity, ordering
  Flow/Blessing/Fell triggers, smart auto-targeting for Friendly Companion/A Blessing,
  and not over-valuing usage extensions that fall past the horizon.
- **Card-iteration pass on the Linnea/Hydro Tulpa/Cryo deck (2-round, damage-only)**:
  * **Countermeasure conversion**: if hand has Lumi Impressive, cast Countermeasure
    (2 Geo) BEFORE playing the token to convert it into Super-duper (3 Geo immediate +
    Lumi Standard) instead of Lumi Super (2 Geo End Phase x2). Policy token-block ordering
    matters; many older policies already had this priority.
  * **Fierce + Friendly**: play Fierce first, then Friendly Companion targeting Fierce
    (adds 1 usage then triggers it: extra Fierce 2 dmg + retrigger all summons, net usage
    unchanged). Friendly auto-target already prefers Fierce/Fell/Moondrift over Silver.
  * **Duplicate dead cards as tuning fodder**: when Silver is already on field, extra
    Silver tokens cannot be played; duplicate Stormterror's Lair/Narration with an
    existing support/Toy are dead in hand. Explicit fallback `tune` rules for those after
    generic fodder gave ~+0.4 (19.05 -> 19.43/19.46); keeping them merely protected leaves
    hand cards stuck and starves tuning.
  * Ordering A Blessing/Fell/Narration/Flow: Blessing before or after Fell both work
    (existing Fell gets stack; later Fell initializes from match counters), but discard
    Toy with a second Narration available for a fresh Toy + dice. Full-zone A Blessing
    discarding Toy may immediately refill the slot via Branching Flow Half-Tulpa, so it
    does not always free a summon slot for Fierce/Silver.
  * Silver late + Lumi conversion + duplicate fodder combined took the lab deck from
    18.87 to **19.43** (30k, median19, P10 14, P90 24, max36, MA R1 73.0%).
  * **Friendly Companion target iteration**: prioritize a stacked **Fell Dragon** or
    **Moondrift** over Fierce when the free trigger damage (1+stacks / 1+extra) exceeds
    Fierce's free 2 dmg; scoring updated (`fell 900+stacks*80`, `moondrift 600+extra*80`;
    Fierce 1000). New deck ~19.47 at 20k (within noise vs 19.43).
  * **Broken Sea + Simulanka engine (implemented + tested)**: Broken Sea now discards a
    low-value support (auto-target prefers generated/least-used supports, avoids Lair
    when possible), triggers `on_support_discard` (Fell match counter +1 and existing
    Fell usage+1), and gives all friendly Simulanka summons +1 usage/+1 effect. Toy Guard
    now actually uses its effect value (`1 + extra_dmg`) for Physical DMG, so Narration
    Toy Guard becomes usage3 / 2 Physical per End Phase after Broken Sea. Engine self-test
    verifies Narration -> Broken Sea -> Fell -> A Blessing: Toy usage3/effect+1, Fell
    initialized with usage2 from the discarded support, then A Blessing discards Toy
    (2 dice), triggers Branching Flow Half-Tulpa and adds +1 Fell effect stack.
  * **Future Fell/support-discard leads (not yet optimized/tested)**:
    - Sunyata Flower discards support -> Fell usage+1, creates 2 random supports; next
      support costs1 less; generated/extra supports can then be fed to Broken Sea.
    - Chang the Ninth: 3 triggers from physical/Piercing/reaction skills -> discards
      itself, draws 2, and feeds Fell usage+1.
    - Opera Epiclese / Seelie / Lair / People of the Springs expiry also feed Fell
      support counters.
    - Calligraphy Tavern + Narration/Toy/Broken Sea would need origami Toy summons
      implemented first (not in dataset), potential Simulanka swarm.
    - Broken Sea lab (Fell/Toy/Furina shell) scored 18.08 on 12k with a rough policy,
      below 19.4; synergy is real but needs a dedicated Simulanka/Toy shell to pay off.
- **Audit findings + saved transfiguration engine**: Seelie was already implemented;
  Tideseal/Katheryne passive dummy inert; Singer/Pneuma, random items/foods and many
  unplayed character talents still approximate/inert. **Elemental Transfiguration
  primaries/secondary tokens are now implemented and saved** (all 11 primary cards,
  token data, reaction hooks, self-tests) because future decks can use them; a quick
  Vaporize lab (Dehya+Hydro Tulpa+Furina, 2-round, no Linnea MA) scored only **14.56**
  on 8k (median 15, P10 10, P90 19, max 28) with a simple policy: losing Linnea MA and
  needing a dedicated duo-element policy makes it below the ~19.4 benchmark, but the
  mechanic is ready for real preset decks. Frozen/Vaporize fixed dice + reaction damage
  are real; thin duo-element character pools limit current ceilings.

### 3.13 Adventure subsystem (all 5 spots + sources) — 2-round viability

Generic Adventure mechanics were implemented in the engine and checked against the
2-round damage-only benchmark (healing ignored as usual):

- **Spots implemented** (`adventure` support with `exp`, staged effects and one-shot
  threshold bits): **Tonatiuh** (staged/exp!=1 convert 1 die to Omni; exp2 draw1; exp4
  active Battle Plan 2; exp6 discard 1 random enemy summon, summon Tide-Turning Sacred
  Lord usage3, finish), **Chenyu Vale** (exp2 2 Chenyu Brew; exp4 Efficient Switch +
  Agile Switch 3 each; exp8 heal/max HP and finish), **Tower of Ipsissimus** (staged 1
  Piercing to active only per GTS code; even exp +1 random basic die; exp5 Wooden Toy
  Sword; exp12 Reforge the Holy Blade and finish), **The Chasm** (staged add 5 random
  eligible events to deck; even exp +1 die + draw1; exp10 The Chasm in Effect: after 2
  non-initial-deck cards in a round -> 3 Omni, dispose The Chasm), **Hall of a Thousand
  Pillars** (staged random collectible; End Phase absorb up to 2 unused dice, each creates
  a random collectible). Collectibles: Ruin Grader (refill dice to min(2+exp/6,4) Omni),
  Floating Dendro Fungus (2+min(exp/4,3) event cards to deck + draw), Blubberbeast (heal).
  Reforge the Holy Blade gives 5 active-element damage on the next Charged Attack.
- **Sources hooked**: Adventurers' Guild (End Phase Adventure, usage3), Seymour (playing
  a card not in the initial deck, 1/round up to 2 total), Bona and Cocouik (on play and
  after Technique 1/round), The Narzissenkreuz Adventure (duplicate faction only),
  An Ancient Sacrifice of Sacred Brocade (1 Adventure, or self 1 Physical + 2 Adventures
  at exp>=4), "An Adventure Through the Morning Mist" (selfDiscard from hand),
  Fell Dragon's Monocle (after attached Elemental Skill, 1/round), Nymph's Dream (after
  attached Skill, 2/round; +1 attached-character skill damage while AdventureCompleted).
  First Adventure chooses/spawns the spot in the Support Zone; default choice is Tonatiuh.
  Lab switches: `GI_ADVENTURE_SPOT=<spot>`, `GI_ADVENTURE_DISABLED=1`.
- **Spot sweep on the existing Fell Dragon deck** (`Linnea + Hydro Tulpa + Jahoda — Fell
  Dragon`, has 2x Narzissenkreuz + 1x Morning Mist; existing policy unchanged; 10k games
  each): disabled 19.70 mean (MA R1 93.1%), **Tonatiuh 20.24 (93.5%)**, Tower 19.92
  (93.5%), Chenyu Vale 19.73 (93.1%), The Chasm 19.74 (93.9%), Hall 19.90 (93.0%).
  Tonatiuh wins because its early value is immediate and generic (Omni die fixing +
  draw1 + 2 Battle Plan discounts saving dice for MA/Fell burst), while Chenyu/Tower/
  Chasm payoffs need exp8/12/10 unreachable with sparse 2-round sources; Hall is second
  but random and End-Phase delayed.
- **Opportunity cost check**: replacing the same deck's 2x Narzissenkreuz + 1x Morning
  Mist with 2x Shadow of the Sand King + 1x Genius's Upgrade Technique scored **20.69**
  on 10k (MA 94.8%, actions 23.1) with the same policy — still above Tonatiuh's 20.24.
  Conclusion: Adventure is a real niche Fell Dragon/support-discard enabler (Sunyata
  discarding Tonatiuh feeds Fell usage; Adventure value adds ~+0.5 in that deck), but
  in the 2-round damage-only benchmark the slot/action cost is not competitive with
  direct draw/damage cards and top decks (25.70) do not use it. If Adventure is played,
  choose **Tonatiuh**.
- **Tests/state**: engine self-tests now **174/174** (16 Adventure checks), 14 clean
  presets, `--simulate-all 100` clean, no temp lab decks left.

### 3.14 Targeted mechanic labs: 7.3/7.2 cards, Scions, Power of Research, Origami

Temporary lab decks (single-card substitutions on existing presets, removed after testing; NOT
deck optimization) were used to verify each mechanic. Baseline means measured on the same
build/policy over 8k games: Furina+Jahoda 25.40, Hydro Tulpa+Columbina 22.94,
Furina+Columbina 20.66.

- **The Eye of Ibni-Belum + To the Moon (both 7.3)** — Eye implemented with exact GTS hand
  logic: play/End Phase gives CR to **4 distinct random non-free hand cards** (cost>0);
  if in hand at declareEnd it returns randomly to deck; support can be discarded as normal.
  `To the Moon` tutors it and discounts by 1+support count (self-test: 3 supports -> cost
  6 same -> 2 same). Lab on Furina+Jahoda replacing Ultimate Surfing Buddy: 24.28 mean
  (8k); trace shows To the Moon drawing Eye (+1/+2 usually, rarely higher), Eye sometimes
  unplayable and returned to deck; when support_count reaches 4/support discounts align,
  Eye is played (5/100 traced games) and grants 4 CR on play + 4 more at End Phase. High
  roll real, but cost 6 same + support-slot/To the Moon setup is too inconsistent in the
  normal 2-round shell.
- **Netochka (322034) + Lunar reactions** — implemented: after Lunar-Charged/Bloom/
  Crystallize, active gains Battle Plan once/round. Self-test confirms Battle Plan +1 and
  once/round cap. Lab on Hydro Tulpa+Columbina replacing Moon and Homeland: 22.58 mean
  (8k; baseline 22.94). Lunar-Crystallize occurred in 40/60 traced games, almost always
  once in R2; Netochka was played/triggered in only ~6/60 traced games (cost 1, no draw),
  so it saves ~1 die when it lines up; real mechanic but low impact in 2-round shell.
- **Scions of the Canopy (321024)** — implemented: starts Daredevil=1; after a non-initial
  card with original dice cost >= count, generates 1 random basic die and increments count
  (self-test with generated Friendly Companion cost1). In Furina+Jahoda shell, generated
  Silver/Lumi/Toy tokens have original cost 0 (never trigger); generated Fierce/Friendly
  cost1 triggers only the first such card before count becomes 2. Lab (replace Ultimate
  Surfing Buddy): 24.68 mean (8k baseline 25.40); 14 triggers across 100 traced games
  (~0.14/game). Better only if a deck repeatedly plays generated cost2+/3+ cards.
- **The Power of Research (332064)** — implemented: cost 1 event gives 3 charges; each
  played card with original dice cost >=3 consumes 1 charge and creates 1 random basic
  die (self-test verified 3->2 with Countdown to the Show: 3). Lab on Furina+Columbina MA
  (Vennessa x2, Countdown3 x2) replacing Shadow of the Sand King: 20.31 mean (8k baseline
  20.66). Traces show triggers on Countdown3/Vennessa when played after Research, but
  only ~4 trigger occurrences across 100 traced games because those cards are often
  played before Research or tuned; cost-neutral at best, no payoff in current low-curve
  shells.
- **Calligraphy Tavern (321029) + Origami summons** — added missing origami event tokens
  301034 Origami Flying Squirrel / 301035 Pop-Up Paper Frog / 301036 Origami Hamster.
  Calligraphy (cost2 unaligned, usage3) creates 1 random origami card on play; at
  declareEnd triggers 1 random friendly Simulanka summon's End Phase effect and consumes
  1 usage; at 0 usage discards (feeds Fell counters). Origami summons: Squirrel usage2
  (+1 Efficient Switch End Phase; eff+1 per Broken Sea), Frog usage2 (draw1; eff+1),
  Hamster usage1 (heal2; eff+1). Broken Sea list already includes all three kinds. Lab
  on Furina+Jahoda replacing Ultimate Surfing Buddy + Lost Legacies with 2x Calligraphy:
  20.65 mean (8k baseline 25.40; extra policy plays tokens). Traces show all origami
  cards played/summoned and Calligraphy triggering Toy Guard/Squirrel/Frog; Frog draws,
  Squirrel gives Efficient Switch, Hamster heals; total direct damage low because
  Squirrel/Hamster non-damage and Calligraphy Toy Guard trigger consumes usage early
  (same total hits unless Broken Sea/People's extends usage). Mechanic works; niche draw/
  switch/Simulanka support engine, not a damage core.
- **Tests/state**: self-tests now **185/185** (11 new checks for these mechanics), 14
  clean presets, no temp lab decks, `--simulate-all 100` clean.

### 3.15 Idea tested: The Power of Research + Sing Your Heart Out ("xibo")

- **Sing Your Heart Out** (`333027`, Food, cost 3 unaligned; user nickname "xibo") was not
  implemented in the Rust engine before this test. Implemented: draws 2 cards, grants 2
  stacks for the next 2 switches to cost 1 fewer Elemental Die (standard switch cost 1 ->
  effectively free via `efficient_switch`), and applies Satiated to all characters
  (engine approximate: `sing_used_round` blocks a second copy in the same round; other
  food Satiated interactions remain out of scope since no current preset plays food).
  Cost 3 >= 3 so it triggers one charge of The Power of Research when Research is active.
- **Combo mechanic verified by self-test**: Power of Research (cost1, 3 charges) ->
  Sing Your Heart Out (cost3): consumes 1 Research charge, creates 1 random basic die
  (refund), draws 2, grants 2 free switches; 3 Omni paid - 1 random refund = net 2 dice
  before counting up to 2 saved switch dice, so with both switches actually needed the
  package is draw2 for ~0 net dice (requires 3 dice upfront and has random refund color).
- **Unoptimized lab on Linnea+Furina+Jahoda (baseline 25.40 at 8k)**: replacing
  Ultimate Surfing Buddy + Moon and Homeland with 1x Research + 1x Sing gave 23.08
  (10k, median25, P10 15, P90 29, max36, MA R1 99.2%, actions27.9); replacing 4 cards
  with 2x Research + 2x Sing gave 20.65 (10k, median21, max31). Traces confirm Research
  triggering on Sing (die created), Sing drawing 2 and free switches being used
  (e.g. "Cambio gratuito → Linnea/Furina"), but naive insertion spends 3 dice upfront
  and dilutes existing card flow/policy; not a drop-in upgrade without a dedicated
  switch/high-cost shell. Recorded as tested combo idea, not an optimized deck.
- Self-tests now **188/188** (3 new checks for Sing + Research + free switches/Satiated).

### 3.16 User candidate cards (noted, not yet implemented/tested in engine)

User flagged these cards as interesting; recorded with exact GTS/data text and assessment for
the 2-round damage-only benchmark:

- **Minty Meat Rolls** (`333008`, Food, cost 1 aligned): target character's next **3 Normal
  Attacks** before this Round ends cost 1 fewer Unaligned Element. At most 1 Food per
  character per Round (so cannot stack with Northern Smoked Chicken on the same character).
  Saves up to 3 dice only if the same character normal-attacks 3 times in the Round;
  normal attacks are low damage in most Linnea shells, so niche unless a normal-attack
  carry/passive is the core.
- **Northern Smoked Chicken** (`333004`, Food, cost **0**): target character's next Normal
  Attack this Round costs 1 less Unaligned Element. Free card-slot/action cost, saves 1
  unaligned die on one normal attack; same 1-Food-per-character-per-Round restriction.
  Best as a 0-cost filler in decks that already use at least one normal attack, otherwise
  dead; low ceiling in current Linnea MA shells.
- **Flickering Four-Leaf Sigil** (`332027`, Standard Event, cost **0**): attach Four-Leaf
  Sigil to target character; at the End Phase of **every** Round, switch to that character.
  User idea is sound: start Linnea, switch Furina to cast Salon, attach Sigil to Linnea ->
  End Phase R1 auto-switches back to Linnea, so R2 starts on Linnea without paying a switch
  die (saves 1 die / free-switch card). Costs 1 card slot + 1 action, forced switch can be
  bad if you want to stay on Furina, and at R2 End Phase is past damage horizon. Engine
  currently lacks the status/End-Phase switch; high-priority small utility test for
  Furina+Jahoda/Albedo/Illuga shells.
- **Golden Wolflord** (`2603`, Geo Monster character, HP10 Energy2; talent **Beastly
  Corrosion** `226031` cost4 Geo): Normal 1 Geo+2 void -> 2 Physical; Skill 3 Geo -> 2 Geo
  DMG + applies 2 Golden Corrosion + summons Rifthound Skull (usage2: End Phase 1 Geo DMG
  + 1 Golden Corrosion to opposing active); Burst 3 Geo+2 Energy -> 3 Geo DMG + 1 Piercing
  to opposing standby + Golden Corrosion all. Golden Corrosion deals Piercing equal to its
  stacks at End Phase only if attached character is on standby, OR if opponent has Beastly
  Corrosion equipped (then stacks up to5 and works on active). With a single 100-HP dummy
  active, corrosion is inert without the talent; with talent skill/summon line gives real
  Geo damage + skull chip + corrosion, but competes for Geo dice/active time and is not
  implemented in the Rust engine yet. Candidate for a separate non-Linnea or Geo-carry
  shell; not a drop-in Linnea support.
- **Combos-running-out view**: inside the Linnea MA shell most high-value interactions are
  already covered and recent targeted labs (Adventure, Eye+To the Moon, Netochka, Scions,
  Power of Research, Sing Your Heart Out, Calligraphy/Origami) mostly gave small/niche
  effects. That is saturation of this shell, not of the card pool: remaining upside is
  more likely in unimplemented mechanics/cards (Flickering Sigil/food discounts, Wolflord
  and other unplayed character shells, Nightmare Omen/Varka/Durin etc.) than adding more
  small riders to the current top list.

### 3.17 Tested in damage: Minty Meat Rolls, Northern Smoked Chicken, Flickering Four-Leaf Sigil, Golden Wolflord

All four implemented in the engine (self-tests now **195/195**) and probed with temporary
lab decks (removed after testing; baseline Linnea+Furina+Jahoda on same build/policy 10k:
**25.43** mean, median26, P10 20, P90 29, max34, MA R1 99.4%, actions28.3).

- **Foods + Linnea Capture Protocol**: Capture Protocol is a Normal Attack, so both foods
  apply to it (and to any Normal Attack skill triggered through talent/card effects via
  cost computation). Engine food statuses: `northern_smoked_chicken` (next Normal Attack
  -1 Unaligned, consumed once) and `minty_meat_rolls` (next 3 Normal Attacks -1 Unaligned
  each); each food sets per-character `satiated` for the round (blocks a second food on
  that character; reset at round start; Sing Your Heart Out also sets Satiated all).
  Master Adventurer's immediate Capture Protocol is free and therefore does not consume
  the food discount; later paid Capture Protocol uses benefit (if MA discount already
  removed all Unaligned, food status is left unconsumed for the next paid use).
  - **Northern Smoked Chicken** (0 cost) replacing Ultimate Surfing Buddy in Furina+Jahoda:
    **25.08** mean 10k (median25, P10 19, P90 29, max34, MA99.3%, actions28.4). Free card
    slot, saves 1 die on a paid Normal Attack; trace shows it played when Linnea active and
    Capture Protocol available.
  - **Minty Meat Rolls** (cost 1 aligned) same slot: **24.49** mean 10k (median25, P10 18,
    P90 29, max33, MA99.3%, actions28.1). Saves up to 3 dice but costs 1 matching upfront
    and the shell rarely uses 3 paid Normal Attacks in one round; worse than Northern here.
- **Flickering Four-Leaf Sigil** (0 cost) replacing Ultimate Surfing Buddy: **25.04** mean
  10k (median25, P10 20, P90 29, max33, MA99.4%, actions28.3). Implemented status
  `four_leaf_sigil`: every End Phase switches active to attached character for free.
  Trace confirms the intended line: Sigil on Linnea while ending R1 on Furina -> End Phase
  "Flickering Four-Leaf Sigil (Linnea): switch a Linnea", so R2 starts on Linnea and saves
  a switch die/free-switch card. Slight below baseline with naive single-card replacement
  (costs an action/slot, forced switch, R2 End Phase beyond horizon); real utility should
  be tested by replacing a free-switch/fodder slot in dedicated policy, not optimized here.
- **Golden Wolflord** (`2603`) implemented as character: `Wolflord's Strike` 2 Physical;
  `Howling Riftcall` 3 Geo -> 2 Geo DMG + 2 Golden Corrosion + Rifthound Skull summon
  (usage2); `Golden Cankerbind` burst 3 Geo+2 Energy -> 3 Geo + 1 Piercing standby
  (ignored by single dummy) + 1 Golden Corrosion all. Rifthound Skull End Phase deals 1 Geo
  and adds +1 Golden Corrosion. Golden Corrosion End Phase deals `stacks` Piercing to
  attached active character and decrements stacks by1, only when attached is standby OR
  opponent has Beastly Corrosion; stacks cap3 normally, cap5 with Beastly Corrosion.
  Talent **Beastly Corrosion** (4 Geo) equips on Golden Wolflord, immediately uses
  Howling Riftcall and activates active-target corrosion. Linnea in team gives first
  summon +1 (Summon DMG Increase): Rifthound first hit 2 Geo, second 1 Geo.
  Damage math from one Howling Riftcall over 2 rounds with Linnea passive: 2 Geo skill +
  (2+1) Rifthound + (3+3) Golden Corrosion End Phases = **11 total** if talent active;
  without talent corrosion is inert on the active dummy and line is 2+3 =5. Self-test
  confirms Howling 2 dmg/+2 stacks/Rifthound; Beastly immediate Howling/cap5; End Phase
  Rifthound+corrosion 7 dmg in that phase. Naive lab policy/deck (Wolf+Linnea+Furina, 8k,
  no deck optimization): only **9.43** mean (median9, P10 4, P90 17, max24, 10 actions)
  because the simple policy often lacks talents/Geo dice/draw and doesn't exploit the
  second skill/burst line; traces show Howling, Rifthound, Golden Corrosion ticks and max
  hits, confirming high ceiling but needing a dedicated Geo/corrosion shell.
- **Actionable strategy notes saved**:
  * In Linnea MA shells, **Northern Smoked Chicken** (0 cost) is the preferred food
    one-of over Minty Meat Rolls: play it while Linnea is active before a paid Capture
    Protocol (Normal Attack). Do not expect value on the free immediate Capture Protocol
    from Master Adventurer; the discount remains for the next paid Capture/other Normal
    Attack. Minty only pays off if the same character makes 2-3 paid Normal Attacks in one
    round and costs 1 matching die upfront.
  * **Flickering Four-Leaf Sigil** line: R1 start on Linnea, attach Sigil to Linnea
    (before or after switching to Furina; target Linnea even while Furina is active), end
    R1 on Furina -> End Phase auto-switches back to Linnea -> R2 starts on Linnea saving a
    switch die/free-switch card. Best tested shells: Furina+Jahoda / Furina+Albedo /
    Furina+Illuga where R1 ends on Furina and R2 wants Linnea. Avoid if you need to stay on
    Furina for R2; note forced switch and R2 End Phase beyond horizon.
  * **Golden Wolflord** line: dedicated Geo/corrosion shell with **Beastly Corrosion**
    (talent) + **Howling Riftcall** + **Linnea** in team for Summon DMG Increase +1 on
    first Rifthound hit. Corrosion only works on the active dummy with the talent (cap5;
    otherwise inert/cap3), so talent access/draw and Geo dice are essential; a naive
    Wolf+Linnea+Furina lab only gave 9.43 but one talented Howling line is worth ~11
    damage over 2 rounds (2 Geo skill + 2+1 Rifthound + 3+3 corrosion), max trace 24.
    Needs a dedicated shell/policy with Geo fixing and talent tutors before judging final
    strength.
- Temp lab decks removed; 14 clean presets; self-tests 195/195; simulate-all 100 clean.

### 3.18 Optimization pass: Linnea + Illuga + Klee — Crystallize/Lava (no MA and MA)

Followed the persistent rule: started from the saved old policy/deck (16.27 at 10k) and
improved incrementally; no policy rewrite from scratch. Temporary lab decks removed.

- **No-MA final**: old deck −1 Calx's Arts +1 Narration Footnotes. Policy changes on top
  of old policy: Strategize moved after Klee applies Pyro/switch to Linnea (no longer
  burns Pyro needed by Klee); Shadow of the Sand King only on Linnea; Legend of Vennessa
  only in Linnea block; R1 Linnea tuning guard preserves >=2 Pyro while Lava/Turnfire
  pending; Moon and Homeland copies Lumi Superduper for next round when possible; safe
  R2 Klee/Turnfire prep stages (no switch loop); mulligan `[Narration, Woven, Moonsign,
  Pounding, Changing, Leave]`. 30k: **17.94 mean**, median18, P10 14, P90 22, max26,
  actions19.7, MA R1 n/a. Tests rejected (no gain over base): Flickering Sigil, Northern
  Smoked Chicken, Minty, Flowing Rings, second Pounding/Shadow, Narration2+Blessing2,
  Genius/Cleaning, Calx/Enduring tuning variants; policy tweaks like playing Covenant at
  0 dice or playing Enduring for shield hurt because they consume tuning fodder/dice.
- **MA final**: old deck −2 Calx's Arts −Tideseal Stone −Knights of Favonius Library
  −1 Elk With Fanged Antlers; +2 Master Adventurer +2 Witch's Homework +1 Narration
  Footnotes. Same improved policy base + MA rules: Witch draws MA (talents count>=3
  includes Pounding), MA on Linnea gives free Capture 2 Physical + discounted Capture,
  Narration enemy Toy supplies target for Capture/Fierce while friendly Toy adds damage;
  mulligan `[MA, Witch, Narration, Woven, Moonsign, Strategize, Leave]`. 30k:
  **18.36 mean**, median19, P10 14, P90 22, max27, actions20.3, MA R1 59.0%. Rejected:
  full Lair/To-the-Moon package (16.85-16.87), MA+Lair/ToMoon no Witch (16.85),
  Blessing/Flowing/second Pounding/second Shadow/Scions/Sigil/Chicken/Genius/Cleaning
  (18.0-18.2).
- **Artifacts**: `data/decks.json` now has 15 clean presets (new MA variant added, no-MA
  updated); policies `linnea_illuga_klee.policy` and `linnea_illuga_klee_ma.policy`;
  self-tests **200/200**; `--simulate-all 100` clean; table/deck sections updated in
  `deck testati.md`.

### 3.19 Reusable optimization lessons (general checklist)

- **Always start from the saved policy+deck** and change one thing at a time; measure with
  the same build/sample size; keep only gains. Do not rewrite the policy from scratch.
- **Colour-dice payment discipline**: auto-payment can spend the colour you need later
  (e.g. Pyro for Klee's skill or Geo for Countermeasure). Move flexible/colourless-cost
  cards (Strategize, Witch, To the Moon, artifact equips) *after* the key colour skill, or
  guard tuning so it never converts the last 2 Pyro needed for Turnfire.
- **Old filler cards are not worthless**: in the simulator they are tuning fodder to fix
  dice colours; replacing too many dead cards with active-but-slow cards can lower average
  damage even if card quality looks higher on paper. Test packages in small increments.
- **Instrument the sequence**: traces show whether the combo actually happens (e.g.
  Turnfire R1/R2 rate, Shadow on Klee stealing Pyro, Moon+Superduper frequency); fix the
  ordering/condition rather than only swapping cards.
- **Mulligan is a separate lever**: keep only cards that advance the plan (or are
  essential combo pieces); keeping generic setup can reduce access to the key card.
- **Avoid stage loops**: one-shot emergency switches/tutors should use a flag/stage
  guard; repeated switch rules can ping-pong and burn the round.
- **Small utility cards can matter**: Narration Footnotes was the only single-card swap
  that beat the tuned baseline in no-MA and MA Klee builds (friendly Toy damage + enemy
  Toy target for MA Capture/Fierce); test it together with Blessing only if Blessing's
  draw/dice synergy is worth losing the friendly Toy hit and shield.
- **MA on non-MA shells**: MA requires active Linnea and free switches/extra dice; on a
  Klee-primary shell with only 8 dice, 2×MA+2×Witch+1×Narration was best (18.36), while
  full Lair/To-the-Moon packages diluted damage/consistency.

- **Burst/Lumi-first sequencing (deck 13 lesson)**: in Lumi/summon shells resolve Memo burst +
  Lumi before lower-value summon setup (Fell/Fierce/Silver/Blessing). Lumi needs a free slot and
  burst needs dice; moving the burst block first gave +0.77 mean in deck 13. Also R2 burst before
  discounted Capture worked better than after.
- **Paid Capture Protocol timing**: extra paid Captures (3 dice, 2 dmg + token + energy) are
  strong when dice are spare (removing them cost ~1.2 mean in deck 13) but terrible as a priority
  above burst/first Capture (played immediately after discounted Capture scored 16.7@10k). Put
  them after core burst/cleanup, never before.
- **R1 vs R2 repeated cards**: the same card can be negative in R1 and positive in R2. Second
  Master Adventurer in R1 cost ~0.5 (dice/refreshes enemy Rare), while removing R2 second MA
  cost ~1.0. Evaluate per-round guards separately.
- **Tutor guards with persistent state**: `ma_equipped` stays true after R1, so old
  `not ma_equipped` R2 guards silently blocked R2 To the Moon/Witch search for a second MA.
  Check `not hand_has("Master Adventurer")` in R2 instead; allowing R2 To the Moon helped.
- **Status-dependent free-dice cards (Cleaning Time)**: play after the setup that applies CR/Emp
  (Genius/Moonsign) and after draws, not in early free setup; moving it later gave +0.38.
- **Dead cards are tuning fodder**: replacing now-unplayed cards (Countdown/Mist/etc.) with
  active cards (Chang/Opera/Seelie) was neutral or worse because 0-cost fodder fixes Geo for MA/
  burst. Stop *playing* dead cards before removing them from the list.
### 3.20 Optimization pass: Linnea + Hydro Tulpa + Cryo Hypostasis — MA/Summon/Fell

Started from saved old policy `/tmp/pol_tulpa_C4_extra2.policy` (19.51 at 10k on current
build; old table19.43 at 30k) and the external deck share code
`J+Di9AsPFEAS9n8PFGFSug4bE6IxAzMgGzJxBLcgDEIQBsEgHGIhasImJ6Gy1HsdDUAA`. No rewrite.

- **Win**: replace **1× Zeitlind with 1× Master Adventurer** (now 2 MA copies): 10k improves
  19.51 → 20.02, MA R1 73.6% → 85.8%; mulligan tuned to
  `[Master Adventurer, Witch's Homework, Stormterror's Lair, Strategize, Narration Footnotes]`
  gives 20.04 at 30k (median20, P10 15, P90 25, max37, MA R1 86.7%, actions19.8). Old policy
  already supports replaying MA (rule has no `not ma_equipped` guard), giving a second
  free Capture/Silver cycle and consistency.
- **Rejected (10k, base T1 20.02)**: Flowing Rings 19.91, Sigil 19.82, To the Moon x1/x2
  19.88/19.66, Broken Sea 19.70, Calligraphy/Origami 19.50, Northern Smoked Chicken 18.34,
  Genius/Cleaning 19.44/19.39, Shadow 19.41, playing People of the Springs 18.88;
  Lumi/Moondrift ordering variants ~20.08 (within noise vs 20.09 MullB).
- **Further "can we optimize more?" audit (all temp decks removed; no change to final)**:
  tested on top of T1 (20.04@30k): Chicken/Minty on non-talent dead slots (19.64-19.84;
  Chicken replacing Sternfrost was extra bad 18.34 because it broke 3-distinct-talent
  threshold for Witch CR), Chang the Ninth x1/x2 (19.78/19.57), Treasure-Seeking Seelie
  x1/x2 (19.66/19.47), Flowing Rings (19.91), Shadow (19.41), Flickering Sigil (19.82),
  To the Moon x1/x2 (19.88/19.66), Broken Sea (19.70), Calligraphy/Origami (19.50),
  Scions (19.80), Frozen Blessing transfiguration (+Frost Rupture, 19.33),
  Nymph's Dream/Narzissenkreuz Adventure/Morning Mist package (19.42-19.95), Genius/Cleaning
  (19.44/19.39), People's play rule (18.88). SoupB relaxing Mystique condition gave 20.13
  at 10k but 20.01 at 30k; SB_A mulligan 20.08 at30k; removing Cryo/Hydro switch rules
  19.94-20.07; Surfing loosening 19.74-19.83; Lumi/Moondrift ordering ~20.08 (noise).
  Best remains **20.04** (30k; 20.03 on re-run); 20.1 at 10k variants are within noise.
  **Conclusion:** with fixed team/cards and 2-round dummy, this list is near a plateau:
  the only robust gain was 2nd MA (+ ~0.5); remaining dead-slot cards are mostly fodder/talent
  thresholds and counterfactual swaps do not beat it. Further gains would need a different
  card/character mechanic or engine change, not another single-card swap.
- **Saved**: share code updated in `deck testati.md`
  (`J0Di9AsPFGAS9n8bFKFSug4gEzIxAzMgG0JxBLcgDGIQBsEmHKIhasIdJ0Gw1N4nD/AA`), policy saved as
  `policies/linnea_hydro_tulpa_cryo.policy`; temp preset removed; 15 presets; self-tests
  200/200; simulate-all 100 clean.

### 3.21 Optimization pass: Linnea + Hydro Tulpa + Jahoda — Fell Dragon

Started from the saved policy `policies/linnea_hydro_tulpa_jahoda.policy` and the same
deck/share code (no rewrite, no deck-list changes). Re-measured saved baseline on current
build: **20.27 mean @30k** (historical table 20.84 @25k). All increments below are kept
only after 30k confirmation; final **23.15 @30k** (second run 23.17; median 24, P10 17,
P90 29, max 37, MA R1 94.8%, actions 24.2, 0 policy errors).

- **Removed R1 second-Master-Adventurer block** (tuning + play lines in R1): 20.27 → 20.80.
  Paying 2 dice in R1 for a second free Capture/Silver (and refreshing enemy Rare) stole
  dice from burst/Lumi/tokens. The R2 second-MA block stays: ablating it costs ~1.0 mean
  at 10k (second free Capture + Silver is strong when R2 dice are plentiful).
- **Burst/Lumi block moved before Fell/Sunyata/Narz/Blessing/Fierce/Silver** in R1, and
  burst block before Fell/Sunyata/Blessing in R2: 20.80 → 21.56. Memo burst + Lumi is the
  damage core (ablations: no burst 16.8, no Lumi 17.6 at 10k) and needs summon slot/dice
  before lower-value setup; Lumi also feeds Silver/Ferocity ordering.
- **R2 tutoring/ordering**: allowed R2 `To the Moon` when MA is missing (old
  `not ma_equipped` guard made it dead in R2) and relaxed redundant `total_dice` guards on
  Witch/To the Moon/Lair play rules: 21.56 → 21.79. (`Witch` stays R1-only when MA missing;
  enabling R2 Witch cost dice.)
- **Stopped playing `Countdown to the Show: 3` (x2) and `An Adventure Through the Morning
  Mist`**: 21.79 → 22.46. Both remain in the deck as 0-/3-cost tuning fodder. Ablations at
  10k: removing Countdown play +0.24, Morning Mist play +0.20; their draw/color fix did not
  repay 3 dice/tempo or the lost fodder in this tempo shell.
- **Moved `Cleaning Time` later** (out of early free setup, to after burst/extra Capture
  before Fell): 22.46 → 22.84. Earlier play often produced 0 dice (no CR/Emp yet); moving
  it after setup draws lets Genius/Moonsign apply statuses first.
- **R2 burst before discounted Capture; extra paid `Capture Protocol` moved after
  burst/Cleaning before Fell/summons** (still also loops at end when dice remain; threshold
  relaxed in tests): 22.84 → 23.15. Extra paid Capture is a major damage engine (removing
  all extra-Capture rules drops ~1.2 at 10k: 2 dmg + token + energy per 3 dice when spare);
  playing it too early-starves burst/Capture-discount hurts badly (e.g. directly after
  discounted Capture scored 16.7@10k), so burst-first + paid Capture cleanup is best.
- **Rejected probes (10k; base E1/F/H7 as appropriate)**: replacing dead slots with
  `Chang the Ninth` x1/x2 (22.2/22.0), `Opera Epiclese` x1/x2 (23.15/22.66; ties at best
  but lowers MA R1 94.0→92.7%), `Treasure-Seeking Seelie` x1/x2 (22.6/22.1), mixed 3-slot
  swaps (22.0-22.6) — dead cards are valuable tuning fodder, so swaps do not beat keeping
  them; `Moondrift Harmony` play rule (neutral/slightly worse), `Countermeasure` conversion
  (23.13 vs 23.10), `fodder` tune query (20.48 — too protective, fails to fix Geo for MA/
  burst), mulligan variants (all 22.7-23.16 vs 23.10, within noise; keep list unchanged),
  removing Sunyata play (~neutral), `Clean Extra`/threshold variants (within noise 23.1).
  Ablations confirm core cards: Narration (-3.1), Lost Legacies R1 (-2.9), Lair (-2.3),
  extra Capture (-1.2), Witch (-1.1), To the Moon (-1.3), Fell (-0.5), Fierce/Silver (-1.5),
  Strategize (-0.4), Narz (-0.35), Rings/Cleaning (-0.25 each).
- **Saved**: deck/share code unchanged; policy saved as
  `policies/linnea_hydro_tulpa_jahoda.policy`; temp `XLab` presets removed (15 presets clean);
  self-tests 200/200; `--simulate-all 100` clean. Deck row moved to 23.15 in
  `deck testati.md` and marked optimized.

### 3.22 Optimization pass: Linnea + Columbina + Fischl — MA

Started from the saved policy/deck (no rewrite, deck/share code unchanged). The saved
`linnea_columbina_fischl.policy` was a Furina+Illuga template (dead Furina stages/cards, but
working r1_linnea/r2_linnea rules); re-measured baseline on current build **20.07 mean @30k**
(historical table 21.75 @25k). Final **21.98 @30k** (median 22, P10 19, P90 25,
max 32, MA R1 98.0%, actions 25.4, 0 policy errors).

- **Burst Geo-tuning fallback** before the late burst rule (both rounds): when Linnea has
  energy>=2, cannot pay Memo, can tune an off-color die and has >=3 dice, allow
  `tune Silver/Fierce/lowest`: 20.07 → 20.87 @10k. Burst plays rose 116 → 145/100 games
  (R1 42→62%, R2 74→83%); previously many games ended with energy 2 and 2-3 dice left
  because the old fallback excluded any token in hand (`not hand_has Silver/Fierce/...`).
- **Geo-tuning fallbacks for discounted Capture, full Capture and R1 MA equip**:
  `tune Silver/lowest` before discounted Capture when MA equipped/discount available but
  unpayable, before fallback Capture when Capture unpayable with >=3 dice (no Master
  Adventurer protection), and before R1 MA equip when MA in hand/unpayable with >=2 dice:
  → 21.47 (captures 236 → 276/100, MA R1 98.3%). Keeping the old `not hand_has Master
  Adventurer` guard on full Capture tune scored slightly lower (21.39).
- **Energy Capture before burst**: `Capture Protocol` if active Linnea, MA equipped,
  can_skill, `active_energy < 2`, total_dice>=3, placed at the late burst block: paid
  Capture charges +1 energy (and 2 dmg/token) then enables/retries burst; R2 burst rate
  83→90%; **21.47 → 21.85 @30k** (V3).
- **Final small fixes (+0.08)**: R2 second-MA tuning fallback before MA2 play (MA2 in hand
  but unpayable, >=2 dice), and play R2 Silver right after Fierce before leftover tunes:
  **21.93 @30k**.
- **Rejected probes (10k, V3 base 21.88)**: card swaps replacing dead/fodder slots with
  Narzissenkreuz Adventure x1/x2/mixed (21.77-21.81), Chang the Ninth (21.73-21.81),
  Treasure-Seeking Seelie (21.79-21.88), Opera Epiclese x1/x2/mixed (21.47-21.78; base
  20.38 vs 20.07 without new tunes but worse once Geo-tuning fallbacks existed), extra
  Genius/Cleaning/Moon (21.68-21.92), Vennessa→Opera (21.54), second Moon (21.92 noise):
  dead cards remain valuable tuning fodder, deck unchanged.
  **Columbina Eternal Tides package** (switch with >=4 spare dice, tune to Hydro, Eternal
  Tides, Gravity Ripple/Lunar/Moondrift): +0.3 on unfixed base (20.38@10k) but neutral/worse
  once burst/Capture tuning was added (c1_both 21.27 vs 21.29; V3+c1 21.87 vs 21.85), since
  4 setup dice compete with burst/Captures; Shadow late play (20.0-20.05 on base), Cleaning
  later, early Narration removal, R2 burst reorder, Countermeasure tuning all neutral/worse.
  Mulligan variants no gain (note saved keep list includes a nonexistent Countdown entry,
  harmless; `noCountdown` was pure noise 21.90).
- **Reusable lessons**: add explicit color-fix tuning fallbacks (`tune [...] lowest`) for every
  key color-hungry action (MA equip, discounted Capture, paid Capture, Geo burst) when
  unpayable but enough total dice exist; old `not hand_has(token)` guards accidentally block
  tuning exactly after Captures; before burst, a paid Capture that reaches 2 energy can
  unlock Memo; check R1/R2 burst frequency from traces as a health metric. Deck 3's saved
  policy was a template mix — clean incremental additions still worked without rewriting.
- **Nod-Krai free-dice package check (user follow-up)**: Moonsign x2/Genius/Cleaning were in deck and
  played (traces 100 games: Moonsign 52, Genius 24, Cleaning 30; Cleaning created 0 dice in
  20/30 plays, 1 die in 10/30, never 2). Added DSL predicates `hand_has_cr` / `hand_has_emp`
  (runner/parser) and reordered r1/r2_linnea setup to Genius's Upgrade Technique (hand<=9)
  → Moonsign → gated Cleaning Time (`hand_has_cr || hand_has_emp`), so Cleaning stops being
  wasted with 0 statuses; 21.93 → **21.98/21.99 @30k**. Extra copies tested (2nd Genius/
  Cleaning replacing Mist/Blessing/Shadow/Vennessa, G1-G9) all 21.87-21.96@10k, no gain
  (dilution/fodder loss); 21.9 remains below top Furina/Jahoda shells (24-26) because this
  deck lacks their engine; Columbina Lunar package remains neutral/worse.
- **Saved**: deck/share code unchanged; policy `linnea_columbina_fischl.policy`; temp
  `XLab` presets removed (15 presets clean); self-tests 200/200; `--simulate-all 100` clean
  (after adding hand_has_cr/hand_has_emp predicates).

### 3.23 Optimization pass: Linnea + Furina + Columbina — Fell Dragon

Started from saved policy/deck (incremental rules, deck swap only after policy tuning).
Saved baseline on current build **20.70 @30k** (historical table 22.04–22.12). Final
**22.90 @30k** (pre-clean 22.96; median 23, P10 19, P90 27, max 38, MA R1 95.2%,
actions 25.5, 0 policy errors).

- **Geo-tuning fallbacks for key color-hungry actions** (same reusable lesson as deck 3/13):
  `tune Silver/lowest worst` before R1 MA equip, discounted Capture, fallback full Capture,
  Geo Memo burst and R2 MA2, plus move burst tuning near burst: 20.70 → 21.66 @10k. Burst
  frequency rose (base trace R1 23/R2 47 Memo plays per 100 → NC 41/56). `Capture Protocol`
  energy rule (`active_energy<2`) tested neutral/hurt here and was omitted.
- **Stop playing Countdown to the Show:3 (x2)** (and remove from mulligan keep): 21.66 →
  22.35 @30k. Like deck 13/3, 3 dice for draw/Omni conversion hurts tempo in this shell;
  Countdown cards remained as fodder.
- **R2 Furina/Salon switch moved after the fallback burst/Capture block** (R1 Furina switch
  stays early): 22.35 → 22.59 @30k. Previously late Salon switch happened before Memo burst,
  routing to r2_end_furina/r2_finish with no Linnea burst; moving it after the burst block
  recovered R2 burst without losing R2 Salon value. Moving R1 switch late or duplicating
  burst before switch hurt (22.2-21.5).
- **Deck swap: −2 Countdown to the Show:3 +2 Opera Epiclese**: 22.59 → 22.96 @30k
  (final clean rerun 22.90; MA R1 95.2%). Opera (1 Matching support) creates an active Geo
  die immediately + another at R2 Action Phase start (usage 3) = +1 net die across horizon
  plus support body; replacing dead Countdowns gave +0.35 despite slightly lower MA R1
  (lost 3-cost fodder). Tested alternatives: Opera replacing Countdown+Shadow 22.93,
  Countdown+Vennessa 22.92, Genius+Cleaning 22.69-22.68, 2nd Genius/Cleaning 22.58-22.60,
  all below chosen swap.
- **Rejected**: relaxing Fell Dragon play from `summon_count == 3` to `<4` (20.77 vs 21.66;
  playing Fell earlier blocks better summons/dice), disabling Furina switch/Salon (hurt
  ~0.3), removing Fell-in-hand switch blocker (hurt), Fell protect-Blessing (neutral),
  energy Capture (neutral/hurt), moving R1 Furina switch late (hurt).
- **Saved**: new deck share code
  `JzLhA2wKJkLCRX8kJ1LyBh0gJmCi4WoODBAQ8sETKBEiMYIQDzFAA/QgE0JhBDYkIGAA`
  (−2 Countdown +2 Opera Epiclese); policy `linnea_furina_columbina_dragon.policy` saved;
  temp `XLab` presets removed (15 presets clean); self-tests 200/200; `--simulate-all 100` clean.

### 3.24 Optimization pass: Linnea + Furina + Columbina — MA

Started from saved policy/deck incrementally. Saved baseline on current build **20.59 @30k**
(historical table 22.19 @20k). Final **23.01 @30k** (pre-clean 23.02; median 23, P10 19,
P90 27, max 37, MA R1 93.2%, actions 26.0, 0 policy errors).

- **Geo-tuning fallbacks** for R1 MA equip, discounted Capture, full Capture, Geo Memo
  burst and R2 MA2 (same pattern as decks 3/12/13): 20.59 → 21.12 @10k.
- **No Countdown:3 plays** (all 5 play rules removed) + remove Countdown from mulligan
  keep: → 21.83 @10k. Countdowns remain fodder.
- **R2 late Furina/Salon switch moved after fallback burst/Lumi/Capture block** (R1 Furina
  switch stays early): 21.83 → 22.41 @10k / 22.41 @30k. As in Fell Dragon variant, moving
  R2 switch after burst recovered R2 Memo plays (R2 burst 70/100) without losing Salon.
  Energy Capture rule neutral (22.42); 30k confirmed M_all 22.41.
- **Deck swap −2 Countdown to the Show:3 +2 Opera Epiclese** (+ rule play Opera early in
  r1/r2_linnea): 22.41 → 22.74 @30k (P1 22.71-22.74; P2 mixed swap 22.75; P4 Mist swap
  22.74). Choice P1 symmetric with deck 12. New share code
  `J6LhKmwKJkLCRX8kJ1LyBh0gJmCi4WoODBAQ8sETKBEiMYIQDzFAA/QgE0JhBDYkImAA`.
  Alternative swaps tested: Opera replacing Countdown+Shadow 22.68, Morning Mist 22.78@10k,
  Genius+Cleaning 22.38 (predicates/rules added), all below P1 at 30k.
- **Mulligan tuning on P1**: keep list already without Countdown; removing Witch's Homework
  and adding Opera Epiclese gave 22.74 → 23.02 @30k (noWitch alone 22.93, addOpera alone
  22.87); keeps MA/Narration/Lair/To the Moon/Woven Waters/Strategize/Moon and Homeland/
  Flowing Rings/Opera. Variants adding Moonsign/Changing Shifts or removing Moon/Rings/
  Strategize/To the Moon/Woven were 22.94-23.04@10k (noise); kept noWitch+Opera.
- **Rejected**: energy Capture (neutral), R2 Silver early (22.74), moving R1 switch late
  (hurt in deck12; not kept), extra Genius/Cleaning copies (22.38).
- **Saved**: new deck/share code above; policy `linnea_furina_columbina.policy`; temp
  `XLab` presets removed (15 presets clean); self-tests 200/200; `--simulate-all 100` clean.

### 3.25 Optimization pass: Linnea + Eula + Freminet — MA

Started from saved policy/deck incrementally (saved policy was a Furina template with dead
Furina stages/rules; active Linnea rules worked). Saved baseline on current build
**20.61 @30k** (historical table 22.22 @25k). Final **22.74 @30k** (median 23, P10 19,
P90 27, max 32, MA R1 95.2%, actions 24.4, 0 policy errors).

- **Geo-tuning fallbacks** (R1 MA equip, discounted Capture, full Capture, burst Memo, R2
  MA2) + no Countdown play/remove from mulligan + energy Capture rule before burst:
  20.61 → 21.63 @10k. Energy Capture is strong here (burst relies on it; R1 Memo 90%).
  `no_early_narr` (remove R1 Narration before MA free Capture so Rare→Silver) +0.13.
- **Preserve Silver/Fierce tokens from explicit tuning**: our first fallback tunes
  explicitly consumed Silver/Fierce tokens whenever present, leaving only 7 Fierce /12
  Silver plays per 100 games. Removing those explicit token tune lines and keeping
  `tune lowest` (which discards 0-cost dead cards Mist/Blessing/Surfing first) raised
  21.63 → 21.97 @10k.
- **Stop playing useless Changing Shifts** (Furina not in team; rule played 0-cost card and
  burned 0-cost tuning fodder): 21.97 → 22.44 @10k. Removing Vennessa play rules was
  neutral/slightly worse; removing both gave 22.39.
- **No early R1 Narration** on top of no-Changing: 22.44 → 22.60 @10k / 22.56 @30k
  (P_noearly+noChanging C1).
- **Deck swap −2 The Legend of Vennessa +2 Opera Epiclese** (Opera rule early after
  Shattering Ice in r1/r2_linnea): 22.56 → 22.73-22.74 @30k. Also tested Opera replacing
  Mist/Blessing/Countdown/Surfing/Greatsword ~22.47-22.62@10k; chosen Vennessa swap best.
  New share code
  `J/Dg3wYOGQBy4H8IJ0HyimogJkKgBMEbDKISBh0gD2BA8vQPKCEiMYITIhGiNioTDWAA`.
- **Rejected**: explicit protect-Master-Adventurer in tuning (hurt 21.49), protect R1 only
  (21.49), Silver R2 early (22.41-22.74 neutral), mulligan add Woven Ice/Shattering/both
  (22.17-22.55), noWitch (22.50), noVennessa (21.93), noChanging+noVennessa (22.39).
- **Further "any other improvement?" audit (no gain, final unchanged)**: removing all
  remaining Silver/Fierce tune lines (22.72-22.74), playing A Blessing on Toy (22.66),
  Ultimate Surfing Buddy rule (22.66); extra card packages replacing dead slots: Genius+
  Cleaning on WhiteIron+Countdown 22.66, on Changing+Mist 22.42, on 2 Mist 22.40;
  Chang the Ninth (22.42/22.30), Treasure-Seeking Seelie (22.48), Chang+Seelie (22.50)
  — all at/below final 22.72-22.74@30k. Traces show R1 Memo 93/R2 77 per 100, MA R2 69%;
  forcing MA protection in tunes lowers total (loses Geo fixing for burst/Capture).
  Conclusion: policy/card-swap plateau reached; further gains need a different team/mechanic.
- **Saved**: new deck/share code above; policy `linnea_eula_freminet.policy`; temp `XLab`
  presets removed (15 presets clean); self-tests 200/200; `--simulate-all 100` clean.

### 3.26 Optimization pass: Linnea + Jahoda + Mavuika — MA

Started from saved policy/deck incrementally (saved policy was a Furina template with dead
Furina stages/rules; active Linnea rules worked). Saved baseline on current build
**20.92 @30k** (historical table 22.63 @25k). Final **23.05 @30k** (median 23, P10 20,
P90 27, max 34, MA R1 97.5%, actions 25.6, 0 policy errors).

- **Geo-tuning fallbacks** (R1 MA equip, discounted Capture, full Capture, burst Memo, R2
  MA2): 20.92 → 21.97 @10k. `lowest` tuning picks dead/fodder items first; deck has no
  Silver/Fierce? Silver tokens generated by MA still exist but lowest works fine.
- **Energy Capture rule** (`active_energy < 2`, MA equipped, can Capture, total_dice>=3)
  before burst: 21.97 → 22.52 @10k. Trace shows Memo burst R1 97 / R2 99 per 100; end
  energy mostly 0 (140) vs previous residual energy; huge tempo.
- **Genius/Moonsign/Cleaning reorder + status gate**: play Genius<=9 → Moonsign →
  Cleaning only if `hand_has_cr || hand_has_emp` (both predicates added earlier), no early
  0-status Cleaning: → 22.72 @10k; requiring both statuses (`clean_both`, produces 2 dice)
  gave 22.87 @10k (trace 20 Cleaning plays / 21 dice, one 2-die).
- **No early R1 Narration** (before MA free Capture, so Rare→Silver): → 22.80 @10k
  (A6); clean_both version 22.87@10k / 22.86@30k.
- **Deck swap −2 The Legend of Vennessa +1 Genius's Upgrade Technique +1 Opera
  Epiclese** (Opera rule after Cleaning in r1/r2_linnea): → **23.05 @30k** (Z1). Second
  Genius gives more Empowerment for Cleaning; Opera adds active Geo die immediately + R2.
  New share code
  `J1LiRWEkHXLiR38gJ0LyBB0jJoKiBmobDKIQOMETKGEiMYITDxJARvQkImCipCoKJEAA`.
  Other swaps tested at 10k: −2 Vennessa +2 Opera 23.01 (Z4; 30k 23.06 tie), −2 Shadow
  +Genius+Opera 22.98, −2 Mist +Genius+Opera 22.97, −2 Genius 22.78/22.92, Blessing+Surfing
  swap 22.98; chose Z1 due best balance/MA R1.
- **Mulligan variants** on A6: add Moon 22.84, noCD (entry absent from deck) 22.83, noWitch
  22.82, addCleaning 22.73, addMoonsign 22.58 — within noise vs 22.80; kept saved keep list.
- **Rejected**: clean_only without fallbacks (20.95), fallback+energy no clean/noearly 22.52,
  clean_both 22.87; extra Genius/Cleaning alone 22.78-22.92 below Z1.
- **Saved**: new deck/share code above; policy `linnea_jahoda_mavuika.policy`; temp `XLab`
  presets removed (15 presets clean); self-tests 200/200; `--simulate-all 100` clean.

### 3.27 Optimization pass: Linnea + Furina + Illuga — NEW

Started from saved policy/deck incrementally. Saved baseline on current build **21.69 @30k**
(historical table 23.19 @25k). Final **23.86 @30k** (pre-clean 23.91; median 24, P10 21,
P90 27, max 36, MA R1 96.7%, actions 26.4, 0 policy errors).

- **Geo-tuning fallbacks** (R1 MA equip, discounted Capture, full Capture, burst Memo, R2
  MA2) + no Countdown play/remove from mulligan keep + energy Capture rule: 21.69 → 22.78
  @10k. Memo burst trace: R1 92 / R2 93 per 100.
- **Genius→Moonsign→Cleaning reorder + status gate**: any status 22.96, **both CR+Emp**
  23.03 @10k. Trace: 17 Cleaning plays generating 33 dice (16 plays gave 2 dice!). Deck
  already has 2 Genius/2 Cleaning/2 Moonsign; Woven Stone valid with Linnea+Illuga.
- **R2 Furina/Salon switch moved after fallback burst/Capture block**: 23.03 → 23.08
  @10k; **no early R1 Narration** (Rare→Silver before MA free Capture): → 23.18 @10k
  / 23.16 @30k (B5).
- **Remove Elk With Fanged Antlers → +Opera Epiclese** (single swap): 23.16 → **23.91
  @30k** (clean rerun 23.86). **Key lesson**: Elk was a third Talent card diluting
  Witch's Homework / Stormterror's Lair draws (MA x2 + Elk x1 → 1/3 chance draw Elk
  instead of MA). Removing it makes all Talent tutors draw MA (MA R1 93→96.5%, and
  downstream captures/bursts up). Opera adds Geo die immediately + at R2 start and support
  body. Tested alternatives: −Elk−Countdown +2 Opera 23.91@30k tie, −Elk−Shadow +2 Opera
  23.87@30k, −Countdown2 +2 Opera keeping Elk 23.32@10k (Elk dilution hurts), −Elk−2
  Countdown +2 Opera +Seelie 23.81@10k, −Elk−Shadow−Countdown +2 Opera +Seelie 23.75.
  Chosen single swap −Elk +Opera, new share code
  `J5Dh6WwkJlLSRX8kJ3LyR2ogJkKgBMEgDGISBoIjKIIiOB0KD0BApPQTGBGhMYoTDmAA`.
- **Rejected/neutral**: clean any status 22.96 (vs both 23.03), B5 without clean/switch
  22.78, Countdown-only Opera swap 23.32; Blessing/Shadow still dead/fodder (0 plays).
- **Saved**: new deck/share code above; policy `linnea_furina_illuga.policy`; temp `XLab`
  presets removed (15 presets clean); self-tests 200/200; `--simulate-all 100` clean.

### 3.28 Optimization pass: Linnea + Mavuika + Furina — MA

Started from saved policy/deck incrementally. Saved baseline on current build **22.99 @30k**
(median 25, P10 14, P90 29, max 33; historical table 23.35 @25k). Final **24.23 @30k**
(median 25, P10 16, P90 29, max 33, MA R1 94.3%, actions 24.9, 0 policy errors).

- **R1 burst priority trap**: moving the R1 Memo/Lumi block before the R1 Furina/Salon
  switch dropped score to 19.1-21.6 @10k (burst after switch only ~2% R1 but Salon R1
  76% is worth far more); kept the saved priority (switch Furina first, end R1 on Furina).
- **Cleaning Time gate on Empowerment** (`hand_has_emp`, no Moonsign in deck): saved
  baseline 22.99 -> 23.65 @10k together with burst Geo-tuning fallback (`tune lowest` when
  energy>=2, Memo unpayable, >=3 dice) and energy Capture; energy Capture itself neutral
  (S5 23.88 vs noenergy 23.89 @30k).
- **Geo-tuning fallbacks for MA/discounted Capture/full Capture/R2 MA2 on top**:
  full Capture fallback +0.2, discounted +0.08, MA2 +0.06, all together → **23.93 @10k
  / 23.88 @30k** (S5).
- **Deck swap −2 Morning Mist +2 Opera Epiclese** (Opera rule early in r1/r2 stages):
  23.88 → **24.23 @30k** (pre-clean 24.17; V1). Tested other slots: −2 Blessing 24.00@10k,
  −2 Surfing 23.74, −2 Shadow 23.93, −Mist−Shadow 24.10/24.14, −Mist−Blessing 24.15/24.11;
  V1 best at 30k. New share code
  `J0LhBN4gFkLABt4gHmAS8n8PJyHyMWojJoKgOMETDBASpIIkKHIhRzYbE6BgpPQbD6AA`.
- **Mulligan variants on V1**: add Opera 24.24@10k, noShadow 24.28, noShadow+addOpera
  24.31, noStrategize 24.27, noWitch 23.99, etc — all within noise of V1 24.33/24.17; kept
  saved keep list (MA/Witch/To the Moon/Strategize/Rings/Narration/Genius/Shadow).
- **Rejected**: moving R1 burst before switch (19.4-21.6 vs 23.0), Seelie swap 23.92@10k,
  cleaning/opera mulligan variants; note R1 Memo remains rare (~2%) by design because
  ending R1 with Salon/Furina is the main value; R2 Memo 74-90%.
- **Saved**: new deck/share code above; policy `linnea_mavuika_furina.policy`; temp `XLab`
  presets removed (15 presets clean); self-tests 200/200; `--simulate-all 100` clean.

### 3.29 Optimization pass: Linnea + Illuga + Mavuika — MA

Started from saved policy/deck incrementally (saved policy was a Furina template with dead
Furina stages/rules; active Linnea rules worked). Saved baseline on current build
**23.14 @30k** (historical table 24.01 @25k). Final **24.53 @30k** (median 24, P10 22,
P90 29, max 33, MA R1 97.3%, actions 25.4, 0 policy errors).

- **Geo-tuning fallbacks** (MA/discounted Capture/full Capture/burst/MA2): 23.14 → 23.65
  @10k. **No Countdown play + remove from mulligan** (deck has 1 Countdown): → 23.81.
- **Energy Capture rule** (`active_energy<2`, MA equipped, can Capture, total_dice>=3)
  before burst: → 24.19 @10k. **Cleaning Time gate** (`hand_has_cr || hand_has_emp`,
  Genius<=9 → Moonsign → Cleaning): → 24.27; `clean_both` 24.21.
- **No early R1 Narration**: clean_any noearly **24.31 @10k / 24.29 @30k** (A7). Trace:
  Memo burst R1 100 / R2 100 per 100, captures R1 99 / R2 162, MA R1 99 / R2 95, Cleaning
  23 plays / 25 dice (one 0-die left). Without Furina in team, burst priority is safe.
- **Deck swap −1 Morning Mist −1 Ultimate Surfing Buddy! +1 Opera Epiclese +1 Cleaning
  Time** (second Cleaning; Opera rule after Cleaning in r1/r2 stages): 24.29 → **24.47 @30k**
  (X8). Other swaps: −2 Mist +2 Opera 24.41, −2 Mist +Genius+Cleaning 24.40, −2 Surfing
  +Opera 24.41, −2 Surfing +Genius+Cleaning 24.38; **removing Elk hurt badly** (23.12@10k,
  MA R1 90%: Elk is the second distinct Talent enabling Stove draw 1; removing it makes
  Stove draw 0). New share code
  `J6Di9G0PHULiKn8gJ0LyBGobJqGgisEkDHISOIIgKGEgMd4kJ2EiMUQkJGFSNkUkDHAA`.
- **Mulligan**: add Opera Epiclese → 24.54 @30k (24.33@10k for X8 before add; variant
  noWitch+addOpera 24.56 but lower MA R1/less consistent); final keep list adds Opera.
- **Rejected**: Elk swap 23.12@10k, clean_both 24.21 vs clean_any 24.27, mulligan variants
  addCleaning/addGenius/addMoonsign/noFlowing/noStrategize/noWitch ~24.3-24.5@10k, all
  within noise or below final.
- **Saved**: new deck/share code above; policy `linnea_illuga_mavuika.policy`; temp `XLab`
  presets removed (15 presets clean); self-tests 200/200; `--simulate-all 100` clean.

### 3.30 Optimization pass: Linnea + Furina + Albedo — MA

Started from saved policy/deck incrementally. Saved baseline on current build **24.12 @30k**
(historical table 24.51 @30k on older build — engine/build drift; saved median 23, P10 20,
P90 29, max 34). Final **24.23 @30k** (pre-clean 24.28; median 24, P10 20, P90 29, max 34,
MA R1 97.3%, actions 24.1, 0 policy errors).

- Trace baseline: R1 Furina Salon 99%, R1 Memo only 1% (Salon/Lunar-Crystallize priority),
  R2 Memo 94%, MA R1 97%, MA R2 only 23%; damage split Physical 11.64, Geo-Lunar 6.13,
  Hydro 5.22, Geo 0.79; Genius 29 plays, no Cleaning/Book/Albedo active.
- **Standard Geo fallback tunes** (MA/disc Capture/full Capture/burst/MA2) + energy Capture:
  neutral (V1 24.10 vs base 24.12 @10k).
- **R2 second-MA search/order tested and rejected**: adding To the Moon/Lair/Witch/
  Strategize tutors before discounted Capture dropped 24.12 → 23.45@10k; forcing early
  second MA before discounted Capture dropped to 21.39; early MA without search 23.05.
  In this shell the R2 dice are better spent on burst/Lumi/Capture/Lunar than on MA2.
- **Cleaning Time card swaps** (deck has Genius already, policy already calls Cleaning):
  replacing Morning Mist/Surfing/Shadow by Cleaning was 24.00-24.03@10k, no gain.
- **Opera Epiclese swaps**: −1 Ultimate Surfing +Opera 24.20@30k (R5), −1 Shadow +Opera
  24.23@30k (R6, pre-clean), −1 Mist +Opera 24.11@10k; double swaps R7-R9 24.05-24.14.
- **Mulligan**: add Opera Epiclese to keep list → R6 24.28@10k / 24.23-24.28 @30k; other
  variants (addCleaning/addGenius/noWitch/noStrategize) 24.14-24.23@10k.
- **Saved**: −1 Shadow of the Sand King +1 Opera Epiclese; new share code
  `J6Dh6WwOApDSpH8PJyDy8mogJkKgBMEgDGISBoIbKKEgA94QJzIQOPQTDxFCMSoTImAA`; policy
  `linnea_furina_albedo.policy`; temp `XLab` presets removed (15 presets clean);
  self-tests 200/200; `--simulate-all 100` clean.

### 3.31 Optimization pass: Linnea + Hydro Tulpa + Columbina — MA

Started from saved policy/deck incrementally. Saved baseline on current build **22.99 @30k**
(historical table 24.94 @25k on older build; median 23, P10 17, P90 28, max 37). Final
**25.01 @30k** (median 25, P10 20, P90 29, max 39, MA R1 96.0%, actions 25.1, 0 policy errors).

- **Geo-tuning fallbacks** (R1 MA equip, discounted Capture, full Capture, burst Memo, R2
  MA2): 22.99 → 23.85 @10k. No Countdown play/remove from mulligan neutral (deck has 1
  Countdown). **Energy Capture rule** before burst: → 24.21 @10k.
- **Genius→Moonsign→Cleaning reorder + gate**: any CR/Emp 24.62, **both CR+Emp 24.80**
  @10k (trace: Cleaning only 4 plays / 7 dice because gate holds it for both statuses;
  stronger than any-status). **No early R1 Narration**: cleanboth → **24.87 @10k /
  24.84 @30k** (P7). Trace P7: Memo R1 96 / R2 87, captures 109/158, MA R1 99 / R2 80,
  Physical 11.21, Geo+Lunar 11.68 (Lunar 2.36), Hydro 1.80; Blessing/Countdown 0 plays.
- **Deck swap tests with Opera Epiclese** (policy bug caught: first S run had marker mismatch so
  Opera rule wasn't inserted; re-ran after fixing): −2 Mist +2 Opera 24.90@10k /24.87@30k,
  −2 Vennessa +2 Opera 25.01@10k /24.95@30k, **−2 Mist +Opera +Flowing Rings(2nd) 25.04@10k
  /25.02@30k** (S8, chosen), −Mist−Vennessa +2 Opera 24.96, −Countdown−Mist 24.96,
  −Mist−Blessing 24.85, −Moon−Mist 24.83. New share code
  `J1LiRQsgJkLCBH8gJ2LyBmoYJqKgOMEjDIISR4IkKHEgA/QQDzJCRh0TDhEQNuETJBAA`.
- **Rejected**: clean any status (24.62 vs clean both 24.80), noCD (negligible), other
  Opera slots ~24.8-24.95 below S8; early Narration removal neutral (+0.02).
- **Saved**: new deck/share code above; policy `linnea_hydro_tulpa_columbina.policy`; temp
  `XLab` presets removed (15 presets clean); self-tests 200/200; `--simulate-all 100` clean.

### 3.32 Optimization pass: Linnea + Emperor of Fire and Iron + Xiangling — MA

Started from saved policy/deck incrementally. Saved baseline on current build **25.85-25.99 @30k**
(historical table 24.99 @20k on older build). Final **26.76 @30k** after cleanup (pre-clean
26.78; median 26, P10 24, P90 30, max 36, MA R1 97.4%, actions 24.8, 0 errors). Deck list and
share code **unchanged** (`J6Dh8l8PASAg494OJzDy5H8OBELiRGogJmKgBsEYDKISBIIgKEEgA/QQDzJCAyogIjAA`).

- Trace baseline: Guoba R1 98%, Memo R1 2% / R2 100%, MA R1 99% / R2 72%, captures 98/115;
  Fervent played only ~0.51/game (burst 7 in ~51% games), Turnfire tuned away never played,
  Fell/Giant draw cards dead; damage split Physical 10.76, Geo[Pyro Crystallize] 8.38,
  Pyro 5.91, Geo 0.63.
- **T2 base fixes (kept)**: Geo-tuning fallback `lowest` before each Memo burst; stop playing
  `Countdown to the Show: 3` (dead fodder): 25.85 → 26.03@30k.
- **MA2 before Capture** in R2 (equip second MA right after burst before discounted Capture):
  25.99 → 26.24@30k (+0.25); MA2 before burst was worse (25.84@10k, spends burst dice).
- **Turnfire**: play `Lava Blessing: Turnfire` after burst only when `!hand_has("Master
  Adventurer")` (so MA2 is played first if in hand): 26.24 → **26.51@30k** (+0.27). Late/end
  positions were 26.29-26.33; no-MA guard prevents Turnfire eating dice reserved for MA2.
  Early Turnfire rule for games where Turnfire was obtained in R1 (see R1 Lumi) added +0.05.
- **R1 Lumi line**: at end of R1, if leftover 2 Geo and no Lumi, play Countermeasure →
  Impressive Strike (free) so Lumi Super triggers after Guoba's R1 EP Pyro, adding 3 R1 Geo
  [Pyro Crystallize] damage (and occasionally R1 Memo) and discarding Lava to give Turnfire
  for R2: +~0.12-0.15@30k; P10 rises 23→24. Position matters: after tutors (end of r1_l) is
  best; before Capture/To the Moon collapsed MA R1 (84.9-94.6%) and was worse.
- **Friendly Companion** play rule before Fierce (targets Lumi via engine heuristic; generated
  only ~5/200): small +0.04@30k → 26.71.
- **Fell Dragon R2 finisher**: preserve Fell from R2 tuning; tune Fell in R1 only when 2 copies
  in hand (`hand_count >= 2`); after burst/MA2/Capture/Silver if Fell in hand, `summon_count<=2`
  and MA not pending, play Fell before Lumi (and if Narration Toy occupies the 4th slot, play
  A Blessing From 'M' to discard friendly Toy Guard for dice + slot first). At R2 EP older
  Guoba/Silver/Toy expirations stack Fell to 3-4 Piercing while Lumi still fits in the last
  slot. Fell played ~0.055/game for ~3 Piercing avg → 26.74-26.78@30k (F4 conditional tuning
  26.78; F3 keep-R1-tuning 26.76; F5 low-priority R1 tuning 26.77).
- **Mulligan**: current keep list is best; removing Narration hurt (25.40@10k), minimal/maOnly
  25.28/25.27, adding Tada/Jade/Vanarana/Changing/Morning/Blessing or removing Fervent/
  Woven/ToMoon/Witch/Lair/Strat all neutral to worse.
- **Tested and rejected**:
  * Energy Capture before burst 25.79@10k (fewer actions); extra/stacked Fervent (remove flag)
    neutral/worse (25.94@10k); double-burst tune rule neutral (26.47-26.49@10k); Countermeasure
    R1 before Capture 26.0-26.6@10k with MA R1 drop; Fierce played before Lumi blocks Lumi
    (26.23@10k); Fierce retrigger weak in R2 because older summons already expire.
  * R2 Strategize early/relaxed 25.92-25.97@10k; R1 Lair/Witch/Strategize relax neutral;
    Woven2 R1/removing dead Changing Shifts neutral (26.66-26.69@30k); 5 Adventure spots all
    ~26.44-26.48@10k (Tonatiuh fine).
  * Deck swaps all ≤ best: Tada!×2 (26.48-26.50@30k, no gain; remember Tada draws next round,
    not now), Opera/Shadow/Genius+Cleaning/Monocle/Nymph/Chang(26.39-26.48@10k)/Revelrous
    (25.6@10k)/Liyue Wharf (25.2@10k); adding Molten Mail dilutes Talent draws (MA R1 90.7,
    25.05@10k).
  * **Jade Chamber / Vanarana** engine support was implemented (roll-phase 2 active dice per
    Jade copy; Jade Action Phase discard+Omni if hand<=3; Vanarana End Phase collects up to 2
    unused dice/copy and reclaims next Action Phase; state flag `vanarana_dice`; logs) and
    tested 1-2 copies with/without mulligan keep: all 26.23-26.59@10k, below best. Reason:
    both are Locations and dilute To the Moon's random Location draw (Stormterror's Lair),
    hurting MA R1 (~-1% to -2%), and consume support slots (block Lair/Tonatiuh). Effects kept
    in engine (self-tests pass), not used in this deck.
- **Saved**: policy `linnea_emperor_xiangling.policy` (policy-only; deck unchanged); 15 presets
  clean; self-tests 200/200; `--simulate-all 100` clean; final 26.76@30k (pre-clean 26.78).

### 3.33 Optimization pass: Linnea + Furina + Jahoda — MA (final unoptimized deck)

Started incrementally from saved policy/deck. Saved baseline on current build **25.38 @30k**
(historical table 25.70 @30k older build). Final **27.60 @30k** after save (pre-copy run 27.56;
median 28, P10 25, P90 31, max 41, MA R1 99.6%, actions 28.2, 0 errors). **Deck/share code
unchanged** (`JxHhMWwgJkISBH8kJ1LyRR0PJiKiOGojDIIQR8EkKHIiBoIgD2FAA/QQCjFAuqQkE2AA`);
policy-only pass.

- Baseline trace (200 games): Salon R1 only **85.5%** (no-Salon games mean 20.10 vs 26.66 with
  Salon!); Memo R2 missing 16%, MA2 missing 14%, Lunar missing 27%; Cleaning 0-die plays 34.5%;
  Fierce generated 0.63/game but played 0.32; Friendly generated 0.30 but played 0; Moondrift
  played 0; Moon copy 0.09; Shadow mostly fodder.
- **Salon 100% fixes** (largest gain, +1.0+):
  * Reserve dice for `switch Furina + Salon` in R1: skip discounted Capture when it would drop
    below Salon threshold (`total_dice == 4` no free switch or `== 3` with free switch); skip
    pre-MA To the Moon/Lair when MA already in hand; disable pre-Salon R1 Vennessa.
  * `r1_furina`: add `tune "fodder"` + `tune "lowest"` fallback while `!can_skill Salon` and
    `total_dice>=3`, so remaining dice are converted to Hydro even if only protected cards remain;
    only switch back to Linnea when Salon summoned (or <=1 die). Fix dead R2 Furina Salon lines
    (`summon_usage("Salon") < 0` → `not has_summon("Salon")`).
  * `r1_pre` fallback if MA never found: play Narration then switch Furina/Salon (saves rare
    0-damage R1 tail). Salon trace rate 200/200.
- **R2 consistency**:
  * `Lost Legacies` R2 guard `not hand_has("Master Adventurer")` (was bottoming fresh second MA);
    fixed line `no enemy Toy/no Narration/Silver`.
  * Cleaning gate `(hand_has_cr || hand_has_emp)` on all stages (avoids 0-die plays; +0.08@10k).
  * Burst fallback: `tune "lowest" worst` when active_energy>=2 && !can_skill Memo &&
    !hand_has MA (fixes no-Memo from missing Geo fodder; Memo R2 94%).
  * MA2 fallback: `tune "lowest" worst` when MA in hand, !can_play MA, not two_ma, hand_size>=2.
  * **Moon and Homeland**: keep in mulligan; play Moon **before** tuning whenever Moon+MA in hand
    so the next played card is MA and R2 gets a copied MA (guaranteed MA2 fuel); MA2 rate → 90.5%,
    Moon copy rate 0.225.
- **Summon-slot / token engine (big gain)**:
  * **Friendly Companion** play rule after summons are placed (`has Fierce/Lumi/Moondrift/Toy`,
    cost1) → engine extends Fierce/Lumi (doubles Lumi/Fierce/Silver); played ~0.155/game and when
    played mean 30.2 vs 27.0. FriendlyPlay alone 27.14@30k (+0.63).
  * **Moondrift Harmony** play when `summon_count<4` after Silver/Friendly → Moondrift 0.37/game
    (+0.23@30k on S6).
  * **A Blessing From 'M' late** after burst when Toy+Salon+Silver and hand has
    Fierce/Impressive/Superduper/Moondrift: discards friendly Toy (1-2 dice + frees 4th slot)
    so Fierce + Lumi/Moondrift both fit; played 0.155, mean 29.3 when played.
  * Final mulligan keep: `Master Adventurer, Witch's Homework, To the Moon, Strategize,
    Flowing Rings, Narration Footnotes, Moon and Homeland` (removed Shadow and Genius from keep;
    noGenius keep +0.09@10k and 27.56@30k).
- **Tested and rejected**: MoonEarly/MoonAny (-0.06/-0.07@10k); CleanAnd (25.41 vs26.51@10k);
  Shadow on Linnea (neutral); Surfing play (neutral); Treasure-Seeking Seelie play (26.34@10k
  vs26.51); Fierce/Friendly early before Lost Legacies (27.28/27.30 vs27.55@10k; blocks Lumi or
  loses tempo); LostLegacy guard vs Fierce (27.36@10k) and LostLegacy moved late (27.35@10k;
  early draw is worth more than preserving token); replaying 2nd Flowing Rings (neutral);
  R2 tutor threshold relax (neutral); Strategize in MA2 finder (neutral); other keep removals/
  additions (noToMoon/noWitch/noRings/noNarr/addCleaning/addBless/addChanging/noStrat all neutral
  to worse; removing Genius from keep was the only keep gain).
- **Saved**: policy `linnea_furina_jahoda.policy`; deck unchanged; 15 presets clean; self-tests
  200/200; `--simulate-all 100` clean; final 27.60@30k.

#### 3.32b CORRECTION (engine fix): Emperor Carapace is NOT active-character Shield

User caught an engine bug: `Lava Blessing: Turnfire` bonus was checking
`player_shield > 0 || any character carapace > 0`, so Emperor's self-only Armored Crab
Carapace on the bench counted as a Shield status for active Linnea. Real rule: Turnfire
requires a Shield status on the **active character**; Emperor's Carapace is only on
Emperor, so Linnea never gets +1 Pyro/Geo from it in this deck. Fixed
`src/engine.rs` damage_enemy Turnfire check to require `player_shield > 0 ||
characters[active].carapace > 0` (and updated comment). With bug: old policy scored
25.90@30k after fix (was 26.76 inflated); removing the two `try play "Lava Blessing:
Turnfire"` rules (Turnfire now pure fodder/tuning, auto Turns when not played) restores
**26.58@30k** (median 26, P10 23, P90 30, max 34, MA R1 97.5%, actions 25.3, 0 errors).
Saved policy updated to no-Turnfire-play version. Klee Lava decks recheck 30k: MA 18.39
(was 18.36), no-MA 17.91 (was 17.94) — no material change. Self-tests 200/200,
simulate-all 100 clean. Lesson: always verify Shield ownership before counting Emperor
as a Turnfire enabler; Emperor is only Pyro-resonance + Lava Blessing legality + fodder
source, not a Turnfire shield.

#### 3.33b Furina+Jahoda further-improvement audit (no gain kept)

User asked to try improving the top deck again. Re-tested policy and card swaps on the
27.60@30k saved policy; **no change beat it significantly** (final confirm 27.59@30k, median28
P10 25 P90 31 max38, MA R1 99.5%):

- Policy ideas all neutral/worse @10k: LostLegacy before Capture (LostEarly 27.56 vs base
  27.65); early Fierce when no friendly Toy (27.62) or with Blessing (27.56/27.49); early
  Friendly (27.30); Surfing play (27.58); Bless late narrow/full (27.62-27.63); Bless early
  usage1 relax (27.51); save a die in r1_furina to return Linnea by skipping Strategize/Shadow
  when total_dice==1 (27.61); Moon copy tutor (27.52); Shadow on Linnea lower threshold (27.60);
  Lumi before Fierce (not better); Cleaning AND was already worse; Friendly/Moondrift already
  in base.
- Deck swaps (XLab J, all 10k; best J5/J17 tested 30k): second Moon replacing Ultimate
  Surfing Buddy **J5 27.63@30k** (+0.05 vs 27.58 same run, within/near noise; 10k +0.04-0.07);
  second Moon replacing Shadow J17 27.64@10k; Tada/J2/J6/J14 27.57-27.63@10k / 30k 27.57-27.61;
  Chang 27.27-27.50@10k; Fell 27.50-27.54; Opera 27.56; Vanarana/Jade 27.17/27.23 (Location
  dilution); second Moon replacing Vennessa/Blessing/Tada combos 27.59-27.61. No swap kept
  because gain ≤0.05 and deck/share code stays canonical.
- Note: Furina `Seats Sacred and Secular` toggles Pneuma → Salon Solitaire summons **Singer of
  Many Waters**, which is NOT implemented as damaging EP in engine (`singer` has no
  trigger_summon_uid arm); Seats correctly remains fodder, Ousia Salon Members is the damage
  line. All XLab J presets removed; 15 presets clean; self-test 200/200; simulate-all 100 clean.

#### 3.32c Amber substitute test for Xiangling (rejected)

Implemented Amber kit in engine/effects (Sharpshooter 2 Physical normal attack; Explosive
Puppet summons Baron Bunny; Fiery Rain 2 Pyro; talent owner Amber; `Bunny Triggered` equip
summons Baron Bunny and after Sharpshooter explodes it for 4 Pyro DMG; owners list adds
Amber). Test variant: Linnea + Emperor + Amber, Crossfire -> Bunny Triggered; policy start
Amber, keep Bunny Triggered, tune to Pyro, play talent (3 Pyro) + Sharpshooter (3 dice) when
enough dice reserve to still switch+MA (thresholds free_switch d>=8 / no-free d>=9; then
Sharpshooter d>=5/6), fallback switch Linnea core. Best result **22.35@10k / MA R1 91%**
(no-Bunny lines also lose Guoba R1/R2 Pyro aura for Fervent; Amber normal attack is Physical,
Baron Bunny is defensive taunt and only explodes via talent + normal attack costing 6 dice
for 2 Phys +4 Pyro). Far below Xiangling 26.58. Not saved (temporary XLab removed, 15 presets);
Amber engine support kept, self-tests 205 pass with test deck -> 200/200 final. Conclusion:
Amber is a poor substitute; if Xiangling unavailable test another Pyro (Klee/Dehya/Mavuika)
rather than Amber, or accept much lower score.

#### 3.32d Emperor -> Amber bench swap (identical damage, adopted)

User pointed out Emperor is never used actively, so any other Pyro character benched in his
slot leaves the deck engine identical (as long as team stays 2 Pyro + 1 Geo for Woven/Fervent
and Lava Blessing; Xiangling remains, so Crossfire stays legal; no shield/Turnfire reliance
after the Turnfire fix). Tested replacing character 2304 Emperor with 1304 Amber in preset
`Linnea + Amber + Xiangling — MA` (characters [Linnea, Amber, Xiangling], 30 cards unchanged,
Crossfire kept), policy copied to `linnea_amber_xiangling.policy` (same logic, deck "Amber").
Result **26.58@30k** (median26 P10 23 P90 30, MA R1 97.5%, actions25.3, 0 errors) — identical
within noise to Emperor version. New share code
`J6Dg8hQPASAg494OJzDy5H8OBELiRGogJmKgBsEYDKISBIIgKEEgA/QQDzJCAyogIjAA` (roundtrip verified).
Amber sits on bench unused; if Xiangling falls in a match, Amber remains as Pyro backup.
Simulator mirror deck updated too; 15 presets clean; self-test 200/200; simulate-all clean.
(Note: earlier 3.32c tested Amber *replacing Xiangling* and scored 22.35 — wrong slot; this
swap replaces Emperor instead and preserves damage.)

## 4. Best cards / ranking summary (for Linnea MA shells)

| Card | Role | Pros | Cons / when not to use |
|---|---|---|---|
| Master Adventurer | Core R1 engine | 2 free Captures, discount, Silver/Fierce tokens, Energy | Needs Linnea active + Geo/any 2 dice; only 2 copies |
| Capture Protocol | Core attack | 2 Physical, +1 Energy, Capture tokens, Normal Attack (rings/heavy) | 3 dice after discount; needs Linnea active |
| Narration Footnotes | Free summon engine | Free Toy damage + Fierce capture target | Enemy Toy hits active; duplicate no stack; can dilute early Rare capture |
| Silver Capybara | Ferocity bomb | Free; huge pop with Fierce/Salon/Toy; heals | Refresh takeMax; dead if alone/without Fierce in R2 |
| Fierce Companion | Retrigger bomb | Doubles End Phase effects of summon list; enables same-round expiries | Cost 1; expires immediately; triggers Dragon early; unique on field |
| Salon Members | Hydro/value | 2 Hydro ×2 triggers, Hydro aura, Ferocity fuel | 3 Hydro + switch; slot competition; skip R2 recast usually |
| Lumi package | Geo/fallback | Burst 3 + heal + Impressive; Countermeasure converts; expiring summons | Countermeasure 2 Geo each; slot/Geo hunger; Impressive blocked if Lumi on field |
| Elemental Resonance: Woven * | Free die | 0 cost; element fixing/extra die | Needs legal 2-character element condition for deckbuilding |
| Stormterror's Lair | Tutor + discount | 2 same -> draw Talent + -1 on talent/4+ skill once/round (3 uses) | Cost 2 same; support dies at usage 0 only after 3 rounds (no Dragon usage in 2 rounds) |
| To the Moon | Lair tutor | Draws Lair; CR =1+supports (free Lair after first support) | Needs Lair in deck; dead if no Location left |
| Witch's Homework | Talent tutor | 1 same draw Talent; CR clause only if ≥3 distinct talents [engine] | 1 same cost; dilutes with extra talents |
| Strategize | Generic draw | 1 same draw 2 | Hand limit; costs a die |
| Countdown to the Show: 3 | Hand/color reset | All dice -> Omni, draw 4 | 3 same dice; can overdraw/starve core actions |
| Heavy Strike | NA boost | Engine charged true at 8 dice => +2 next NA (MA free/Capture) for 1 die | 1 die cost; only next NA; engine dependence |
| Genius's Upgrade + Cleaning Time | Free dice engine | 0 cost Genius + 2 Cleaning = up to +2 dice; creates fodder | Needs 3 slots; random items/dice; dead alone |
| Fervent Flames | Burst amplifier | +3 on next Pyro-related active-character reaction (Geo burst on Pyro aura) | Cost 1 Pyro; needs Pyro aura + reaction; active char must be Linnea |
| Lava Blessing | Color fixer | Auto converts 4 dice to 2 Pyro + 2 Geo R1; free support | Turnfire/Remelting effects not automated; consumed on Pyro Crystallize |
| A Blessing From 'M' | Summon-to-dice | Free 1–2 dice; frees slot; heals if usage≥3 | Engine may discard Toy/Lumi/Silver; loses End Phase value if misused |
| Changing Shifts | Switch fixer | Free switch | Only 1 copy usually needed; dead after first switch |
| Flowing Rings | Free draw artifact | 0 cost; draw on Normal Attack once/round | Needs artifact slot; duplicate fodder |
| Moonsign: Ascendant Gleam | Free CR | 0 cost; random hand + top deck CR | Random target; need ≥2 Nod-Krai characters legal |
| Fell Dragon's Awakening | Piercing finisher | Can hit up to 5 Piercing; bypasses shields | 2 same dice + summon slot; slow/fragile to set stacks; Fierce ordering issues |
| The Bestest Travel Companion! | Color fix | 2 Unaligned -> 2 Omni | Net dice neutral, only fixing |
| The Legend of Vennessa | Dice converter | 3 same -> 4 distinct basic dice (net +1) | Random colors; no Omni; often fodder |
| An Adventure Through the Morning Mist | Free filter | 0 cost draw same number as bottomed junk | Engine only bottom low-value surplus; otherwise risky |
| Moon and Homeland | Copy engine | Copies MA/Fierce/Narration for R2 | Delays value to R2; needs specific next card |
| Shadow of the Sand King | Draw/artifact | 1 same draw 1; reaction draw once/round | Competes with Flowing Rings artifact; often fodder |
| Crossfire / Molten Mail | Talent enablers | Enable Stove ≥2 distinct talents draw 1 | Mostly dead effects/expensive; just enablers/fodder |
| Emperor of Fire and Iron | Pyro tank/support | Carapace/shields, Pyro skills | Low damage unless dedicated; no summon/draw synergy in this shell |
| Xiangling Guoba | Pyro summon | 3 Pyro -> Guoba 2 Pyro ×2 EP; Crossfire +1 | Guoba Attack combat action; needs Pyro dice/Talent enabler |
| Hydro Tulpa | Bench passive / summon engine | Branching Flow repeatedly summons Half-Tulpas when other summons leave play; Blessing->Toy discards fuel it | Half-Tulpa fills summon slots; Tulpa loses 2 HP per trigger (needs HP>=3); no active-skill line needed |
| The Narzissenkreuz Adventure | Adventure engine | 1 same: draw 1 (dup weapon) + Tonatiuh (Omni die fixing, exp draws) | Needs duplicate weapon/faction; Tonatiuh takes a support slot; weak without Sunyata |
| Sunyata Flower | Fell Dragon enabler | 0: discard Tonatiuh -> Fell +1 Usage + 2 random supports + next support -1 | Needs Tonatiuh on field; random supports usually fodder; support slot pressure |
| Half-Tulpa | Free summon | 1 Hydro End Phase usage 2; repeated Branching Flow triggers; discard heals Tulpa 2 | Occupies summon slot; HP/4-summon cap limits count; no direct synergy in non-Tulpa decks |
| Lava Blessing: Turnfire / Remelting | Pyro/Geo payoff | Roll fixing 2 Pyro+2 Geo; Turnfire +1 Pyro/Geo with Shield (3/round); Remelting gives 2 Shield | Needs Pyro Crystallize to create; Lava Blessing only legal with exactly Pyro+Geo team |
| Klee + Pounding Surprise / Sparkborne Magic | Pyro carry / Spark | Pounding: 3 Pyro -> Jumpy 3 dmg + 2 Spark uses; charged Kaboom costs 1 less Pyro and +1 dmg; Sparkborne adds +2 Pyro on charged attacks | Needs even current dice for Charged Attack; Jumpy costs 3 Pyro; deck 11 lacks MA/Furina engine |
| The Boar Princess / Lyresong | Equipment cycle package | Boar: +1 Omni on artifact replacement (max 2); Lyresong: return artifact + discount next | Needs multiple artifacts/equipment slots; underperformed core in 2-round sims |
| "Revelrous Beats" | Draw + Omni engine | 2 Unaligned -> draw 2 + 1 Omni per category with >1 Weapon/Artifact in hand (max 2) | Needs duplicate Weapon or Artifact in hand after draw; not for decks without equipment density |
| Quick Knit | Summon extender | 1 Matching -> +1 Usage; extends Fierce/Lumi/Fell from R1 to R2 | Only adds 2-round damage on usage-1 summons and R1 timing; competes with core dice |
| Kachina / Turbo Twirly / Let It Rip / Turbo Drill Field | Geo technique/summon engine | 2 Geo skill -> Turbo Twirly + 2 Nightsoul; 1 Geo technique 2 Geo (+1 field); switch-out summons Let It Rip; burst 3 Geo + field boosts Turbo hits | Skill+technique+switch costs multiple dice for modest damage; competes with Linnea MA/Capture/Geo; best used with King's discount or spare Geo; 3 Geo team enables Narzissenkreuz duplicate weapon |
| King's Squire | Bow weapon / discount | +1 DMG on all Linnea Character damage (captures/burst/normal); next Talent or Elemental Skill costs 2 less | Costs 3 Matching (same-color/Omni heavy); only worth if pairing discount with MA/Countermeasure/Kachina skill; bad when it starves burst |
| Streaming Song | Arcane reaction engine | 3 Omni on roll + 3 dice->Omni on play; +1 reaction DMG and heal 1 up to 3/round | Needs 3 different elements; costs 2 Matching + Arcane; reaction-only bonus |
| Escoffier / Cooking Mek / All-Spectrum Mek | Cryo summon + food engine | Skill 1 Cryo + 2-use Cooking Mek; passive support makes random food on Cryo reactions; bursts heals | 3 Cryo skill cost; foods random/inert if not used; support zone competition |
| Silver and Melus | Draw support | Tracks 3+ element types; End Phase discard draw 3 + Fell Dragon usage | Needs 3 elemental types dealt before EP; 1 cost support; slow vs 2-round dummy |
| Katheryne / Treasure-Seeking Seelie / Tideseal Stone / Library / Calx's Arts | Mostly dead in engine | only marginal/log effects | Treat as tuning fodder unless engine implements them; avoid spending deck slots |

## 5. Policy optimization playbook (DSL)

1. **Mulligan**: keep key R1 enablers (MA, tutors, Narration, free draw/dice) and drop
   cards that are only fodder unless they enable a combo. Remember `Lost Legacies` is
   arcane and always in hand (not part of mulligan discard? policy runner discards only
   non-arcane not in keep list).
2. **Stage flow**: use stages per round/active character (`r1_x`, `r1_l`, `r2_l`,
   `r2_furina_start`, `r2_end_furina`, etc.) and marker stages to set flags after a rule
   succeeds when needed for counting/ordering.
3. **Rule priority**:
   - 0-cost value/dice setup first (Woven, Moonsign, Genius/Cleaning, Changing Shifts,
     Stove, Flowing Rings, Heavy Strike before attacks).
   - Tutors/draw before core only when missing key pieces; avoid spending dice needed for
     core combo.
   - Core combo actions in exact summon-entry order (Toy -> Silver -> Fierce -> Salon/
     Dragon as appropriate).
   - Fallback damage with leftover dice: burst, Lumi/Impressive, extra Capture, Vennessa,
     Moondrift Harmony; then end_round only if nothing else works.
4. **Tuning rules**: generate explicit tune lines for each fodder card + element
   preference; protect key cards with conditions (`not hand_has("Master Adventurer")`,
   etc.). Prefer tuning surplus fodder over Seats; use `can_tune_useful` to avoid burning
   Omni for no gain. Note DSL `dice("Element")` metric parsing has limitations in this
   build (`dice("Element")` works in current parser via comparison, e.g. `dice("Geo") < 3`); numeric metrics available:
   `round`, `hand_size`, `deck_size`, `discard_size`, `total_dice`, `summon_count`,
   `enemy_summon_count`, `support_count`, `enemy_support_count`, `active_energy`,
   `active_hp`, `enemy_hp`, `summon_usage("X")`, `hand_count("X")`.
5. **Ordering pitfalls**:
   - Play Silver last (after other summons) to maximize Ferocity; play Silver before Fierce
     only when you need Fierce to expire Silver/Toy same round.
   - Do not play duplicate Narration when Toy usage already 2; use `< 2` condition.
   - Do not refresh Silver in R2 when its pop is needed.
   - Do not let Lumi fill the summon slot before playing Superduper/Dragon; play Impressive
     first only when you want both Lumi forms.
   - Do not play Dragon when summon zone is full (add_summon fails; card consumed).
6. **Common policy bugs to avoid**:
   - Policies that reference cards removed from the deck compile fine (card name exists in
     data) but rules silently never fire; clean when changing deck lists.
   - Free 0-cost cards gated by a flag can accidentally prevent a second copy from being
     played (e.g. Woven Flames `flag w1` in deck-7 policy).
   - Hand overflow: ensure draw rules only fire with `hand_size <= 7/8` to avoid discarding
     the drawn cards (hand cap 10).
   - Tuning before Dragon/Heavy Strike can destroy same-color pairs needed to pay
     `same` costs; tune after reserving key costs or use Omni-preserving rules.
7. **Adding engine features**: card effects and predicates live in `src/effects.rs` /
   `src/engine.rs` and `src/policy/*`. Rebuild release after `data/cards.json` or
   `data/decks.json` changes (embedded via `include_str!`).

## 6. Workspace / current state (for resuming)

- Standard presets: decks 0–12 in `data/decks.json` (deck 12 = Fell Dragon variant).
- **Deck 7 optimization done (consistency-first, user request)**: kept 2x Fell Dragon's
  Awakening (no Heavy Strike); `policies/linnea_emperor_xiangling.policy` updated with
  MA-enabling tuning, MA before tutors, R2 Geo tuning for second MA + burst. Final 24.99
  mean, MA R1 97.6% on 20k games.
- **Deck 0 (Jahoda) optimization done (no Bestest, user request)**: Katheryne replaced
  by Moon and Homeland; Ultimate Surfing Buddy! kept (fodder); 2x Bestest removed.
  `policies/linnea_furina_jahoda.policy` updated with optimized mulligan, Moon copying
  MA/Narration rules, situational changing-shift/Leave-It-to-Me tuning, Geo tuning,
  R2 burst-first dig gating, Lumi-after-Fierce/Silver ordering and spare-die switch-back.
  Final 25.70 mean, MA R1 99.4% on 30k games.
- All temporary `JahodaVar` / `Variant` / `Consistency` test presets were removed from
  `data/decks.json`; release binary rebuilt with final lists (13 standard presets).
- Bestest x2 variant scored 26.13 mean / 99.1% MA R1, but the user rejects The Bestest
  Travel Companion; without it, Moon and Homeland replacing Katheryne is the best list
  (~25.70, essentially tied with the old Katheryne list at 25.71, with actual utility).
  Other replacements tested for Katheryne (Changing Shifts, Leave It to Me!, Adventure,
  Countdown, Heavy Strike, Fell Dragon) scored 25.2-25.6; swapping both Katheryne and
  Surfing for other cards did not beat keeping Surfing as fodder. R1 Blessing discard for
  dice, playing Moondrift Harmony, proactive draws and other mulligan tweaks were neutral
  or slightly worse.
- Tested and rejected in deck 7: Heavy Strike (25.10/96.4 but user prefers consistency),
  Flowing Rings, Treasure-Seeking Seelie, Shadow of the Sand King, Moon and Homeland,
  Bestest Travel Companion, Genius's Upgrade + Cleaning Time; adding Heavy Strike/Changing
  Shifts to mulligan or moving MA2 before burst also did not help.
- **Deck 1 (Albedo) optimization done (no Heavy Strike/Bestest)**: 2x Heavy Strike ->
  2x Flowing Rings (Mulligan keeps Flowing Rings; extra copies tuned to Geo in every
  tuning block; Changing Shifts/Leave It to Me! only played when no free switch is active
  so spare copies stay fodder; Surfing Buddy played with >=2 summons). Final 24.51 mean,
  MA R1 98.1% on 30k games (up from 24.28/98.2). Other Heavy replacements tested lower:
  CT2 24.01, CT+Genius 24.14, LIM2 24.28, Countdown2 23.76, Book+CT 23.47, Dragon2 24.14.
- **Jahoda re-check with latest knowledge**: current deck/policy (Moon and Homeland +
  Ultimate Surfing Buddy!, no Bestest) is stable at 25.70 mean / 99.4% MA R1 (15k and 30k
  runs). Moon and Homeland is statistically neutral vs Katheryne (25.71-25.73) but is a
  real, implemented effect and the best non-Katheryne replacement; replacing Surfing with
  a second Moon, Changing Shifts, Leave It to Me!, Adventure or Cleaning Time all scored
  25.26-25.59, so the list is unchanged.
- **Boar Princess / Lyresong test (corrected per-artifact ruling)**: engine support was
  added for The Boar Princess (`+1 Omni` when an equipped Weapon/Artifact is replaced,
  max 2/round) and Lyresong (returns the highest-cost equipped Artifact to hand; next
  Artifact costs 1 less, or 2 less if Lyresong is the first card played that round).
  Flowing Rings' "once per Round" draw is now tracked per equipped Artifact instance
  (`flowing_used` character status), not globally: replacing it with another copy or
  returning/replaying it with Lyresong resets the draw for the new instance. With the
  corrected engine and dedicated policy, the Boar+Lyresong lists scored 25.01-25.17
  (best 25.17), up from 23.27 under the old global flag, but still below 25.70. Replaying
  a second Flowing Rings for an extra draw in the normal list scored 25.62. The package
  works, but the slot cost still does not beat the current deck.
- **New deck 13 (Linnea + Hydro Tulpa + Jahoda — Fell Dragon)**: user share code decoded
  with the official new base64/offset format (old gicc codec in model.rs cannot decode
  codes with `last` offset byte; use the piovium sharing algorithm). No Feasting was
  present in the code, so nothing to replace; tested and optimized without Feasting.
  Implemented engine support for The Narzissenkreuz Adventure (duplicate weapon draw,
  duplicate faction Adventure -> Tonatiuh; duplicate element heal) and Sunyata Flower
  (discard Tonatiuh/adventure support, trigger on_support_discard for Fell Dragon usage,
  create 2 random supports, next support costs 1 less). Also implemented Hydro Tulpa's
  Branching Flow passive and Half-Tulpa summons: when a non-Half-Tulpa summon leaves
  play and Tulpa HP >= 3, Tulpa takes 2 Piercing and summons the first free Half-Tulpa
  (usage 2, End Phase 1 Hydro; when discarded heals Tulpa 2). Per user ruling/witnessed
  gameplay this can trigger multiple times in the same round (not once/round), limited
  by HP >= 3 and the 4-summon cap (up to 4 Half-Tulpas). Enemy summons
  expiring no longer trigger friendly on-summon-leave effects. Final list swaps Gambler's
  Earrings, 2x Chang the Ninth, 2x Vennessa and 2x Surfing Buddy for 2x Flowing Rings,
  Stormterror's Lair, 2x Witch's Homework and 2x To the Moon: 20.84 mean / MA R1 93.6%
  on 25k games (with multi-trigger Branching Flow + Blessing avoiding Fell; 20.41 with
  once/round; 19.16 before implementing Hydro Tulpa passive / Half-Tulpa). Without the
  swaps the original code scored ~16.5 with the old engine.
- **Deck 3 (Linnea + Columbina + Fischl) checked**: policy derived from the Illuga core
  with In Every House a Stove added (2 distinct talents MA + Radiance -> draws 1 R1, 1
  card R2); 21.75 mean / MA R1 94.7% on 25k games. Replacing Radiance drops Stove draw
  and scores ~20.7-20.9. Columbina/Fischl are bench passives, Radiance is fodder/talent
  enabler.
- **Deck 4 (Linnea + Eula + Freminet) checked**: Woven Ice free Cryo die + Shattering
  Ice (+2 next Linnea damage) rules added to the Illuga-derived core. No Bestest per user
  preference: Bestest x2 -> Flowing Rings x2. Final 22.22 mean / MA R1 96.8% on 25k games;
  with Bestest ~22.3, other replacements (Shadow, Genius+Cleaning, CT, Surfing, etc.)
  21.5-22.1.
- **Deck 5 (Linnea + Hydro Tulpa + Columbina) checked**: CF core with Woven Waters and
  Blessing->Toy discard loop using Hydro Tulpa Branching Flow/Half-Tulpa; policy also
  plays re-summoned Narration. Fell Dragon was cut for Flowing Rings (24.94 vs 24.75
  base, 25k games); other swaps (Shadow, Countdown, Surfing) were close but lower.
  Final 24.94 mean / MA R1 97.1%.
- **Deck 6 (Linnea + Mavuika + Furina) checked**: core MA + Furina Salon with Stove and
  Humanity's Name talent enabler. No Heavy Strike per user preference: Heavy x2, Rhythm,
  Chang x2 -> second Flowing Rings, Shadow, Cleaning x2, Surfing. Final 23.19 mean /
  MA R1 96.7% on 25k games.
- **Deck 9 (Linnea + Illuga + Mavuika) checked**: Illuga/Eula-derived core with Stove,
  Lava Blessing auto-dice, Moonsign/Moon and Homeland; second Flowing Rings replacing
  one Chang the Ninth and second Moon and Homeland replacing Lost Legacies (dead second
  Arcane alongside Stove). Final 24.01 mean / MA R1 98.8% on 25k games.
- **Deck 10 (Linnea + Jahoda + Mavuika) checked**: Seelie x2 (unimplemented effect),
  Chang x2 and Countdown x2 replaced with Flowing Rings x2, Shadow x2 and Moon and Homeland
  x2. Final 22.63 mean / MA R1 97.9% on 25k games (baseline ~21.8).
- **Deck 11 (Linnea + Illuga + Klee Crystallize/Lava) checked**: no MA preset; added
  Lava Blessing: Turnfire token to data (2 Pyro support: roll 2 Pyro + 2 Geo, +1
  Pyro/Geo dmg with Shield 3/round) and fixed Klee Kaboom! to include spark bonus.
  Also added Remelting token, Sparkborne Magic (equip Klee + Spark, +2 Pyro on charged
  attacks 2/round), dynamic Charged Attack parity check before every skill, and Kaboom!
  spark bonus. Dedicated policy: Klee applies Pyro -> switch Linnea -> Countermeasure
  x2/Superduper triggers Pyro Crystallize -> Turnfire; final 16.24 mean, no MA, max 23.
  Tested the Linnea double skill -> Klee skill -> Superduper/Covenant -> Klee attack
  line as well (~12.2, worse). Many preset cards remain low-value; swaps tested lower.
- **Recent engine additions beyond presets**: Quick Knit / Revelrous Beats, Kachina full
  kit (Turbo Twirly technique + Let It Rip + Turbo Drill Field + talent), King's Squire
  (+1 DMG + 2-die discount), `linnea_has_artifact` policy predicate; Adventure subsystem
  all 5 spots + sources now implemented (`GI_ADVENTURE_SPOT`, `GI_ADVENTURE_DISABLED`
  lab switches; default Tonatiuh; see 3.13); targeted mechanic labs for Eye+To the Moon,
  Netochka, Scions of the Canopy, The Power of Research, Calligraphy Tavern/Origami are
  in 3.14; Power of Research + Sing Your Heart Out ("xibo") implemented/tested in 3.15
  (Sing effect + Satiated approximation + free switches; lab 1+1 23.08 vs 25.40, 2+2
  20.65; combo works mechanically, not drop-in); Linnea+Illuga+Klee Crystallize/Lava
  optimization completed in 3.18 (no-MA 17.94, MA 18.36 at 30k; old policy base 16.27);
  self-test now 200/200 checks after final cleanup (15 presets incl new MA variant). Candidate cards from user (Minty Meat Rolls, Northern Smoked
  Chicken, Flickering Four-Leaf Sigil, Golden Wolflord) recorded in 3.16 with assessment;
  Flickering Sigil is the most promising small utility test, Wolflord needs separate shell
  and implementation. All four implemented/tested in damage - see 3.17 (baseline 25.43;
  Chicken 25.08, Minty 24.49, Sigil 25.04; Wolf skill with talent 11 dmg/3-Geo line,
  naive lab 9.43). Self-test 195/195.
- **All 14 presets now have a tested policy** (decks 0-13); full table in section 2 and
  `deck testati.md`. Highest: Emperor+Xiangling 24.99, Furina+Jahoda 25.70 (no Bestest),
  Hydro Tulpa+Columbina 24.94, Furina+Albedo 24.51, Illuga+Mavuika 24.01; lowest: deck 11
  Klee Crystallize/Lava ~16.2 (no MA, many inert cards).
- **User preferences/rulings learned**: no Feasting in a Shared Toast (symmetric buff,
  dummy doesn't use resources so simulator would overvalue it); no The Bestest Travel
  Companion (replaced by Rings/Moon/Rings-in-mulligan depending on deck); no Heavy Strike;
  Katheryne is useless (logs only); Moon and Homeland is often neutral but real utility;
  Flowing Rings draw is per artifact instance; Hydro Tulpa Branching Flow can summon
  multiple Half-Tulpas in one round; Turnfire/Remelting and other missing tokens
  implemented as listed above.
- Current `git` note: `genshin-tcg/` is untracked in the outer repository; work only inside
  `genshin-tcg/`.

### 3.34 External test: Linnea + Hydro Tulpa + Illuga — MA/Summon (temporary preset, not saved)

User asked to test the previously untested team **Linnea + Hydro Tulpa + Illuga**
(2 Geo + Hydro; Woven Stone legal, Woven Waters not). Started from the closest similar
shell, preset deck 8 (`Linnea + Furina + Illuga`): swapped Furina -> Hydro Tulpa and adapted
the deck-8 policy incrementally (no Furina/Salon lines). Baseline **24.67@10k**.

- **Policy gains (base deck)**: play A Blessing on player Toy (v1) -> 24.80; add Friendly
  Companion play rule (targets Fierce/Lumi/Half-Tulpa) and protect Fierce/Friendly/Narration
  from fallback tuning (v2full) -> **25.71@30k** (median25 P10 21 P90 31 max42, MA R1 95.3%,
  actions25.3). Trace: Fierce plays 0.13 -> 0.32/game, Friendly 0 -> 0.32/game, Silver
  0.54 -> 0.66, Half-Tulpa/Branching Flow ~3/game, Hydro damage 1.45 -> 2.45; MA R1 stays
  ~95%. Narration before MA was neutral (25.74@30k) because it redirects MA free Capture
  from Rare/Silver to Toy/Friendly-Fierce; Narration+early A Blessing neutral.
- **Deck swaps tested @10k** (base 25.69-25.71): Fell Dragon replacing Countdown/Shadow
  24.72-24.91 (Fell rarely played/tuned; protection + Fell rules still 25.52-25.54);
  Flow Convergence replacing Shadow 24.01 (dilutes Lair/Witch MA tutor: MA R1 95% -> 90.4%,
  and fills summon slots); Vennessa 24.81; **Moon and Homeland replacing 2x Countdown
  25.85@10k / 25.84@30k** (chosen; copied MA/Fierce occasionally, dead Countdown was only
  fodder). Moon replacing Shadow 25.65-25.76. Extra Moon+Lumi copy rules, early
  Countermeasure conversion, R2 Storm Surge fallback: all ~25.7-25.8@30k (within noise;
  not kept in the simple final test policy).
- **Final result**: **25.84@30k** (median25 P10 21 P90 31 max43, MA R1 95.5%, actions25.5,
  0 policy errors) with Linnea + Hydro Tulpa + Illuga and deck list = deck 8 shell with
  Furina->Hydro Tulpa, -2 Countdown +2 Moon and Homeland. Share code:
  `J2LiBgshJtLQOKQjCoJARcEkDFIQRukkDmKQR/QkD3JBajEmE6IRfzYnIPJCggQoICAA`.
  Gameplan: Linnea active MA/Capture + Narration Toy Guard; Branching Flow spawns multiple
  Half-Tulpas from expiring/discarded summons (Toy/Lumi/Fierce); Fierce + Friendly retrigger
  Half-Tulpas/Silver for Physical+Ferocity; Memo burst/Lumi/Moondrift Geo with Lunar-Crystallize
  when Half-Tulpas provide Hydro. No permanent preset/policy saved (external deck rule);
  temp XLab presets/policies removed, 15 presets clean, self-test 200/200, simulate-all 100 clean.

### 3.35 External optimization: Linnea + Escoffier + Hydro Tulpa — Reaction/Summon (temporary, not saved)

Resumed the archived external deck (share code in table; list in 3.11) from its saved temporary
policy `pol_esco_P13` and deck, incrementally. Saved baseline on current build **20.21@30k**
(historical 20.33@20k; median20 P10 16 P90 25 max34, MA R1 41.9%, actions19.6). Final
**22.49@30k** (median22 P10 18 P90 28 max43, MA R1 45.1%, actions20.1, 0 policy errors).

- **Deck swap kept**: −2× Tideseal Stone +2× Opera Epiclese (inert Location → 1-same support
  giving active-element die once/round; +0.25@30k with Opera play rule). Share code
  `IVFSlX4bIKGwusocDMGgzPIdD0Eg1PQgDzJAA/YgD0JhBAMgEGIxBjYnE9Jhf0onGfAA`.
  Rejected swaps (10k, base 20.29-20.46): Flow Rings 20.05, Genius 19.94, Seelie 19.83,
  Witch/Lair 19.8-20.1, Vanarana 20.09, Jade 20.33, Silver and Melus 2nd 19.85,
  Sunyata 19.97, Calligraphy 19.47; Opera+Rings/Genius/Witch/Seelie ~21.5-21.8 on final policy
  (neutral/slightly below 21.81 pre-Friendly).
- **Policy gains**: remove `not can_skill("Countermeasure")` from Escoffier switch; add
  Escoffier **Kitchen Skills** fallback (1 Cryo +2 unaligned = 2 Physical for leftover dice),
  paid **Capture Protocol** fallback, Memo dead-card Geo tuning; remove wasted switch-to-Tulpa
  line (23 switches, 1 Storm Surge); mulligan `[Master Adventurer, Opera Epiclese, Strategize,
  Narration Footnotes, A Blessing From]` (drops Silver and Melus/Fell/Changing/Leave keeps;
  MA R1 41.9% → 45%); **Friendly Companion play rule** targeting Fierce/Lumi/Half-Tulpa/
  Cooking Mek (any active): +0.7 (22.48@30k vs 21.77 without). Friendly+protection/extra
  targets (Toy/Moondrift/Fell), Moondrift play, Fell early R2, A Blessing usage1, Opera while
  Escoffier active, Escoffier fodder tuning all neutral/slightly lower.
- Trace final: Geo 12.25, Physical 6.56, Hydro 2.76, Cryo 0.84, Piercing 0.28; Friendly
  0.20/game, Fierce 0.14, Low-Temp 0.23, Kitchen Skills 0.27, MA 0.65, Capture 1.67,
  Countermeasure 2.15, Memo 1.16, leftover dice 0.87/round (was 1.14). Temp XExt4 presets
  removed (15 presets clean), final temporary policy in
  `/tmp/esco_final_linnea_escoffier_tulpa.policy`; self-test 200/200; simulate-all 100 clean.

### 3.36 External optimization: Linnea + Jahoda + Mavuika — popular share-code deck (temporary, not saved)

Decoded user's popular share code `J0HiimEY...` (Linnea/Jahoda/Mavuika; 2 MA, 2 Narration,
2 Blessing, 2 Narzissenkreuz, 2 Chang, 2 Seelie, 2 Fell, 2 Countdown, 1 Humanity's Name,
1 Scions, 1 Gambler, 1 Genius, 1 Lost, 2 Moonsign, 2 Strategize, 2 Witch, 1 Surfing).
Adapted saved preset policy `linnea_jahoda_mavuika.policy` (deck8-style) with support rules
for Chang/Seelie/Narz/Scions/Fell/Friendly; baseline **19.34@10k**. Final **23.48@30k**
(median23 P10 20 P90 27 max38, MA R1 98.0%, actions26.3, 0 errors).

- **Policy wins**: stop playing Countdown (3 dice draw4; 19.34 → 20.26); add Friendly
  Companion rule (targets Fierce/Lumi/Fell) and support/Fell play rules; mulligan
  `[Master Adventurer, Narration Footnotes, Witch's Homework, Stormterror's Lair,
  To the Moon, Strategize, Flowing Rings, Opera Epiclese, Moon and Homeland]`
  (Lair/To the Moon package; +0.1). Protect Friendly/Fierce/Narration or free A Blessing
  neutral/slightly lower.
- **Deck swaps kept**: −2 Countdown −1 Humanity's Name −1 Gambler's Earrings −1 Scions
  −1 Ultimate Surfing −2 Chang −2 Seelie; +2 Flowing Rings +2 Genius's Upgrade Technique
  (2nd) +1 Opera Epiclese +2 Moon and Homeland +2 Stormterror's Lair +2 To the Moon.
  Final deck share code `J9LiHmEhHeLgOMEjDIIQRfQkD1JBRjEkE2IRRzYkIHIyagMmIKJCfwQnIPJiggYoISAA`.
  Rejected: Rings/Opera/Genius single swaps (20.35-20.71), Moon package on pre-Lair deck
  (21.40-21.42), Lair/To the Moon replacing Fell/Chang/Seelie combos (22.1-22.8; Chang+
  Seelie removal was best), A Blessing/Fell/Narz replacements, Sunyata 21.66, Opera+Silver
  Melus 20.97, Fell→Chang/Seelie/Opera swaps 22.9-23.2. Existing preset 23.05 remains.
- Trace final: Physical 11.64, Geo 11.04, Piercing 0.43; MA 1.86, Capture 2.36, Memo 1.89,
  Lumi 1.82, Narz 0.99, Lair 0.65, Moon 0.17, Fell 0.17, Friendly 0.18. Temp XLab presets
  removed (15 presets clean), final temp policy
  `/tmp/popmj_final_linnea_jahoda_mavuika.policy`; self-test 200/200; simulate-all 100 clean.

### 3.37 External test/optimization: Linnea + Amber + Lyney (Lava/Prop Arrow; temporary, not saved)

Replaced Xiangling with Lyney in the optimized Lava deck (same 30 cards initially), adapted
`linnea_amber_xiangling.policy` (start Lyney, Prop Arrow instead of Guoba, Hat/Grin-Malkin
checks). Baseline **24.25@10k** (trace 24.06: Prop Arrow 0.99/game, Pyro 3.96, Physical
11.2, Geo 8.19, Piercing 0.71). Final **25.17@30k** (median25 P10 22 P90 29 max40, MA R1
97.3%, actions25.4, 0 errors) with deck −Crossfire −Countdown +Conclusive Ovation +Flowing
Rings, and mulligan +Conclusive Ovation.

- **Conclusive Ovation** (3 Pyro Talent, equips Lyney + immediate Prop Arrow, +2 dmg vs
  Pyro-affected Lyney/Hat once/round) is the main gain (25.02@10k / 25.17@30k with Flowing
  Rings; played 0.57/game, Prop Arrow 0.41 skill + Ovation immediate). Share code
  `JyHgMRQgETKQA8EgDEIQBN4gDmIwBuMiDqJAKuQkD0IgavImD6JAf/QnEPIxggMoEiAA`.
- **Gladiator's Triumphus / Flowing Rings / Chang the Ninth** (user suggestion):
  - Gladiator on Lyney works (Prop Arrow 3→2 Pyro at hand<=2) but hand<=2 is rare: 23.39@10k
    replacing Crossfire/Countdown, 24.96@30k with Ovation+Rings (below 25.17).
  - Flowing Rings on Linnea/Lyney (Normal Attack draws) neutral/slight (25.02@10k; 1 copy
    kept in final deck because Ovation+Rings package best); 2nd copy 25.02@10k neutral.
  - Chang the Ninth (draw2 after Physical/Piercing/reaction triggers) neutral (23.43@10k
    alone, 24.96@10k with Ovation+Rings); replacing fodder hurts more than draw gains.
  - Conclusive Ovation x2 24.48@10k (dilutes Lair/Witch MA tutors, MA R1 89.4%).
  - Lyney R2 switch+Prop Arrow fallback 25.13@10k neutral; not kept.
- Comparison: Lyney replacement ~**25.17** vs Xiangling Lava **26.58** (−1.4): Guoba's
  2 Pyro End Phase each round + Xiangling line remains stronger in 2-round dummy; Prop
  Arrow/Hat applies Pyro + self Piercing + Ovation bonus but only one Hat usage/R1.
- Temp XLab presets removed (15 presets clean), temp policy `/tmp/lava_lyney_final.policy`;
  self-test 200/200; simulate-all 100 clean.

#### 3.37b Lyney+Linnea combo recheck (no gain over 25.17)

Rechecked full Lyney kit with Linnea: Prop Arrow stacks Grin-Malkin Hat usage (up to 2)
and Prop Surplus (up to 3); Bewildering Lights deals 3+Surplus Pyro; Wondrous Trick burst
3 Pyro+2E + Hat + Surplus; Conclusive Ovation immediate Prop Arrow + +2 vs Pyro-affected;
Gladiator's Triumphus hand<=2 discount (Prop Arrow 3→2 Pyro), Flowing Rings/Chang/Heart
draws, Fervent R1, Turnfire play, R2 Lyney switch, full R1 combo (Ovation+Prop Arrow+
Bewildering/burst). Best remains **25.17@30k** (final deck unchanged): all combo variants
~24.9-25.18@10k; extra Lyney casts lower MA R1 97→83-96% and/or replace fodder, offsetting
Pyro gains. Gladiator hand-dump tuning reached ~25.05-25.13 (hand<=2 rare); Flowing Rings
2nd/Heart/Fervent/Turnfire/R2 Lyney neutral. Note: Echoes of an Offering, Machine Assembly
Line, Gladiator's Finale, Thundering Poise, Raven Bow/Skyward Harp/Aqua dmg bonus are not
implemented in engine (only Flowing Rings/Chang/Heart/Gladiator's Triumphus/End of the Line);
if user means one of those, implement/test separately. Temp XLab presets removed; 15 presets
clean; self-test 200/200; simulate-all 100 clean.

#### 3.33c Ultimate Surfing Buddy! legality fix (engine, no top-deck policy change)

Engine effect for Ultimate Surfing Buddy! was already implemented (random friendly + enemy
End Phase trigger), but legality was missing: play_card/can_play accepted it with fewer than
2 total summons on the field. Fixed src/effects.rs play_card and src/client.rs
can_play_hand_index to require player+enemy summons >=2; added self-test (now 201/201).
Top Furina+Jahoda policy intentionally treats it as fodder: adding a broad play rule drops
27.56→26.85-27.03@10k because triggering a random friendly summon early burns Salon/Silver/
Fierce/Toy usages; a restricted R2 rule (no Salon/Silver, Moondrift/Lumi/Fierce/Fell present)
scores ~27.59@10k (neutral), so saved policy unchanged. simulate-all 100 clean.

### 3.38 Rust GUI AI assistant stepper fix + Furina+Columbina policy feedback pass

- **Stepper bug (GUI)**: `PolicyRuntime::step`/`preview` handled internal `set flag X -> goto Y`
  by setting the flag but ignoring the rule's `goto`; after R2 MA2 the stage stayed in
  `r2_mark_ma2` and fell back to end round with 6 dice left. Fixed in
  `rust-sim/src/policy/runner.rs` (apply `rule.goto` for internal SetFlag/Goto in both
  preview and step); self-test now 204/204 with a dedicated SetFlag→goto stage test.
- **Feedback pass on `policies/linnea_furina_columbina.policy`** (deck unchanged, saved
  baseline 23.02@100k / 23.00@30k):
  - Seats before Lost Legacies in tune order: 22.98@30k (neutral/slightly down), not kept.
  - Play A Blessing from 'M' on Toy Guard u2 to fund Furina Salon: 22.93–23.02@30k
    (neutral/slightly down), not kept; with 2 off-color dice + distinct basic dice + switch
    cost, one tuning cannot reach 3 Hydro anyway.
  - Discounted Capture before MA2: 22.70@50k (skill-only) / 22.02@50k (full block) vs 23.02,
    not kept; after the stepper fix the saved order already uses discounted Capture after MA2.
  - Tune Seats→Geo to enable Lumi Battle Cry (2 Geo) with 2 dice: **23.08@100k** (+0.06 vs
    23.02), 23.07@30k; kept in R1 and R2 fallback before Countermeasure. Table row updated.
- Verification: self-test 204/204, `--simulate-all 100` clean, 0 policy errors.

### 3.39 User feedback corrections applied to Linnea + Furina + Jahoda policy

- Moved `Seats Sacred and Secular` tuning ahead of `A Blessing From 'M'` / `Lost Legacies in the Sand` in all tune blocks (11 blocks), so Seats is discarded first as requested.
- Gated leftover R1 `To the Moon` / `Stormterror's Lair` rules in `r1_post` with `not hand_has("Master Adventurer")` (pre-MA location rules were already gated), so no location setup is played while MA is already in hand.
- 50k A/B: base 27.59, only To-the-Moon gate 27.59, only Seats-first 27.59, combined 27.57; final saved combined **27.56@30k / 27.58@100k**, MA R1 99.5%, 28.2 actions, 0 errors (neutral within noise; applied per explicit user request).
- GUI default deck changed to `Client::new(0)` (Linnea + Furina + Jahoda). Self-test 204/204; `--simulate-all 100` clean; table row updated.

### 3.40 Jahoda feedback fixes + workflow correction

- **Tuning `worst` die team-aware**: `DieSel::Worst` now avoids Omni and prefers a die outside the active element and all team character elements (Geo/Hydro/Anemo for Linnea+Furina+Jahoda), falling back to active-other then non-team then non-Omni. Prevents wasting Hydro/Anemo when Dendro/Pyro/Electro/Cryo dice are available. Base top deck 27.58→27.66@50k (pre-10k-cap measurement).
- **Feedback fixes applied to `policies/linnea_furina_jahoda.policy`**:
  - Tune `Purr-loined Treasure Flask` before `Moonsign: Ascendant Gleam` when both in hand (5 Moonsign play sites; `can_tune_useful && hand_size >= 3`), so Moonsign CR cannot land on Purr.
  - R2 `Lost Legacies in the Sand` requires `not hand_has("Witch's Homework")`: try the MA tutor before the free full redraw.
  - `Genius's Upgrade Technique` only played when `Cleaning Time` is in hand (Empowerment → dice via Cleaning Time); otherwise Genius is dead value and clogs hand.
- **Simulation policy going forward**: user requested **max 10,000 games per test** (no 30k/50k/100k sweeps). Final check 10k: **27.54** mean, median 28, P10 25, P90 31, max 37, MA R1 99.4%, 27.5 actions, 0 errors. Self-test 204/204; `--simulate-all 100` clean.
- **Workflow issue**: pure greedy mean-damage patching over a flat ordered rule list caused priority inversions (Lost Legacies before Witch, Moonsign before Purr, dead Genius plays) and overfitting to noise; fixes matching sound play score slightly lower on greedy mean but are kept per user feedback. Proposed workflow: explicit priority layers + card-role table + invariant checks (never tune high-value before low-value, tutors before redraw, no dead-card plays) and 10k A/B batches; review with user before rewriting policy DSL.

### 3.41 Linnea + Furina + Jahoda workflow v10 (user-directed logic)

- **Search MA**: explicit efficiency order after mulligan: `Witch's Homework` → `Stormterror's Lair` (if in hand) → `To the Moon` → `Strategize` → `Shadow of the Sand King` → `Lost Legacies` last; free combo (`Moonsign`/`Genius` with `Cleaning Time`/`Cleaning Time`) always before attacks/search; `Genius` only with `Cleaning Time` in hand.
- **Tuning order**: in all contiguous tune blocks `Purr-loined Treasure Flask` and `Seats Sacred and Secular` are first fodder, then Ultimate Surfing, A Blessing, Changing (if redundant), Moon (if not copying MA), etc.; useful cards only as last resort. `DieSel::Worst` is team-aware (avoids Geo/Hydro/Anemo while off-team dice exist); `can_switch_and_cast_tuned` now accepts any hand card as tuning fodder instead of requiring Seats.
- **R1 after MA (4-dice decision, 10k A/B)**: switch Furina + Salon **27.48** vs attack + burst **27.44** (tied within noise; keep switch+Salon for paid 4 dice, attack+burst when 5+ dice or free switch).
- **R2 decision (10k A/B)**: after first discounted Capture, search second MA **27.44** vs continue attacking without search **26.82** → searching second MA is clearly better (+0.62), so early R2 draws moved after first attack and tutor order is Witch → Lair → To the Moon → Strategize → Shadow → Lost Legacies last.
- Final saved policy **27.45@10k** (median 28, P10 25, P90 31, max 37, MA R1 99.2%, 27.4 actions, 0 errors). Self-test 204/204; `--simulate-all 100` clean. Simulation cap max 10k per test.

### 3.42 Jahoda feedback fixes #2 (Moonsign, To the Moon/Lost Legacies, Friendly Companion)

- **Moonsign engine fix**: CR now only targets hand cards with >=1 elemental die cost (skips Cleaning Time/0-cost cards) and top deck only if top card has >=1 die cost; policy adds `hand_has_costly` and gates all Moonsign plays (and Purr pre-tune) on it. Self-test 205/205 includes a Moonsign 0-cost skip check.
- **Search priority**: r1_furina now has Witch → Stormterror → To the Moon → Strategize → Shadow → Lost Legacies (missing To the Moon rule added, To the Moon before Shadow); r1_post prep has Stormterror before To the Moon. Lost Legacies rules require no tutor in hand (Witch/To the Moon/Stormterror/Strategize/Shadow) — last resort only.
- **Friendly/Fierce**: Friendly Companion is played before burst tuning in R1/R2 (never tuned away when a good summon exists); engine target priority now `salon`=700 > Lumi Super 650 > Toy Guard 450 > Silver, so it hits Salon Members. Fierce also played before tuning.
- Final **27.09@10k** (median 26, P10 25, P90 30, MA R1 99.5%, 25.5 actions, 0 errors); the mean drop vs 27.45 is the cost of the requested To the Moon/Lost Legacies and Moonsign constraints. `--simulate-all 100` clean.

### 3.43 Jahoda Lost Legacies unlock rule

- Clarified unlock: play `To the Moon` -> get `Stormterror's Lair` -> play Lair -> get MA -> play MA; once those cards are out of hand, Lost Legacies is unlocked (last resort). If `flag two_ma` is already set (both MA copies played, none left in deck), Lost Legacies is allowed even with tutors in hand. Applied to all 3 Lost Legacies rules; final **27.21@10k** (median 26, P10 25, P90 30, MA R1 99.5%, 26.9 actions, 0 errors). Self-test 205/205; simulate-all 100 clean.

### 3.44 Jahoda Lost Legacies after MA + no Lair with two_ma

- Lost Legacies allowed after first MA (`ma_equipped`) for the free hand cycle, and with `flag two_ma` (both MA copies played) even with tutors in hand. With `flag two_ma`, To the Moon / Stormterror's Lair / Witch's Homework search plays are blocked (no MA left). To the Moon -> Lair -> MA remains the deterministic priority; Lost Legacies is last resort/cycle. Final **27.66@10k** (median 28, P10 25, P90 31, MA R1 99.3%, 27.3 actions, 0 errors).

### 3.45 New experimental deck/policy: Linnea + Furina + Jahoda — Pot of Greed

- Added preset [15] from share code `J0HhA2wQJjHSCH8QJ4HwO5cYCqFAiqQgE0IRBDMgIWLQBukjDoKSR0UkJHJQXvQdD8AA` (decoded Linnea/Furina/Illuga; kept Linnea/Furina/Jahoda characters, 30 action cards) with −2× Elemental Resonance: Woven Stone (illegal with 1 Geo) +1× Genius's Upgrade Technique +1× The Power of Research. New share code `J6Hh3GwgJkIQBJcgCmJABqQhD9JAOPQjEIIxRQMkEFKBRwgkE3IRXjMlE+Kxf4onGPAA`; policy `policies/linnea_furina_jahoda_pot_of_greed.policy`.
- Policy focus: maximum draw engine (Narration+A Blessing free dice combo, Genius+Cleaning, Moonsign+Seats/Purr, Boar Princess + artifacts replacement, Countdown to the Show 1/2/3 chain via tuning, Strategize, Sing Your Heart Out, Shadow/Lyresong replay, Heart/Flowing draws, Lost Legacies last), then MA → discounted Capture → burst/Lumi → Salon. Engine fix: Countdown discarded places next Countdown on top of deck (end of Vec).
- Final **17.74@10k** (median 19, P10 7, P90 24, max 32, MA R1 75.3%, 27.4 actions, 0 errors); experimental risk deck, far below top MA deck 27.66. Self-test 210/210; simulate-all 100 clean.

### 3.46 Pot of Greed: draw shell from user example decks

- Decoded examples `IkHBA5kQ...` (Ineffa + Hydro Hilichurl Rogue + Flins) and `IrHCOwsY...` (Ineffa + Hydro Tulpa + Flins): both use Revelrous Beats ×2, Narzissenkreuz Adventure ×2, Boar Princess ×2, Countdown ×2, Strategize ×2, Cleaning ×2, Heart/Lyresong/Shadow + Electro dice/energy shell (Woven Thunder, High Voltage).
- Adapted our Pot of Greed list: −Gambler's Earrings, −1× Genius, −1× Power of Research, −Sing Your Heart Out; +2× Revelrous Beats, +2× The Narzissenkreuz Adventure. Policy adds Narzissenkreuz (draw1 + Adventure; our Linnea/Jahoda share Bow + Nod-Krai) and Revelrous Beats (draw2 + Omni with >1 Artifact in hand).
- Final **17.75@10k** (median 19, P10 8, P90 24, MA R1 80.3%, 28.2 actions, 0 errors); new share code `J0LhBGwgJmIQBqQgCnJAB/QhD9JBHgMhEOIxOAgkEFKBRTEkE3IxRzslGOKhf4onIPAA`.

### 3.47 Linnea + Furina + Illuga optimization (from 24.03 to 27.43@10k)

- Baseline saved deck/policy 24.03@10k (old policy never played Countdown to Show 3/Aedon, outdated workflow).
- Deck: −2× Countdown to the Show: 3, −Opera Epiclese, +2× The Legend of Vennessa, +Moon and Homeland; kept 2× Woven Stone (free Geo dice legal with Linnea+Illuga Geo). Policy: adapted Jahoda workflow v10 (search order, Purr/Seats fodder, Moonsign cost≥1, Genius with Cleaning, combo before attacks, R2 Capture then MA2, Lost Legacies rules) + Woven Stone play rules.
- 10k variants: old deck+new policy 26.17; new deck **27.43** (MA R1 98.9%, 27.2 actions); copy Fierce 27.42; 2nd Moon 27.37; exact Jahoda cards with Illuga 27.25; −Woven+Changing 27.23; −Vennessa+Opera 27.46 (noise/lower MA R1, not kept). New share code `J0LhBmwgJmLQHaQjCoJAOMEkDFIQRekkDmKQR/QkD3JBagMmEKIxfzEnE/ISggQoICAA`. Gap to Jahoda 27.66 is ~Jahoda Purr free fodder; reaching 30 needs more dice/damage per die, not just consistency.

### Linnea + Illuga + Mavuika — PvP (Retaim bot list)

- Preset 9 updated to the PvP list used by Retaim bots: Linnea+Illuga+Mavuika, Lava Blessing (auto 2 Pyro + 2 Geo), 2× MA, 2× Witch's Homework, 2× Strategize, 2× Chang, 2× Treasure-Seeking Seelie, Scions, Moonsign×2, Narration×2, Blessing×2, Fell Dragon×2, Ultimate×2, Countdown×2, Cleaning×2, Genius, Gambler's Earrings, Lost Legacies, Humanity's Name.
- Policy `policies/linnea_illuga_mavuika.policy`: PvP-oriented rules for Mavuika (Flamestrider, Humanity's Name, fighting_spirit burst finisher), Illuga (skill/burst/Aedon, switch when Linnea cannot Capture), second MA free Capture, MA/Capture fallback, Countdown/Lost opening fix, Friendly Companion, Fell/Fierce/Blessing/Ultimate. Added `fighting_spirit` metric to policy engine.
- Dummy benchmark @10k: **21.40** (median 22, P10 14, P90 27, max 41, MA R1 88.9%, 23.1 actions, 0 errors). Lower than dummy-optimized decks because the list is built for real PvP kill pressure/finishers, not 2-round dummy average.
- **Mavuika FS fix**: any allied Normal Attack (including Linnea Capture Protocol) now charges Mavuika Fighting Spirit; PvP deck @10k 21.51 (was 21.40), MA R1 89.9%. This matches the real-game plan: Linnea MA/Capture spam → Illuga pressure → Mavuika burst finisher.

### Linnea + Columbina + Mualani — PvP (莉邪-3 con Vennessa)

- Preset 16: deck 莉邪-3 (Linnea+Columbina+Mualani) with −2× Tideseal Stone +2× The Legend of Vennessa (net +1 die, fast action). Core: 2 MA, 2 Witch's Homework, 2 Strategize, 2 Fruit of Fulfillment + 2 Where Is the Unseen Razor? (catalyst draw engine), 2 Countdown, 2 Narration, 2 Blessing, 2 Narzissenkreuz, 2 Moonsign, 2 Cleaning, Genius, Power of Research, Sunyata, Lost Legacies, Fell, Night Realm's Gift.
- Implemented missing engine pieces for Mualani (skills/burst Shark Missile), Fruit of Fulfillment, Where Is the Unseen Razor?, Night Realm's Gift, plus any_weapon_equipped predicate.
- Policy `policies/linnea_columbina_mualani.policy`: mulligan MA/Narration/Witch/Strategize; setup Narzissenkreuz/Sunyata/Narration/Genius/Cleaning/Vennessa; Fruit/Razor engine; MA→Capture scontata→Blessing→burst/Lumi→Capture full; Fell/Friendly/Fierce/Silver; fallback Columbina. Dummy @10k: **18.05** (median 18, P10 12, P90 24, max 33, MA R1 90.8%, 21.3 actions, 0 errors). PvP value/control deck, not dummy-optimized.

### Linnea + Jahoda + Mualani — PvP (莉邪-2)

- Preset 17 from 莉邪-2 share code: MA×2, Gambler's Earrings, Chang×2, Seelie×2, Lost, Moonsign×2, Strategize×2, Countdown×2, Ultimate Surfing×2, Fell Dragon×2, Narration×2, Blessing×2, Narzissenkreuz×2, Genius, Cleaning×2, Witch's Homework×2, Night Realm's Gift.
- Policy `policies/linnea_jahoda_mualani.policy`: MA/Capture/burst/Lumi, Purr tuning fodder, Chang/Seelie/Narzissenkreuz draw, Blessing on Toy, Fell/Friendly/Fierce/Ultimate/Silver, fallback Mualani. Dummy @10k: **19.96** (median 21, P10 14, P90 25, max 36, MA R1 90.2%, 22.3 actions, 0 errors). PvP-oriented, higher dummy score than 莉邪-3 (18.05).

### 3.48 New deck: Linnea + Furina + Illuga — Silver OTK (preset 18, share code J0Dh...)

- User deck `J0Dh/GwQJjHSCH8QJ4HwO5cYCqFAiqQgE0IRBDMgIWLQBukgDnKSB0UjJIJQR/QkD3AA` (preset 18): Linnea+Furina+Illuga, 2× Master Adventurer, 1× Gambler's Earrings, 2× Shadow of the Sand King, 1× Flowing Rings, 1× Heart of Khvarena's Brilliance, 1× Lost Legacies in the Sand, 2× Elemental Resonance: Woven Stone, 2× Moonsign: Ascendant Gleam, 2× Strategize, 1× Quick Knit, 1× The Legend of Vennessa, 2× Lyresong, 1× The Boar Princess, 2× Countdown to the Show: 3, 2× Narration Footnotes, 2× "A Blessing From 'M'", 2× "Revelrous Beats", 1× Genius's Upgrade Technique, 2× Cleaning Time.
- Dedicated policy `policies/linnea_furina_illuga_silver_otk.policy` (Furina start): R1 free setup/Lost Legacies → tune Hydro and cast Salon first (full hand = fodder), switch Linnea → equip MA (free Capture → Silver token; Rare-Colored Capybara first so the silver token is guaranteed) → Narration/Toy Guard before Silver → play Silver once after Salon (usage 2→1 so it explodes R2) → discounted Capture (1 Geo) + Friendly trigger → leftover draw setup. R2: Narration/Toy (enemy usage 2 for token captures), discounted Capture + second MA free Capture → Friendly/Fierce tokens, Fierce+Friendly combo before Silver explosion, burst (Memo) → Lumi, spare-dice Countermeasure upgrade (Impressive → Super-duper +2 dmg), leftover draws/full Capture.
- Benchmark-specific findings: Quick Knit only adds usage for future rounds (one trigger per summon per End Phase), so it is dead in a 2-round benchmark and is tuned away; Silver replay refreshes usage to 2 and must never be played while on field; `Lost Legacies in the Sand` is a free (0-dice, arcane 1/game) hand bottom + draw; the artifact engine (Shadow/Lyresong/Flowing Rings + Boar Omni) is a strong draw source; Furina-start casts Salon with full-hand fodder and saves one switch versus Linnea-start (Linnea start reached 24.40@10k; Furina start first 23.19 then after pre-Salon draws + no-MA Narration/Capture fallbacks + tuning hierarchy 25.38–25.39@10k).
- Tuning hierarchy (all Furina/Salon blocks): Quick Knit → duplicate/spare Silver → A Blessing → Seats → Gambler's → duplicate Boar → Lost Legacies → second MA → Strategize/Revelrous/Legend/Countdown/Shadow/Lyresong/Flowing/Heart/Narration/Genius/Cleaning/Boar/tokens → generic fodder. Once Silver is on field, any Silver token in hand is bad fodder and is discarded first; sole MA is never tuned.
- Engine fix (`src/effects.rs`): Quick Knit auto-target no longer gives Silver the high base/ferocity bonus, so Quick Knit prefers Salon/Fierce/Toy and never extends Silver (which would delay the explosion).
- 10k results: **25.39** before swap; after replacing Quick Knit with Opera Epiclese: **25.49** (median 26, P10 18, P90 33, max 40, MA R1 73.7%, 24.5 actions, 0 errors); MA R1 games average ~28.1, non-MA games ~18.7 (no Silver token without MA). Self-test 225/225, `--simulate-all 100` clean, preset 18 kept (19 presets, no temp presets).
- **Quick Knit disliked by user — replacement test @10k (all temp presets cleaned)**: Quick Knit (baseline 25.38) never played in 2-round benchmark; tested 1-copy swaps: Changing Shifts (+play before switch) 25.31, Leave It to Me! 25.14, Moon and Homeland (+play before MA to copy it R2) 24.98, second Genius's Upgrade Technique 25.41, second The Legend of Vennessa 25.38, second Heart of Khvarena 25.02, Opera Epiclese (+play R1 rule) **25.43** (saved final run 25.49). Chose **Opera Epiclese** at the Quick Knit slot; removed all Quick Knit tune rules and added `try play "Opera Epiclese" if can_play("Opera Epiclese") && (can_skill("Salon Solitaire") || hand_size >= 3)` in R1. New share code `J0HhNmwQJjHSCH8QJ4HwO5cYCqFAiqQgE0IRBDMgIWLQBukgDnKSB0UjJIJQR/QkD3AA`.
- Tested user-proposed alternative "R1 only Furina Salon + draw/setup, no MA/Silver/Capture R1; R2 one-shot": temp policy 15.85@10k (median 17, P10 9, max 31) vs 25.39. Reason: Silver played in R2 only triggers once at End Phase (usage 2→1) and does not explode unless Fierce retriggers it; getting Silver + Fierce same R2 is unreliable (Rare/Toy random capture targets) and Silver loses R1 Salon ferocity; keeping Furina active R1 is therefore much worse in the 2-round damage-only benchmark.

- **User request: Opera Epiclese → Fell Dragon's Awakening** (pre-final, replacing former Quick Knit slot): deck card `321017` → `332051` (share id 310 → 515); policy Opera R1 rule removed and Fell rules added late R2 (`try tune Silver/fodder` to pay 2 same, then `try play "Fell Dragon's Awakening"` after burst/Lumi/Countermeasure and final Capture). Fell inherits Summon-Zone discard flags (max 4) and triggers End Phase before? no — inserted last so expiring Salon/Silver/Toy/Fierce/Lumi stack it first: up to 5 Piercing. @10k: Fell late R2 before draws 25.28, at very end after Capture 25.32/25.24, before draws after capture 24.79, threshold 3 dice 25.13, mulligan keep Fell 25.25, Lost guard 24.95, A Blessing discard Toy when dice<2 24.66. Kept single copy as requested (did not touch Gambler's Earrings); slight −0.2 vs Opera but user-directed. New share code `J0LhA2wQJjHSCH8QJ4HwO5cYCqFAiqQgE0IRBDMgIWLQBukgDnKSB0UjJIJQR/QkD3AA`. Self-test 225/225, simulate-all 100 clean; temp policy files removed.


### 3.48 Mega mechanics audit — decks 8 & 19 (2026-12-25)

Authoritative source: vendored `gts-data` 7.3.50 card/character definitions plus `src/port` reaction/engine constants. Every card/mechanic reachable from deck 8 (Linnea/Furina/Illuga) and deck 19 (Varka/Sethos/Columbina), including generated tokens and the 8 Item supports, was checked and covered by deterministic self-tests (298/298). Summary of concrete fixes:

- **Costs / dice**: gts deduction priority `Aligned(same) → specific element → Void(unaligned)` for Cost Reduction, omni cost reductions (Lair/Lyresong/Gladiator/Seed/Memento/Kusava), and CR attachments; Elemental Tuning cannot select Omni/current element and is not a Discard (no Countdown/discard triggers); natural Roll dice remain 8-sided incl. Omni; no discard reshuffle; overdraw does not trigger hand-inserted/discard effects; end-of-round draw 2 keeps previous-round per-round usage but resets before new-round Moon and Action Phase start effects; To the Moon CR is applied to the drawn Location card itself; Moon and Homeland expires if no next card this round and copies the card definition next round; Moonsign Ascendant Gleam targets topmost non-free deck card (no extra Verdant Gift); Cleaning Time generates distinct basic dice; Summon DMG Increase consumes one stack (+1) per summon damage instance; Furina Revelry works as one stack per next instance; Linnea passive once/round after any summon entering either side (duel external notifications).
- **Varka**: Sturm und Drang triggers after NAs (1 Anemo; after 2 NAs creates Windbound Execution token; count preserved on E recast; duration 2); infusion priority Pyro>Hydro>Electro>Cryo applied to all Varka Physical DMG including Azure Devour; Windbound Execution event token cost 2 Matching (Fast Action) chooses delayed Four Winds' Ascension (prepared 6 Anemo) or Azure Devours (prepared 2 uses, 2 Physical converted, no energy/Sturm/use-skill events); official Prepare Skill lock enforced (ready prepared skill is the only action that turn and ends the turn; switches blocked; Dehya also locked); immediate E from For None May Take grants +1 energy, runs after-skill triggers (Thunder Convergence), and triggers talent/artifact hooks; For None May Take Swirl bonus grants next Anemo +1 and next matching element +1 (non-reaction) once/round; burst converts 3 by team priority + 2 Anemo (Northwind Avatar status equivalent).
- **Sethos**: Twilight Meditation (-1 Unaligned cost on NA, Physical→Electro, +1 DMG, 1 Piercing lowest-HP after NA, duration 2); Black Kite's Enigma consumes all Energy after NA for Energy+1 Piercing to lowest-HP enemy; NA generates no energy; Thunder Convergence +1 Energy after the skill resolves (after Black Kite consumption) when any Electro-related reaction occurred (includes Lunar-Charged and non-damage application); Ancient Rite applies Electro without damage, triggers non-damage reactions/core effects (Lunar-Charged/Thundercloud/Gravity, etc.), attaches Thunder Convergence, auto-switches to next alive character; both Piercing hits carry lowest-HP target metadata in duel.
- **Columbina / Lunar / reactions**: Lunar-Charged core bonus 0, Thundercloud base 2 (or 3 under Lunar Domain), usage-stack + Conductive on entry/usage gain; Lunar-Bloom core +1 DMG and CR snapshot on random non-free hand card; Lunar-Crystallize replaces Hydro Crystallize with +1 DMG and Moondrift Harmony; Lunar Domain full implementation (+2 Lunar-Charged damage, 3 Thundercloud, 3 CR, 3 Moondrift, 3 Conductive, usage decremented only on opponent-received Lunar reaction and refreshed to 3); Moonlit Melancholy creates domain before its 3 Hydro hit; Gravity Interference normal matching 1 DMG once/round after opponent Lunar reaction (can be shielded/reduce/react; re-applies Electro); Gravity Ripple effect usage max 2, End Phase 1 Hydro; Moondew Cascade passive (>=4 Lunar reactions received by opponents, once/round CR card top-deck + 1 Dendro); innate Lunar conversion: Linnea enables Lunar-Crystallize, Columbina enables all three; Quicken now creates Catalyzing Field (usage 2, +1 next Electro/Dendro active DMG); Conductive persistence/layers and End Phase highest-HP Piercing verified; standard reaction helpers for non-deck reactions remain simplified (documented in README).
- **Linnea/Furina/Illuga**: MA free immediate Capture (does not consume once/round cost discount; energy +1; after-Capture token/Flowing Rings hooks; Rare-Colored Capybara on enemy side; Capture target usage checked before decrement; Silver/Friendly/Fierce costs 1 Matching and Aedon 2 Matching + Combat Action); Countermeasure random conversion preserves attachments; Memo heals only alive via shared helper; Lumi restrictions and forms verified; Salon/Singer usage append cap 4, heal/pierce/damage order and no revives; Seats form swap transforms existing summon; Illuga passive only alive, non-initial card **name**, positive current dice cost, once/round; Nightingale +1 per own summon enter, persists, recast +3; Silver/Fierce/Toy/Moondrift end-phase behavior verified; item supports all implemented (see 3.11).
- **Duplicate talent copies**: gts `should_enter_override_entity` overrides non-character/non-support entities with the same definition id, so replaying a duplicate Talent on a character replaces/refreshes that entity (old entity disposes → Boar Princess +1 Omni; per-round usage refreshed: Master Adventurer discount / For None May Take reaction bonus), while different Talents coexist. This was fixed after the first audit pass and re-benchmarked (Linnea dummy 28.52, duel 54.9/45.1).
- **Deck 19 cards**: Rather Lose creates Omni before owner declared end / Shield after; usage refresh max 3 (takeMax), trigger on every opponent die gain with chain handling; Zeitlind checks **owner's** initial deck names, heals most injured 1 per copy, 2 uses per copy per round, consumes usage at full HP; Boar Princess triggers on equipment replaced or KO discard (weapon/artifact/talent/technique) max 2/round; Lyresong discounts sum when stacked (2 if first action card of round, else 1), clears artifact per-round statuses; Memento/Seed/Kusava/Lumenstone/NRE/Parametric/Red Feather/Treasure items; Streaming Song 3 Omni fixed in Roll Phase, converts 3 dice to Omni, +1 reaction damage (3/round), heal most injured 1 after reaction (3/round); Arcane Legend once per match; Gladiator/Chicken/Northern/Heart/Shadow/Flowing/Gambler all audited with correct cost priority, conditions, per-round/per-match usage, Gold/Omni gain events.
- **Duel simulator**: end-phase order refactored (first declarer resolves full End Phase before second; both before next round roll/draw/start); summon mirroring transfers actor-created enemy-side summons (Rare-Colored Capybara, enemy Toy Guard→Toy Guard) and writes back Capture changes; external summon entries feed opponent Linnea/Illuga; shields ignore Piercing and absorb after reductions; Lotus before Shield, does not apply to Piercing; lowest-HP Piercing targets standby; Swirl secondary hits standby with simple aura update; Conductive requests drain to opponent hand and resolve at their End Phase; Gambler triggers once even via propagate and also when opponent self-KOs; RatherLose/Gambler/Opponent dice chains; opponent Heart/Universal Revelry handled on reduced-to-0 damage events; Parametric Transformer cross-side skill notifications; prepared skill lock respected in both engines.
- **Final post-audit benchmark (10k each, 5k per first-player split, 0 draws/errors)**:
  - Duel Varka PvP (P0) vs Linnea PvP (P1), 15-round cap: **Varka 54.9% / Linnea 45.1%**. Varka starts: Varka 51.8% / Linnea 48.2%. Linnea starts: Varka 58.1% / Linnea 41.9%. Avg 4.17 rounds, final HP [3.6, 5.1].
  - Dummy 100 HP @10k, 2 rounds: deck 8 saved policy **28.52** mean (median 29, P10-P90 25-33, max 39, MA R1 98.9%, 27.4 actions); deck 19 saved policy **11.85** mean (median 12, P10-P90 8-15, max 21, 20.3 actions).
  - Policy changes kept: PvP policies use rounds 15 and Varka PvP includes prepared-skill rules at top of r1/r2. Policy A/B variants (Windbound Execution token always/spare dice; Linnea Aedon/Moondrift/Genius+Item plays) were tested within the 10k cap and were neutral/negative or within noise, so not kept. Pre-audit win rates (Varka 34.5%/Linnea 65.5% etc.) are superseded.
  - Self-test 298/298; `--simulate-all 100` 20 decks, 0 invariant failures; final documentation updated (README, deck testati, strategy, MEMORY).

### 3.49 Opening start comparison — Furina start dominates Varka PvP (2026-12-25)

Follow-up to the 3.48 audit and user's Illuga-aura idea. Temporary policy variants (not saved; deleted after tests) were A/B-tested vs current `varka_sethos_columbina_pvp.policy` (15-round cap, 10,000 games per test with 5,000 per first-player split, 0 draws/errors):

| Deck 8 opening | Linnea overall | Varka starts first | Linnea starts first | Avg final HP [Varka, Linnea] |
|---|---:|---:|---:|---:|
| Linnea start (saved `linnea_furina_illuga_pvp.policy`) | 46.5% | 50.0% | 43.0% | [3.6, 5.3] |
| Illuga → Furina → Salon → Linnea MA | 51.3% | 48.4% | 54.2% | [3.7, 6.2] |
| **Furina start v3** (Salon first → Linnea/MA) | **61.5%** | **62.0%** | **61.1%** | [2.6, 8.2] |
| Furina start v3, swapped sides control | **60.8%** | **61.4%** | **60.3%** | [8.2, 2.6] |

- **Mechanics finding**: Illuga's Electro-absorption only works in the Varka-starts-first branch (Sethos acts before our first turn). If Linnea's side moves first, we switch to Furina before Sethos acts, so Sethos simply applies Electro to Furina and Illuga start is strictly dominated by Furina start (costs 1 extra die + 1 Combat Action and delays Salon to turn 2). Even when Varka starts first, saving the switch die and getting Salon on turn 1 is worth more than routing Electro to Illuga: Furina (12 HP) absorbs Sethos Electro + Varka pressure, Linnea stays clean/full HP for the R2 burst, and average team HP left rises to 8.2 (vs 5.3 / 6.2). Furina start v3 wins ~61% in **both** turn-order branches, ~15 points above the saved Linnea-start policy.
- **Updated Furina-start R1 logic**: start active Furina → free engine (Woven Stone, Genius→Moonsign→Cleaning, Flowing Rings) → tune fodder to Hydro and cast **Salon as soon as possible** → switch to Linnea once Salon is up (early switch when MA is in hand or hand <=2; otherwise draw/search MA as Furina while Salon ticks, then switch Linnea and equip MA/Capture; keep Linnea active for R2 burst). R2 continues the normal MA/Capture/Memo/Countermeasure/Super-duper/Moondrift/Fierce plan.
- **Status update (3.50)**: Furina start + early Lost was promoted to the saved `policies/linnea_furina_illuga_pvp.policy`; README/`deck testati.md`/MEMORY updated. Old Linnea-start 54.9/45.1 results are historical only.
- **Follow-up A/B while searching Retaim decks (2026-12-25)**: with Furina start as base, the only promising extra was **early Lost Legacies in R1** while Furina is active (play Lost before Salon/tuning when no MA and no tutor—Witch/Lair/To the Moon/Strategize—in hand, hand<=8, arcane unused): **62.7% @10k** (Varka first 63.9%, Linnea first 61.5%, 0 draws/errors) vs 61.5% Furina-start base, ~+16 pts over the saved Linnea-start policy. Small (~+1.2) and borderline vs sample noise; promoted together with Furina start in 3.50. Rejected/neutral (5k screens, temp policies removed): swapping Fierce before Friendly in all blocks ~61.7–62.6%, Fierce/Friendly swap + R1 Vennessa 60.5%, adding R1 Vennessa only (60.5% combined), R1 A Blessing on Toy in addition to early Lost 63.0% vs 63.4%, early Lost moved after Salon 62.7%, mulligan keeping Genius/Cleaning/Moonsign 63.1% or Lair 63.3% vs 63.4%. Loss-trace observations for future ideas: Varka's `For None May Take` immediate Windbound Execution + Hydro-infused NA + Sturm can cause Hydro Swirl; Varka tank-switches to Columbina/Sethos after our MA and can stall our burst; policy has no enemy-Lotus status predicate to bait -3 with a small hit (engine only exposes own active_status).

### 3.50 Opponent deck 20 (Linnea + Jahoda + Hydro Tulpa — Fell OTK) policy + winning strategy (2026-12-25)

- Added preset 20 = exact Retaim deck `[v7.3] 3. 邪龙OTK7.1` (share code `J6HiimEbIKGyun8gJzLyAw4gCUJwBMogDGKgBtkhDeKSHh0jJIJSR0UkD3JAavQmGKAA`, chars 1614/1516/2206; 30-card list decoded 100% from gameLog(18) player 1 `#5🔥3莉雅水v7final`; also in community.toml/universal.toml/universal_v6.toml/v6_curriculum.toml). Added policy `policies/linnea_jahoda_hydro_tulpa_otk.policy` (rounds 15, Linnea start; Chang/Seelie/Narz/Fell/Flow/Countdown engine, A Blessing on Toy/Rare to trigger Hydro Tulpa Branching Flow → 2 Piercing + Half-Tulpa, Jahoda/Hydro Tulpa fallbacks; `--duel` validation 0 errors).
- Added preset 21 = user's gameLog(18) P0 deck (`Linnea + Furina + Illuga — Fell Draw (user log)`): deck 8 with −2 Shadow −2 To the Moon −1 Moon and Homeland, +2 Chang the Ninth +2 Fell Dragon's Awakening +1 Countdown to the Show: 3; saved policy `policies/linnea_furina_illuga_fell_draw_pvp.policy` (same Furina-start+early-Lost base + Chang/Countdown/Fell rules).
- **Winning strategy vs Fell OTK**: keep the Furina start + early Lost policy. A/B @10k (5k per first-player split, 0 draws/errors):
  - saved deck 8 policy vs Fell OTK: **Linnea 70.6% / opponent 29.4%** (opponent first: Linnea 76.1%; Linnea first: 65.2%; avg 3.70 rounds, final HP [3.3, 11.1]).
  - user Fell Draw deck 21 policy vs Fell OTK: **Linnea 70.1% / opponent 29.9%** (opponent first: 76.8%; Linnea first: 63.4%; avg 3.64 rounds, final HP [3.4, 11.2]).
  - old saved Linnea-start policy on deck 21 was only ~50.0% (2k screen); Furina start + early Lost is the decisive change (~+20 points).
  - matchup-specific screens (5k): no-Narration 71.2% vs 71.0% baseline (neutral; conceptually avoids giving enemy Toy for A Blessing/Hydro Tulpa/Fell stacks, not required); R1 A Blessing 70.8% (neutral). Keep standard policy.
- **Why the old game was lost / their engine**: their Hydro Tulpa passive Branching Flow triggers whenever another owned summon leaves at HP>=3 (2 Piercing to Hydro Tulpa + independent Half-Tulpa); our Narration gives their side Toy Guard and our MA gives their side Rare-Colored Capybara, both discardable with their A Blessing for 2 d20 dice + Branching Flow + Fell Dragon stacks. Fell Dragon then resolves huge End Phase Piercing (a 5-Piercing Fell Dragon killed Linnea through our board in the loss trace). Their win path is engine + Half-Tulpa/Fell burn; our counter is tempo: Salon turn 1 with Furina start, Linnea clean/full HP, early Lost cycle, fast MA/Capture/Narration/Silver/Fierce/Memo burst to kill Linnea before R3, not slow grinding.
- **GameLog(20) opponent policy upgrade (3.51 follow-up)**: real opponent did NOT follow our first-pass policy: they opened Countdown to the Show: 3 turn 1, played Cleaning Time after Moonsign CR, and used early Narration → A Blessing on Toy (Branching Flow 2 Piercing + Half-Tulpa) → A Blessing on Half-Tulpa (heal Hydro Tulpa 2 + 2 dice) loop before MA, plus Friendly Companion, Fell R2, Purr-loined Flask. Rebuilt `policies/linnea_jahoda_hydro_tulpa_otk.policy` to mirror that (early Cleaning/Narration/A Blessing loop, countdown order, Friendly, Purr). Opponent strength jumped: vs saved Linnea PvP 29.4% → **36.7%** (5k; Linnea 63.3%; opponent first 32.1%, Linnea first 41.3%); vs user Fell Draw policy opponent 37.5% (Linnea 62.5%, 5k). Our strategy still wins ~63%, but manual play must execute the engine/burst checklist (3.51).
- **GameLog(21) review (3.51 follow-up)**: P0 followed the engine much better (Furina start, Moonsign, Witch→MA, Salon R1, Lost→Countdown/Vennessa×2/Strategize/Lair/MA/Capture/Silver), but still lost. Key trap: P0's **Narration Footnotes** gave both sides Toy Guard; opponent's MA + Capture converted P0's Toy into **Friendly** (usage 2→1) then **Fierce** (usage 1→0). Opponent kept Fierce+Friendly and wiped Linnea (4 HP) and Furina (3 HP) with the Fierce retrigger chain in R2. P0 also never played Memo (2 energy), Fell Dragon (drawn R1), or Countermeasure/Super-duper, and switched Linnea at 4 HP into their board. Fix: vs Fell OTK **skip Narration Footnotes** (denies Fierce/Friendly tokens); deck-21 policy now no-Narration + plays Fell Dragon R1 when drawn: **64.5% @5k** vs improved opponent (up from 62.5%), Varka 56.4%@3k. Saved deck-8 policy keeps Narration because vs Varka it is much stronger (62.7% with Narration vs 53.2% without @3k; vs Fell OTK 63.3% with vs 64.2% without — optional manual swap only in this matchup).
- Verified self-test 308/308; temp policies/traces removed.

### 3.51 GameLog(20) review: manual Furina-start still lost to Fell OTK (2026-12-25)

- User (P0, same Fell Draw deck 21) started Furina + turn-1 Salon but lost to same Fell OTK deck 20. Timeline shows the loss was not the Furina-start line itself: the deck's engine was never used. P0 never played Lost Legacies (Arcane Legend starts in hand; still unused at game end), Chang the Ninth, Countdown to the Show: 3, Fell Dragon's Awakening, A Blessing, or Strategize; played only 1 Silver token, no Narration (despite drawing 2 Narration at R2 start and never playing them), no Fierce/Friendly, no Memo/Countermeasure/Super-duper. Switched Linnea→Furina at end R1 (step35), back to Linnea R2 (step41), again to Furina (step44) = 3 switches/dice and tempo; Linnea entered R2 at 4–5 HP and died.
- Opponent instead opened Countdown to Show 3 turn 1 (draw 4 + all Omni), Moonsign/Cleaning/2× Strategize, Narration + A Blessing → Branching Flow/Half-Tulpa, Lost Legacies, Seelie, MA/Capture/Memo/Lumi/Silver; then R2 Fell Dragon/R2 burst. P0 dealt far too little R1 damage and never assembled the Salon+Silver+Fierce/Friendly/Memo burst.
- Corrected piloting checklist for deck 21 (matches saved `linnea_furina_illuga_fell_draw_pvp.policy`, 70.1% vs modeled Fell OTK @10k): while Furina active play ALL free/cheap fast engine first (Woven, Genius→Moonsign→Cleaning, Chang, Countdown if playable, Strategize/Witch draws, early Lost if no MA/tutor, Flowing Rings); only switch to Linnea once MA is in hand (draw/tutor are fast actions — play them before switching); after MA do free Capture → discounted Capture → Narration → Silver → Fierce before Friendly → Memo/Countermeasure/Super-duper with spare Geo; play Fell Dragon late R2 after discard/summon-zone stacks; don't burn switches; if Linnea is low and you switch Furina, do not switch Linnea back into their burst window. Manual play that skips the engine/draw/burst is much weaker than the policy.
- **Further log21/pushback experiments (3.52)**: User reports Linnea always dies after switching. Tested non-Linnea strategies vs improved deck20 opponent, all failed: Furina+Illuga never Linnea **15.7% @2k**; one-action hit-and-run Linnea (switch in, one action, switch back) **20.4% @2k**; safe-window Linnea only after opponent declares Round End **~10% @2k** (needs waiting actions/dice and loses pressure; experimental `opponent_ended` flag hook added in duel runner). With the current deck, winning still requires Linnea active; protecting her is the lever: deck 22 swaps 2× Narration (already removed from play as trap) for **2× Lotus Flower Crisp** (-3 next damage, played on active Linnea before opponent burst, not Piercing). Policy `linnea_furina_illuga_fell_draw_lotus_pvp.policy`: **66.7% @5k** vs improved Fell OTK (was 64.5% no-Narration+Fell deck21; final HP [4.1, 11.1]); vs Varka 54.2%@3k. Alternative deck: saved Varka PvP beats deck20 Fell OTK **62.9% @1k** (splits 66.0%/59.8%). Saved preset 22; temp policies removed; self-test 308/308.
### 3.53 Opponent Fell OTK rotation optimized — their deck beats ours (2026-12-25)

User asked to optimize **their** rotation (decklist fixed as optimal). Key insight from logs 20/21: after R1 setup they **switch Linnea out to Jahoda** as a tank, run the R2 draw/Fell/Fierce/Friendly/Ultimate engine with Jahoda active, and only switch Linnea in for MA/Capture/Memo then switch back. Our policy kept Linnea active all the time and was therefore under-modeled.

Changes in `policies/linnea_jahoda_hydro_tulpa_otk.policy` (A/B vs Varka PvP, 3k screens unless noted):
- R1: add bottom switch Linnea → Jahoda (tank, 1 die) after all R1 actions. This alone lifted Fell win rate vs Varka from 35.6% to 53.6% (3000).
- R2: relax active_is("Linnea") guards for non-Linnea actions (Narration, A Blessing, Chang/Seelie/Narz/Strategize/Witch/Lost, Fell Dragon, Fierce/Friendly/Silver/Lumi, Vennessa/Joke/Tune? keep Geo tunes on Linnea); switch Linnea in at bottom when `active_is("Jahoda") && can_switch && total_dice>=2 && (can_skill_for Linnea Memo/Capture || hand_has MA || ma_equipped)`; switch back Linnea → Jahoda after actions with flag `r2_linnea_done` reset each round (59.8% @3k vs Varka).
- Purr-loined Treasure Flask playable while any active (+1.5 pts; 58.9% with back).
- **Ultimate Surfing Buddy! late** (remove early free-setup lines, keep late after summons/Fell/Fierce): 59.8% → **63.1% @3k**, biggest multiplier; fighting through Fierce/Fell/summon setup instead of triggering random early.
- Hydro Tulpa tank variant was worse than Jahoda (53.8% vs 57.4%); switch threshold d3/d4 neutral; Countdown ≤9/always neutral; Fjord/other mulligan keep unchanged.
- Final saved results: **Fell OTK 64.1% vs Varka PvP @5k**; **Fell 63.3% vs saved deck 8 Furina-start @5k** (after mirror-derived A Blessing on Silver); **Fell 63.0% vs Fell Draw deck 21 @3k**; 61.0% @3k vs Fell Draw+Lotus deck 22. This confirms user's real-game observation: with correct Linnea↔Jahoda rotation and late Ultimate, their Fell OTK is stronger than our deck and even beats Varka; earlier our deck 63-67% / Varka 64% were against an under-rotated opponent model and are superseded. Counter options now need updating (Lotus/Narration fixes only bring us to ~38%; perhaps other deck/tech required).
- **Replay-driven follow-up (logs 18/19/20/21, 2026-12-25)**: extracted all four opponent replays. Confirmed rotation patterns: R1 engine → Narration/A Blessing Branching-Flow loop → MA/Capture/Memo/Lumi/Silver → switch Jahoda at R1 end; R2 start Jahoda → global engine/Fell/Fierce/Friendly → switch Linnea for captures/burst, Ultimate late; logs also showed second Narration, A Blessing on Silver, Silver refresh at usage1, Gambler's Earrings equip, second Countdown, Flow late. Re-tested these on top of saved rotation-optimized policy vs Varka @3k: Lumi Super-duper before Impressive 64.2% (63.9@5k, neutral), Silver refresh guard 65.1% (63.9@5k, neutral), A Blessing on Silver 63.7% (neutral), Gambler equip 58.9% (worse), mulligan no Fell 63.0% (neutral), Countdown ≤9 62.9% (neutral), start Jahoda 52.0% (worse), tank Hydro Tulpa 53.8% (worse), early A Blessing on Rare 61.0-62.6% vs our decks (neutral). No further gain above saved **Fell 64.1% vs Varka / 61.5% vs deck8 / 62.5% vs deck21 @5k**; kept the saved policy.
- **Mirror gameLog(22) review (2026-12-25)**: P1 (#1🔥6v7final) mirrors best line: R1 A Blessing on Rare/Half + MA/Capture/Memo/switch Jahoda; R2 Hydro Tulpa active with Storm Surge retriggering Fierce (step76/80) + Friendly/Ultimate. P0 (TechAle manual) lost edge by misplays: played Narration/Chang/Witch/Seelie in non-policy order, left own Half-Tulpa as Capture token (P1 turned it into Friendly/Fierce), and at R2 step59 **Ultimate Surfing Buddy** triggered opponent Silver End Phase explosion on own active (Jahoda 3→0 KO); switched Hydro Tulpa late. Tested mirror-derived variants on top of saved policy: Ultimate safety (skip if enemy Silver/Fierce/Fell & active_hp>=4) dropped main benchmarks (Varka 62.0@3k, deck8 59.3@3k; mirror 51.7@1k); skip-Ult-vs-Silver only 60.2@3k deck8 / 64.1@3k Varka / 51.0@1k mirror (mixed, noise); Hydro Tulpa Storm-Surge rotation when Fierce on field 62.7@3k Varka / 60.5@2k deck8 / 48.9@1k mirror (neutral/worse). Mirror transfer that DID measure a gain: **A Blessing on Silver** (engine auto-target; P1 used it at mirror step43) added to both R1/R2 after Toy/Rare/Half rules: vs deck 8 61.5%→**63.3% @5k** (36.7% Linnea), Varka unchanged 64.1%@5k; deck21 63.0%@3k, deck22 61.0%@3k. Rejected mirror tests: Lumenstone Adjuvant only 62.0%@5k Varka (worse), generated-Items bundle 62.8%/62.1%@5k, Gambler equip 58.9%@3k, Ultimate safety/Storm-Surge rotation mixed/worse, early Rare Blessing neutral. Policy saved with A Blessing Silver.

### 3.54 GameLog(23) winning opponent review: Lost Legacies first is the transferable move (2026-12-25)

- Replay `gameLog (23).json`: P0 `#9莉雅水v7final` (exact deck 20) beat TechAle (`Linnea + Jahoda + Hydro Tulpa` mirror). P0's **first action R1 step5 was Lost Legacies in the Sand before Moonsign/Countdown/Narration setup**; then Moonsign/Countdown→Chang/Narration/Seelie→MA+Capture×2→Memo→Genius→Lumi→switch Jahoda. R2: switch Linnea, equip Gambler's Earrings (step50; enables +2 Omni after Capture KO step58-59), Strategize, Narzissenkreuz Adventure ×2 (Chenyu Vale path: 2 Chenyu Brew + Cleaning Time; adventure draws), Capture KO on TechAle Jahoda, switch Jahoda/Hydro Tulpa, Fierce/Friendly/Narration; R3 Fierce. The extractor's `gioca/scarta` + die conversion lines were **Elemental Tuning**, not plays: Purr-loined Flask step6, Kusava step44, Moondrift Harmony step51, Master Adventurer step68.
- A/B on saved policy (Varka / deck8 @3k): **Lost-first** (same condition as existing bad-opening rule but moved before free setup: `round==1 && !ma_equipped && !hand_has(MA) && can_play("Lost Legacies in the Sand") && hand_size<=8 && !arcane_used`) is the only winning transfer: **Varka 66.2%@10k** (was 64.1%@5k), **deck8 69.1%@10k** (was 63.3%@5k), **deck21 69.1%@5k** (was 62.5%), **deck22 68.5%@5k** (was 61.0%@3k). Saved in `policies/linnea_jahoda_hydro_tulpa_otk.policy`.
- Rejected P0-derived variants on top of saved policy (all <= baseline): Moondrift Harmony R2 64.1%@5k Varka / 63.3%@10k deck8 (noise); Kusava R1/R2 mixed/worse (deck8 62.5-63.9%@3k, Varka 62.5-64.2%@3k); Gambler's Earrings kept+equipped R2 (60.6-64.0%@3k Varka, 61.3-61.9%@3k deck8; removing tuning lines hurt MA consistency); early Linnea switch R2 64.0-64.1%@3k Varka / 62.2-63.2%@3k deck8 (neutral/worse); always Lost 61.1%@3k Varka; Moondrift + Kusava combo worse. No gain beyond Lost-first; kept policy updated only with Lost-first.

### 3.55 GameLog(26) review: Jahoda-active tuning/burst + late R1 Lost cycle (2026-12-25)

- Replay `gameLog (26).json`: TechAle mirror vs `#7莉雅水v7final`. P1's winning/notable lines: **Lost Legacies late R1 (step30)** after MA/Capture/Silver, cycling 5 dead cards (Collectible Ruin Grader, second Countdown, Lost, Purr-loined, Ultimate) into 5 fresh cards; **tuned generated Seed Dispensary (step40)** to Geo (fodder); after Linnea KO switched line to **Jahoda active**: R2 tuned Narration Footnotes/Seelie/Witch/2nd Narration to **Anemo** (steps70-72,76), played Strategize/Cleaning Time, **Fell Dragon usage 4 (step75)**, then **Hidden Aces (step77)** and **Strike While the Arrow's Hot (step79)** to KO TechAle Hydro Tulpa. TechAle (P0) also used Collectible: Floating Dendro Fungus (step15; generates random events, Starsigns appeared R2), Seed Dispensary support (step43) and Savvy Strategy (step62); P1 tuned rather than played Collectible Ruin Grader/Narration when Linnea was dead.
- Implemented in `policies/linnea_jahoda_hydro_tulpa_otk.policy`: (1) when `active_is("Jahoda")`, `tune "fodder" worst` to Anemo while energy>=2 and `not can_skill("Hidden Aces")` with total_dice>=3/hand_size>=2, and again when total_dice>=3 and `dice("Anemo") < 1` for Strike; (2) burst-first Jahoda order **Hidden Aces > Strike While the Arrow's Hot > Savvy Strategy** in both stages; (3) late R1 `Lost Legacies in the Sand` before switch Jahoda when MA already held/equipped, `not arcane_used`, can_play, `hand_size >= 4`.
- Measured (0 errors): combined policy vs Varka **66.9%@10k** (was 66.2%), vs deck8 **71.3%@10k** (was 69.1%), vs deck21 **71.4%@5k** (baseline refresh 71.0), vs deck22 **69.0%@5k** (baseline 68.0). Isolated @10k: jahoda_tune_burst (Jahoda tuning + burst order, no late Lost) 66.8% Varka / 70.2% deck8; jahoda_tune keep Savvy-first 66.6/69.2 (neutral); late R1 Lost hand>=4 alone 66.1/70.3; late R2 Lost neutral (66.3/69.1); skip Narration when Linnea dead worse (65.8/70.4); Lost thresholds 3/5, Lost both rounds, early Linnea switch, Moondrift/Kusava/Gambler-R2 retained from earlier rejected. Saved combined policy; docs updated; temp files removed; self-test 313/313.

### 3.56 GameLog(26) combo follow-up: Half-Tulpa Hydro + Memo Lunar-Crystallize and R1 second MA (2026-12-25)

- User noted the log26 combo: use cards/A Blessing to trigger Branching Flow → **Half-Tulpa applies Hydro** to the enemy, then Linnea's Geo **Memo burst** triggers **Lunar-Crystallize** (+1 DMG → 4 instead of 3, creates Moondrift Harmony); `Friendly Companion` can also trigger Half-Tulpa immediately (End Phase 1 Hydro) before Memo, and Moondrift Harmony can be played for extra Geo. TechAle log26 sequence: step26 A Blessing on Silver → Half-Tulpa; step38 **second Master Adventurer in R1** after first Capture discount spent → refreshes MA discount, immediate Capture (damage/energy), extra Rare→Silver/Friendly tokens; step44 Friendly on Half-Tulpa applies Hydro; step45-46 tune to Geo; step47 Memo 4 Geo kills P1 Linnea.
- Policy was missing the **R1 second Master Adventurer** block (only R2 had second MA). Added R1 copy after first discounted Capture: `round==1 && active_is("Linnea") && ma_equipped && not ma_discount_available && hand_has("Master Adventurer")` with same Geo-tuning lines as R2, so the second copy equips only after the first discount is used and refreshes it.
- Measured (0 errors): deck8 **72.2%@10k** (was 70.7% fresh / 71.3% prior), deck22 **70.9%@5k** (was 68.0% fresh), deck21 **71.3%@5k** (baseline refresh 71.0), Varka **66.7%@10k** (current 66.9% fresh, neutral). Saved in `policies/linnea_jahoda_hydro_tulpa_otk.policy`.
- Explicit combo variants on top of saved policy were neutral/negative and rejected: Friendly Companion pre-Memo on Half-Tulpa (any active 69.9% deck8@10k; reserve/Geo-gated ~71-72%@3k, no gain), Memo-on-Hydro-aura early (71.2%@10k vs 70.7 baseline noise), Moondrift Harmony play (71.0%@10k vs 70.7), early Linnea switch on Hydro burst (worse). Reason: policy already generates Lunar-Crystallize via A Blessing Silver/Toy→Half-Tulpa, and engine Friendly auto-priority prefers Fierce/Lumi/Moondrift over Half-Tulpa unless reordered. Kept R1 second MA only; docs updated; temp removed; self-test 313/313.

### 3.57 GameLog(27) review: Hydro Tulpa-active tuning + Thundering Tide/Storm Surge priority (2026-12-25)

- Replay `gameLog (27).json` mirror `#1🔥7v7final` (P0) vs TechAle: P0 opened with Lost first (already adopted log23), Narration, Strategize, Chang, MA/Capture, Narzissenkreuz Adventure→Hall of a Thousand Pillars (Collectible Floating Dendro Fungus), Purr tuning/Geo, Genius→Red Feather Fan tuned, Silver, switch Jahoda. R2 P0 switched Linnea early then lost Linnea (step47) and Jahoda (step48) to TechAle's A Blessing Silver→Half-Tulpa/Fell/Fierce/Friendly chain; with only **Hydro Tulpa active** P0 **tuned Countdown/Bestest Travel Companion!/Countdown/Adventure to Hydro (steps50-51,54-55)**, cast **Storm Surge (step52)**, Fell Dragon (step56), Friendly Companion (step57), equipped Gambler's Earrings (step58). TechAle used Narration/A Blessing/Fell/Fierce/Friendly×2/Capture/Countermeasure/Lumi.
- Policy lacked Hydro Tulpa-active tuning; added to both stages before Hydro skills: `tune "fodder" worst` toward **Thundering Tide** (energy>=3, total>=4) or **Storm Surge** (total>=3) whenever not affordable, and reordered Hydro skills burst-first **Thundering Tide > Storm Surge > Savage Swell** (previously Storm Surge fired before Thundering Tide).
- Measured (0 errors): combined `hydro_tune_burst` **Varka 68.6%@10k** (was 66.7, +1.9), **deck21 72.3%@5k** (was 71.3), **deck22 71.3%@5k** (was 70.9), **deck8 72.1%@10k** (neutral vs 72.2; 3k screen 74.0 vs 72). Isolated 3k: hydro_order only 72.8% deck8/67.7 Varka; hydro_tune (keep Storm-first) 71.6/68.6; hydro_burst_tune_only 72.4/66.7; hydro_savage_tune 71.9/67.5. Saved combined policy in `policies/linnea_jahoda_hydro_tulpa_otk.policy`. Collectibles/Starsigns depend on official Hall spot (not default policy-selectable simulator spot); early Linnea switch/Gambler equip previously rejected. Docs updated; temp removed; self-test 313/313.

### 3.58 GameLog(28) review: TechAle loss, what he could improve, dead-MA Hydro fodder from bot (2026-12-25)

- Replay `gameLog (28).json`: TechAle (P0) loses to bot `#1莉雅水v7final` (P1) in R3. **TechAle's key R1 mistake**: at step7 A Blessing Toy→Half-Tulpa; at step19 used the second **A Blessing on Half-Tulpa** (heal Hydro 8→10, +2 dice) consuming the Half-Tulpa before using **Friendly Companion** (generated step21) to trigger its 1 Hydro and give the bot Linnea Hydro aura. Step25 Memo then dealt only **3** (HP7→4) instead of **4 + Lunar-Crystallize + Moondrift Harmony**; with +1 dmg, after bot Memo heal (4→5), Capture (5→3) and Lumi Super End Phase (3→1), bot Linnea would have died at R2 roll (3→1 then 2 dmg → 0) instead of surviving at 1 HP and winning. TechAle also Lost-cycled away Silver (step16) instead of using Silver + A Blessing Silver/Branching Flow for extra Half-Tulpa; and in R2 after killing bot Linnea with Gambler's Earrings equipped on Jahoda + Friendly (step53-54, good play) he spent dice on Strategize×2/Adventure/Seelie/Savvy, switched to Hydro Tulpa via Savvy (step56) with only 1 Omni left and ended turn without any Hydro Tulpa skill; Flow Convergence (drawn step51) was never played.
- **Bot inspiration in log28**: bot kept Half-Tulpa alive, played A Blessing on Rare-Colored Capybara (from opponent MA), used NRE/fodder tuning, and with Linnea KO + **Hydro Tulpa active** tuned **Countdown (step58) AND dead Master Adventurer (step59)** to Hydro, then cast **Storm Surge (step60)** followed by Purr-loined Flask/Fell/Silver (bot repeated log27 Hydro line). Already-added Hydro tuning from log27 handled Countdown, but `fodder` protection skips Master Adventurer; added a specific Hydro-active rule: `try tune "Master Adventurer" worst if active_is("Hydro Tulpa") && char_hp("Linnea") <= 0 && hand_has("Master Adventurer") && total_dice >= 3 && can_tune_useful` (both stages).
- Measured with dead-MA fodder on top of saved policy (0 errors): Varka **68.8%@10k** (68.6 prior, +0.2), deck8 **72.8%@10k** (72.1 prior, +0.7; Linnea 27.2%), deck21 **72.9%@5k** (72.3 prior, +0.6; Linnea 27.1%), deck22 **70.9%@5k** (71.3 prior, -0.4 noise). Combined net slight positive; kept in `policies/linnea_jahoda_hydro_tulpa_otk.policy`.
- Rejected log28-inspired variants (@3k): skip/guard A Blessing on Half to preserve combo 70.9-71.9% deck8 / 66.8-67.8% Varka vs 73.4%/68.6% baseline; Friendly pre-Memo without A Blessing guard 70.9/66.9; broader MA fodder when Linnea alive 72.4/68.3. Bot's Hall/Collectible item line remains outside default Tonatiuh simulator spot. Docs updated; temp files removed; self-test 313/313.

### 3.59 GameLog(30) review: bot long-game tech tested, no gain over saved policy (2026-12-25)

- Replay `gameLog (30).json`: bot `#1🔥2莉雅水v7final` vs TechAle, long R4 (106 steps). Bot lines: R1 step11 **large Lost Legacies cycle** after MA/Capture (bottomed 7 cards: 2× Countdown, Fell, Lost, Purr, Silver, Ultimate → drew A Blessing/Chang/Cleaning/Fell/Adventure/Seelie/Ultimate); A Blessing on Toy→Half-Tulpa; Friendly Companion on Half-Tulpa (step21) then Memo (step22) 4 dmg Lunar-Crystallize + Moondrift Harmony; R2/R3/R4: Hydro Tulpa/Jahoda switches, Ultimate Surfing Buddy step43, Savvy step50, Hidden Aces step69, Collectible: Blubberbeast step64 heal (Hall of a Thousand Pillars), R4 Moondrift Harmony step101, Gambler's Earrings step103, Witch's Homework step104, Storm Surge step105 (Hydro Tulpa tuning/Storm Surge already adopted log27/28).
- Tested log30-derived additions on saved policy (@3k, 0 errors; baseline 73.3% deck8 / 70.3% Varka): Friendly pre-Memo Half with Geo reserve 73.5/68.4, total>=4 72.2/67.8, total>=5 73.8/69.1 (mixed/worse Varka); Moondrift Harmony any active 71.4/66.8, late round>=3 73.0/68.1; Witch's Homework after MA R2 71.8/67.5, R1 72.5/70.5, both 72.9/70.2, late>=3 72.1/67.2; Gambler's Earrings on active Hydro 73.5/67.5, late>=3 71.9/68.9; Lost mid-cycle thresholds 4/5/6 = 72.5/66.8, 71.0/69.2, 74.1/67.9; Strategize-before-Lost 72.4/69.6; late all 72.4/66.5. No variant beat saved policy across matchups; kept `policies/linnea_jahoda_hydro_tulpa_otk.policy` unchanged. Collectible play depends on Hall of a Thousand Pillars spot (env GI_ADVENTURE_SPOT, default Tonatiuh) and is not a default policy-action gain.

### 3.60 GameLog(31) review: Strategize before Lost when both are in hand (2026-12-25)

- Replay `gameLog (31).json`: bot `#8🔥13v7final` vs TechAle. Bot opening: **Strategize ×2 first (steps5-6) then huge Lost Legacies cycle with 8 cards (step7)** before Countdown/MA setup (got A Blessing/Chang×2/Cleaning/Countdown/Narration/Seelie×2); then Narration→A Blessing Toy→Half-Tulpa, Chang×2, Countdown→MA, double Capture, Silver, A Blessing on Rare-Colored, tuning Flow Convergence/Seelie to Geo, Memo; R1 later Moonsign×2, Cleaning, Lumi, Adventure→Hall of a Thousand Pillars, **played Collectible: Ruin Grader**, **Witch's Homework**, Friendly Companion, **second MA R1 + Capture kill on TechAle Linnea**, second Capture on Jahoda, Fierce; R2 after Linnea KO: switch Hydro Tulpa, Fierce, Genius→Seelie, tuning Seelie to Hydro, Countdown, Cleaning, Moondrift Harmony, Fell Dragon. TechAle killed bot Linnea with Savvy Strategy switching to Hydro Tulpa.
- New transfer adopted: when R1 Lost-first condition holds but **Strategize is in hand and playable**, play Strategize first (grows hand/draws into MA or a bigger Lost cycle); Lost remains fallback/line67/late if still needed. This mimics bot's two-Strategize→large Lost opening.
- Measured on top of saved policy (0 errors): **Varka 69.4%@10k** (was 68.8, +0.6), **deck8 72.7%@10k** (was 72.8, neutral), **deck21 73.3%@5k** (was 72.9, +0.4), **deck22 72.3%@5k** (was 70.9, +1.4). Kept in `policies/linnea_jahoda_hydro_tulpa_otk.policy`.
- Rejected log31-derived variants (@3k vs baseline 73.3% deck8 / 70.3% Varka): explicit tuning of Flow Convergence/Seelie/Adventure/Fell before `lowest` 72.5-73.2% deck8 / 68.2-69.5% Varka; Collectible: Ruin Grader/Blubberbeast plays depend on Hall spot (env GI_ADVENTURE_SPOT, not default simulator Tonatiuh); Moondrift/Gambler/Witch late already neutral/worse in log30 tests. Docs updated; temp removed; self-test 313/313.

