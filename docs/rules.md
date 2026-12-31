# Genius Invokation TCG — Rules Reference

Rules notes for Genshin Impact's Genius Invokation TCG, kept in English and
written for quick consultation while building decks or analyzing cards (patch
7.3 era).

Sources:
- Genshin Impact Wiki (Fandom) — *Genius Invokation TCG/Rules*
  https://genshin-impact.fandom.com/wiki/Genius_Invokation_TCG/Rules
- HoYoWiki — *Genius Invokation TCG* (in-game rulebook summary)
  https://wiki.hoyolab.com/pc/genshin/entry/8270
- Bilibili Game Wiki — *七圣召唤* (Chinese rules summary)
  https://wiki.biligame.com/ys/%E4%B8%83%E5%9C%A3%E5%8F%AC%E5%94%A4
- Fandom card pages (Arcane Legend / Elemental Transfiguration / Food rules)

> Card-specific effects always override the general summary.

---

## 1. Core objective

- Each player brings **3 Character Cards** and a **30-card Action Deck**.
- Characters fight using their skills; equip Action Cards and use events to
  support them.
- Defeat all of your opponent's Character Cards to win.
- A match lasts at most **15 rounds**; if nobody has won by then, the game ends
  automatically (both players concede / draw).

## 2. Deck building

- **3 Character Cards** + **30 Action Cards** (valid deck requirement).
- Each Action Card: **max 2 copies** per card, except:
  - **Arcane Legend**: **max 1 copy of each Arcane Legend card** (you may
    include different Arcane Legend cards, one copy each).
  - **Elemental Transfiguration**: **max 1 copy of each Elemental Transfiguration card** (2 copies are illegal).
- **Talent cards** (Equipment or Event): the corresponding Character Card must
  be in the deck.
- **Elemental Resonance cards**: deck must contain at least **2 Character
  Cards of the specified element**.
- **Event cards with a nation/region requirement** (cards such as Simulanka
  cards): deck must contain at least **2 characters from that nation/region**
  when the card requires it.
- **Food / Technique / other subtypes**: normal 2-copy limit unless stated.
- Deck share codes can be used to import/export decks.

### Special rules to remember

#### Arcane Legend cards

- Each player can **play only 1 Arcane Legend card during the entire match**.
- Arcane Legend cards are **always in your starting hand**.
  - If your deck has **5 Arcane Legend cards**, your 5-card starting hand will
    consist of those 5 Arcane Legend cards.
  - If a deck somehow contains more Arcane Legend cards than the starting hand
    size, **random Arcane Legend cards** appear in the starting hand.
- Cost type shown as **Arcane Edict** (see `md/arcane-legend-cards.md`).

#### Elemental Transfiguration cards

- A **Support Card** subtype (see `md/elemental-transfiguration-cards.md`).
- Can only be used/activated when your team has **characters of the two
  required element types and no characters of any other element**.
  - Example: **Elemental Transfiguration: Superconduct Blessing** requires
    Cryo + Electro: at least 1 Cryo character and 1 Electro character, and
    **no** characters of any other element.
  - If a team has Cryo + Electro + another element, the card does not activate.
- Card rule: **Roll Phase** — always roll 2 dice of each of the two required
  elements.
- When the **Action Phase starts**, if the team matches the two elements and no
  other elements: take this card into your hand, then discard it and play it
  onto the field, then convert 4 dice to those elemental types.
- After the required reaction is triggered: discard this card and choose one of
  its two blessing follow-up cards to add to your hand.

#### Food cards

- Playing a Food Event Card makes the target character **Satiated**.
- A Satiated character cannot be targeted by other Food cards and is not
  affected by them; Satiated is removed at the end of the Round or when the
  character is defeated.
- For Food cards with a **Revival** effect: after one is played, no other
  Revival Food card can be played during that Round.

#### Technique cards

- A Technique can be used only when the active character has the matching
  Technique card equipped.
- Using a Technique is a **Combat Action**.
- Using a Technique is **not** using a Skill: it cannot trigger "after using a
  Skill" / "after character triggers reaction" effects, and its damage is not
  considered damage dealt by the character.
- If the character cannot use Skills (Frozen, Petrification, Stun, etc.),
  they also cannot use Techniques.

---

## 3. Game flow

### Preparation

1. Both players draw **5 Action Cards** to form their starting hand.
   Arcane Legend cards are guaranteed to be drawn (if more than 5, random ones
   fill the hand).
2. Each player gets **one mulligan**: put any number of cards (0–5) back into
   the Draw Pile and draw the same number.
3. Both players secretly choose **1 active Character Card**; revealed at the
   same time. Round 1 begins.

### Round structure

Each round has three phases:

1. **Roll Phase**
2. **Action Phase**
3. **End Phase**

#### Roll Phase

- Roll **8 Elemental Dice**: Cryo, Hydro, Pyro, Electro, Anemo, Geo, Dendro,
  or **Omni** (counts as any element).
- You get **one reroll**: choose any number of dice to reroll.
- Maximum dice held at once: **16**; no more can be gained beyond that.

#### Action Phase

Players alternate actions starting from the first player.

Available actions:

- **Use Skill** — pay the active character's skill cost and use it.
- **Switch Characters** — pay **1 Elemental Die of any type** to switch the
  active character.
- **Play Card** — pay the card's cost and play a card from your Hand.
- **Elemental Tuning** — discard 1 card from Hand; change 1 Elemental Die to
  the Elemental Type of your active character.
- **Declare Round End** — end your actions for this round.

Action types:

- **Combat Action**: after it resolves, the turn passes to the opponent.
  - Skills, switching characters, playing most Talent cards, and declaring
    Round End are Combat Actions.
  - Some Action Cards have the **Combat Action** tag: playing them counts as a
    Combat Action, not a Fast Action.
- **Fast Action**: after it resolves, you may continue taking actions.
  - Playing most Action Cards and Elemental Tuning are Fast Actions.

Important:

- The **first player to declare Round End** becomes the **first player of the
  next Round** and their End Phase effects resolve first.
- Remaining Elemental Dice **do not carry over** to the next round.

#### End Phase

1. Starting from the first player, resolve all effects triggered by "End Phase"
   (summons, supports, statuses, etc.).
2. Both players draw **2 cards** from their Draw Pile.
3. Start the next round (Roll Phase).

---

## 4. Card types

### Character Cards

- Each has: **HP**, **Energy** requirement, **Normal Attack**, **Elemental
  Skill(s)**, **Elemental Burst**, and optionally **Passive Skill(s)**.
- **Normal Attack**: typically 0–1 matching die + 2 unaligned dice; every
  character has one.
- **Elemental Skill**: typically 3 (sometimes 5) matching dice; 0–2 per
  character.
- **Elemental Burst**: typically 3–4 matching dice + 2–3 Energy; every
  character has one.
- **Energy**: using a Normal Attack or Elemental Skill gains **1 Energy** for
  that character (unless an effect states otherwise). When Energy is full, the
  Elemental Burst can be used.
- Equipment limits per character: at most **1 Weapon** and **1 Artifact**;
  any number of other equipment types (Talents, etc., per card rules).
- Statuses can be **Character Statuses** (stay on that character) or **Team
  Combat Statuses** (move with the active character when switching).

### Action Cards

Three main categories:

1. **Equipment Card**
   - **Weapon** — matches weapon type (Sword, Claymore, Polearm, Bow,
     Catalyst); one Weapon per character.
   - **Artifact** — one Artifact per character unless stated otherwise.
   - **Talent** — usually requires the matching Character Card in the deck;
     some are Event Cards instead of Equipment Cards.
   - **Technique** — grants a Technique usable by the active character.
2. **Support Card**
   - **Companion**, **Location**, **Item** — placed in the Support Zone.
   - **Elemental Transfiguration** — special support with the strict team
     element requirement described above.
3. **Event Card**
   - Standard events, **Food**, **Elemental Resonance**, **Arcane Legend**,
     special Talent events, region cards (Simulanka).

### Costs

- **Matching Element** — pay the listed number of Elemental Dice of the same
  type. Omni dice count as any type.
- **Unaligned Element** — pay the listed number of Elemental Dice of any type.
- **Arcane Edict** — cost used by Arcane Legend cards.
- Some cards also require **Energy** (character bursts / certain Talent cards).

### Zones & limits

| Zone | Limit / rule |
|---|---|
| Character Zone | 3 Character Cards |
| Active Character | 1; only the active character can use Skills |
| Summons Zone | max 4 summons per player |
| Support Zone | max 4 support cards per player |
| Hand | max 10 cards; excess drawn cards are discarded |
| Draw Pile | 30 Action Cards (after removing Character Cards) |
| Elemental Dice | max 16 at once |

---

## 5. Elemental application and reactions

- **Cryo, Hydro, Pyro, Electro, Dendro DMG** applies the corresponding element
  to the target.
- **Anemo and Geo DMG do not apply elements**.
- If the target already has an element applied:
  - Dealing a reacting type of Elemental DMG triggers the reaction and clears
    the involved auras.
  - Applying an element via a non-damage effect can also trigger a reaction;
    damage-dealing/increasing parts of that reaction are ignored.

### Standard reactions

| Reaction | Elements | Effect |
|---|---|---|
| **Crystallize** | Geo + Cryo/Hydro/Pyro/Electro | DMG +1 for this instance; active character gains 1 Shield point (stacks, max 2) |
| **Swirl** | Anemo + Cryo/Hydro/Pyro/Electro | Deals 1 DMG of the involved non-Anemo element to all opposing characters except the target |
| **Frozen** | Cryo + Hydro | DMG +1; target cannot act this round (removed early if target takes Physical or Pyro DMG, which then deals +2 DMG) |
| **Melt** | Cryo + Pyro | DMG +2 |
| **Superconduct** | Cryo + Electro | DMG +1; deals 1 Piercing DMG to all opposing characters except the target |
| **Electro-Charged** | Hydro + Electro | DMG +1; deals 1 Piercing DMG to all opposing characters except the target |
| **Overloaded** | Pyro + Electro | DMG +2; target is forcibly switched to the next character |
| **Quicken** | Electro + Dendro | DMG +1; creates Catalyzing Field (+1 DMG to the next 2 instances of Dendro/Electro DMG) |
| **Burning** | Pyro + Dendro | DMG +1; creates Burning Flame (End Phase: 1 Pyro DMG, max 2 stacks) |
| **Bloom** | Hydro + Dendro | DMG +1; creates Dendro Core (+2 DMG to the next Pyro/Electro DMG instance) |
| **Vaporize** | Hydro + Pyro | DMG +2 |

> Newer **Lunar-*** reactions (e.g. Lunar-Crystallize, Lunar-Charged,
> Lunar-Bloom) are card/mechanic-specific (Moonsign, Nod-Krai); read the exact
> card text.

---

## 6. Special terms & resolution rules

- **Shield**: absorbs DMG before HP; some effects cap Shield stacks (e.g.
  Crystallize max 2).
- **Piercing DMG**: no element; cannot be increased by bonuses; ignores
  Shields/DMG immunity.
- **Usage(s)**: each trigger consumes 1; when 0, the card/effect is discarded.
- **Duration (Rounds)**: decreases by 1 at each End Phase; discarded at 0.
- **Defeated**: HP reaches 0; after the current skill/effect resolves, the
  character is defeated, equipment/statuses are discarded and Energy is
  cleared.
- **Will not be defeated**: if an effect prevents defeat at 0 HP and heals,
  the character is not considered defeated (equipment/statuses/Energy stay).
- **Satiated**: Food restriction (see Food cards above).
- **Resolution order** when multiple effects trigger at the same time:
  1. Current player's effects resolve before the opponent's.
  2. Within one player: **Character Cards → Character Equipment & Statuses →
     Team Combat Status → Summons → Support Cards**.
  3. Same type: resolve in the order they entered the field.
- **Elemental Tuning**: discard 1 card from Hand to convert 1 die into the
  active character's element; it is a Fast Action.

---

## 7. Quick checklist (things easy to forget)

- [ ] Deck = 3 characters + 30 action cards; max 2 copies each, **1 copy per
      Arcane Legend** card and **1 copy per Elemental Transfiguration** card.
- [ ] **Arcane Legend**: max **1 played per match**; all are in your starting
      hand (5 Arcane Legends → 5-card opening hand).
- [ ] **Elemental Transfiguration**: requires **exactly** its two elements and
      **no other elements** on the team (e.g. Superconduct = Cryo + Electro
      only, at least 1 of each).
- [ ] Elemental Resonance requires at least 2 characters of that element in
      the deck.
- [ ] Energy is gained by Normal Attack / Elemental Skill; Burst needs full
      Energy.
- [ ] Switching characters costs 1 die; first to declare Round End goes first
      next round.
- [ ] Hand limit 10, Dice limit 16, Summons max 4, Supports max 4.
- [ ] Dice do not carry between rounds; Elemental Tuning is a Fast Action.
