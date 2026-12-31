# Linnea — Genius Invokation TCG (Patch 7.3)

Updated sheet for **Linnea**, her **Lumi** tokens and her talent card
**Master Adventurer**. Data verified on **7.3.50**.

Sources:
- Nanoka CC (7.3.50 data): https://gi.nanoka.cc/gcg/1614 and https://gi.nanoka.cc/gcg/216141
  (JSON: `https://static.nanoka.cc/gi/7.3.50/en/gcg/1614.json`, `216141.json`)
- genshin-builds: https://genshin-builds.com/en/tcg/card/linnea and `/card/master_adventurer`
- BitTopup Wiki: https://wiki.bittopup.com/genshin/tcg/1614 and `/216141`
- Project Amber (Chinese names): https://gi.yatta.moe/chs/gcg/1614/linnea

> Full card list is in `md/character-cards.md` (Linnea) and `md/talent-cards.md`
> (Master Adventurer); this file adds the Lumi / capybara token details.

---

## Character Card — Linnea

| Field | Value |
|---|---|
| Name | Linnea · 莉奈娅 |
| Element / Weapon / Faction | Geo · Bow · Nod-Krai |
| HP / Energy | **11** / **2** |
| Type | Character Card |
| Talent card | Master Adventurer |

### Skills

#### 1. Capture Protocol — 捕获方案
- **Type:** Normal Attack
- **Cost:** 1 Geo + 2 Unaligned Element
- **Effect:** Deals **2 Physical DMG**.

#### 2. Countermeasure: Lumi's Battle Cry! — 对策·露米呀吼吼！
- **Type:** Elemental Skill
- **Cost:** 2 Geo
- **Effect:** Create **Lumi Unleashes an Impressive Strike!** in your Hand. If
  **Lumi Unleashes an Impressive Strike!** is already in your Hand, convert 1
  random **Lumi Unleashes an Impressive Strike!** into **Lumi Unleashes a
  Super-duper Impressive Strike!** instead.

#### 3. Memo: Survival Guide in Extreme Conditions — 备忘·绝境生存指南
- **Type:** Elemental Burst
- **Cost:** 3 Geo + 2 Energy
- **Effect:** Deals **3 Geo DMG**. Heals all allied characters for **1 HP**.
  Creates 1 **Lumi Unleashes an Impressive Strike!** in your Hand.

#### 4. Moonsign Benediction: Habitat Survey — 月兆祝赐·栖地考察
- **Type:** Passive Skill
- **Effect:** (Passive) During this game, when your opponent is affected by the
  **Hydro Crystallize** reaction, it will be converted into the
  **Lunar-Crystallize** reaction instead. **After Summons on both sides enter
  the field:** You gain **Summon DMG Increase**. (Once per Round)
- **Lunar-Crystallize (月结晶):** This DMG +1, and create 1 *Moondrift Harmony*
  that can summon and enhance *Moondrift* and add it to your Hand.
- **Summon DMG Increase (召唤物伤害增加):** Deal +1 DMG the next time one of
  your summons deals damage. (Can stack, no stack limit.)

---

## Lumi Tokens (created by the Elemental Skill)

These are **Undiscoverable** cards (cannot be put in a deck), created by
*Countermeasure: Lumi's Battle Cry!*.

| Card | Chinese name | Effect |
|---|---|---|
| **Lumi Unleashes an Impressive Strike!** | 露米，以超厉害形态出击！ | Undiscoverable. Can only be used when **Lumi** is not on your side of the field. Summons 1 **Lumi: Super Power Form**. *(Lumi: Super Power Form: End Phase: Deals 2 Geo DMG. Usage(s): 1)* |
| **Lumi: Super Power Form** | 露米·超厉害形态 | Summon. **End Phase:** Deal 2 Geo DMG. **Usage(s): 1** |
| **Lumi Unleashes a Super-duper Impressive Strike!** | 露米，以究极厉害形态出击！ | Undiscoverable. Can only be used when **Lumi** is not on your side of the field. Deals **3 Geo DMG**. Summons **Lumi: Standard Power Form**. *(Lumi: Standard Power Form: End Phase: Deals 1 Geo DMG. Usage(s): 1)* |
| **Lumi: Standard Power Form** | 露米·普通厉害形态 | Summon. **End Phase:** Deal 1 Geo DMG. **Usage(s): 1** |

Note: in the TCG Lumi has two forms (Super Power Form and Standard Power Form);
the open-world "Ultimate Power Form" is not a separate card here.

---

## Talent Card — Master Adventurer

| Field | Value |
|---|---|
| Name | Master Adventurer · 大师级的冒险者 |
| Type | Equipment Card — Talent · Combat Action |
| Cost | **1 Geo + 1 Unaligned Element** |

### Effect

> **Combat Action:** When your active character is **Linnea**, equip this card.
> After **Linnea** equips this card, summon 1 **Rare-Colored Capybara** on the
> opposing side of the field, and immediately use **Capture Protocol** once.
>
> When there is **Linnea** on the field who has this card equipped: When your
> **Linnea** uses **Capture Protocol**, spend 2 fewer **Unaligned Element**
> (Once per Round). Additionally, after your **Linnea** uses **Capture
> Protocol**, reduces the **Usage(s)** of 1 random enemy Summon by 1, and create
> 1 card in your Hand based on the target Summon.
>
> - If the selected target is **Rare-Colored Capybara**, create **Silver
>   Capybara** in your Hand.
> - If the selected target is another Summon with at least 2 **Usage(s)**,
>   create **Friendly Companion** in your Hand.
> - If the selected target is another Summon with less than 2 **Usage(s)**,
>   create **Fierce Companion** in your Hand.
>
> (You must have Linnea in your deck to add this card to your deck.)

### Cards Created by the Talent Card

| Card | Chinese name | Effect |
|---|---|---|
| **Rare-Colored Capybara** | 颜色罕见的豚兽 | Enemy Summon. **End Phase:** Takes no action. **Usage(s): 2** |
| **Silver Capybara** | 银色豚兽 | Undiscoverable. Summons 1 Silver Capybara: **End Phase:** Heals your most injured character for 1 HP; **When your other Summon deals DMG:** This card gains 1 Ferocity; **When this card is discarded:** If its Usage(s) is 0, deals Physical DMG equal to this card's Ferocity. **Usage(s): 2** |
| **Friendly Companion** | 友善伙伴 | Undiscoverable. Cost: 1 elemental die (any). Select 1 Summon on your side and increase its Usage(s) by 1. This immediately triggers its End Phase effect. |
| **Fierce Companion** | 凶猛伙伴 | Undiscoverable. Cost: 1 elemental die (any). Summons 1 Fierce Companion: **End Phase:** Deals 2 Physical DMG, then trigger the End Phase effects of all friendly Summons other than this card. **Usage(s): 1** |

---

## PDF Notes

There is **no official HoYoverse PDF** with updated cards. Fan-made material
around is mostly:
- old printable fan projects on Miyoushe (86×59 mm format, not updated to Linnea);
- physical TCG rulebook/brochure PDFs (tesera.ru, not 7.3);
- Google Drive image collections of card art (not PDF).

`linnea.pdf` was generated from these updated 7.3.50 data for convenience.
