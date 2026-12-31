# Genius Invokation TCG — Markdown Knowledge Base

English-only reference generated from `../cards.json` (genshin-builds /
`dvaJi/genshin-data`, game version 7.3) with numeric values resolved from
Nanoka CC 7.3.50 (`../nanoka-7.3.50-en.json`).

Regenerate with:

```bash
node genshin-tcg/organize-cards.mjs
```

## Files

| File | Cards | Notes |
|---|---:|---|
| [character-cards.md](character-cards.md) | 149 | Playable character cards (player cards) |
| [equipment-cards.md](equipment-cards.md) | 274 | All equipment cards (weapon + artifact + talent + technique) |
| [support-cards.md](support-cards.md) | 92 | All support cards (companion + location + item + elemental transfiguration) |
| [event-cards.md](event-cards.md) | 128 | All event cards (standard + food + resonance + simulanka + special + arcane legend) |
| [arcane-legend-cards.md](arcane-legend-cards.md) | 15 | Arcane Legend cards (event subtype, Arcane Edict cost) |
| [card-index.md](card-index.md) | 643 | Alphabetical index: name, type, file |
| [../rules.md](../rules.md) | — | **Game rules reference** (deckbuilding, phases, special card rules) |
| [../linnea.md](../linnea.md) | — | Linnea, Lumi tokens and Master Adventurer (resolved 7.3.50) |

### Subtype files

| Subtype | Cards | File |
|---|---:|---|
| Weapon Cards | 49 | [weapon-cards.md](weapon-cards.md) |
| Artifact Cards | 60 | [artifact-cards.md](artifact-cards.md) |
| Talent Cards | 155 | [talent-cards.md](talent-cards.md) |
| Technique Cards | 10 | [technique-cards.md](technique-cards.md) |
| Companion Cards | 35 | [companion-cards.md](companion-cards.md) |
| Location Cards | 38 | [location-cards.md](location-cards.md) |
| Item Cards | 8 | [item-cards.md](item-cards.md) |
| Elemental Transfiguration Cards | 11 | [elemental-transfiguration-cards.md](elemental-transfiguration-cards.md) |
| Standard Event Cards | 66 | [standard-event-cards.md](standard-event-cards.md) |
| Food Cards | 25 | [food-cards.md](food-cards.md) |
| Elemental Resonance Cards | 15 | [elemental-resonance-cards.md](elemental-resonance-cards.md) |
| Simulanka Cards | 4 | [simulanka-cards.md](simulanka-cards.md) |
| Special Talent Event Cards (Undiscoverable) | 3 | [special-event-talent-cards.md](special-event-talent-cards.md) |
| Arcane Legend Cards | 15 | [arcane-legend-cards.md](arcane-legend-cards.md) |

## Conventions

- Costs are written as `N Type + M Type` (e.g. `1 Geo + 2 Unaligned Element`).
- `Matching Element` = dice must match each other; `Unaligned Element` = any die;
  `Arcane Edict` = Arcane Legend cost.
- Effects are resolved from Nanoka placeholders (e.g. `$[D__KEY__DAMAGE]` -> number).
- Flavor text, card titles, IDs, Share IDs, sources, character origin info and monster/enemy cards are intentionally excluded.
- Extra resolved info for Linnea, her Lumi tokens and talent card:
  [../linnea.md](../linnea.md).

## Quick lookup (ripgrep)

```bash
rg -n "Lumi" genshin-tcg/md                          # search text
rg -n "^### .*Linnea|^### .*Master Adventurer" genshin-tcg/md
rg -n "Arcane Legend" genshin-tcg/md/arcane-legend-cards.md
```
