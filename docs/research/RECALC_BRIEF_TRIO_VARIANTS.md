# Trio-variant recalculation brief (Linnea + Pyro/Geo third + Xiangling)

You are recalculating ONE assigned variant of a Genius Invokation TCG 7.3.50 deck. Use ONLY local files under `/Users/alessandrocondello/WebstormProjects/foundryWar/genshin-tcg/` (`rules.md`, `linnea.md`, `MEMORY.md`, `md/`, `cards.json`, `nanoka-7.3.50-en.json`, `simulator/RECALC_BRIEF_UPDATED.md` for shared wording, and this brief). NO websearch/webfetch/browser and NO parametric card knowledge beyond local files + explicit rulings below. Read local files yourself; cite sources. Do NOT modify repo files. Temp simulation code only under `/private/var/folders/hy/5zbw5s791xx7r4s14gdsn0400000gn/T/opencode/`.

## Variants to assign (one per subagent)

### Variant A — Linnea + Emperor of Fire and Iron + Xiangling (current 30-card list)
Characters: Linnea, Emperor of Fire and Iron, Xiangling.
Actions (30): 1x In Every House a Stove; 2x Master Adventurer; 1x Crossfire; 2x Witch's Homework; 2x Stormterror's Lair; 2x To the Moon; 2x Strategize; 2x "An Adventure Through the Morning Mist"; 2x Changing Shifts; 2x Elemental Resonance: Woven Flames; 2x Elemental Resonance: Fervent Flames; 1x Elemental Transfiguration: Lava Blessing; 2x Fell Dragon's Awakening; 2x "A Blessing From 'M'"; 1x Countdown to the Show: 3; 2x Narration Footnotes; 2x The Legend of Vennessa.
SPECIAL CORRECTION for Emperor: **Emperor starts combat with 3 Armored Crab Carapace stacks (user ruling overrides local 5). Carapace/shields only protect Emperor himself; Buster Blaze +1 at >=7 stacks and Searing Blast +1 per 2 Carapace stacks apply ONLY to Emperor's own attacks, never to team/other characters/summons.**
NOTE: local card text for Emperor's passive says 5 initial; use 3. This list differs from any old 29.99 run (no Heavy Strike/Bestest, only 1 Lava, includes Fell Dragon/A Blessing/Countdown).

### Variant B — Linnea + Arlecchino + Xiangling (same 30-card shell as Variant A, replace Emperor with Arlecchino)
Characters: Linnea, Arlecchino, Xiangling.
Actions: exact same 30-card list as Variant A.
Legal: Geo + Pyro + Pyro (only two elemental types, so Lava Blessing activates; 2 Pyro enables Woven/Fervent Flames).
Model Arlecchino from local files (All Is Ash creates Blood-Debt Directive on opponent side and deals 2 Pyro; Normal Attack consumes target Bond of Life stacks up to 3 for +DMG; Burst 3 Pyro + 3 Energy deals 4 Pyro and heals self per Bond of Life; passive: no healing from other sources, Physical DMG converted to Pyro while Bond of Life attached to self). Check local nanoka/md for exact Blood-Debt Directive / Bond of Life texts and state assumptions/gaps.

### Variant C — Linnea + Illuga + Xiangling (adapted 30-card list)
Characters: Linnea, Illuga, Xiangling.
Actions (30): 1x In Every House a Stove; 2x Master Adventurer; 1x Crossfire; 2x Witch's Homework; 2x Stormterror's Lair; 2x To the Moon; 2x Strategize; 2x "An Adventure Through the Morning Mist"; 2x Changing Shifts; 2x Elemental Resonance: Woven Stone; 2x Moonsign: Ascendant Gleam; 1x Elemental Transfiguration: Lava Blessing; 2x Fell Dragon's Awakening; 2x "A Blessing From 'M'"; 1x Countdown to the Show: 3; 2x Narration Footnotes; 2x The Legend of Vennessa.
Why changed: only one Pyro character (Xiangling), so Woven Flames/Fervent Flames are illegal and were replaced by Woven Stone (2 Geo: Linnea+Illuga) and Moonsign (2 Nod-Krai: Linnea+Illuga). Lava Blessing still legal (only Geo + Pyro types).
Model Illuga: Dawnbearing Songbird 3 Geo deals 3 Geo and creates Aedon in hand; Burst 3 Geo+2 Energy deals 3 Geo and creates Nightingale's Song with 3 Usage; passive: when a card whose name was not in your initial deck is added to your Hand, apply Cost Reduction to it (once per round). Aedon cost 2 (user ruling; model its cost type per local data/user convention and state it). Nightingale's Song details from local nanoka/md; state gaps.

### Variant D — Linnea + Mavuika + Xiangling (same 30-card shell as Variant A, replace Emperor with Mavuika)
Characters: Linnea, Mavuika, Xiangling.
Actions: exact same 30-card list as Variant A.
Legal: Geo + Pyro + Pyro (Lava + Pyro resonance legal).
Model Mavuika from local files; flag that local data may only include Flamestrider: Full Throttle text while Soaring Ascent/Blazing Trail are absent locally. Do not invent missing Flamestrider effects; model what local data gives and state understatement/gaps.

## Metrics (assigned variant only)
- P(Master Adventurer equipped in R1)
- Mean total raw damage through End Phase of Round 2 (plus R1/R2 mean/median)
- Median, IQR (P25-P75), P10-P90, observed max, estimated ideal ceiling
- State exact N, seed(s), heuristic, assumptions, caveats.
Use realistic random opening + ONE mulligan + heuristic (not exact-opener goldfishing). NO damage-boosting Food. Goldfish passive opponent: no incoming damage/disruption/pre-existing summons; only generated enemy summons (Rare-Colored Capybara, enemy Toy Guard); raw damage through R2 End Phase including overkill; no HP cap.

## Shared authoritative rulings
- Token/generated costs: Silver Capybara 0; Lumi strikes 0; Moondrift Harmony 1; Friendly/Fierce Companion 1; Aedon 2; other generated cards 0. (Where exact cost type absent locally, state convention.)
- MA costs 1 Geo + 1 Unaligned; free immediate Capture does NOT consume once/round discount; later discounted Capture costs 1 Geo, deals 2 Physical.
- Friendly/Fierce check after Capture's -1 Usage; Rare-Colored Capybara always creates Silver and loses 1 Usage at End Phase.
- Summon DMG Increase triggers once/round when any summon enters either side; +1 next friendly summon damage instance.
- Silver Ferocity +1 per other friendly summon damage instance; 0-Usage discard deals Physical equal to Ferocity.
- Cost Reduction -1/stack min 0 on Current Elemental Dice cost; Moonsign 0 cost attaches CR to 1 random hand card + top deck card; legal with >=2 Nod-Krai.
- Elemental Transfiguration: max 1 copy per card (deck lists already legal). Lava Blessing: Pyro+Geo no other types; Action Phase start take/discard/play it free, convert 4 dice to Pyro/Geo (model per local rules + stated distribution), Roll Phase always 2 Pyro + 2 Geo. After Pyro Crystallize discard Lava Blessing and add either Turnfire or Remelting to hand (choose Turnfire for goldfish damage unless stated; Turnfire: Roll Phase 2 Pyro+2 Geo; if you have Shield status/combat status on field, +1 Pyro and +1 Geo DMG, 3 times per round). Lava Blessing/Turnfire support slots and discard timing matter.
- Fell Dragon's Awakening: 2 Matching, summon Fell Dragon (End Phase 1 Piercing, Usage 1). Each Support-Zone discard gives Fell Dragon +1 Usage; each Summon-Zone discard gives +1 Effect (max 4 stacks -> max 5 Piercing per trigger, per user ruling). Account for natural summon expiry/discards, A Blessing discards, Lava Blessing self-discard, support expiry, etc. If local text ambiguity on retroactive counts, state assumption.
- "A Blessing From 'M'": 0 cost; discard one own summon, gain up to 2 basic dice of different types (random vs chosen: state assumption); heal 2 if usage>=3; discarding Silver with >0 Usage does not trigger 0-Usage pop. Synergy: discarding from Summon Zone gives Fell Dragon +1 Effect.
- The Legend of Vennessa: 3 Matching -> 4 basic dice of different types (random distinct among 7 basic, no Omni). Countdown to the Show: 3: 3 Matching -> convert all dice to Omni, draw 4; discard chain per local data.
- Narration Footnotes: both sides summon Toy Guard (2 Usage; End Phase 1 Physical).
- Gravity Ripple (if relevant in deck? not in these variants except no Columbina) — not applicable here.
- No damage-boosting Food. Arcane Legend (Stove/Lost) starts in opening hand; max 1 Arcane played per match; Stove draws per local text (2 distinct Talents initially: MA only => draws 1 Talent in R1).
- Any local data gaps (Flamestrider, Blood-Debt/Bond of Life details, Nightingale's Song, Fell Dragon Effect wording, Aedon cost type) must be explicitly stated.

## Output
Concise report: variant name, exact N/seed, P(MA R1), mean/median/IQR/P10-P90, R1/R2 split, observed max, ideal ceiling estimate, heuristic, assumptions, caveats. Finish when you have N>=10,000 (preferred) or state exact N if constrained.
