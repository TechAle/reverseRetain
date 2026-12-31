#!/usr/bin/env node
// Build compact simulator card data + preset decks from local genshin-tcg files.
import { readFile, writeFile, readdir } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, '..');
const cardsRaw = JSON.parse(await readFile(join(ROOT, 'data', 'cards.json'), 'utf8'));
const nanoka = JSON.parse(await readFile(join(ROOT, 'data', 'nanoka-7.3.50-en.json'), 'utf8'));
const en = cardsRaw.en;
const allCards = [...en.characterCards, ...en.actionCards];

// Parse cleaned markdown sheets for readable effect texts and skills.
const mdInfo = {};
const mdDir = join(ROOT, 'docs', 'card-reference');
for (const f of await readdir(mdDir)) {
  if (!f.endsWith('.md') || f === 'index.md' || f === 'card-index.md') continue;
  const text = await readFile(join(mdDir, f), 'utf8');
  for (const block of text.split(/\n### /).slice(1)) {
    const lines = block.split('\n');
    const name = lines[0].trim();
    const info = { file: f, lines };
    const typeLine = lines.find((l) => l.startsWith('**Type:**'));
    const costLine = lines.find((l) => l.startsWith('**Cost:**'));
    const effectIdx = lines.findIndex((l) => l.startsWith('**Effect:**'));
    const skillStart = lines.findIndex((l) => l.startsWith('**Skills:**'));
    if (typeLine) info.typeLine = typeLine.replace(/\*\*/g, '');
    if (costLine) info.costLine = costLine.replace(/\*\*/g, '');
    if (effectIdx >= 0) {
      const effLines = [];
      for (let j = effectIdx; j < lines.length; j++) {
        if (j > effectIdx && (lines[j].startsWith('## ') || lines[j].startsWith('[Standalone') || lines[j].startsWith('# '))) break;
        effLines.push(lines[j]);
      }
      info.effect = effLines.join(' ').replace(/^\*\*Effect:\*\*\s*/, '').replace(/\*\*/g, '').trim();
    }
    if (skillStart >= 0) {
      info.skills = lines.slice(skillStart + 1).filter((l) => l.startsWith('- ')).map((l) => {
        const m = l.match(/^- \*\*(.+?)\*\* \((.+?)\) — (.*)$/);
        return m ? { name: m[1], meta: m[2], effect: m[3] } : { name: l.slice(2).slice(0, 60), meta: '', effect: l };
      });
    }
    if (!mdInfo[name] || (info.skills && !mdInfo[name].skills) || (info.effect && !mdInfo[name].effect)) mdInfo[name] = info;
  }
}

function stripMarkup(s) {
  return String(s || '')
    .replace(/<color=#[0-9A-Fa-f]+>/g, '').replace(/<\/color>/g, '')
    .replace(/\{SPRITE_PRESET#\d+\}/g, '')
    .replace(/\\n/g, '\n')
    .replace(/\$\[K(\d+)\]/g, (_, id) => (nanoka.keywords?.[id]?.name || `[K${id}]`).replace(/<[^>]+>/g, ''))
    .replace(/\$\[A(\d+)\]/g, (_, id) => (nanoka.cards?.[id]?.name || nanoka.cardIndex?.[id] || `[A${id}]`))
    .replace(/\$\[C(\d+)\]/g, (_, id) => (nanoka.cardIndex?.[id] || nanoka.cards?.[id]?.name || `[C${id}]`))
    .replace(/\$\[S(\d+)\]/g, (_, id) => `[Skill ${id}]`)
    .replace(/\$\[(D|P)__KEY__[A-Z_]+\]/g, '')
    .replace(/\$\{SPRITE_PRESET#\d+\}/g, '')
    .replace(/\s+/g, ' ').trim();
}

function parseNanokaActionCost(c) {
  const out = [];
  for (const part of (c.cost || [])) {
    if (!part || !part.cost_type || !part.count) continue;
    const raw = part.cost_type.replace('GCG_COST_DICE_', '').replace('GCG_COST_', '').toLowerCase();
    let type = raw;
    if (raw === 'void' || raw === 'unaligned') type = 'unaligned';
    else if (raw === 'same' || raw === 'matching') type = 'same';
    else if (raw === 'legend' || raw === 'arcane') type = 'arcane';
    else if (raw === 'energy') type = 'energy';
    out.push({ type, count: part.count });
  }
  return out;
}
function parseSkillCost(cost) {
  const out = [];
  for (const [k, v] of Object.entries(cost || {})) {
    if (!v) continue;
    if (k === 'gcg_cost_energy') out.push({ type: 'energy', count: v });
    else if (k === 'gcg_cost_dice_void') out.push({ type: 'unaligned', count: v });
    else if (k.startsWith('gcg_cost_dice_')) out.push({ type: k.replace('gcg_cost_dice_', ''), count: v });
    else if (k === 'gcg_cost_special_energy') out.push({ type: 'special_energy', count: v });
  }
  return out;
}
const ELEMENTS = ['Cryo','Hydro','Pyro','Electro','Anemo','Geo','Dendro'];

const cards = {};
for (const c of allCards) {
  const n = nanoka.cards[String(c._id)] || {};
  const info = mdInfo[c.name] || {};
  const isChar = en.characterCards.includes(c);
  const tags = n.tag || c.attributes?.tags || [];
  let skills = [];
  if (isChar) {
    if (info.skills?.length) {
      skills = info.skills.map((s) => {
        const metaParts = s.meta.split(' · ');
        const type = metaParts[0] || '';
        const costText = (metaParts.find((p) => p.startsWith('Cost:')) || '').replace('Cost:', '').trim();
        let cost = [];
        // try nanoka skill by name for structured cost
        const nSkills = n.talent && !n.talent.name ? Object.values(n.talent) : {};
        const ns = Object.values(nSkills).find((x) => x && x.name === s.name);
        if (ns && ns.cost) cost = parseSkillCost(ns.cost);
        if (!cost.length) {
          if (/None|—/i.test(costText)) cost = [];
          else {
            for (const m of costText.matchAll(/(\d+)\s*(Cryo|Hydro|Pyro|Electro|Anemo|Geo|Dendro|Unaligned Element|Energy)/gi)) {
              const t = m[2].toLowerCase().startsWith('unaligned') ? 'unaligned' : m[2].toLowerCase();
              cost.push({ type: t, count: Number(m[1]) });
            }
          }
        }
        return { name: s.name, type, costText, cost, effect: s.effect };
      });
    } else if (n.talent && !n.talent.name) {
      skills = Object.values(n.talent).filter(Boolean).map((s) => ({
        name: s.name, type: s.tag || '', costText: '', cost: parseSkillCost(s.cost || {}), effect: stripMarkup(s.desc),
      }));
    }
  }
  const element = isChar ? (tags.find((t) => ELEMENTS.includes(t)) || n.tag?.find((t) => ELEMENTS.includes(t)) || '') : '';
  const weapon = isChar ? (tags.find((t) => ['Sword','Claymore','Polearm','Bow','Catalyst','Other Weapons'].includes(t)) || '') : '';
  const faction = isChar ? tags.filter((t) => !ELEMENTS.includes(t) && !['Sword','Claymore','Polearm','Bow','Catalyst','Other Weapons'].includes(t)) : [];
  const actionCost = isChar ? [] : parseNanokaActionCost(n);
  const effect = isChar ? '' : (info.effect || stripMarkup(n.talent?.desc || c.desc || ''));
  let costText = isChar ? '' : (info.costLine?.replace(/^Cost:\s*/, '') || '');
  if (/^none$/i.test(costText)) costText = '';
  cards[String(c._id)] = {
    id: c._id, slug: c.id, shareId: c.shareId, name: c.name, kind: isChar ? 'character' : 'action',
    typeLine: info.typeLine || (isChar ? 'Character Card' : 'Action Card'),
    category: info.typeLine?.split('Category:')[1]?.split('·')[0]?.trim() || '',
    tags, element, weapon, faction,
    hp: isChar ? (c.attributes?.hp ?? n.hp ?? 10) : undefined,
    energy: isChar ? (c.attributes?.energy ?? 2) : undefined,
    attackType: isChar ? null : (tags.includes('Combat Action') ? 'Combat Action' : 'Fast Action'),
    costText, cost: actionCost, effect, skills,
    image: `images/${c.id}.png`,
    source: c.attributes?.source || '',
  };
}

// Synthetic token cards (generated cards, not part of the 643-card dataset) so the simulator hand editor can add them.
const tokenDefs = [
  ['token_silver_capybara', 'Silver Capybara', [], 'Summons 1 Silver Capybara. (End Phase: Heals your most injured character for 1 HP; Whenever your other Summon deals DMG: gains 1 Ferocity; When discarded with 0 Usage: deals Physical DMG equal to Ferocity; Usage 2)'],
  ['token_lumi_impressive', 'Lumi Unleashes an Impressive Strike!', [], 'Can only be used when Lumi is not on your side of the field. Summons 1 Lumi: Super Power Form. (End Phase: Deals 2 Geo DMG; Usage 1)'],
  ['token_lumi_superduper', 'Lumi Unleashes a Super-duper Impressive Strike!', [], 'Can only be used when Lumi is not on your side of the field. Deals 3 Geo DMG. Summons 1 Lumi: Standard Power Form. (End Phase: Deals 1 Geo DMG; Usage 1)'],
  ['token_friendly_companion', 'Friendly Companion', [{ type: 'unaligned', count: 1 }], 'Select 1 Summon on your side: increase its Usage(s) by 1; immediately trigger its End Phase effect.'],
  ['token_fierce_companion', 'Fierce Companion', [{ type: 'unaligned', count: 1 }], 'Summons 1 Fierce Companion. (End Phase: Deals 2 Physical DMG, then trigger the End Phase effects of all friendly Summons other than this card; Usage 1)'],
  ['token_moondrift_harmony', 'Moondrift Harmony', [{ type: 'unaligned', count: 1 }], 'Summons 1 Moondrift (2 Usages; End Phase: 1 Geo DMG; +1 DMG per extra Harmony enhancement).'],
  ['token_seats_sacred', 'Seats Sacred and Secular', [], 'Switches Furina between Arkhe: Ousia and Arkhe: Pneuma.'],
  ['token_purr_loined_flask', 'Purr-loined Treasure Flask', [{ type: 'unaligned', count: 4 }], 'Deals 2 Anemo DMG to the opposing active character. Then deals 1 Anemo DMG once again.'],
  ['token_aedon', 'Aedon', [{ type: 'unaligned', count: 2 }], 'Deal 1 Geo DMG to a chosen opposing character.'],
  ['token_toy_guard', 'Toy Guard', [], 'Summons 1 Toy Guard. (End Phase: Deals 1 Physical DMG; Usage 2)'],
];
for (const [id, name, cost, effect] of tokenDefs) {
  cards[id] = { id, slug: id, shareId: null, name, kind: 'action', typeLine: 'Token Card', category: 'Token', tags: ['Undiscoverable'], element: '', weapon: '', faction: [], costText: cost.map(c => `${c.count} ${c.type === 'unaligned' ? 'Unaligned' : c.type}`).join(' + '), cost, effect, skills: [], image: '', source: 'Generated token (simulator)' };
}

// shareId -> id map & card list
const shareMap = {};
for (const c of Object.values(cards)) if (c.shareId != null) shareMap[String(c.shareId)] = String(c.id);
await writeFile(join(HERE, 'data', 'cards.json'), JSON.stringify({ generatedAt: new Date().toISOString(), cards, shareMap }, null, 0));

// Preset decks (names only; resolve to ids)
const presets = [
  ["Linnea + Furina + Jahoda — MA", ["Linnea","Furina","Jahoda"], [["Master Adventurer",2],["Lost Legacies in the Sand",1],["Witch's Homework",2],["Stormterror's Lair",2],["To the Moon",2],["Strategize",2],["Shadow of the Sand King",2],["Flowing Rings",2],["Narration Footnotes",2],["Moonsign: Ascendant Gleam",2],["Changing Shifts",1],["Katheryne",1],["Genius's Upgrade Technique",2],["Cleaning Time",2],["\"A Blessing From 'M'\"",2],["Ultimate Surfing Buddy!",1],["The Legend of Vennessa",2]]],
  ["Linnea + Furina + Albedo — MA", ["Linnea","Furina","Albedo"], [["Master Adventurer",2],["Witch's Homework",2],["Stormterror's Lair",2],["To the Moon",2],["In Every House a Stove",1],["Book of Blinding Light",1],["Strategize",2],["\"An Adventure Through the Morning Mist\"",2],["Elemental Resonance: Woven Stone",2],["Shadow of the Sand King",2],["Changing Shifts",2],["Narration Footnotes",2],["\"A Blessing From 'M'\"",2],["Ultimate Surfing Buddy!",1],["The Legend of Vennessa",2],["Heavy Strike",2],["Genius's Upgrade Technique",1]]],
  ["Linnea + Furina + Columbina — MA", ["Linnea","Furina","Columbina"], [["Master Adventurer",2],["Lost Legacies in the Sand",1],["Witch's Homework",2],["Stormterror's Lair",2],["To the Moon",2],["Strategize",2],["Countdown to the Show: 3",2],["\"An Adventure Through the Morning Mist\"",2],["Shadow of the Sand King",1],["Moonsign: Ascendant Gleam",2],["\"A Blessing From 'M'\"",2],["Elemental Resonance: Woven Waters",2],["Changing Shifts",1],["Flowing Rings",2],["The Legend of Vennessa",2],["Narration Footnotes",2],["Moon and Homeland",1]]],
  ["Linnea + Columbina + Fischl — MA", ["Linnea","Columbina","Fischl"], [["In Every House a Stove",1],["Master Adventurer",2],["Radiance Over Blossoms and Peaks",1],["Witch's Homework",2],["Stormterror's Lair",2],["To the Moon",2],["\"An Adventure Through the Morning Mist\"",2],["Strategize",2],["Shadow of the Sand King",2],["Flowing Rings",2],["Moonsign: Ascendant Gleam",2],["Narration Footnotes",2],["Ultimate Surfing Buddy!",1],["\"A Blessing From 'M'\"",2],["Genius's Upgrade Technique",1],["Cleaning Time",1],["The Legend of Vennessa",2],["Moon and Homeland",1]]],
  ["Linnea + Eula + Freminet — MA", ["Linnea","Eula","Freminet"], [["Master Adventurer",2],["Witch's Homework",2],["Stormterror's Lair",2],["Lost Legacies in the Sand",1],["Strategize",2],["To the Moon",2],["\"An Adventure Through the Morning Mist\"",2],["The Bestest Travel Companion!",2],["Elemental Resonance: Woven Ice",2],["Elemental Resonance: Shattering Ice",2],["White Iron Greatsword",1],["Countdown to the Show: 3",1],["Narration Footnotes",2],["Ultimate Surfing Buddy!",1],["\"A Blessing From 'M'\"",2],["The Legend of Vennessa",2],["Changing Shifts",2]]],
  ["Linnea + Hydro Tulpa + Columbina — MA", ["Linnea","Hydro Tulpa","Columbina"], [["Master Adventurer",2],["Witch's Homework",2],["Stormterror's Lair",2],["To the Moon",2],["Strategize",2],["\"An Adventure Through the Morning Mist\"",2],["Lost Legacies in the Sand",1],["Elemental Resonance: Woven Waters",2],["Moonsign: Ascendant Gleam",2],["Narration Footnotes",2],["\"A Blessing From 'M'\"",2],["Fell Dragon's Awakening",1],["Countdown to the Show: 3",1],["Genius's Upgrade Technique",2],["Cleaning Time",2],["The Legend of Vennessa",2],["Moon and Homeland",1]]],
  ["Linnea + Mavuika + Furina — MA", ["Linnea","Mavuika","Furina"], [["In Every House a Stove",1],["\"Humanity's Name\" Unfettered",1],["Master Adventurer",2],["Witch's Homework",2],["Stormterror's Lair",2],["To the Moon",2],["\"An Adventure Through the Morning Mist\"",2],["Strategize",2],["Narration Footnotes",2],["\"A Blessing From 'M'\"",2],["Heavy Strike",2],["Changing Shifts",2],["Flowing Rings",1],["Rhythm of the Great Dream",1],["Chang the Ninth",2],["The Legend of Vennessa",2],["Genius's Upgrade Technique",2]]],
  ["Linnea + Emperor + Xiangling — MA", ["Linnea","Emperor of Fire and Iron","Xiangling"], [["In Every House a Stove",1],["Master Adventurer",2],["Crossfire",1],["Witch's Homework",2],["Stormterror's Lair",2],["To the Moon",2],["Strategize",2],["\"An Adventure Through the Morning Mist\"",2],["Changing Shifts",2],["Elemental Resonance: Woven Flames",2],["Elemental Resonance: Fervent Flames",2],["Elemental Transfiguration: Lava Blessing",1],["Fell Dragon's Awakening",2],["\"A Blessing From 'M'\"",2],["Countdown to the Show: 3",1],["Narration Footnotes",2],["The Legend of Vennessa",2]]],
  ["Linnea + Furina + Illuga — NEW", ["Linnea","Furina","Illuga"], [["Master Adventurer",2],["Witch's Homework",2],["Stormterror's Lair",2],["To the Moon",2],["Lost Legacies in the Sand",1],["Strategize",2],["Countdown to the Show: 3",2],["Elemental Resonance: Woven Stone",2],["Moonsign: Ascendant Gleam",2],["Cleaning Time",2],["Narration Footnotes",2],["\"A Blessing From 'M'\"",2],["Genius's Upgrade Technique",2],["Shadow of the Sand King",2],["Flowing Rings",2],["Elk With Fanged Antlers",1]]],
  ["Linnea + Illuga + Mavuika — NEW", ["Linnea","Illuga","Mavuika"], [["Master Adventurer",2],["Witch's Homework",2],["Stormterror's Lair",2],["To the Moon",2],["In Every House a Stove",1],["Lost Legacies in the Sand",1],["Elk With Fanged Antlers",1],["Elemental Transfiguration: Lava Blessing",1],["Moonsign: Ascendant Gleam",2],["Chang the Ninth",2],["Strategize",2],["\"An Adventure Through the Morning Mist\"",2],["Narration Footnotes",2],["Ultimate Surfing Buddy!",2],["Countdown to the Show: 3",1],["Cleaning Time",1],["Genius's Upgrade Technique",1],["\"A Blessing From 'M'\"",1],["Flowing Rings",1],["Moon and Homeland",1]]],
  ["Linnea + Jahoda + Mavuika — NEW", ["Linnea","Jahoda","Mavuika"], [["Master Adventurer",2],["Lost Legacies in the Sand",1],["Witch's Homework",2],["Stormterror's Lair",2],["To the Moon",2],["Strategize",2],["Countdown to the Show: 3",2],["\"An Adventure Through the Morning Mist\"",2],["Moonsign: Ascendant Gleam",2],["Chang the Ninth",2],["Treasure-Seeking Seelie",2],["Cleaning Time",2],["Narration Footnotes",2],["Genius's Upgrade Technique",1],["\"A Blessing From 'M'\"",1],["Ultimate Surfing Buddy!",1],["The Legend of Vennessa",2]]],
  ["Linnea + Illuga + Klee — Crystallize/Lava (no MA)", ["Linnea","Illuga","Klee"], [["Elemental Transfiguration: Lava Blessing",1],["Elemental Resonance: Enduring Rock",2],["Elemental Resonance: Woven Stone",2],["Calx's Arts",2],["Changing Shifts",2],["Leave It to Me!",2],["Moon and Homeland",2],["Moonsign: Ascendant Gleam",2],["Strategize",2],["Tideseal Stone",1],["Knights of Favonius Library",1],["Chang the Ninth",2],["Treasure-Seeking Seelie",2],["Elk With Fanged Antlers",2],["Shadow of the Sand King",1],["Pounding Surprise",1],["Covenant of Rock",1],["The Legend of Vennessa",2]]],
];
const byName = {};
for (const c of Object.values(cards)) byName[c.name] = c;
const decks = [];
for (const [name, chars, entries] of presets) {
  const actionIds = [];
  for (const [cn, count] of entries) {
    const c = byName[cn];
    if (!c) { console.warn('Deck', name, 'MISSING card:', JSON.stringify(cn)); continue; }
    for (let i = 0; i < count; i++) actionIds.push(String(c.id));
  }
  const charIds = chars.map((cn) => { const c = byName[cn]; if (!c) console.warn('Deck', name, 'MISSING char:', cn); return c ? String(c.id) : null; });
  if (actionIds.length !== 30) console.warn('Deck', name, 'action count =', actionIds.length);
  const counts = {};
  for (const id of actionIds) {
    const c = cards[id];
    counts[c.name] = (counts[c.name] || 0) + 1;
  }
  for (const [cn, cnt] of Object.entries(counts)) {
    if (cnt > 2) console.warn('Deck', name, 'ILLEGAL: >2 copies of', cn, cnt);
    if (cnt > 1 && (cards[Object.keys(cards).find(k => cards[k].name === cn)]?.tags || []).includes('Elemental Transfiguration')) console.warn('Deck', name, 'ILLEGAL: >1 copy of Elemental Transfiguration card', cn, cnt);
  }
  decks.push({ name, characters: charIds, cards: actionIds });
}
await writeFile(join(HERE, 'data', 'decks.json'), JSON.stringify(decks, null, 2));
console.log('cards:', Object.keys(cards).length, 'missing md effects:', Object.values(cards).filter(c => c.kind==='action' && !c.effect).length);
console.log('decks:', decks.length);
