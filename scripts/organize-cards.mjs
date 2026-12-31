#!/usr/bin/env node
// Genera la knowledge base Markdown (solo inglese) in docs/card-reference/
// a partire da cards.json + nanoka-7.3.50-en.json.
//
// Uso: node scripts/organize-cards.mjs

import { mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "..");
const MD_DIR = join(ROOT, "docs", "card-reference");

const data = JSON.parse(await readFile(join(ROOT, "data", "cards.json"), "utf8"));
const cards = data.en;
const nanoka = JSON.parse(
  await readFile(join(ROOT, "data", "nanoka-7.3.50-en.json"), "utf8"),
);

// ---------------------------------------------------------------------------
// Text cleanup + resolution of Nanoka placeholders ($[K106], $[C...], ...)
// ---------------------------------------------------------------------------

function clean(input) {
  if (input === null || input === undefined) return "";
  let s = String(input);
  s = s.replace(/\\n/g, "\n");
  s = s.replace(/<br\s*\/?>/gi, "\n");
  s = s.replace(/<\/(p|div|li)>/gi, "\n");
  s = s.replace(/<[^>]*>/g, "");
  s = s.replace(/\{SPRITE_PRESET#\d+\}/g, "");
  s = s
    .replace(/&nbsp;/g, " ")
    .replace(/&quot;/g, '"')
    .replace(/&#39;|&apos;/g, "'")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&#(\d+);/g, (_, n) => String.fromCodePoint(Number(n)))
    .replace(/&amp;/g, "&");
  s = s.replace(/[ \t]+\n/g, "\n").replace(/\n{3,}/g, "\n\n");
  return s.trim();
}

const nameById = new Map();
for (const c of cards.characterCards) nameById.set(c._id, c.name);

const skillNames = new Map(); // "16141" -> "Capture Protocol"
for (const n of Object.values(nanoka.cards)) {
  if (n.type !== "Character" || !n.talent || typeof n.talent !== "object") continue;
  for (const [sid, val] of Object.entries(n.talent)) {
    if (val && typeof val === "object" && typeof val.name === "string") {
      if (!skillNames.has(sid)) skillNames.set(sid, clean(val.name));
    }
  }
}

const ELEMENT_NAMES = {
  GCG_ELEMENT_VOID: "Physical DMG",
  GCG_ELEMENT_PHYSIC: "Physical DMG",
  GCG_ELEMENT_CRYO: "Cryo DMG",
  GCG_ELEMENT_HYDRO: "Hydro DMG",
  GCG_ELEMENT_PYRO: "Pyro DMG",
  GCG_ELEMENT_ELECTRO: "Electro DMG",
  GCG_ELEMENT_ANEMO: "Anemo DMG",
  GCG_ELEMENT_GEO: "Geo DMG",
  GCG_ELEMENT_DENDRO: "Dendro DMG",
};

function lookupChild(child, key) {
  const low = key.toLowerCase();
  // $[A1614] -> character name (Nanoka sometimes resolves this to the card name)
  if (/^a\d+$/.test(low)) {
    const id = Number(low.slice(1));
    if (nameById.has(id)) return nameById.get(id);
  }
  // Nanoka uses single underscores in child keys (d_key_damage) but double in
  // placeholders (D__KEY__DAMAGE).
  const norm = low.replace(/__/g, "_");
  const candidates = [low, norm];
  const stripped = norm.replace(/_\d+$/, "");
  if (stripped !== norm) candidates.push(stripped);
  let v;
  for (const k of candidates) {
    if (child?.[k] !== undefined) {
      v = child[k];
      break;
    }
  }
  if (v !== undefined && v !== null) {
    if (typeof v === "number") return String(v);
    if (typeof v === "string") {
      if (ELEMENT_NAMES[v]) return ELEMENT_NAMES[v];
      // $[S16141] -> skill name from the global skill map
      if (/^s\d+$/.test(low)) {
        const sid = low.slice(1);
        if (skillNames.has(sid)) return skillNames.get(sid);
      }
      if (/^S\d+$/i.test(v) || /^s\d+$/.test(v)) {
        const sid = v.slice(1);
        if (skillNames.has(sid)) return skillNames.get(sid);
      }
      return v;
    }
    if (typeof v === "object") {
      if (typeof v.name === "string") return v.name;
      if (typeof v.desc === "string") return v.desc;
    }
  }
  if (/^s\d+$/.test(low)) {
    const sid = low.slice(1);
    if (skillNames.has(sid)) return skillNames.get(sid);
  }
  if (/^k\d+$/.test(low)) {
    const kid = low.slice(1);
    const kw = nanoka.keywords?.[kid];
    if (kw?.name) return kw.name;
  }
  if (/^c\d+$/.test(low)) {
    const cid = low.slice(1);
    const name = nanoka.cardIndex?.[cid];
    if (name) return name;
  }
  return null;
}

function resolveNanoka(text, child) {
  if (!text) return "";
  let out = String(text);
  for (let pass = 0; pass < 12; pass++) {
    let changed = false;
    out = out.replace(/\$\[([A-Za-z0-9_|]+)\]/g, (match, rawKey) => {
      const key = rawKey.split("|")[0];
      const val = lookupChild(child, key);
      if (val === null || val === undefined || val === match) return match;
      changed = true;
      return String(val);
    });
    if (!changed) break;
  }
  return clean(out);
}

// Resolved skill descriptions for characters, keyed by "id:skillName".
const resolvedCharSkills = new Map();
const resolvedActionEffects = new Map();

for (const c of cards.characterCards) {
  const n = nanoka.cards[c._id];
  if (!n || !n.talent || typeof n.talent !== "object") continue;
  const byName = new Map();
  const byIndex = [];
  for (const val of Object.values(n.talent)) {
    if (!val || typeof val !== "object" || !val.desc) continue;
    const resolved = resolveNanoka(val.desc, val.child || {});
    byName.set(clean(val.name), resolved);
    byIndex.push(resolved);
  }
  c.skills.forEach((skill, idx) => {
    const resolved = byName.get(clean(skill.name)) ?? byIndex[idx];
    if (resolved) resolvedCharSkills.set(`${c._id}:${skill.name}`, resolved);
  });
}

for (const c of cards.actionCards) {
  const n = nanoka.cards[c._id];
  if (!n || !n.talent) continue;
  let resolved = "";
  if (typeof n.talent === "object" && !Array.isArray(n.talent)) {
    if (typeof n.talent.desc === "string") {
      resolved = resolveNanoka(n.talent.desc, n.talent.child || {});
    } else {
      // Some action cards store a map of skill entries; take the longest text.
      const texts = Object.values(n.talent)
        .filter((v) => v && typeof v === "object" && typeof v.desc === "string")
        .map((v) => resolveNanoka(v.desc, v.child || {}));
      resolved = texts.sort((a, b) => b.length - a.length)[0] || "";
    }
  }
  if (resolved) resolvedActionEffects.set(c._id, resolved);
}

let unresolved = 0;
for (const c of cards.actionCards) {
  const eff = resolvedActionEffects.get(c._id) ?? clean(c.skills?.[0]?.desc || c.in_play_description);
  if (eff.includes("$[") || eff.includes("?")) unresolved++;
}

// ---------------------------------------------------------------------------
// Formatting helpers
// ---------------------------------------------------------------------------

function formatCost(points) {
  if (!Array.isArray(points) || points.length === 0) return "None";
  const parts = points
    .filter((p) => p && p.count > 0)
    .map((p) => `${p.count} ${p.type || p.id}`);
  return parts.length ? parts.join(" + ") : "None";
}

function actionEffect(c) {
  return (
    resolvedActionEffects.get(c._id) ||
    clean(c.skills?.[0]?.desc || c.in_play_description || "")
  );
}

function charSkillEffect(c, skill) {
  return (
    resolvedCharSkills.get(`${c._id}:${skill.name}`) ||
    clean(skill.desc || "")
  );
}

function oneLine(s) {
  return s.replace(/\n+/g, " ").replace(/\s{2,}/g, " ").trim();
}

function cardTypeLabel(c, category) {
  const attrs = c.attributes || {};
  if (category === "characterCards") return "Character Card";
  if (category === "enemyCards") return "Monster / Enemy Character Card";
  const base = attrs.card_type || "Action Card";
  return base;
}

// ---------------------------------------------------------------------------
// Card classification
// ---------------------------------------------------------------------------

function classifyAction(c) {
  const attrs = c.attributes || {};
  const ts = new Set(attrs.tags || []);
  if (attrs.card_type === "Equipment Card") {
    if (ts.has("Weapon")) return "weapon";
    if (ts.has("Artifact")) return "artifact";
    if (ts.has("Talent")) return "talent";
    if (ts.has("Technique")) return "technique";
    return "equipment-other";
  }
  if (attrs.card_type === "Support Card") {
    if (ts.has("Companion")) return "companion";
    if (ts.has("Location")) return "location";
    if (ts.has("Item")) return "item";
    if (ts.has("Elemental Transfiguration")) return "elemental-transfiguration";
    return "support-other";
  }
  if (attrs.card_type === "Event Card") {
    if (ts.has("Arcane Legend")) return "arcane-legend";
    if (ts.has("Elemental Resonance")) return "elemental-resonance";
    if (ts.has("Food")) return "food";
    if (ts.has("Simulanka")) return "simulanka";
    if (ts.has("Talent")) return "event-talent";
    return "event-normal";
  }
  return "other";
}

const CATEGORIES = {
  weapon: { title: "Weapon Cards", group: "equipment", file: "weapon-cards.md" },
  artifact: { title: "Artifact Cards", group: "equipment", file: "artifact-cards.md" },
  talent: { title: "Talent Cards", group: "equipment", file: "talent-cards.md" },
  technique: { title: "Technique Cards", group: "equipment", file: "technique-cards.md" },
  companion: { title: "Companion Cards", group: "support", file: "companion-cards.md" },
  location: { title: "Location Cards", group: "support", file: "location-cards.md" },
  item: { title: "Item Cards", group: "support", file: "item-cards.md" },
  "elemental-transfiguration": {
    title: "Elemental Transfiguration Cards",
    group: "support",
    file: "elemental-transfiguration-cards.md",
  },
  "event-normal": {
    title: "Standard Event Cards",
    group: "event",
    file: "standard-event-cards.md",
  },
  food: { title: "Food Cards", group: "event", file: "food-cards.md" },
  "elemental-resonance": {
    title: "Elemental Resonance Cards",
    group: "event",
    file: "elemental-resonance-cards.md",
  },
  simulanka: { title: "Simulanka Cards", group: "event", file: "simulanka-cards.md" },
  "event-talent": {
    title: "Special Talent Event Cards (Undiscoverable)",
    group: "event",
    file: "special-event-talent-cards.md",
  },
  "arcane-legend": {
    title: "Arcane Legend Cards",
    group: "event",
    file: "arcane-legend-cards.md",
  },
};

const GROUPS = {
  equipment: {
    title: "Equipment Cards",
    file: "equipment-cards.md",
    cats: ["weapon", "artifact", "talent", "technique"],
  },
  support: {
    title: "Support Cards",
    file: "support-cards.md",
    cats: ["companion", "location", "item", "elemental-transfiguration"],
  },
  event: {
    title: "Event Cards",
    file: "event-cards.md",
    cats: [
      "event-normal",
      "food",
      "elemental-resonance",
      "simulanka",
      "event-talent",
      "arcane-legend",
    ],
  },
};

// ---------------------------------------------------------------------------
// Card renderers
// ---------------------------------------------------------------------------

function renderActionCard(c, category) {
  const attrs = c.attributes || {};
  const lines = [];
  lines.push(`### ${c.name}`);
  const meta = [
    `**Type:** ${cardTypeLabel(c, "actionCards")}`,
    `**Category:** ${CATEGORIES[category]?.title.replace(/ Cards$/, "") || category}`,
    `**Tags:** ${(attrs.tags || []).join(", ") || "None"}`,
  ];
  lines.push(meta.join(" · "));
  lines.push(`**Cost:** ${formatCost(attrs.energy)}`);
  lines.push(`**Effect:** ${actionEffect(c)}`);
  return lines.join("\n");
}

function renderCharacterCard(c, kind) {
  const attrs = c.attributes || {};
  const lines = [];
  lines.push(`### ${c.name}`);
  const meta = [
    `**Type:** ${cardTypeLabel(c, kind)}`,
    `**Element:** ${attrs.element || "—"}`,
    `**Weapon:** ${attrs.weapon || "—"}`,
    `**Faction:** ${(attrs.faction || []).join(", ") || "—"}`,
    `**HP:** ${attrs.hp ?? "—"}`,
    `**Energy:** ${attrs.energy ?? "—"}`,
  ];
  lines.push(meta.join(" · "));
  if (attrs.talent_card && typeof attrs.talent_card === "object") {
    const tc = attrs.talent_card;
    lines.push(`**Talent card:** ${tc.name}`);
  }
  lines.push("**Skills:**");
  for (const skill of c.skills || []) {
    const tags = (skill.skillTag || []).join(" / ") || "Passive";
    const cost = formatCost(skill.points);
    const effect = oneLine(charSkillEffect(c, skill));
    lines.push(`- **${skill.name}** (${tags} · Cost: ${cost}) — ${effect}`);
  }
  return lines.join("\n");
}

function fileHeader(title, subtitle, intro) {
  return [
    `# ${title}`,
    "",
    `> ${subtitle}`,
    ">",
    `> Source: genshin-builds.com/en/tcg (\`dvaJi/genshin-data\`, 7.3) + resolved values from nanoka.cc (7.3.50). Flavor text omitted.`,
    "> [Back to index](index.md)",
    "",
    intro ? intro + "\n" : "",
  ]
    .join("\n")
    .trimEnd();
}

// ---------------------------------------------------------------------------
// Build collections
// ---------------------------------------------------------------------------

const byCategory = new Map();
for (const key of Object.keys(CATEGORIES)) byCategory.set(key, []);
const otherActions = [];
for (const c of cards.actionCards) {
  const cat = classifyAction(c);
  if (byCategory.has(cat)) byCategory.get(cat).push(c);
  else otherActions.push(c);
}
for (const list of byCategory.values()) list.sort((a, b) => a._id - b._id);
otherActions.sort((a, b) => a._id - b._id);

const characters = [...cards.characterCards].sort((a, b) => a._id - b._id);

// card id -> file link for the master index
const cardFileLink = new Map();
for (const c of characters) cardFileLink.set(c._id, { file: "character-cards.md", type: "Character" });
for (const [cat, list] of byCategory) {
  for (const c of list) {
    cardFileLink.set(c._id, {
      file: CATEGORIES[cat].file,
      type: CATEGORIES[cat].title.replace(/ Cards$/, ""),
    });
  }
}

await rm(MD_DIR, { recursive: true, force: true });
await mkdir(MD_DIR, { recursive: true });

// 1) Character cards
{
  const parts = [
    fileHeader(
      "Character Cards (Player Cards)",
      `Genius Invokation TCG · ${characters.length} playable character cards · sorted by ID.`,
      "All playable character cards with stats, costs, skills and flavor text.",
    ),
    "",
  ];
  for (const c of characters) parts.push(renderCharacterCard(c, "characterCards"), "");
  await writeFile(join(MD_DIR, "character-cards.md"), parts.join("\n"));
}

// 2) Individual action subtype files
for (const [cat, info] of Object.entries(CATEGORIES)) {
  const list = byCategory.get(cat) || [];
  const parts = [
    fileHeader(
      info.title,
      `Genius Invokation TCG · ${list.length} cards · sorted by ID.`,
      `Filter: ${info.title}. Part of the ${GROUPS[info.group].title} group.`,
    ),
    "",
  ];
  for (const c of list) parts.push(renderActionCard(c, cat), "");
  await writeFile(join(MD_DIR, info.file), parts.join("\n"));
}

// 4) Combined group files (equipment / support / event)
for (const [groupKey, group] of Object.entries(GROUPS)) {
  const total = group.cats.reduce((n, cat) => n + (byCategory.get(cat)?.length || 0), 0);
  const parts = [
    fileHeader(
      group.title,
      `Genius Invokation TCG · ${total} cards total · grouped by subtype, then sorted by ID.`,
      "Combined list: " +
        group.cats
          .map((cat) => `${CATEGORIES[cat].title} (${byCategory.get(cat).length})`)
          .join(", ") +
        ".",
    ),
    "",
  ];
  for (const cat of group.cats) {
    const list = byCategory.get(cat) || [];
    parts.push(`## ${CATEGORIES[cat].title} (${list.length})`, "");
    parts.push(`[Standalone file](${CATEGORIES[cat].file})`, "");
    for (const c of list) parts.push(renderActionCard(c, cat), "");
  }
  await writeFile(join(MD_DIR, group.file), parts.join("\n"));
}

// 5) Master index (alphabetical by name)
{
  const rows = [
    ...characters.map((c) => ({ c, kind: "Character" })),
    ...cards.actionCards.map((c) => {
      const cat = classifyAction(c);
      return { c, kind: CATEGORIES[cat]?.title.replace(/ Cards$/, "") || cat };
    }),
  ].sort((a, b) => a.c.name.localeCompare(b.c.name, "en", { sensitivity: "base" }));

  const lines = [
    "# Card Index",
    "",
    `Alphabetical index of all **${rows.length}** cards in the dataset.`,
    "",
    "| Card | Type | File |",
    "|---|---|---|",
  ];
  for (const { c, kind } of rows) {
    const info = cardFileLink.get(c._id);
    lines.push(
      `| ${c.name.replace(/\|/g, "\\|")} | ${kind} | [${info.file}](${info.file}) |`,
    );
  }
  await writeFile(join(MD_DIR, "card-index.md"), lines.join("\n") + "\n");
}

// 6) Index / README of the md folder
{
  const content = `# Genius Invokation TCG — Markdown Knowledge Base

English-only reference generated from \`../cards.json\` (genshin-builds /
\`dvaJi/genshin-data\`, game version 7.3) with numeric values resolved from
Nanoka CC 7.3.50 (\`../nanoka-7.3.50-en.json\`).

Regenerate with:

\`\`\`bash
node genshin-tcg/organize-cards.mjs
\`\`\`

## Files

| File | Cards | Notes |
|---|---:|---|
| [character-cards.md](character-cards.md) | ${characters.length} | Playable character cards (player cards) |
| [equipment-cards.md](equipment-cards.md) | ${GROUPS.equipment.cats.reduce((n, c) => n + byCategory.get(c).length, 0)} | All equipment cards (weapon + artifact + talent + technique) |
| [support-cards.md](support-cards.md) | ${GROUPS.support.cats.reduce((n, c) => n + byCategory.get(c).length, 0)} | All support cards (companion + location + item + elemental transfiguration) |
| [event-cards.md](event-cards.md) | ${GROUPS.event.cats.reduce((n, c) => n + byCategory.get(c).length, 0)} | All event cards (standard + food + resonance + simulanka + special + arcane legend) |
| [arcane-legend-cards.md](arcane-legend-cards.md) | ${byCategory.get("arcane-legend").length} | Arcane Legend cards (event subtype, Arcane Edict cost) |
| [card-index.md](card-index.md) | ${cardFileLink.size} | Alphabetical index: name, type, file |
| [../rules.md](../rules.md) | — | **Game rules reference** (deckbuilding, phases, special card rules) |
| [../linnea.md](../linnea.md) | — | Linnea, Lumi tokens and Master Adventurer (resolved 7.3.50) |

### Subtype files

| Subtype | Cards | File |
|---|---:|---|
${Object.entries(CATEGORIES)
  .map(([cat, info]) => `| ${info.title} | ${byCategory.get(cat).length} | [${info.file}](${info.file}) |`)
  .join("\n")}

## Conventions

- Costs are written as \`N Type + M Type\` (e.g. \`1 Geo + 2 Unaligned Element\`).
- \`Matching Element\` = dice must match each other; \`Unaligned Element\` = any die;
  \`Arcane Edict\` = Arcane Legend cost.
- Effects are resolved from Nanoka placeholders (e.g. \`$[D__KEY__DAMAGE]\` -> number).
- Flavor text, card titles, IDs, Share IDs, sources, character origin info and monster/enemy cards are intentionally excluded.
- Extra resolved info for Linnea, her Lumi tokens and talent card:
  [../linnea.md](../linnea.md).

## Quick lookup (ripgrep)

\`\`\`bash
rg -n "Lumi" genshin-tcg/md                          # search text
rg -n "^### .*Linnea|^### .*Master Adventurer" genshin-tcg/md
rg -n "Arcane Legend" docs/card-reference/arcane-legend-cards.md
\`\`\`
`;
  await writeFile(join(MD_DIR, "index.md"), content);
}

console.log("Generated md files in", MD_DIR);
console.log("Cards:", {
  characters: characters.length,
  actionCards: cards.actionCards.length,
  otherActions: otherActions.length,
  unresolvedActionEffects: unresolved,
});
